//! `console.elf` — the Track U.3 console service domain (R-U-1).
//!
//! A `DRIVER_DOMAINS` service domain carrying the native-UART claim
//! (R-U-2): init mints the subdivided COM1 IoPort cap (0x3F8..0x3FF)
//! and the IRQ-4 singleton Interrupt cap into this domain's declared
//! `claim_span` territory, plus a second worker TCB at the declared
//! `reserved_slot`. The domain self-enables the port range on its
//! worker TCBs (SYS_IOPORT_ENABLE — the TSS bitmap is per-thread),
//! inits the 16550 (8N1 115200, FIFO on, IER data-ready), binds IRQ-4
//! to the service band's IRQ notification, registers `console`, and
//! serves the `shared::console_contract` wire — a D3-patterned
//! byte-stream (`WRITE` bytes / `READ` byte-or-none / `FLUSH`) over
//! the reply-bound door.
//!
//! Three threads:
//!   * main — corroborates DDENV and optional display metadata, spawns workers,
//!     registers the service, then runs the in-domain evidence client
//!     (HELLO/WRITE/FLUSH/READ/CLOSE over door EP@97), then reads file snapshots.
//!   * provider (TCB@98) — UART/display owner: init, IRQ bind, door service.
//!   * rx (aux TCB@34) — the IRQ leg: `wait` on IRQ_NOTIF@102 → drain
//!     RBR into the SPSC ring + echo the byte back on the wire →
//!     `irq_ack` re-arms the line.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use crate::console_log::print;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{
    cnode_revoke, interrupt_bind, ioport_enable, irq_ack, signal, tcb_configure, tcb_create,
    tcb_start, wait, yield_now,
};
use libveridian::types::MessageRegisters;
use userland_rt::{call_deadline, entry_rdi, halt, park, print_dec, print_hex, recv_out};
use veridian_shared::boot_info::*;
use veridian_shared::console_contract as cc;
mod recent_documents;
mod file_jobs;
mod file_index;
mod saved_file_search;
mod file_inventory;
mod file_discovery;
mod file_discovery_view;
mod view_arrangement;
mod arrangement_history;
mod layout_exchange;
mod arrangement_suite;
mod arrangement_view;
mod process_compare;
mod process_journal;
mod process_report;
mod process_suite;
mod process_suite_view;
mod block_edit;
mod delimiter_scan;
mod note_marks;
mod editing_suite;
mod editing_view;
mod terminal_memory;
mod terminal_reader;
mod terminal_suite;
mod terminal_suite_view;
mod desktop_style;
mod style_exchange;
mod personalization;
mod personalization_view;
mod file_workflows;
mod file_workflows_view;
mod wide_math;
mod desktop_navigation;
mod desktop_links;
mod desktop_portal;
mod desktop_portal_view;
mod notice_centre;
mod actions;
mod activity;
mod session;
mod session_view;
mod buffer;
mod canvas;
mod vector;
mod compositor;
mod shadow;
mod vibrancy;
mod aqua;
mod motion;
#[allow(dead_code)] // AQ11 model; native Mission Control hookup pending (needs the VRAM arena).
mod mission;
mod aqua_motion;
mod components;
mod controls;
mod desktop;
mod scrollback;
mod terminal_search;
mod text_navigation;
mod text_replace;
mod file_copy;
mod file_inspect;
mod file_read;
mod console_log;
mod calculator;
mod appearance;
mod transcript;
mod text_tools;
mod file_places;
mod accessibility;
mod desktop_events;
mod dialogs;
mod document;
mod edit_history;
mod text_search;
mod document_ops;
mod document_worker;
mod exchange;
mod file_exchange;
mod file_preview;
mod file_worker;
mod files;
mod fonts;
mod ttf;
mod text_raster;
mod text;
mod icon_raster;
mod icons;
mod app_icons;
mod graphics;
mod help;
mod keyboard;
mod file_history;
mod outline;
mod compact_text;
mod clipboard;
mod text_batch;
mod notebook_query;
mod markup;
mod preview_tools;
mod integer_expr;
mod units;
mod workbench;
mod recovery;
mod visual_profiles;
mod csv_table;
mod file_compare;
mod desktop_suite;
mod desktop_suite_view;
mod note_guard;
mod input_field;
mod pixel_studio;
mod contact_book;
mod worksheet;
mod text_pipeline;
mod data_digest;
mod creative_suite;
mod creative_view;
mod report_text;
mod graph_data;
mod pattern_query;
mod template_fill;
mod table_report;
mod document_metrics;
mod workflow_suite;
mod workflow_view;
mod command_index;
mod desktop_hub;
mod desktop_hub_view;
mod context_help;

mod task_board;
mod json_tree;
mod note_merge;
mod notebook_replace;
mod desktop_preset;
mod calendar;
mod snippets;
mod data_codec;
mod finance;
mod layout_library;
mod essentials;
mod essentials_view;
mod productivity;
mod productivity_view;
mod launcher;
mod input_lease;
mod ui_focus;
mod layout;
mod monitor;
mod mouse;
mod notes;
mod notebook;
mod pointer_events;
mod pointer_capture;
mod scrollbar;
mod damage;
mod repaint;
mod pointer;
mod preferences;
mod provider;
mod theme;
mod workspace;
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_IRQ_NOTIF_SLOT, DOMAIN_SERVICE_PROVIDER_TCB_SLOT, DOMAIN_SERVICE_REGISTRY_SLOT,
    DOMAIN_SERVICE_REQ_NOTIF_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[CONSOLE] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

// ── The native-UART claim (R-U-2) ───────────────────────────────────
//
// Child-CNode layout — the spec's declared claim territory is
// `claim_span` 32..44: UART32..34 (no inventory record
// exists for the ISA UART, so init mints them directly), the aux RX
// TCB sits at `reserved_slot` 34 (declared non-claim), and the frozen
// DOMAIN_SERVICE band mints 96..102 as usual. Optional graphics
// grants occupy35..40, the Display claim40..43, and IoMem frame43.
const CPTR_UART_IOPORT: u64 = 32;
const CPTR_UART_IRQ: u64 = 33;
const CPTR_RX_TCB: u64 = 34;

