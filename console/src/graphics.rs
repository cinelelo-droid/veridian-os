//! Bochs DISPI framebuffer backend, owned by the console-provider thread.
//! No raw physical mapping: init delegates the original bounded foreign
//! untyped only after an exclusive Display claim, and SYS_RETYPE/MAP enforce it.
use crate::desktop::{Desktop, HEIGHT, Pixels, WIDTH};
use crate::theme;
use crate::{desktop_events, file_exchange, files, mouse, pointer};
use core::sync::atomic::{AtomicUsize, Ordering};
use crate::console_log::print;
use libveridian::syscalls::{
    cnode_revoke, ioport_enable, retype, signal, vspace_map_frame_into,
};
use veridian_shared::boot_info::*;
use veridian_shared::ddenv::*;
use veridian_shared::syscall_abi::*;

const FRAMEBUFFER: u64 = 0x6000_0000_0000;
const FRAME_BYTES: usize = 1 << 21;
// Construct resident storage at link time: provider stacks are one page.
static mut DESKTOP: Option<Desktop> = Some(Desktop::new());
static mut ENABLED: bool = false;
static mut ACTIVE: u8 = 0;
static mut READY: bool = false;
static mut DAMAGE: crate::damage::Damage = crate::damage::Damage::new();
static mut REPORT_PENDING: bool = false;
static THEME_REQUESTED: AtomicUsize = AtomicUsize::new(0);
static mut APPLIED_THEME: usize = 0;
static mut APPLIED_ACCENT:u8=0;
static mut APPLIED_STYLE:u64=0;
static mut APPLIED_ACCESS: crate::accessibility::Settings = crate::accessibility::Settings::new();
static POINTER_POSITION: AtomicUsize = AtomicUsize::new(0);
static mut POINTER: pointer::Pointer = pointer::Pointer::new();
static mut PAINTED_POSITION: usize = 0;
static EVENTS: desktop_events::Events = desktop_events::Events::new();
static CANCELLED_POINTER: AtomicUsize = AtomicUsize::new(0);
static APPLICATION_FOCUS: AtomicUsize = AtomicUsize::new(4);
static PREVIOUS_APP: AtomicUsize = AtomicUsize::new(4);
static mut APPLICATION_VISIBLE: bool = false;
static mut WORKSPACE: crate::workspace::Workspace = crate::workspace::Workspace::new();

pub(crate) struct Hidden;
impl Pixels for Hidden {
    fn pixel(&mut self, _: usize, _: usize, _: u32) {}
    fn bounds(&self) -> (usize, usize, usize, usize) {
        (0, 0, 0, 0)
    }
}

pub fn application_focused() -> bool {
    crate::ui_focus::captured(APPLICATION_FOCUS.load(Ordering::Acquire))
}

pub fn input_ready() -> bool {
    EVENTS.room_for_packet() && crate::terminal_available()
}

pub fn request_event(event: desktop_events::Event) -> bool {
    if !EVENTS.push(event) {
        print("[CONSOLE] UI action refused: busy/full (15 intents)\n");
        return false;
    }
    let _ = APPLICATION_FOCUS.try_update(Ordering::AcqRel, Ordering::Acquire, |old| {
        crate::ui_focus::requested(old, event)
    });
    true
}

pub fn request_previous() -> bool {
    let id = PREVIOUS_APP.load(Ordering::Acquire) as u8;
    crate::actions::app_from_value(id)
        .is_some_and(|app| request_event(desktop_events::Event::Open(app)))
}
pub fn cancel_pointer(id: usize) {
    CANCELLED_POINTER.fetch_max(id, Ordering::AcqRel);
    print("[CONSOLE] pointer gesture cancelled\n");
}

fn load_files(workspace: &mut crate::workspace::Workspace, root: files::Root) {
    match file_exchange::EXCHANGE.request(file_exchange::Job::List(root)) {
        Ok(token) => workspace.files.begin(root, token),
        Err(_) => {
            workspace.files.begin(root, 0);
            if workspace.files.complete(0, files::Snapshot::failed("busy")) {crate::file_discovery::accept(workspace,0);}
        }
    }
    print("[FILES] loading root=");
    print(root.path());
    print("\n");
}

fn read_file(browser: &mut files::Browser, name: [u8; 32]) {
    let request = file_exchange::EXCHANGE.request(file_exchange::Job::Read(browser.root, name));
    browser.begin_preview(name, request.unwrap_or(0));
    if request.is_err() {
        browser.complete_preview(0, crate::file_preview::Data::failed("busy"));
    }
    print("[FILES] opening\n");
}

/// Input workers publish position only; painting stays on the sole provider.
pub fn request_pointer(x: usize, y: usize) {
    POINTER_POSITION.store(
        (1 << 20) | x.min(WIDTH - 1) | (y.min(HEIGHT - 1) << 10),
        Ordering::Release,
    );
}

pub fn enable_pointer() {
    request_pointer(mouse::INITIAL.0, mouse::INITIAL.1);
}

#[inline(never)]
pub fn begin_frame() {
    // SAFETY: provider only; the overlay is removed before any frame/text mutation.
    unsafe {
        if ENABLED && (&*(&raw const DESKTOP)).is_some() {
            (&mut *(&raw mut POINTER)).hide(&mut NativePixels);
        }
    }
}

#[inline(never)]
pub fn finish_frame() {
    // SAFETY: provider only; all references end before reply/receive IPC.
    unsafe {
        if !ENABLED { return; }
        let position = POINTER_POSITION.load(Ordering::Acquire);
        if position & (1 << 20) == 0 {
            return;
        }
        if let Some(desktop) = (&*(&raw const DESKTOP)).as_ref() {
            let x = position & 1023;
            let y = (position >> 10) & 1023;
            (&mut *(&raw mut POINTER)).show(&mut NativePixels, desktop.theme(), x, y);
            if position != PAINTED_POSITION {
                PAINTED_POSITION = position;
                print("[CONSOLE] pointer x=");
                decimal(x);
                print(" y=");
                decimal(y);
                print("\n");
            }
        }
    }
}