/// IRQ-4 badge delivered into IRQ_NOTIF@102 on each RX delivery.
const IRQ4_BADGE: u64 = 1;
/// Bit the provider sets on REQ_NOTIF@100 once the UART is armed —
/// main waits for it before registering the service (the published
/// name is never ahead of a serving door). IPC-FASE4: the word rides
/// the mint's badge; kept as the choreography vocabulary mirror.
#[allow(dead_code)]
const PROVIDER_READY: u64 = 1;

// ── 16550 UART (COM1 = 0x3F8) ───────────────────────────────────────

const UART_BASE: u16 = 0x3F8;
const UART_DATA: u16 = 0; // RBR (read) / THR (write) / DLL (DLAB)
const UART_IER: u16 = 1; // Interrupt Enable / DLM (DLAB)
const UART_FCR: u16 = 2; // FIFO Control (write)
const UART_LCR: u16 = 3; // Line Control
const UART_MCR: u16 = 4; // Modem Control
const UART_LSR: u16 = 5; // Line Status
const LSR_DR: u8 = 1 << 0; // Data Ready
const LSR_THRE: u8 = 1 << 5; // TX holding register empty
const LSR_TEMT: u8 = 1 << 6; // Transmitter empty
const LCR_DLAB: u8 = 1 << 7;