fn decimal(mut value: usize) {
    let mut bytes = [0u8; 20];
    let mut start = bytes.len();
    loop {
        start -= 1;
        bytes[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    if let Ok(text) = core::str::from_utf8(&bytes[start..]) {
        print(text);
    }
}

/// IRQ/input workers publish intent only. The provider owns all scene changes.
pub fn request_next_theme() {
    let _ = THEME_REQUESTED.try_update(Ordering::AcqRel, Ordering::Acquire, |current| {
        Some((current + 1) % theme::THEMES.len())
    });
}

pub fn claims_match(env: &Ddenv, info: &DisplayBootInfo) -> bool {
    if env.magic != DDENV_MAGIC
        || env.version != DDENV_VERSION
        || info.magic != DISPLAY_BOOT_INFO_MAGIC
        || info.version != DISPLAY_BOOT_INFO_VERSION
    {
        return false;
    }
    if env.device_count == 0 {
        return info.present == 0;
    }
    if env.device_count != 1 || info.present != 1 {
        return false;
    }
    let d = env.devices[0];
    let Some(fb) = info.framebuffer() else {
        return false;
    };
    d.namespace == DEVICE_NS_PLATFORM as u8
        && d.device_id == 1
        && d.class == DDENV_CLASS_DISPLAY
        && d.claim_generation != 0
        && d.access == CLAIM_ACCESS_EXCLUSIVE as u8
        && d.mmio_count == 1
        && d.mmio[0].phys_base == fb.address
        && d.mmio[0].len == 4096
        && d.mmio[0].cap_slot == DISPLAY_CONSOLE_CLAIM_BASE as u16
        && d.mmio[0].chunk_count == 1
        && d.irq_count <= 1
        && d.dma_authority_slot == DDENV_SLOT_NONE
        && d.handle_slot == DISPLAY_CONSOLE_CLAIM_BASE as u16 + 1 + u16::from(d.irq_count)
        && (d.irq_count == 0
            || (d.irq[0].line == 0 && d.irq[0].cap_slot == DISPLAY_CONSOLE_CLAIM_BASE as u16 + 1))
        && fb.address != 0
        && fb.address % FRAME_BYTES as u64 == 0
        && fb.size >= FRAME_BYTES as u64
        && fb.bytes_per_pixel == 4
        && fb.width != 0
        && fb.height != 0
        && fb.stride >= fb.width
        && u64::from(fb.stride)
            .checked_mul(u64::from(fb.height))
            .and_then(|pixels| pixels.checked_mul(4))
            .is_some_and(|bytes| bytes <= fb.size)
        && fb.address.checked_add(fb.size).is_some()
}

fn write_register(index: u16, value: u16) {
    // SAFETY: called only after exact 0x1ce..0x1d0 IoPort enable succeeds.
    unsafe {
        core::arch::asm!("out dx, ax", in("dx") 0x1ceu16, in("ax") index,
            options(nomem, nostack, preserves_flags));
        core::arch::asm!("out dx, ax", in("dx") 0x1cfu16, in("ax") value,
            options(nomem, nostack, preserves_flags));
    }
}

fn read_register(index: u16) -> u16 {
    let value: u16;
    // SAFETY: same exact enabled range; these are the DISPI index/data registers.
    unsafe {
        core::arch::asm!("out dx, ax", in("dx") 0x1ceu16, in("ax") index,
            options(nomem, nostack, preserves_flags));
        core::arch::asm!("in ax, dx", in("dx") 0x1cfu16, out("ax") value,
            options(nomem, nostack, preserves_flags));
    }
    value
}

pub trait ModeIo {
    fn read(&mut self, index: u16) -> u16;
    fn write(&mut self, index: u16, value: u16);
}
struct NativeMode;
impl ModeIo for NativeMode {
    fn read(&mut self, index: u16) -> u16 {
        read_register(index)
    }
    fn write(&mut self, index: u16, value: u16) {
        write_register(index, value);
    }
}

/// The admitted native backend is verified before any mode mutation.
pub fn select_mode(io: &mut impl ModeIo) -> bool {
    let id = io.read(0);
    if !(0xb0c2..=0xb0c5).contains(&id) {
        return false;
    }
    let mut saved = [0u16; 10];
    for index in 1..10 {
        saved[index] = io.read(index as u16);
    }
    for (index, value) in [
        (4, 0),
        (1, WIDTH as u16),
        (2, HEIGHT as u16),
        (3, 32),
        (5, 0),
        (6, WIDTH as u16),
        (8, 0),
        (9, 0),
        (4, 0x41),
    ] {
        io.write(index, value);
    }
    let accepted = io.read(1) == WIDTH as u16
        && io.read(2) == HEIGHT as u16
        && io.read(3) == 32
        && io.read(6) == WIDTH as u16
        && io.read(7) >= HEIGHT as u16
        && io.read(8) == 0
        && io.read(9) == 0
        && io.read(4) & 0x41 == 0x41;
    if !accepted {
        io.write(4, 0);
        for index in [1, 2, 3, 5, 6, 8, 9] {
            io.write(index, saved[index as usize]);
        }
        io.write(4, saved[4]);
    }
    accepted
}

struct NativePixels;
impl pointer::Surface for NativePixels {
    fn read_pixel(&self, x: usize, y: usize) -> u32 {
        if x >= WIDTH || y >= HEIGHT {
            return 0;
        }
        // SAFETY: reads the same RW IoMem cap mapping and checked raster as stores.
        unsafe {
            (FRAMEBUFFER as *const u32)
                .add(y * WIDTH + x)
                .read_volatile()
        }
    }
}
impl Pixels for NativePixels {
    fn pixel(&mut self, x: usize, y: usize, colour: u32) {
        if x >= WIDTH || y >= HEIGHT {
            return;
        }
        let offset = y * WIDTH + x;
        if offset >= FRAME_BYTES / 4 {
            return;
        }
        // SAFETY: a successful 2MiB cap map backs the entire checked raster.
        // DISPI 32bpp stores B,G,R,reserved; colour is 0x00RRGGBB.
        unsafe {
            (FRAMEBUFFER as *mut u32).add(offset).write_volatile(colour);
        }
    }
}

/// AQ02: console-local slot for the second 2 MiB IoMem frame of the display
/// untyped (outside init's claim span 32..44, inside console's own CNode).
const AQUA_ARENA_SLOT: u64 = DISPLAY_CONSOLE_FRAME_SLOT + 1;
/// AQ02 option b: console-local slot where init grants one ordinary 2 MiB
/// RAM frame for the compositor arena (`init/src/console_graphics.rs`,
/// `AQUA_ARENA_RAM_SLOT`; see docs/aqua/AQ02.md "Arena de RAM").
const AQUA_ARENA_RAM_SLOT: u64 = DISPLAY_CONSOLE_FRAME_SLOT + 2;

/// Map the compositor arena's frame 2 right after the visible frame and
/// build the compositor. Off-screen VRAM is preferred (no RAM spent);
/// when the framebuffer untyped is exactly the visible 2 MiB (GOP-sized,
/// F-CNODE-1-4) the RAM frame init granted is used instead. On any
/// refusal the desktop keeps direct composition.
#[inline(never)]
fn aqua_arena() {
    let arena = FRAMEBUFFER + FRAME_BYTES as u64;
    let kind = if retype(DISPLAY_CONSOLE_UNTYPED_SLOT, AQUA_ARENA_SLOT, CAP_TYPE_IOMEM, 21, 1) != u64::MAX {
        if vspace_map_frame_into(AQUA_ARENA_SLOT, 0, arena, FRAME_MAP_WRITE).is_err() {
            let _ = cnode_revoke(AQUA_ARENA_SLOT);
            print("[AQUA] arena unavailable: map refused; direct composition\n");
            return;
        }
        "vram"
    } else if vspace_map_frame_into(AQUA_ARENA_RAM_SLOT, 0, arena, FRAME_MAP_WRITE).is_ok() {
        print("[AQUA] vram tail refused (fb untyped = visible frame); using ram arena\n");
        "ram"
    } else {
        print("[AQUA] arena unavailable: retype refused, no ram grant; direct composition\n");
        return;
    };
    // SAFETY: provider thread; frame 43 and the arena frame now map 4 MiB
    // contiguously at FRAMEBUFFER.
    if unsafe { crate::aqua::init(FRAMEBUFFER as usize, crate::layout::NATIVE.window_radius as i32) } {
        print("[AQUA] compositor ready arena=");
        print(kind);
        print(" frames=43,");
        print(if kind == "vram" { "44" } else { "45" });
        print(" layers=1 shadows=active,inactive vibrancy=menu,dock\n");
    }
}

pub fn initialize(provider_tcb: u64) -> bool {
    // SAFETY: init always installs this initialized readonly page in console.
    let info = unsafe { &*(DISPLAY_BOOT_INFO_VADDR as *const DisplayBootInfo) };
    if info.present != 1 {
        print("[CONSOLE] graphics unavailable: no display grant\n");
        return false;
    }
    if ioport_enable(provider_tcb, DISPLAY_CONSOLE_VBE_IO_SLOT).is_err() {
        print("[CONSOLE] graphics unavailable: video port refused\n");
        return false;
    }
    if !(0xb0c2..=0xb0c5).contains(&read_register(0)) {
        print("[CONSOLE] graphics unavailable: unsupported video backend\n");
        return false;
    }
    if retype(
        DISPLAY_CONSOLE_UNTYPED_SLOT,
        DISPLAY_CONSOLE_FRAME_SLOT,
        CAP_TYPE_IOMEM,
        21,
        1,
    ) == u64::MAX
        || vspace_map_frame_into(
            DISPLAY_CONSOLE_FRAME_SLOT,
            0,
            FRAMEBUFFER,
            FRAME_MAP_WRITE | FRAME_MAP_WC,
        )
        .is_err()
    {
        let _ = cnode_revoke(DISPLAY_CONSOLE_FRAME_SLOT);
        print("[CONSOLE] graphics unavailable: framebuffer map refused\n");
        return false;
    }
    if !select_mode(&mut NativeMode) {
        let _ = cnode_revoke(DISPLAY_CONSOLE_FRAME_SLOT);
        print("[CONSOLE] graphics unavailable: mode readback refused; prior mode restored\n");
        return false;
    }
    aqua_arena();
    // Keep device/service readiness ahead of the first expensive composition.
    // User WRITE/READ begins after registration and the startup client's CLOSE.
    // SAFETY: this function and every later renderer access run on the provider.
    unsafe {
        ENABLED = true;
        (&mut *(&raw mut DAMAGE)).full();
    }
    print("[CONSOLE] graphics ready backend=bochs width=800 height=600 stride=800 bpp=32\n");
    true
}

// Submit directly from resident model storage; never materialize a document on this stack.
#[inline(never)]
fn submit_document(
    workspace: &mut crate::workspace::Workspace,
    kind: crate::document_ops::Kind,
    name: [u8; 32],
) -> bool {
    use crate::document_ops::{CHANNEL, Kind};
    let result = match kind {
        Kind::Save => CHANNEL.submit(
            kind,
            name,
            workspace.notes.revision,
            workspace.notes.document.text.value(),
        ),
        Kind::Remove => CHANNEL.submit(kind, name, 0, &[]),
        Kind::Copy(_) => CHANNEL.submit(kind, name, 0, &[]),
    };
    match result {
        Ok(token) => {
            match kind {
                Kind::Save => {
                    workspace.notes.pending = Some(token);
                    workspace.notes.status = Some("A guardar uma copia na RAM...");
                }
                Kind::Remove => {
                    workspace.pending_remove = Some(token);
                    workspace.file_notice = Some("A remover da RAM...");
                }
                Kind::Copy(_) => {
                    workspace.pending_copy = Some(token);
                    workspace.file_notice = Some("A copiar para a RAM...");
                }
            }
            workspace.dialog = None;
            true
        }
        Err(_) => {
            if let Some(dialog) = workspace.dialog.as_mut() {
                dialog.error = Some("Operacao ocupada. Tenta quando terminar.");
            }
            false
        }
    }
}
#[inline(never)]
unsafe fn accept_document(workspace: &mut crate::workspace::Workspace) -> bool {
    if let Some(completion) = crate::document_ops::CHANNEL.take_completion() {
        if workspace.document_complete(completion) {
            workspace.pointer_capture = None;
            unsafe {
                (&mut *(&raw mut DAMAGE)).full();
                REPORT_PENDING = true;
            }
            let scheduled=crate::file_workflows::drive(workspace,&crate::document_ops::CHANNEL);
            if workspace.refresh_after_document() {
                load_files(workspace, files::Root::Ram);
                return true;
            }
            return scheduled;
        }
    }
    false
}

// Provider automatic stacks are one page. Keep copied completions out of paint's call chain.
#[inline(never)]
unsafe fn route_inputs(workspace: &mut crate::workspace::Workspace, desktop: &mut Desktop) -> bool {
    let Some(_input_lease) = crate::lease_input() else {
        return false;
    };
    let mut wake_worker = false;
    unsafe {
        use crate::{actions::App, workspace::Command};
        let focus_before = APPLICATION_FOCUS.load(Ordering::Acquire);
        workspace.cancel_pointer_through(CANCELLED_POINTER.load(Ordering::Acquire));
        for _ in 0..15 {
            let Some(event) = EVENTS
                .pop_when(|event| !workspace.terminal_key(event) || crate::terminal_available())
            else {
                break;
            };
            let before = crate::repaint::Before::new(workspace);
            let command = workspace.handle(event);
            if !matches!(command, Command::None | Command::File(files::Change::None)) {
                REPORT_PENDING = !matches!(command, Command::TerminalByte(_)) || REPORT_PENDING;
            }
            match command {
                Command::File(files::Change::Load(root)) => {
                    load_files(workspace, root);
                    wake_worker = true;
                }
                Command::File(files::Change::ReadAt(place))=>{
                    workspace.files.open_place(place);read_file(&mut workspace.files,place.name);wake_worker=true;
                }
                Command::File(files::Change::Read(name)) => {
                    read_file(&mut workspace.files, name);
                    wake_worker = true;
                }
                Command::File(files::Change::Inspect(row)) => {
                    let token=file_exchange::EXCHANGE.request(file_exchange::Job::Inspect(workspace.files.root,row.name));
                    workspace.files.begin_inspection(row,token.unwrap_or(0));
                    if token.is_err() {workspace.files.complete_inspection(0,crate::file_inspect::Report::failed(userland_rt::streams::Error::Busy));}
                    else {wake_worker=true;}
                }
                Command::RefreshMonitor => {
                    match crate::monitor::EXCHANGE.request(()) {
                        Ok(token) => workspace.monitor.begin(token),
                        Err(_) => {
                            workspace.monitor.begin(0);
                            workspace.monitor.complete(crate::monitor::Completion {
                                token: 0,
                                content: Err(userland_rt::streams::Error::Busy.into()),
                            });
                        }
                    }
                    wake_worker = true;
                }
                Command::TerminalWork => {if let Err(e)=crate::terminal_suite::perform(workspace,desktop,&mut |bytes|crate::terminal_stage(bytes)){workspace.workbench.status=Some(e);}}
                Command::Jobs => {wake_worker |= crate::file_workflows::drive(workspace,&crate::document_ops::CHANNEL);}
                Command::Save => {
                    if let Some(dialog) = workspace.dialog.as_ref() {
                        wake_worker |= submit_document(
                            workspace,
                            crate::document_ops::Kind::Save,
                            dialog.name.bytes,
                        );
                    }
                }
                Command::Remove(name) => {
                    wake_worker |=
                        submit_document(workspace, crate::document_ops::Kind::Remove, name);
                }
                Command::Copy(source, name) => {
                    wake_worker |= submit_document(workspace, crate::document_ops::Kind::Copy(source), name);
                }
                Command::TerminalByte(byte) => {
                    if !crate::terminal_input(byte) {
                        print("[CONSOLE] UI terminal input refused: ring full\n");
                    } else {
                        print("[CONSOLE] UI terminal byte forwarded\n");
                    }
                }
                Command::TerminalScroll(pages) => {
                    if desktop.scroll(pages) { (&mut *(&raw mut DAMAGE)).full(); }
                }
                Command::Transcript=>{
                    match workspace.capture_terminal(desktop) {
                        Ok(lines)=>{print("[TRANSCRIPT] lines=");decimal(lines);print(" bytes=");decimal(workspace.notes.document.text.len);print(" status=ready\n");}
                        Err(error)=>{print("[TRANSCRIPT] status=");print(error);print("\n");}
                    }
                }
                Command::TerminalSearch(event) => {
                    desktop.search_event(event);
                    (&mut *(&raw mut DAMAGE)).full();
                }
                Command::NextTheme => request_next_theme(),
                Command::Theme(index) => {
                    THEME_REQUESTED.store(index % theme::THEMES.len(), Ordering::Release);
                }
                _ => {}
            }
            before.invalidate(workspace, &mut *(&raw mut DAMAGE));
            if workspace.active == App::Terminal
                && matches!(
                    event,
                    desktop_events::Event::Terminal | desktop_events::Event::Key(27)
                )
            {
                print("[FILES] terminal\n");
            }
        }
        // A newer input-side focus request wins over this consumed batch.
        let _ = APPLICATION_FOCUS.compare_exchange(
            focus_before,
            (focus_before & !255)
                | workspace.session.visible.map(|app| crate::ui_focus::destination(app,
                    workspace.workbench.open || workspace.launcher.open || workspace.session.panel != crate::session::Panel::None || workspace.terminal_search)).unwrap_or(0),
            Ordering::AcqRel,
            Ordering::Acquire,
        );
        PREVIOUS_APP.store(
            workspace.launcher.previous(workspace.active) as usize,
            Ordering::Release,
        );
        APPLICATION_VISIBLE = workspace.session.visible != Some(App::Terminal)
            || workspace.workbench.open || workspace.launcher.open || workspace.session.panel != crate::session::Panel::None;
        ACTIVE = if APPLICATION_VISIBLE {
            workspace.active as u8
        } else {
            0
        };
    }
    wake_worker
}
#[inline(never)]
unsafe fn accept_monitor(workspace: &mut crate::workspace::Workspace) {
    use crate::actions::App;
    unsafe {
        if let Some(result) = crate::monitor::EXCHANGE.take() {
            if workspace.monitor.complete(result) {
                crate::process_suite::accept(workspace);
                REPORT_PENDING=true;
                workspace.pointer_capture = None;
                if workspace.active == App::Processes { (&mut *(&raw mut DAMAGE)).full(); }
            }
        }
    }
}
// Provider-only resident slot: extracting the mailbox cannot leave another payload
// on the stack while dispatching the preview. No IPC or reentrant paint here.
static mut FILE_COMPLETION: Option<file_exchange::Completion> = None;
// Finish mailbox extraction before dispatching a potentially nested preview update.
#[inline(never)]
fn take_file_completion() -> Option<file_exchange::Completion> {
    file_exchange::EXCHANGE.take()
}
#[inline(never)]
unsafe fn accept_files(workspace: &mut crate::workspace::Workspace) {
    use crate::actions::App;
    unsafe {
        let pending = &mut *(&raw mut FILE_COMPLETION);
        *pending = take_file_completion();
        if let Some(completion) = pending.as_ref() {
            let listing = matches!(&completion.content, file_exchange::Content::Listing(_));
            let changed = match &completion.content {
                file_exchange::Content::Listing(snapshot) => workspace.files.complete(completion.token, *snapshot),
                file_exchange::Content::Preview(data) => workspace.preview_complete(completion.token,*data),
                file_exchange::Content::Inspection(report)=>workspace.files.complete_inspection(completion.token,*report),
            };
            if changed && listing {
                crate::file_discovery::accept(workspace,completion.token);
                REPORT_PENDING=true;
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::file_discovery::supported(t)) {
                    (&mut *(&raw mut DAMAGE)).add(crate::layout::Rect::new(108,104,584,400));
                }
            }
            if changed {
                workspace.pointer_capture = None;
                if workspace.active == App::Files { (&mut *(&raw mut DAMAGE)).full(); }
            }
        }
        *pending = None;
    }
}

/// At most24 scanlines per door request, after replying. Dirty bands share the
/// same budget as initial composition; new input never restarts unrelated bands.
/// The app scene: wallpaper, window chrome and the active application.
#[inline(never)]
fn paint_scene(workspace: &crate::workspace::Workspace, desktop: &Desktop, strip: &mut impl Pixels) {
    if workspace.session.visible != Some(crate::actions::App::Terminal) {
        workspace.paint(strip, desktop.theme());
    } else {
        desktop.paint_in(strip, workspace.session.layout());
        if workspace.workbench.open {crate::workbench::paint(workspace,strip,desktop.theme());}
    }
}

/// Global layers above every window: menu titles, Dock, launcher, panels.
#[inline(never)]
fn paint_overlays(workspace: &crate::workspace::Workspace, desktop: &Desktop, strip: &mut impl Pixels) {
    crate::components::toolbar(strip,desktop.theme(),workspace.session.layout(),
        workspace.session.visible.map(|app| app as u8).unwrap_or(255));
    // AQ07/08/09/23: Aqua menu bar, Dock and chrome under the panels.
    crate::aqua_shell::paint_under(workspace,strip,desktop.theme());
    crate::desktop_suite::space_badge(workspace,strip,desktop.theme());
    // SAFETY: provider-only flag read.
    let ready = unsafe { READY };
    desktop.readiness(strip, ready);
    workspace.launcher.paint(strip, desktop.theme());
    crate::session_view::paint(workspace,strip,desktop.theme());
    crate::aqua_shell::paint_over(workspace,strip,desktop.theme(),ready);
}

/// AQ02: desktop layer into the strip buffer, the app into its window
/// surface, window composed with shadow and AA corners, overlays on top,
/// then one store per pixel to the visible raster.
#[inline(never)]
fn aqua_area(workspace: &crate::workspace::Workspace, desktop: &Desktop, area: crate::layout::Rect) {
    use crate::aqua;
    let layout = workspace.session.layout();
    let theme = desktop.theme();
    let active = !(workspace.launcher.open || workspace.dialog.is_some()
        || workspace.session.panel != crate::session::Panel::None);
    // SAFETY: provider only; both frames were mapped by `initialize`.
    unsafe {
        let key = (APPLIED_THEME as u64) ^ (u64::from(APPLIED_ACCENT) << 8) ^ (APPLIED_STYLE << 16)
            ^ ((layout as *const crate::layout::Layout as u64) << 1);
        aqua::backdrops(theme, layout, key);
        aqua::place(layout, workspace.session.visible.is_some(), active);
    }
    let mut strip = aqua::AquaPixels::strip(area);
    if aqua::window_visible() {
        if workspace.session.visible == Some(crate::actions::App::Terminal) {
            crate::components::scene(&mut strip, theme, layout);
        } else {
            crate::components::scene_with_hint(&mut strip, theme, layout, workspace.hint());
        }
        let clip = aqua::intersect(area, layout.window);
        if clip.width != 0 && clip.height != 0 {
            paint_scene(workspace, desktop, &mut aqua::AquaPixels::surface(clip));
        }
        // SAFETY: provider only, after init.
        unsafe { aqua::compose(area) };
    } else {
        paint_scene(workspace, desktop, &mut strip);
    }
    paint_overlays(workspace, desktop, &mut strip);
    // SAFETY: the visible raster is the mapped frame 1.
    unsafe { aqua::present(area, FRAMEBUFFER as *mut u32) };
}

pub fn compose_step() {
    use crate::actions::App;
    let mut wake_worker = false;
    // SAFETY: only the provider calls this after replying; no IPC in paint.
    unsafe {
        if !ENABLED { return; }
        if let Some(desktop) = (&mut *(&raw mut DESKTOP)).as_mut() {
            let workspace = &mut *(&raw mut WORKSPACE);
            crate::terminal_suite::sync(workspace,desktop);
            wake_worker = route_inputs(workspace,desktop);
            if workspace.term.pending.is_some(){if let Err(e)=crate::terminal_suite::perform(workspace,desktop,&mut |bytes|crate::terminal_stage(bytes)){workspace.workbench.status=Some(e);}(&mut *(&raw mut DAMAGE)).add(crate::layout::Rect::new(108,104,584,400));}
            crate::terminal_suite::sync(workspace,desktop);
            desktop.search.open=workspace.terminal_search;
            if workspace.session.visible==Some(App::Terminal) && desktop.search.open && desktop.search.dirty {
                desktop.refresh_search(None);
                (&mut *(&raw mut DAMAGE)).full();
            }
            accept_monitor(workspace);
            accept_files(workspace);
            wake_worker |= accept_document(workspace);
            let requested = THEME_REQUESTED.load(Ordering::Acquire);
            workspace.preferences.theme_index = requested % theme::THEMES.len();
            if requested != APPLIED_THEME || workspace.preferences.access != APPLIED_ACCESS || workspace.preferences.accent != APPLIED_ACCENT || workspace.personal.revision != APPLIED_STYLE {
                workspace.pointer_capture = None;
                desktop.set_accessible(theme::at_generation(requested),workspace.preferences.access);
                if !workspace.preferences.access.contrast {desktop.set_accent(crate::appearance::colour(theme::at_generation(requested),workspace.preferences.accent));}
                desktop.set_personalization(workspace.personal.live,workspace.preferences.access);
                crate::desktop_style::publish(desktop.theme().dock_order);
                APPLIED_STYLE=workspace.personal.revision;
                APPLIED_ACCENT=workspace.preferences.accent;
                APPLIED_ACCESS=workspace.preferences.access;
                APPLIED_THEME = requested;
                (&mut *(&raw mut DAMAGE)).full();
            }
            let damage = &mut *(&raw mut DAMAGE);
            crate::aqua_shell::tick(workspace, desktop.theme(), POINTER_POSITION.load(Ordering::Acquire), damage);
            if let Some(area) = damage.take() {
                if (*(&raw const crate::aqua::STATE)).ready {
                    aqua_area(workspace, desktop, area);
                } else {
                    let mut strip = crate::damage::Clip { pixels: &mut NativePixels, area };
                    paint_scene(workspace, desktop, &mut strip);
                    paint_overlays(workspace, desktop, &mut strip);
                }
            }
            if damage.idle() && (REPORT_PENDING || damage.finishable()) {
                let work = damage.finish().unwrap_or_default();
                REPORT_PENDING = false;
                print("[RENDER] strips="); decimal(work.strips);
                print(" pixels="); decimal(work.pixels);
                print(" full="); decimal(usize::from(work.full)); print("\n");
                print("[CONSOLE] desktop composed strips="); decimal(work.strips); print("\n");
                print("[CONSOLE] desktop theme=");
                for &byte in desktop.theme().name {
                    let bytes = [byte];
                    if let Ok(text) = core::str::from_utf8(&bytes) {
                        print(text);
                    }
                }
                print("\n");
                if workspace.session.visible == Some(crate::actions::App::Terminal) {
                    print("[TERMINAL] history="); decimal(desktop.history.len);
                    print(" offset="); decimal(desktop.history.offset); print("\n");
                    print("[TERMSEARCH] open="); decimal(usize::from(desktop.search.open));
                    print(" matches="); decimal(desktop.search.count);
                    print(" row="); decimal(desktop.search.selected.map_or(0,|h|h.row));
                    print(" col="); decimal(desktop.search.selected.map_or(0,|h|h.col));
                    print(" query="); if let Ok(q)=core::str::from_utf8(desktop.search.query.value()) { print(q); }
                    print(" status=ready\n");
                }
                if workspace.active==App::Calculator {
                    print("[CALC] input=");if let Ok(value)=core::str::from_utf8(workspace.calculator.input.value()) {print(value);}
                    print(" result=");if let Some(value)=workspace.calculator.result {let mut digits=[0;21];if let Ok(s)=core::str::from_utf8(crate::calculator::number(value,&mut digits)) {print(s);}}else {print("none");}
                    print(" history=");decimal(workspace.calculator.len);print(" status=");print(workspace.calculator.error.unwrap_or("ready"));print("\n");
                }
                if workspace.workbench.open {
                    print("[HUB] help=");decimal(usize::from(workspace.workbench.hub.help));
                    print(" collection=");decimal(workspace.workbench.index.filter as usize);
                    print(" favorites=");decimal(workspace.workbench.index.favorites as usize);
                    print(" recent=");decimal(workspace.workbench.index.recent_len);
                    print(" clips=");decimal(workspace.notes.clips.len);
                    print(" armed=");decimal(workspace.workbench.hub.armed as usize);print("\n");
                    print("[WORKBENCH] mode=");decimal(match workspace.workbench.mode {crate::workbench::Mode::Catalog=>0,crate::workbench::Mode::Tool(t)=>t as usize+1});
                    print(" query=");if let Ok(s)=core::str::from_utf8(workspace.workbench.query.value()){print(s);}
                    print(" selected=");decimal(workspace.workbench.selected);print(" value=");if let Some(v)=workspace.workbench.value{decimal(v as usize);}else{print("none");}
                    print(" result=");if let Ok(s)=core::str::from_utf8(workspace.workbench.result.value()){print(s);}
                    print(" status=");print(workspace.workbench.status.unwrap_or("ready"));print("\n");
                }
                print("[NAVIGATION] length=");decimal(workspace.portal.history.len);
                print(" cursor=");decimal(workspace.portal.history.cursor);
                print(" app=");decimal(workspace.active as usize);print(" space=");decimal(workspace.session.space+1);print("\n");
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::desktop_portal::supported(t)) {
                    print("[PORTAL] links=");decimal(workspace.portal.links.len);print(" filter=");decimal(workspace.portal.filter as usize);
                    print(" editing=");decimal(usize::from(workspace.portal.editing));print(" name=");
                    if let Ok(name)=core::str::from_utf8(workspace.portal.name.value()){print(name);}print("\n");
                }
                if workspace.session.panel==crate::session::Panel::Activity {
                    print("[NOTICES] filter=");decimal(workspace.portal.notices.filter as usize);print(" quiet=");decimal(usize::from(workspace.activity.quiet));
                    print(" visible=");decimal(workspace.portal.notices.count(&workspace.activity));print(" selected=");decimal(workspace.activity.selected.unwrap_or(0) as usize);
                    print(" preview=");decimal(usize::from(workspace.portal.notices.preview));print(" query=");if let Ok(query)=core::str::from_utf8(workspace.portal.notices.query.value()){print(query);}print("\n");
                }
                print("[STYLE] accent=");decimal(workspace.preferences.accent as usize);print(" colour=");decimal(desktop.theme().palette.accent as usize);print("\n");
                print("[SUITE] space=");decimal(workspace.session.space+1);
                print(" panel=");decimal(usize::from(workspace.workbench.open));
                print(" checkpoints=");decimal(workspace.notes.recovery.len);
                print(" table_rows=");decimal(workspace.table.table.rows);print(" table_cols=");decimal(workspace.table.table.cols);
                print(" table_edit=");decimal(usize::from(workspace.table.editing));
                print(" profile=");decimal(workspace.profiles.selected);print(" profile_theme=");decimal(workspace.profiles.draft.settings.theme);
                print(" profile_accent=");decimal(workspace.profiles.draft.settings.accent as usize);print(" profile_caret=");decimal(usize::from(workspace.profiles.draft.settings.access.caret));
                print(" compare=");decimal(workspace.comparison.verdict() as usize);print(" differences=");decimal(workspace.comparison.visit(|_|{}));print("\n");
                print("[SPACES] current=");decimal(workspace.session.space+1);print(" views=");decimal(workspace.session.count());print(" files_home=");decimal(workspace.session.home(App::Files)+1);print(" notes_home=");decimal(workspace.session.home(App::Notes)+1);print("\n");
                if workspace.workbench.open {
                    let s=&workspace.productivity;
                    print("[PRODUCTIVITY] tasks=");decimal(s.tasks.len);print(" done=");decimal(s.tasks.completed());
                    print(" json_nodes=");decimal(s.json.len);print(" formatted=");decimal(usize::from(s.json.formatted));print(" preview=");decimal(usize::from(s.json.preview));
                    print(" hunks=");decimal(s.merge.len);print(" accepted=");decimal(s.merge.accepted);
                    print(" matches=");decimal(s.replace.total());print(" plan=");decimal(usize::from(s.replace.ready));print(" preset=");decimal(usize::from(s.preset.preset.is_some()));print(" preset_bytes=");decimal(s.preset.text.len);print("\n");
                    print("[PRODUCTIVITY_INPUT] task=");if let Ok(s)=core::str::from_utf8(s.tasks.input.value()){print(s);}print(" query=");if let Ok(s)=core::str::from_utf8(s.replace.query.value()){print(s);}print(" value=");if let Ok(s)=core::str::from_utf8(s.replace.value.value()){print(s);}print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::workflow_suite::supported(t)) {
                    let s=&workspace.workflows;
                    print("[WORKFLOW] source=");decimal(s.source.len);print(" ready=");decimal(usize::from(s.ready));
                    print(" bytes=");decimal(workspace.workbench.scratch.len);print(" selected=");decimal(s.selected);
                    print(" rows=");decimal(s.chart.len);print(" hits=");decimal(s.hits.len);print(" top=");decimal(s.top);
                    print(" input=");if let Ok(v)=core::str::from_utf8(s.input.value()){print(v);}print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::creative_suite::supported(t)) {
                    let c=&workspace.creative;
                    print("[CREATIVE] pixels=");decimal(c.studio.bits.iter().map(|v|v.count_ones()as usize).sum());
                    print(" contacts=");decimal(c.contacts.len);print(" focus=");decimal(c.contacts.focus);print(" cell=");decimal(c.sheet.selected);print(" sheet_input=");if let Ok(v)=core::str::from_utf8(c.sheet.input.value()){print(v);}
                    print(" preview=");decimal(usize::from(c.pipeline.ready));print(" hash=");if let Ok(v)=core::str::from_utf8(c.digest.hash.value()){print(v);}print("\n");
                    print("[CREATIVE_INPUT] name=");if let Ok(v)=core::str::from_utf8(c.contacts.draft.name.value()){print(v);}print(" email=");if let Ok(v)=core::str::from_utf8(c.contacts.draft.email.value()){print(v);}print(" phone=");if let Ok(v)=core::str::from_utf8(c.contacts.draft.phone.value()){print(v);}
                    print(" prefix=");if let Ok(v)=core::str::from_utf8(c.pipeline.prefix.value()){print(v);}print(" width=");if let Ok(v)=core::str::from_utf8(c.pipeline.width.value()){print(v);}print(" expected=");if let Ok(v)=core::str::from_utf8(c.digest.expected.value()){print(v);}print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::essentials::supported(t)) {
                    let e=&workspace.essentials;
                    print("[ESSENTIALS] agenda=");decimal(e.agenda.len);print(" editing=");decimal(usize::from(e.agenda.editing.is_some()));
                    print(" snippets=");decimal(e.snippets.len);print(" codec_bytes=");decimal(e.codec.output.len);print(" codec_ready=");decimal(usize::from(e.codec.ready));
                    print(" finance_ready=");decimal(usize::from(e.finance.ready));print(" layouts=");decimal(e.layouts.entries.iter().flatten().count());print("\n");
                    print("[ESSENTIALS_INPUT] date=");if let Ok(s)=core::str::from_utf8(e.agenda.input.value()){print(s);}print(" title=");if let Ok(s)=core::str::from_utf8(e.agenda.title.value()){print(s);}
                    print(" snippet=");if let Ok(s)=core::str::from_utf8(e.snippets.name.value()){print(s);}print(" amount=");if let Ok(s)=core::str::from_utf8(e.finance.amount.value()){print(s);}
                    print(" rate=");if let Ok(s)=core::str::from_utf8(e.finance.rate.value()){print(s);}print(" layout=");if let Ok(s)=core::str::from_utf8(e.layouts.name.value()){print(s);}print("\n");
                }
                if workspace.workbench.open && workspace.workbench.mode==crate::workbench::Mode::Tool(crate::workbench::Tool::Table) {
                    print("[TABLE] row=");decimal(workspace.table.row);print(" col=");decimal(workspace.table.col);print(" editing=");decimal(usize::from(workspace.table.editing));
                    print(" value=");for &b in workspace.table.table.cell(workspace.table.row,workspace.table.col){let byte=if matches!(b,32..=126){b}else{b'.'};let a=[byte];if let Ok(s)=core::str::from_utf8(&a){print(s);}}
                    print(" input=");for &b in workspace.table.input.value(){let byte=if matches!(b,32..=126){b}else{b'.'};let a=[byte];if let Ok(s)=core::str::from_utf8(&a){print(s);}}print("\n");
                }
                if workspace.active==App::Files {
                    print("[PLACES] mode=");decimal(workspace.files.places.mode as usize);print(" favorites=");decimal(workspace.files.places.favorite_count());print(" recent=");decimal(workspace.files.places.recent_count());print("\n");
                }
                if workspace.active==App::Notes && workspace.notes.tools.open {
                    let stats=crate::text_tools::stats(workspace.notes.document.text.value());
                    print("[TEXTTOOLS] words=");decimal(stats.words);print(" lines=");decimal(stats.lines);print(" query=");if let Ok(s)=core::str::from_utf8(workspace.notes.tools.line.value()) {print(s);}print(" status=");print(workspace.notes.tools.error.unwrap_or("ready"));print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::file_workflows::supported(t)) {
                    print("[FILEFLOW] recent=");decimal(workspace.fileflow.recent.len);print(" filter=");decimal(workspace.fileflow.filter as usize);
                    print(" marked=");decimal(workspace.fileflow.marked.count_ones()as usize);print(" prefix=");if let Ok(s)=core::str::from_utf8(workspace.fileflow.input.value()){print(s);}print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::personalization::supported(t)) {
                    print("[STYLE] revision=");decimal(workspace.personal.revision as usize);print(" wall=");decimal(workspace.personal.live.wallpaper as usize);
                    print(" draft=");decimal(workspace.personal.draft.wallpaper as usize);print(" custom=");decimal(usize::from(workspace.personal.live.custom_theme));
                    print(" dock=");for id in workspace.personal.live.dock.ids(){decimal(id as usize);print(",");}
                    print(" captured=");decimal(usize::from(workspace.personal.imported.is_some()));print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::terminal_suite::supported(t)) {
                    print("[TERMINAL_INPUT] text=");if let Ok(s)=core::str::from_utf8(workspace.term.input.value()){print(s);}print(" value=");if let Ok(s)=core::str::from_utf8(workspace.term.value.value()){print(s);}print(" ready=");decimal(usize::from(workspace.term.ready));print("\n");
                }
                if workspace.workbench.open {print("[COMMAND_INDEX] capacity=128 favorites_hi=");decimal(workspace.workbench.index.favorites_hi as usize);print("\n");}
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::editing_suite::supported(t)) {
                    print("[EDITING] ready=");decimal(usize::from(workspace.editing.ready));print(" analyzed=");decimal(usize::from(workspace.editing.analyzed));print(" option=");decimal(workspace.editing.option);print(" pairs=");decimal(workspace.editing.scan.len);print(" marks=");decimal(workspace.editing.marks.len);print(" applied=");decimal(workspace.editing.applied);print(" input=");if let Ok(s)=core::str::from_utf8(workspace.editing.input.value()){print(s);}print(" value=");if let Ok(s)=core::str::from_utf8(workspace.editing.value.value()){print(s);}print("\n");
                }
                if workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::file_discovery::supported(t)) {
                    let s=&workspace.discovery;print("[DISCOVERY] ready=");decimal(s.index.ready()as usize);print(" epoch=");decimal(s.index.epoch as usize);print(" disk=");decimal(s.index.current[0].sequence as usize);print(" ram=");decimal(s.index.current[1].sequence as usize);print(" searches=");decimal(s.searches.len);print(" scope=");decimal(s.scope as usize);print(" compared=");decimal(usize::from(s.compared==Some(s.index.epoch)));print(" differences=");decimal(s.index.delta_count(s.input.value(),s.scope));print(" planned=");decimal(usize::from(s.planned.is_some()));print(" field=");decimal(usize::from(s.field));print(" matches=");decimal(s.index.count(s.input.value(),s.scope));print(" selected=");decimal(s.selected.unwrap_or(0)as usize);print(" errors=");decimal(s.index.errors.iter().filter(|e|e.is_some()).count());print(" query=");if let Ok(v)=core::str::from_utf8(s.input.value()){print(v);}print(" name=");if let Ok(v)=core::str::from_utf8(s.name.value()){print(v);}print("\n");
                }
                if matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::arrangement_suite::supported(t)) && workspace.workbench.open {
                    let s=&workspace.arrange;print("[ARRANGE] space=");decimal(workspace.session.space+1);print(" visible=");decimal(workspace.session.visible.map_or(0,|a|a as usize));print(" mask=");decimal(s.mask as usize);print(" dest=");decimal(s.destination as usize+1);print(" plan=");decimal(s.plan.map_or(0,|p|p.kind as usize));print(" version=");decimal(s.history.version as usize);print(" records=");decimal(s.history.len);print(" cursor=");decimal(s.history.cursor);print(" input=");if let Ok(v)=core::str::from_utf8(s.input.value()){print(v);}print("\n");
                    let map=crate::view_arrangement::current(&workspace.session);for (i,app) in crate::session::APPS.iter().enumerate(){print("[VIEW] app=");decimal(*app as usize);print(" space=");decimal(map.homes[i]as usize+1);print(" state=");decimal(map.states[i]as usize);print(" expanded=");decimal(usize::from(map.expanded&(1<<i)!=0));print("\n");}
                }
                if workspace.active==App::Processes || workspace.workbench.open && matches!(workspace.workbench.mode,crate::workbench::Mode::Tool(t) if crate::process_suite::supported(t)) {
                    let s=&workspace.process;print("[PROCESS_DIAG] ready=");decimal(usize::from(s.journal.ready));print(" stamp=");decimal(s.journal.last.observed_us as usize);print(" base=");decimal(usize::from(s.journal.base_ready));print(" watch=");decimal(s.journal.watch_len);print(" alerts=");decimal(s.journal.alerts());print(" events=");decimal(s.journal.event_len);print(" compared=");decimal(usize::from(crate::process_suite::compared(workspace)));print(" changes=");decimal(crate::process_suite::count(workspace,crate::workbench::Tool::ProcessCompare));print(" plan=");decimal(usize::from(s.planned.is_some()));print(" detail=");decimal(usize::from(s.detail));print(" selected=");decimal(s.selected.unwrap_or(0)as usize);print(" input=");if let Ok(v)=core::str::from_utf8(s.input.value()){print(v);}print(" error=");print(s.error.unwrap_or("none"));print("\n");
                }
                print("[TERMINAL_FLOW] history=");decimal(workspace.term.history.len);print(" saved=");decimal(workspace.term.saved.len);print(" marks=");decimal(workspace.term.marks.len);print(" capture=");decimal(usize::from(workspace.term.capture.is_some()));print(" staged=");decimal(workspace.term.staged);print("\n");
                print("[JOBS] count=");decimal(workspace.fileflow.queue.len);print(" active=");decimal(usize::from(workspace.fileflow.queue.active));
                print(" paused=");decimal(usize::from(workspace.fileflow.queue.paused));print(" running=");decimal(usize::from(workspace.fileflow.queue.token.is_some()));
                print(" done=");decimal(workspace.fileflow.queue.items[..workspace.fileflow.queue.len].iter().filter(|j|j.state==crate::file_jobs::State::Done).count());
                print(" failed=");decimal(workspace.fileflow.queue.items[..workspace.fileflow.queue.len].iter().filter(|j|j.state==crate::file_jobs::State::Failed).count());
                print(" waiting=");decimal(workspace.fileflow.queue.items[..workspace.fileflow.queue.len].iter().filter(|j|j.state==crate::file_jobs::State::Waiting).count());print("\n");
                print("[A11Y] contrast=");decimal(usize::from(workspace.preferences.access.contrast));
                print(" caret=");decimal(usize::from(workspace.preferences.access.caret));print(" status=ready\n");
                if let Some(info)=workspace.files.inspection.as_ref().filter(|_|workspace.active==App::Files) {
                    print("[PROPERTIES] name=");if let Ok(name)=core::str::from_utf8(info.row.name()) {print(name);}
                    print(" bytes=");decimal(info.row.size as usize);print(" crc=");decimal(info.result.map_or(0,|r|r.crc as usize));
                    print(" status=");print(info.result.map_or("loading",|r|r.error.map_or("ready",|e|e.name())));print("\n");
                }
                print("[DESKTOP] visible app=");
                decimal(workspace.active as usize);
                print("\n");
                if let Some(target) = crate::pointer_capture::target(workspace) {
                    let scroll = crate::pointer_capture::scroll(workspace, target);
                    print("[SCROLL] app="); decimal(workspace.active as usize);
                    print(" top="); decimal(scroll.top); print(" total="); decimal(scroll.total);
                    print(" page="); decimal(scroll.page);
                    print(" captured="); decimal(usize::from(workspace.pointer_capture.is_some())); print("\n");
                }
                print("[SESSION] visible=");
                decimal(workspace.session.visible.map(|a|a as usize).unwrap_or(0));
                print(" views="); decimal(workspace.session.count());
                print(" panel="); decimal(workspace.session.panel as usize);
                print(" maximized="); decimal(usize::from(workspace.session.layout().window.x == 0));
                print(" notices="); decimal(workspace.activity.len);
                print(" unread="); decimal(workspace.activity.unread());
                print("\n");
                if workspace.launcher.open {
                    print("[LAUNCHER] visible query=");
                    if let Ok(q) = core::str::from_utf8(workspace.launcher.query.value()) {
                        print(q);
                    }
                    print(" count=");
                    decimal(workspace.launcher.count());
                    print(" selected=");
                    decimal(workspace.launcher.selected_id().unwrap_or(0) as usize);
                    print(" top=");
                    decimal(workspace.launcher.top);
                    print("\n");
                }
                if workspace.active == App::Processes {
                    print("[MONITOR] visible rows=");
                    decimal(workspace.monitor.data.len);
                    print(" shown=");
                    decimal(workspace.monitor.count());
                    print(" page=");
                    decimal(workspace.monitor.page);
                    print(" filter=");
                    print(if workspace.monitor.live_only {
                        "live"
                    } else {
                        "all"
                    });
                    print(" status=");
                    print(if workspace.monitor.loading {
                        "loading"
                    } else {
                        workspace.monitor.error.unwrap_or("ready")
                    });
                    print("\n");
                }
                if workspace.active == App::Notes {
                    print("[NOTEBOOK] active=");decimal(workspace.notes.notebook.active);
                    print(" documents=");decimal(workspace.notes.notebook.count());
                    print(" dirty=");decimal(workspace.notes.dirty_count());
                    print(" pending=");decimal(workspace.notes.pending_count());print("\n");
                    print("[NOTES] visible bytes=");
                    decimal(workspace.notes.document.text.len);
                    print(" cursor=");
                    decimal(workspace.notes.document.text.cursor);
                    print(" dirty=");
                    print(if workspace.notes.dirty() { "yes" } else { "no" });
                    print(" pending=");
                    print(if workspace.notes.pending.is_some() {
                        "yes"
                    } else {
                        "no"
                    });
                    print(" status=");
                    print(workspace.notes.status.unwrap_or("ready"));
                    print("\n");
                    print("[EDITOR] selected=");
                    decimal(workspace.notes.selection().map_or(0, |(a, b)| b - a));
                    print(" undo=");
                    decimal(workspace.notes.history.undo_count());
                    print(" redo=");
                    decimal(workspace.notes.history.redo_count());
                    print(" clipboard=");
                    decimal(workspace.notes.clipboard_len());
                    print(" replace="); decimal(usize::from(workspace.notes.search.replace.open));
                    print(" replaced="); decimal(workspace.notes.search.replace.count);
                    print(" query=");
                    if let Ok(query) = core::str::from_utf8(workspace.notes.search.query.value()) {
                        print(query);
                    }
                    print(" matches=");
                    decimal(
                        workspace
                            .notes
                            .search
                            .count(workspace.notes.document.text.value()),
                    );
                    print("\n");
                }
                if let Some(dialog) = workspace.dialog.as_ref() {
                    print("[DIALOG] visible kind=");
                    print(match dialog.kind {
                        crate::dialogs::Kind::Copy(_) => "copy",
                        crate::dialogs::Kind::Save => "save",
                        crate::dialogs::Kind::New => "new",
                        crate::dialogs::Kind::Import => "import",
                        crate::dialogs::Kind::Remove => "remove",
                        crate::dialogs::Kind::CloseTab => "close-tab",
                    });
                    print(" name=");
                    if let Ok(name) = core::str::from_utf8(dialog.name.value()) {
                        print(name);
                    }
                    print("\n");
                }
                let browser = &workspace.files;
                if workspace.active == App::Files {
                    print("[FILES] visible root=");
                    print(browser.root.path());
                    print(" entries=");
                    decimal(browser.snapshot.len);
                    print(" status=");
                    print(if browser.loading {
                        "loading"
                    } else {
                        browser.snapshot.error.unwrap_or("ready")
                    });
                    print("\n");
                    print("[FILES] view shown=");
                    decimal(browser.visible);
                    print(" query=");
                    if let Ok(query) = core::str::from_utf8(browser.query.value()) {
                        print(query);
                    }
                    print(" sort=");
                    print(if browser.sort == files::Sort::Name {
                        "name"
                    } else {
                        "size"
                    });
                    print("\n");
                    if let Some(index) = browser.selected {
                        print("[FILES] selected name=");
                        if let Ok(name) = core::str::from_utf8(browser.snapshot.rows[index].name())
                        {
                            print(name);
                        }
                        print("\n");
                    }
                    if let Some(preview) = browser.preview.as_ref() {
                        print("[FILES] preview name=");
                        let len = preview.name.iter().position(|&b| b == 0).unwrap_or(32);
                        if let Ok(name) = core::str::from_utf8(&preview.name[..len]) {
                            print(name);
                        }
                        print(" bytes=");
                        decimal(preview.data.total as usize);
                        print(" captured=");
                        decimal(preview.data.len);
                        print(" page=");
                        decimal(preview.page);
                        print(" mode=");
                        print(if preview.data.text() && !preview.hex { "text" } else { "hex" });
                        print(" status=");
                        print(if preview.loading {
                            "loading"
                        } else {
                            preview.data.error.unwrap_or("ready")
                        });
                        print("\n");
                    }
                }
                print("[DESKTOP] report complete\n");
            }
        }
    }
    // All model/renderer references end before notification IPC. Multiple
    // queued requests coalesce into the latest stamped root/refresh.
    if wake_worker {
        let _ = signal(veridian_shared::slot_layout::DOMAIN_SERVICE_REQ_NOTIF_SLOT);
    }
}