#[inline(always)]
fn outb(port: u16, value: u8) {
    unsafe {
        core::arch::asm!(
            "out dx, al",
            in("dx") port,
            in("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
}

#[inline(always)]
fn inb(port: u16) -> u8 {
    let value: u8;
    unsafe {
        core::arch::asm!(
            "in al, dx",
            in("dx") port,
            out("al") value,
            options(nomem, nostack, preserves_flags)
        );
    }
    value
}

/// 16550 init: 8N1 @ 115200 (divisor 1), FIFO on + cleared, OUT2 on
/// (the IRQ line is gated through MCR.OUT2 on a real 16550 — QEMU's
/// model honors it), IER = data-ready only (THR-empty stays off: TX
/// is polled, not interrupt-driven).
fn uart_init() {
    outb(UART_BASE + UART_IER, 0x00); // interrupts off while configuring
    outb(UART_BASE + UART_LCR, LCR_DLAB);
    outb(UART_BASE + UART_DATA, 0x01); // divisor low — 115200
    outb(UART_BASE + UART_IER, 0x00); // divisor high
    outb(UART_BASE + UART_LCR, 0x03); // 8N1, DLAB off
    // U41: interactive input must wake on one character. A 14-byte
    // trigger makes short commands depend on the UART timeout clock.
    outb(UART_BASE + UART_FCR, 0x07); // FIFO on, RX+TX cleared, one-byte trigger
    outb(UART_BASE + UART_MCR, 0x0B); // DTR + RTS + OUT2
    outb(UART_BASE + UART_IER, 0x01); // data-ready IRQ on
}

/// THRE-gated TX of one byte (bounded — a dead transmitter fails
/// visible instead of wedging the provider loop).
fn uart_write_byte(byte: u8) -> bool {
    let mut spins = 0u32;
    while inb(UART_BASE + UART_LSR) & LSR_THRE == 0 {
        spins += 1;
        if spins > TX_SPIN_BOUND {
            return false;
        }
    }
    outb(UART_BASE + UART_DATA, byte);
    true
}

/// ~50k LSR polls ≈ tens of ms of TX time at 115200 — a byte takes
/// ~87µs on the wire; the bound covers a full FIFO drain with margin.
const TX_SPIN_BOUND: u32 = 1 << 16;

/// e2e-platform: the interactive echo policy -- the wire mirrors
/// what a cooked tty would show for one drained byte.
///   - `\r`/`\n` echo as exactly one CRLF pair: a terminal's Enter
///     must drop the cursor to a fresh line, not just column 0, and
///     the `\n` of a `\r\n` pair must not double the break;
///   - bytes of an ESC-initiated sequence (CSI `ESC [`, SS3 `ESC O`
///     -- arrow keys, Home/End/Del, F-keys) never echo: a real
///     terminal would run them as cursor/screen commands and desync
///     the display from the line the shell edits. The bytes still
///     enter the ring; the line discipline drops the same sequence;
///   - every other byte echoes verbatim -- the erase accounting the
///     line discipline runs (`\x08 \x08` per backspace) stays 1:1.
static mut ECHO_TERM: u8 = 0; // last line-terminator byte echoed
static mut ECHO_ESC: u8 = 0; // 0: none, 1: ESC seen, 2: in CSI/SS3

fn rx_echo(byte: u8) {
    unsafe {
        if ECHO_ESC != 0 {
            ECHO_ESC = match ECHO_ESC {
                1 => {
                    if byte == 0x1b {
                        1
                    } else if byte == b'[' || byte == b'O' {
                        2
                    } else {
                        0
                    }
                }
                _ => {
                    if (0x40..=0x7e).contains(&byte) {
                        0
                    } else {
                        2
                    }
                }
            };
            return;
        }
        if byte == 0x1b {
            ECHO_ESC = 1;
            return;
        }
        match byte {
            b'\r' => {
                let _ = uart_write_byte(b'\r');
                let _ = uart_write_byte(b'\n');
                ECHO_TERM = b'\r';
            }
            b'\n' => {
                if ECHO_TERM == b'\r' {
                    ECHO_TERM = 0;
                } else {
                    let _ = uart_write_byte(b'\r');
                    let _ = uart_write_byte(b'\n');
                }
            }
            _ => {
                ECHO_TERM = 0;
                let _ = uart_write_byte(byte); // echo -- the wire sees the byte come back
            }
        }
    }
}

/// Drain the RX FIFO into the ring + echo each byte back on the wire.
/// Returns the drained count.
fn uart_drain_rx_owned() -> u32 {
    let mut n = 0u32;
    while n < 64 && inb(UART_BASE + UART_LSR) & LSR_DR != 0 {
        if graphics::application_focused() {
            graphics::request_event(desktop_events::Event::Terminal);
        }
        let byte = inb(UART_BASE + UART_DATA);
        TOOLBAR_ACTION.store(0, Ordering::Release);
        rx_push(byte);
        rx_echo(byte);
        n += 1;
        print("[CONSOLE] rx byte=0x");
        print_hex(byte as u64);
        print("\n");
    }
    n
}

// ── RX ring (SPSC — rx thread produces, provider consumes) ─────────

const RX_CAP: usize = 256;
static mut RX_BUF: [u8; RX_CAP] = [0; RX_CAP];
static RX_HEAD: AtomicUsize = AtomicUsize::new(0);
static RX_TAIL: AtomicUsize = AtomicUsize::new(0);
// IRQ receiver and provider's opportunistic drain serialize their producer
// work without spinning or retaining a lock across IPC/yield.
static INPUT_DRAIN: AtomicBool = AtomicBool::new(false);
static KEYBOARD_READY: AtomicBool = AtomicBool::new(false);
static MOUSE_READY: AtomicBool = AtomicBool::new(false);
static TOOLBAR_ACTION: AtomicU8 = AtomicU8::new(0);
// Startup's wire witnesses remain on UART; visual output starts behind
// the evidence client's final WRITE, before it releases the input epoch.
static GRAPHICAL_USER_SESSION: AtomicBool = AtomicBool::new(false);
static mut KEYBOARD: keyboard::Keyboard = keyboard::Keyboard::new();
static mut MOUSE: mouse::Mouse = mouse::Mouse::new();
static mut POINTER_STREAM: pointer_events::Stream = pointer_events::Stream::new();

// The provider uses this same producer lease when UI events become terminal input.
pub(crate) fn lease_input() -> Option<input_lease::Lease<'static>> {
    input_lease::acquire(&INPUT_DRAIN)
}
pub(crate) fn terminal_available() -> bool {
    let head = RX_HEAD.load(Ordering::Relaxed);
    let tail = RX_TAIL.load(Ordering::Acquire);
    (head + 1) % RX_CAP != tail
}
pub(crate) fn terminal_input(byte: u8) -> bool {
    if !rx_push_batch(&[byte]) {
        return false;
    }
    TOOLBAR_ACTION.store(0, Ordering::Release);
    rx_echo(byte);
    true
}
/// Provider holds the input producer lease. Publish a complete draft, without Enter.
pub(crate) fn terminal_stage(bytes:&[u8])->bool{
    if !crate::terminal_memory::valid_command(bytes)||RX_HEAD.load(Ordering::Relaxed)!=RX_TAIL.load(Ordering::Acquire){return false;}
    if !rx_push_batch(bytes){return false;}
    TOOLBAR_ACTION.store(0,Ordering::Release);
    for &byte in bytes{rx_echo(byte);}
    true
}
/// Shared keyboard/click delivery. Reserve whole input packets before publishing.
fn deliver_action(number: u8, clicked: bool) -> u32 {
    let Some(action) = actions::by_id(number) else {
        return 0;
    };
    let accepted = match action.effect {
        actions::Effect::Launcher => graphics::request_event(desktop_events::Event::Launcher),
        actions::Effect::Overview => graphics::request_event(desktop_events::Event::Overview),
        actions::Effect::Activity => graphics::request_event(desktop_events::Event::Activity),
        actions::Effect::Previous => graphics::request_previous(),
        actions::Effect::CycleTheme => {
            graphics::request_next_theme();
            true
        }
        actions::Effect::Files => graphics::request_event(desktop_events::Event::Files),
        actions::Effect::Terminal => graphics::request_event(desktop_events::Event::Terminal),
        actions::Effect::Open(app) => graphics::request_event(desktop_events::Event::Open(app)),
        actions::Effect::Input(_) => {
            let bytes = keyboard::shortcut(number);
            if graphics::application_focused()
                && !graphics::request_event(desktop_events::Event::Terminal)
            {
                return 0;
            }
            if !rx_push_batch(bytes) {
                print("[CONSOLE] action refused: ring full\n");
                return 0;
            }
            TOOLBAR_ACTION.store(number, Ordering::Release);
            for &byte in bytes {
                rx_echo(byte);
            }
            true
        }
    };
    if accepted {
        print(if clicked {
            "[CONSOLE] mouse action="
        } else {
            "[CONSOLE] keyboard shortcut="
        });
        print_dec(u64::from(number));
        print("\n");
    }
    actions::input(number).len() as u32
}

// All callers hold INPUT_DRAIN. Only the provider changes the captured model.
fn publish_pointer(intent: pointer_events::Intent) {
    if !graphics::request_event(desktop_events::Event::Pointer(intent)) {
        graphics::cancel_pointer(intent.id);
        unsafe { (&mut *(&raw mut POINTER_STREAM)).refused(intent.id); }
    }
}
fn flush_pointer_motion() {
    let pending = unsafe { (&mut *(&raw mut POINTER_STREAM)).flush() };
    if let Some(intent) = pending { publish_pointer(intent); }
}
fn cancel_pointer_input() {
    let cancelled = unsafe { (&mut *(&raw mut POINTER_STREAM)).cancel() };
    if let Some(id) = cancelled { graphics::cancel_pointer(id); }
}

fn rx_push_batch(bytes: &[u8]) -> bool {
    let head = RX_HEAD.load(Ordering::Relaxed);
    let tail = RX_TAIL.load(Ordering::Acquire);
    let free = (tail + RX_CAP - head - 1) % RX_CAP;
    if bytes.len() > free {
        return false;
    }
    for (i, &byte) in bytes.iter().enumerate() {
        // SAFETY: INPUT_DRAIN serializes both producers; the free-space
        // check reserves the whole packet before publishing any byte.
        unsafe {
            RX_BUF[(head + i) % RX_CAP] = byte;
        }
    }
    RX_HEAD.store((head + bytes.len()) % RX_CAP, Ordering::Release);
    true
}

fn uart_drain_rx() -> u32 {
    if INPUT_DRAIN
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return 0;
    }
    let mut n = uart_drain_rx_owned();
    if KEYBOARD_READY.load(Ordering::Acquire) && GRAPHICAL_USER_SESSION.load(Ordering::Acquire) {
        for _ in 0..64 {
            // Leave bytes in the controller while its downstream queues are
            // full. The provider drains UI intents under this same lease;
            // IRQ ACK/late drain and shell polling resume the physical stream.
            // Never consume a make/break byte that we cannot deliver in order.
            if !graphics::input_ready() { break; }
            let status = inb(0x64);
            if status & 1 == 0 {
                break;
            }
            let raw = inb(0x60);
            if status & 0xc0 != 0 {
                // Corrupt AUX input cannot complete an old partial packet.
                if status & 0x20 != 0 {
                    unsafe {
                        (&mut *(&raw mut MOUSE)).reset_packet();
                    }
                    cancel_pointer_input();
                }
                continue;
            }
            if status & 0x20 != 0 {
                if MOUSE_READY.load(Ordering::Acquire) {
                    // SAFETY: INPUT_DRAIN owns both decoders; workers publish intent only.
                    let (update, held, cancelled) = unsafe {
                        let mouse = &mut *(&raw mut MOUSE);
                        (mouse.feed(raw), mouse.held(), mouse.take_cancelled())
                    };
                    if cancelled { cancel_pointer_input(); }
                    if let Some(update) = update {
                        graphics::request_pointer(update.x, update.y);
                        if update.left_pressed {
                            flush_pointer_motion();
                            cancel_pointer_input();
                            if let Some(action) = actions::hit_test(update.x, update.y) {
                                n += deliver_action(action, true);
                            } else {
                                let intent = unsafe { (&mut *(&raw mut POINTER_STREAM)).start(update.x, update.y) };
                                if let Some(intent) = intent { publish_pointer(intent); }
                                else { print("[CONSOLE] pointer gesture refused: sequence exhausted\n"); }
                            }
                        } else {
                            let intent = unsafe { (&mut *(&raw mut POINTER_STREAM)).sample(update.x, update.y, held) };
                            if let Some(intent) = intent { publish_pointer(intent); }
                        }
                    }
                }
                continue;
            }
            // SAFETY: decoder is accessed only while holding INPUT_DRAIN.
            flush_pointer_motion();
            let key = unsafe { (&mut *(&raw mut KEYBOARD)).feed(raw) };
            match key {
                Some(keyboard::Key::Byte(byte)) => {
                    if graphics::application_focused() || byte == 6 || byte == 5 {
                        graphics::request_event(desktop_events::Event::Key(byte));
                        continue;
                    }
                    if rx_push_batch(&[byte]) {
                        rx_echo(byte);
                        n += 1;
                        TOOLBAR_ACTION.store(0, Ordering::Release);
                    } else {
                        print("[CONSOLE] keyboard input refused: ring full\n");
                    }
                }
                Some(keyboard::Key::Shortcut(number)) => {
                    n += deliver_action(number, false);
                }
                Some(keyboard::Key::History(forward)) => {
                    graphics::request_event(desktop_events::Event::History(forward));
                }
                Some(keyboard::Key::DocumentNext(reverse)) => {
                    if graphics::application_focused() {graphics::request_event(desktop_events::Event::DocumentNext(reverse));}
                }
                Some(keyboard::Key::Text(command,select)) => {
                    if graphics::application_focused() {graphics::request_event(desktop_events::Event::Text(command,select));}
                    else {
                        let byte=match command {text_navigation::Command::DeleteBefore=>Some(8),text_navigation::Command::DeleteAfter=>Some(127),_=>None};
                        if let Some(byte)=byte {if rx_push_batch(&[byte]) {rx_echo(byte);n+=1;TOOLBAR_ACTION.store(0,Ordering::Release);}else{print("[CONSOLE] keyboard input refused: ring full\n");}}
                    }
                }
                Some(keyboard::Key::Navigation(key)) => {
                    if graphics::application_focused() || matches!(key, keyboard::Navigation::PageUp | keyboard::Navigation::PageDown) {
                        graphics::request_event(desktop_events::Event::Navigate(key));
                    }
                }
                Some(keyboard::Key::Edit(key)) => {
                    if graphics::application_focused() {
                        graphics::request_event(desktop_events::Event::Edit(key));
                    }
                }
                Some(keyboard::Key::SelectEdit(key)) => {
                    if graphics::application_focused() {
                        graphics::request_event(desktop_events::Event::SelectEdit(key));
                    }
                }
                Some(keyboard::Key::SelectNavigate(key)) => {
                    if graphics::application_focused() {
                        graphics::request_event(desktop_events::Event::SelectNavigate(key));
                    }
                }
                None => {}
            }
        }
    }
    flush_pointer_motion();
    INPUT_DRAIN.store(false, Ordering::Release);
    n
}

fn ps2_wait(mask: u8, value: u8) -> bool {
    for _ in 0..16_384 {
        if inb(0x64) & mask == value {
            return true;
        }
    }
    false
}

fn keyboard_initialize() -> bool {
    if ioport_enable(
        DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
        DISPLAY_CONSOLE_KB_DATA_SLOT,
    )
    .is_err()
        || ioport_enable(
            DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
            DISPLAY_CONSOLE_KB_CONTROL_SLOT,
        )
        .is_err()
        || interrupt_bind(
            DISPLAY_CONSOLE_KB_IRQ_SLOT,
            DOMAIN_SERVICE_IRQ_NOTIF_SLOT,
            2,
        )
        .is_err()
    {
        return false;
    }
    for _ in 0..64 {
        if inb(0x64) & 1 == 0 {
            break;
        }
        let _ = inb(0x60);
    }
    if !ps2_wait(2, 0) {
        return false;
    }
    outb(0x64, 0x20);
    if !ps2_wait(1, 1) {
        return false;
    }
    let command = inb(0x60);
    if !ps2_wait(2, 0) {
        return false;
    }
    outb(0x64, 0x60);
    if !ps2_wait(2, 0) {
        return false;
    }
    outb(0x60, (command | 0x41) & !0x10); // IRQ1, Set1 translation, keyboard clock enabled.
    if !ps2_wait(2, 0) {
        return false;
    }
    outb(0x64, 0xae);
    if !ps2_wait(2, 0) {
        return false;
    }
    outb(0x60, 0xf4);
    if !ps2_wait(1, 1) || inb(0x60) != 0xfa {
        return false;
    }
    KEYBOARD_READY.store(true, Ordering::Release);
    if libveridian::syscalls::irq_ack(DISPLAY_CONSOLE_KB_IRQ_SLOT).is_err() {
        KEYBOARD_READY.store(false, Ordering::Release);
        return false;
    }
    print("[CONSOLE] keyboard ready backend=ps2 set=1 irq=1\n");
    true
}

fn mouse_initialize() {
    struct Ports;
    impl mouse::Controller for Ports {
        fn status(&mut self) -> u8 {
            inb(0x64)
        }
        fn data(&mut self) -> u8 {
            inb(0x60)
        }
        fn command(&mut self, byte: u8) {
            outb(0x64, byte);
        }
        fn send(&mut self, byte: u8) {
            outb(0x60, byte);
        }
    }
    match mouse::initialize(&mut Ports) {
        Ok(()) => {
            MOUSE_READY.store(true, Ordering::Release);
            graphics::enable_pointer();
            print("[CONSOLE] mouse ready backend=ps2 packet=3 polled irq12=disabled\n");
        }
        Err(error) => {
            print("[CONSOLE] mouse unavailable: ");
            print(match error {
                mouse::InitError::Busy => "controller busy",
                mouse::InitError::Timeout => "response timeout",
                mouse::InitError::Source => "unexpected response source",
                mouse::InitError::Data => "response parity/timeout error",
                mouse::InitError::Ack => "command ack refused",
                mouse::InitError::Device => "unsupported packet device",
            });
            print("; keyboard and serial retained\n");
        }
    }
}

fn rx_push(byte: u8) {
    let head = RX_HEAD.load(Ordering::Relaxed);
    let next = (head + 1) % RX_CAP;
    if next == RX_TAIL.load(Ordering::Acquire) {
        // Ring full — drop is honest: the byte was served to the wire
        // echo; a READ client is simply behind. Bounded buffer by
        // contract (the UART itself FIFOs 16).
        return;
    }
    unsafe {
        RX_BUF[head] = byte;
    }
    RX_HEAD.store(next, Ordering::Release);
}

fn rx_pop() -> Option<u8> {
    let tail = RX_TAIL.load(Ordering::Relaxed);
    if tail == RX_HEAD.load(Ordering::Acquire) {
        return None;
    }
    let byte = unsafe { RX_BUF[tail] };
    RX_TAIL.store((tail + 1) % RX_CAP, Ordering::Release);
    Some(byte)
}

// ── Provider thread — the door ─────────────────────────────────────

extern "C" fn provider_server() -> ! {
    // The port range is per-TCB — each worker self-enables COM1 on its
    // own thread before touching the UART (the TSS bitmap reloads on
    // every context switch from the TCB's allowed_io_ranges).
    if ioport_enable(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, CPTR_UART_IOPORT).is_err() {
        print("[CONSOLE] FAIL reason=ioport-enable-provider\n");
        park();
    }
    print("[CONSOLE] uart ioport enabled\n");
    uart_init();
    print("[CONSOLE] uart init 8n1 115200 fifo ier=dr\n");
    // IRQ-4 → the service band's IRQ notification (R-U-2's bind leg).
    if interrupt_bind(CPTR_UART_IRQ, DOMAIN_SERVICE_IRQ_NOTIF_SLOT, IRQ4_BADGE).is_err() {
        print("[CONSOLE] FAIL reason=irq4-bind\n");
        park();
    }
    print("[CONSOLE] irq4 bound notif=102\n");
    // Bind leaves the line masked at the IOAPIC; IRQ_ACK is the arming
    // edge — after it, a non-empty RX FIFO raises IRQ-4, and each
    // mask-on-arrival re-arm is the rx worker's post-drain ack.
    if irq_ack(CPTR_UART_IRQ).is_err() {
        print("[CONSOLE] FAIL reason=irq4-arm\n");
        park();
    }
    print("[CONSOLE] irq4 armed\n");
    if graphics::initialize(DOMAIN_SERVICE_PROVIDER_TCB_SLOT) {
        if keyboard_initialize() {
            mouse_initialize();
        } else {
            print("[CONSOLE] keyboard unavailable: setup refused; serial input retained\n");
        }
    }
    let _ = signal(DOMAIN_SERVICE_REQ_NOTIF_SLOT);

    struct Door;
    impl provider::Door for Door {
        fn receive(&mut self, out: &mut [u64; 16]) -> u64 {
            recv_out(DOMAIN_SERVICE_SELF_ENDPOINT_SLOT, out, 0)
        }
        fn reply(&mut self, word: u64) -> u64 {
            // SAFETY: frozen standalone one-word REPLY; no extra words/caps,
            // reserved inputs zeroed by the existing raw syscall wrapper.
            unsafe {
                libveridian::syscalls::syscall(
                    veridian_shared::syscall_abi::SYS_REPLY,
                    0,
                    word,
                    0,
                    0,
                    0,
                )
            }
        }
        fn failure(&mut self, word: u64) {
            print("[CONSOLE] transport refusal=");
            print_hex(word);
            print("\n");
        }
    }
    struct Service {
        open: bool,
        tid: u64,
    }
    impl provider::Service for Service {
        fn begin(&mut self) {
            graphics::begin_frame();
        }
        fn serve(&mut self, request: u64, out: &mut [u64; 16]) -> u64 {
            let mut words = [0; 8];
            words.copy_from_slice(&out[4..12]);
            words[0] = request;
            dispatch(out[0], &words, out, &mut self.open, &mut self.tid)
        }
        fn finish(&mut self) {
            if GRAPHICAL_USER_SESSION.load(Ordering::Acquire) {
                graphics::finish_frame();
            }
        }
        fn paint(&mut self, request: u64) {
            // Startup handshake and CLOSE never wait for the first composition.
            if GRAPHICAL_USER_SESSION.load(Ordering::Acquire) && request != cc::CONSOLE_OP_CLOSE {
                graphics::compose_step();
            }
        }
    }
    let mut door = Door;
    let mut service = Service {
        open: false,
        tid: 0,
    };
    let mut out = [0; 16];
    let mut request = provider::Door::receive(&mut door, &mut out);
    loop {
        request = provider::step(&mut door, &mut service, request, &mut out);
    }
}

/// One door WRITE call carrying `bytes` (<=48 payload bytes on the
/// v1 register form). Returns whether the op ACKed. Milestone and
/// banner writes both ride this so post-claim liveness is wire-visible.
fn door_write(door: u64, out: &mut libveridian::types::RecvOutput, bytes: &[u8]) -> bool {
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_WRITE;
    msg.words[1] = bytes.len() as u64;
    let mut payload = [0u64; 6];
    unsafe {
        core::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            payload.as_mut_ptr().cast::<u8>(),
            bytes.len(),
        );
    }
    msg.words[2..8].copy_from_slice(&payload);
    msg.info.length = 8;
    call_deadline(door, &msg, out) == cc::console_reply(cc::CONSOLE_OP_ACK, bytes.len() as u32)
}

fn err_marker(op: u64, reason: &str) {
    print("[CONSOLE] ERR op=");
    print_hex(op);
    print(" reason=");
    print(reason);
    print("\n");
}

fn dispatch(
    sender_tid: u64,
    w: &[u64; 8],
    out: &mut [u64; 16],
    session_open: &mut bool,
    session_tid: &mut u64,
) -> u64 {
    // m-U-1: a message may deposit ≤3 caps — the wire reserve carries
    // no authority on v1 and the domain CNode is bounded, so every
    // arm's deposits are freed BEFORE dispatch (was HELLO-arm only —
    // each non-HELLO deposit leaked a slot forever).
    if out[12] > 0 {
        let _ = cnode_revoke(out[13]);
        for i in 1..out[12].min(3) {
            let _ = cnode_revoke(out[13 + i as usize]);
        }
    }
    match w[0] {
        cc::CONSOLE_OP_OUTPUT => {
            let len = w[1];
            if len == 0 || len > cc::CONSOLE_CHUNK_BYTES as u64 || out[2] < 2 + len.div_ceil(8) {
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_MALFORMED);
            }
            // The input owner and RX state are untouched. Decode explicit
            // little-endian bytes without sharing the legacy epoch write.
            for i in 0..len as usize {
                let byte = (w[2 + i / 8] >> (8 * (i % 8))) as u8;
                if !uart_write_byte(byte) {
                    return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_FAULT);
                }
                if GRAPHICAL_USER_SESSION.load(Ordering::Acquire) {
                    graphics::write(byte);
                }
            }
            cc::console_reply(cc::CONSOLE_OP_ACK, len as u32)
        }
        cc::CONSOLE_OP_HELLO => {
            // w[1] = ver_min | ver_max<<32 — stray bits are shape
            // errors; an empty window is NOT a shape error, it is a
            // version range that can never intersect — the truthful
            // class is unsupported-version (m-U-4).
            let ver_min = w[1] as u16;
            let ver_max = (w[1] >> 32) as u16;
            if w[1] & 0xffff_0000_ffff_0000 != 0 {
                err_marker(w[0], "malformed");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_MALFORMED);
            }
            if ver_min > ver_max {
                err_marker(w[0], "unsupported-version");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_UNSUPPORTED_VERSION);
            }
            if *session_open && sender_tid != *session_tid {
                err_marker(w[0], "busy");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_BUSY);
            }
            let Some(ver) = cc::console_negotiate_version(ver_min, ver_max) else {
                err_marker(w[0], "unsupported-version");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_UNSUPPORTED_VERSION);
            };
            let _ = cc::console_negotiate_features(w[2] as u32);
            *session_open = true;
            *session_tid = sender_tid;
            cc::console_reply(cc::CONSOLE_OP_ACK, ver as u32)
        }
        // CLOSE is a session-boundary op like HELLO (A-31-BLK): on a
        // dead epoch it still ACKs — the requested post-state already
        // holds; on an open one it is owner-only, so it sits ahead of
        // the no-hello gate but inside the busy gate.
        cc::CONSOLE_OP_CLOSE if !*session_open || sender_tid == *session_tid => {
            *session_open = false;
            cc::console_reply(cc::CONSOLE_OP_ACK, 0)
        }
        _ if !*session_open => {
            err_marker(w[0], "no-hello");
            cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_NO_HELLO)
        }
        _ if sender_tid != *session_tid => {
            err_marker(w[0], "busy");
            cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_BUSY)
        }
        cc::CONSOLE_OP_WRITE => {
            let len = w[1];
            if len == 0 || len > cc::CONSOLE_CHUNK_BYTES as u64 {
                err_marker(w[0], "malformed");
                return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_MALFORMED);
            }
            let mut written = 0u32;
            let bytes = unsafe { core::slice::from_raw_parts(w[2..].as_ptr().cast::<u8>(), 48) };
            for &byte in bytes.iter().take(len as usize) {
                if !uart_write_byte(byte) {
                    err_marker(w[0], "fault");
                    return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_FAULT);
                }
                if GRAPHICAL_USER_SESSION.load(Ordering::Acquire) {
                    graphics::write(byte);
                }
                written += 1;
            }
            cc::console_reply(cc::CONSOLE_OP_ACK, written)
        }
        cc::CONSOLE_OP_READ => match rx_pop() {
            Some(byte) => {
                if GRAPHICAL_USER_SESSION.load(Ordering::Acquire) {
                    graphics::echo(byte, TOOLBAR_ACTION.load(Ordering::Acquire));
                }
                cc::console_reply(cc::CONSOLE_OP_BYTE, byte as u32)
            }
            // corr-e2e-vfs (F-E2E-VFS-1): an rx byte whose IRQ
            // arrival is masked/retired before the rx worker's
            // drain sits in the UART FIFO forever — `rx_pop` alone
            // reports NONE and the polling client holds the console
            // epoch for its full bound (shell HELLOs busy meanwhile
            // — a boot wedge). Drain the hardware FIFO
            // opportunistically on an empty ring so the byte is
            // observed on the next poll instead of never.
            None => match uart_drain_rx() {
                0 => cc::console_reply(cc::CONSOLE_OP_NONE, 0),
                _ => match rx_pop() {
                    Some(byte) => {
                        if GRAPHICAL_USER_SESSION.load(Ordering::Acquire) {
                            graphics::echo(byte, TOOLBAR_ACTION.load(Ordering::Acquire));
                        }
                        cc::console_reply(cc::CONSOLE_OP_BYTE, byte as u32)
                    }
                    None => cc::console_reply(cc::CONSOLE_OP_NONE, 0),
                },
            },
        },
        cc::CONSOLE_OP_FLUSH => {
            let mut spins = 0u32;
            while inb(UART_BASE + UART_LSR) & LSR_TEMT == 0 {
                spins += 1;
                if spins > TX_SPIN_BOUND {
                    err_marker(w[0], "fault");
                    return cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_FAULT);
                }
            }
            cc::console_reply(cc::CONSOLE_OP_ACK, 0)
        }
        _ => {
            err_marker(w[0], "unknown-op");
            cc::console_reply(cc::CONSOLE_OP_ERR, cc::CONSOLE_ERR_UNKNOWN_OP)
        }
    }
}