pub fn write(byte: u8) {
    // SAFETY: provider is the sole renderer owner; no reference survives IPC.
    unsafe {
        if !ENABLED { return; }
        if let Some(desktop) = (&mut *(&raw mut DESKTOP)).as_mut() {
            if !READY {
                desktop.readiness(&mut NativePixels, true);
                READY = true;
                crate::layout::AQUA_BAR_DIRTY.store(true, Ordering::Release);
            }
            if APPLICATION_VISIBLE {
                desktop.write(&mut Hidden, byte);
            } else {
                desktop.write(&mut NativePixels, byte);
                if desktop.search.open { (&mut *(&raw mut DAMAGE)).full(); }
            }
        }
    }
}

pub fn echo(byte: u8, active: u8) {
    // SAFETY: only the provider's READ dispatch accesses this model.
    unsafe {
        if !ENABLED { return; }
        if let Some(desktop) = (&mut *(&raw mut DESKTOP)).as_mut() {
            if !READY {
                desktop.readiness(&mut NativePixels, true);
                READY = true;
                crate::layout::AQUA_BAR_DIRTY.store(true, Ordering::Release);
            }
            if APPLICATION_VISIBLE {
                // A byte admitted before F2 can still be awaiting READ. Retain
                // its echo in the hidden model; focus changes are ordered intents.
                desktop.echo(&mut Hidden, byte);
                return;
            }
            if ACTIVE != active {
                desktop.toolbar(&mut NativePixels, active);
                ACTIVE = active;
                crate::layout::AQUA_BAR_DIRTY.store(true, Ordering::Release);
            }
            let browsing = desktop.history.offset != 0;
            desktop.echo(&mut NativePixels, byte);
            if browsing { desktop.history_controls(&mut NativePixels, (&*(&raw const WORKSPACE)).session.layout()); }
        }
    }
}