// ── RX thread — the IRQ leg ─────────────────────────────────────────

extern "C" fn rx_thread() -> ! {
    if ioport_enable(CPTR_RX_TCB, CPTR_UART_IOPORT).is_err() {
        print("[CONSOLE] FAIL reason=ioport-enable-rx\n");
        park();
    }
    // These optional caps exist only on the display-backed console profile.
    // SAFETY: the loader always maps initialized readonly display metadata.
    if unsafe { (*(DISPLAY_BOOT_INFO_VADDR as *const DisplayBootInfo)).present } == 1
        && (ioport_enable(CPTR_RX_TCB, DISPLAY_CONSOLE_KB_DATA_SLOT).is_err()
            || ioport_enable(CPTR_RX_TCB, DISPLAY_CONSOLE_KB_CONTROL_SLOT).is_err())
    {
        print("[CONSOLE] FAIL reason=keyboard-ioport-enable-rx\n");
        park();
    }
    loop {
        let bits = wait(DOMAIN_SERVICE_IRQ_NOTIF_SLOT);
        if bits == u64::MAX {
            print("[CONSOLE] FAIL reason=rx-wait\n");
            park();
        }
        if bits & 1 != 0 {
            print("[CONSOLE] irq4 fired\n");
        }
        if bits & 2 != 0 {
            print("[CONSOLE] keyboard irq1 fired\n");
        }
        let drained = uart_drain_rx();
        if drained > 0 {
            print("[CONSOLE] rx drained n=");
            print_dec(drained as u64);
            print("\n");
        }
        if irq_ack(CPTR_UART_IRQ).is_err() {
            print("[CONSOLE] FAIL reason=irq4-ack\n");
            park();
        }
        if KEYBOARD_READY.load(Ordering::Acquire) && irq_ack(DISPLAY_CONSOLE_KB_IRQ_SLOT).is_err() {
            print("[CONSOLE] FAIL reason=irq1-ack\n");
            park();
        }
        // m-U-2: IRQ-4 is edge-triggered — a byte that landed between
        // the last drain byte and the ACK can have its edge swallowed
        // by the masked-line transition (latched-then-consumed),
        // leaving data in the FIFO with no pending IRQ. Drain once
        // more post-ACK so the window is pinned closed; an empty
        // second drain is the common case and costs one FIFO check.
        let late = uart_drain_rx();
        if late > 0 {
            print("[CONSOLE] rx drained n=");
            print_dec(late as u64);
            print("\n");
        }
    }
}

// ── Domain entry — bring-up + the in-domain evidence client ────────

/// Bounded READ poll window for the scripted-byte leg — the byte's
/// IRQ leg needs a few scheduler rounds to land in the ring.
/// e2e-platform: the poll HOLDS the door epoch while it runs, so its
/// cost is paid by the shell's HELLO -- under TCG one door
/// call_deadline is tens of us and the old 4M bound meant minutes of
/// epoch-busy before the first `veridian> ` could ever print. 32K
/// calls still span orders of magnitude more scheduler rounds than a
/// scripted byte needs, and free the epoch in seconds when no byte
/// arrives -- the boot->prompt handover, not just the scripted leg.
const READ_POLL_BOUND: u32 = 1 << 15;

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    #[cfg(target_os="none")] if !wide_math::native_self_check() {print("[CONSOLE] WIDE_INTEGER_FAIL\n");park();}
    #[cfg(target_os="none")] print("[CONSOLE] wide-integer selfcheck PASS cases=8\n");
    let entry_rdi = entry_rdi();
    if entry_rdi != DDENV_MAP_VADDR {
        print("[CONSOLE] CONSOLE_RDI_MISMATCH rdi=");
        print_hex(entry_rdi);
        print("\n");
        print("[CONSOLE] FAIL reason=rdi-door\n");
        park();
    }
    print("[CONSOLE] CONSOLE_RDI_MATCH rdi=");
    print_hex(entry_rdi);
    print("\n");
    // SAFETY: both readonly handoff pages were installed before this TCB starts.
    let env = unsafe { &*(entry_rdi as *const veridian_shared::ddenv::Ddenv) };
    let display = unsafe { &*(DISPLAY_BOOT_INFO_VADDR as *const DisplayBootInfo) };
    if !graphics::claims_match(env, display) {
        print("[CONSOLE] FAIL reason=display-ddenv-mismatch\n");
        park();
    }
    if env.device_count == 0 {
        print("[CONSOLE] CONSOLE_DDENV_CORROBORATED devices=0\n");
    } else {
        print("[CONSOLE] CONSOLE_DDENV_CORROBORATED devices=1 display=exclusive\n");
    }

    // Worker threads — provider owns the UART + door; rx owns the IRQ
    // drain. Both inherit this domain's VSpace/CSpace (auto stacks).
    if tcb_create(DOMAIN_SERVICE_PROVIDER_TCB_SLOT, 0) == u64::MAX
        || tcb_configure(
            DOMAIN_SERVICE_PROVIDER_TCB_SLOT,
            provider_server as *const () as u64,
            0,
            0,
            0,
        ) == u64::MAX
        || tcb_start(DOMAIN_SERVICE_PROVIDER_TCB_SLOT) != 0
    {
        print("[CONSOLE] FAIL reason=provider-thread\n");
        park();
    }
    print("[CONSOLE] provider thread started\n");
    if tcb_create(CPTR_RX_TCB, 0) == u64::MAX
        || tcb_configure(CPTR_RX_TCB, rx_thread as *const () as u64, 0, 0, 0) == u64::MAX
        || tcb_start(CPTR_RX_TCB) != 0
    {
        print("[CONSOLE] FAIL reason=rx-thread\n");
        park();
    }
    print("[CONSOLE] rx thread started\n");

    // The registered name publishes only behind a serving door — wait
    // the provider's armed-signal first.
    let _ = wait(DOMAIN_SERVICE_REQ_NOTIF_SLOT);
    print("[CONSOLE] provider ready\n");
    if !userland_rt::register_service(
        DOMAIN_SERVICE_REGISTRY_SLOT,
        "console",
        DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
        64,
    ) {
        print("[CONSOLE] FAIL reason=console-register\n");
        park();
    }
    print("[CONSOLE] console registered\n");

    // ── In-domain evidence client over the reply-bound door ─────────
    let door = DOMAIN_SERVICE_SELF_ENDPOINT_SLOT;
    let mut out = libveridian::types::RecvOutput::new();

    // HELLO: ver window 1..1, no features.
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_HELLO;
    msg.words[1] = (cc::CONSOLE_VERSION_MIN as u64) | ((cc::CONSOLE_VERSION_MAX as u64) << 32);
    msg.info.length = 3;
    if call_deadline(door, &msg, &mut out)
        != cc::console_reply(cc::CONSOLE_OP_ACK, cc::CONSOLE_VERSION as u32)
    {
        print("[CONSOLE] FAIL reason=hello\n");
        park();
    }
    print("[CONSOLE] hello ack ver=1\n");

    // e2e-platform: post-claim the held ring mutes `print!`, so the
    // client's liveness milestones ride the door WRITE op itself --
    // U3H after HELLO, U3P after FLUSH, U3C after CLOSE. A stalled
    // sequence shows exactly which call wedged instead of a silent
    // hang (the epoch stays owned while the client is alive).
    if !door_write(door, &mut out, b"U3H") {
        print("[CONSOLE] FAIL reason=write\n");
        park();
    }

    // WRITE: the wire banner — the bytes land on COM1 verbatim.
    let banner = b"U3WIRE\r\n";
    if !door_write(door, &mut out, banner) {
        print("[CONSOLE] FAIL reason=write\n");
        park();
    }
    print("[CONSOLE] write ack bytes=");
    print_dec(banner.len() as u64);
    print("\n");

    // FLUSH: wait the transmitter empty.
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_FLUSH;
    msg.info.length = 2;
    if call_deadline(door, &msg, &mut out) != cc::console_reply(cc::CONSOLE_OP_ACK, 0) {
        print("[CONSOLE] FAIL reason=flush\n");
        park();
    }
    print("[CONSOLE] flush ack\n");
    let _ = door_write(door, &mut out, b"U3P");

    // READ: byte-or-none — the scripted serial byte arrives over the
    // IRQ leg during this poll window.
    let mut read_byte: Option<u8> = None;
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_READ;
    msg.info.length = 2;
    for _ in 0..READ_POLL_BOUND {
        let reply = call_deadline(door, &msg, &mut out);
        let (class, payload) = cc::console_reply_split(reply);
        if class == cc::CONSOLE_OP_BYTE {
            read_byte = Some(payload as u8);
            break;
        }
        yield_now();
    }
    match read_byte {
        Some(byte) => {
            print("[CONSOLE] read byte=0x");
            print_hex(byte as u64);
            print("\n");
        }
        None => {
            print("[CONSOLE] read none\n");
        }
    }

    // CLOSE: release the epoch for future clients. U3C marks the
    // close-imminent point (a WRITE after CLOSE would hit no-hello).
    let _ = door_write(door, &mut out, b"U3C");
    GRAPHICAL_USER_SESSION.store(true, Ordering::Release);
    let mut msg = MessageRegisters::new();
    msg.words[0] = cc::CONSOLE_OP_CLOSE;
    msg.info.length = 2;
    if call_deadline(door, &msg, &mut out) != cc::console_reply(cc::CONSOLE_OP_ACK, 0) {
        print("[CONSOLE] FAIL reason=close\n");
        park();
    }
    print("[CONSOLE] close ack\n");
    print("[CONSOLE] serving door=97\n");
    file_worker::run();
}
