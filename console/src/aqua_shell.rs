//! AQ07/AQ08/AQ09/AQ23 provider glue: owns the shell's hover/menu/resize
//! state, turns pointer motion into damage, executes menu commands against
//! the workspace and paints the menu bar, Dock and window chrome over the
//! legacy scene. Provider-only (no IPC); the pure parts live in `menubar`,
//! `dock_view`, `chrome` and `cursors` and are host tested there.
use crate::actions::{self, App};
use crate::canvas::{blend, Paint, Pixels};
use crate::chrome::{self, DoubleClick, Edge};
use crate::cursors::{self, Shape};
use crate::damage::Damage;
use crate::desktop_events::Event;
use crate::dock_view::{self, Entry, Kind};
use crate::layout::{Rect, HEIGHT, WIDTH};
use crate::menubar::{self, Cmd, Context, MenuState, Outcome, Status, View};
use crate::pointer_events::Phase;
use crate::session::{Control, Panel, State, APPS};
use crate::theme::Theme;
use crate::workspace::{Command, Workspace};
use core::sync::atomic::Ordering;

pub fn enabled() -> bool {
    crate::layout::aqua_shell()
}

const _: () = assert!(dock_view::ICON_BOTTOM - dock_view::MAX == crate::layout::AQUA_DOCK_TOP);



#[derive(Clone, Copy)]
struct Resize {
    id: usize,
    edge: Edge,
    start: (usize, usize),
    now: (usize, usize),
    window: Rect,
    maximized: bool,
}

struct Shell {
    menu: MenuState,
    pointer: (usize, usize),
    dock_pointer: Option<usize>,
    dock_hovered: Option<usize>,
    lights: bool,
    bounce: Option<(u8, u64)>,
    double: DoubleClick,
    resize: Option<Resize>,
    locked: bool,
    about: Option<&'static [u8]>,
    pending: Option<Rect>,
    key: u64,
    open_mask: u8,
    minute: u64,
    clock: [u8; 5],
    dock_extent: (usize, usize),
}

static mut SHELL: Shell = Shell {
    menu: MenuState::new(),
    pointer: (400, 300),
    dock_pointer: None,
    dock_hovered: None,
    lights: false,
    bounce: None,
    double: DoubleClick::new(),
    resize: None,
    locked: false,
    about: None,
    pending: None,
    key: u64::MAX,
    open_mask: 1,
    minute: u64::MAX,
    clock: *b"00:00",
    dock_extent: (0, WIDTH),
};

fn shell() -> &'static mut Shell {
    // SAFETY: provider-only state; every caller runs on the provider thread
    // and no reference outlives the call that took it.
    unsafe { &mut *(&raw mut SHELL) }
}

fn now_us() -> u64 {
    libveridian::syscalls::sched_now_us()
}

fn union(a: Option<Rect>, b: Rect) -> Rect {
    match a {
        None => b,
        Some(a) => {
            let x0 = a.x.min(b.x);
            let y0 = a.y.min(b.y);
            let x1 = (a.x + a.width).max(b.x + b.width);
            let y1 = (a.y + a.height).max(b.y + b.height);
            Rect::new(x0, y0, x1 - x0, y1 - y0)
        }
    }
}

fn invalidate(r: Rect) {
    let s = shell();
    s.pending = Some(union(s.pending, r));
}

const BAR: Rect = Rect::new(0, 0, WIDTH, menubar::BAR_HEIGHT);

pub fn app_name(id: u8) -> &'static [u8] {
    match id {
        1 => b"Ajuda",
        2 => b"Ficheiros",
        3 => b"Processos",
        4 => b"Terminal",
        6 => "Definições".as_bytes(),
        7 => b"Notas",
        12 => b"Calculadora",
        _ => "Secretária".as_bytes(),
    }
}

fn icon_index(app: App) -> Option<usize> {
    actions::by_id(app as u8).and_then(|a| a.dock).map(|d| d.icon as usize)
}

fn context(w: &Workspace) -> Context {
    let mut ctx = Context::desktop();
    if let Some(app) = w.session.visible {
        ctx.app = app as u8;
        ctx.app_name = app_name(app as u8);
        ctx.has_window = true;
        ctx.maximized = w.session.layout().window.x == 0;
        ctx.notes = app == App::Notes;
    } else {
        ctx.app_name = app_name(0);
    }
    let mut n = 0;
    for &app in APPS.iter() {
        let state = w.session.state(app);
        if state != State::Closed {
            ctx.views[n] = Some(View { id: app as u8, name: app_name(app as u8), minimized: state == State::Minimized });
            n += 1;
        }
    }
    ctx
}

fn status<'a>(w: &Workspace, s: &'a Shell, ready: bool) -> Status<'a> {
    Status { clock: &s.clock, unread: w.activity.unread(), ready, space: w.session.space, keyboard: b"US" }
}

/// Dock entries in display order: personalised apps, minimised windows, trash.
fn entries(w: &Workspace, order: [u8; 7], out: &mut [Entry; dock_view::MAX_ENTRIES]) -> usize {
    let mut n = 0;
    for action in order.iter().filter_map(|id| actions::by_id(*id)) {
        let Some(dock) = action.dock else { continue };
        let running = actions::app(action.effect).is_some_and(|app| w.session.state(app) != State::Closed);
        if n < out.len() - 1 {
            out[n] = Entry { id: action.id, kind: Kind::App(dock.icon as usize), label: app_name(action.id), running };
            n += 1;
        }
    }
    for &app in APPS.iter() {
        if w.session.state(app) == State::Minimized && n < out.len() - 1 {
            if let Some(icon) = icon_index(app) {
                out[n] = Entry { id: app as u8, kind: Kind::Minimized(icon), label: app_name(app as u8), running: false };
                n += 1;
            }
        }
    }
    out[n] = Entry { id: 2, kind: Kind::Trash, label: b"Lixo", running: false };
    n + 1
}

fn window_active(w: &Workspace) -> bool {
    !(w.launcher.open || w.session.panel != Panel::None || w.workbench.open || shell().menu.open.is_some())
}

fn dock_damage(l: &dock_view::Layout) -> Rect {
    let s = shell();
    let left = l.shelf.x.min(s.dock_extent.0).saturating_sub(80);
    let right = (l.shelf.x + l.shelf.width).max(s.dock_extent.1) + 80;
    s.dock_extent = (l.shelf.x, l.shelf.x + l.shelf.width);
    Rect::new(left, dock_view::REGION.y, right.min(WIDTH) - left, dock_view::REGION.height)
}

/// Called once per compose step, before damage is drained. Not inlined:
/// its Dock entry list would otherwise land in `graphics::compose_step`'s
/// frame (U85 stack bound 512 B; 1672 B when inlined).
#[inline(never)]
pub fn tick(w: &Workspace, theme: &Theme, position: usize, damage: &mut Damage) {
    if !enabled() {
        return;
    }
    let s = shell();
    let now = now_us();
    // Clock (no RTC is granted: time since boot).
    let minute = now / 60_000_000;
    if minute != s.minute {
        s.minute = minute;
        let (h, m) = ((minute / 60) % 24, minute % 60);
        s.clock = [b'0' + (h / 10) as u8, b'0' + (h % 10) as u8, b':', b'0' + (m / 10) as u8, b'0' + (m % 10) as u8];
        damage.add(BAR);
    }
    let mut list = [Entry { id: 0, kind: Kind::Trash, label: b"", running: false }; dock_view::MAX_ENTRIES];
    let n = entries(w, theme.dock_order, &mut list);
    let list = &list[..n];
    // Structural changes: focus, views, panels, notices, theme.
    let mut mask = 0u8;
    for (i, &app) in APPS.iter().enumerate() {
        if w.session.state(app) == State::Open {
            mask |= 1 << i;
        }
    }
    let key = w.session.presentation_key()
        ^ (w.session.visible.map_or(0, |a| a as u64) << 40)
        ^ (u64::from(w.launcher.open) << 48)
        ^ ((w.session.panel as u64) << 49)
        ^ (u64::from(w.workbench.open) << 52)
        ^ ((w.activity.unread() as u64 & 15) << 53)
        ^ ((theme.name.as_ptr() as u64 & 0xff) << 57)
        ^ (w.session.space as u64) << 35;
    if key != s.key {
        s.key = key;
        damage.add(BAR);
        damage.add(dock_view::REGION);
        let window = w.session.layout().window;
        damage.add(Rect::new(window.x, window.y, window.width, w.session.layout().title_height));
        for (i, &app) in APPS.iter().enumerate() {
            if mask & (1 << i) != 0 && s.open_mask & (1 << i) == 0 {
                s.bounce = Some((app as u8, now));
            }
        }
        s.open_mask = mask;
    }
    if let Some((_, start)) = s.bounce {
        if now.saturating_sub(start) > dock_view::BOUNCE_US {
            s.bounce = None;
        }
        damage.add(dock_view::REGION);
    }
    // Pointer motion.
    if position & (1 << 20) != 0 {
        let (x, y) = (position & 1023, (position >> 10) & 1023);
        if (x, y) != s.pointer {
            s.pointer = (x, y);
            let ctx = context(w);
            if s.menu.open.is_some() {
                let before = s.menu.open;
                if s.menu.pointer(&ctx, x, y) {
                    damage.add(BAR);
                    if let Some(open) = before {
                        damage.add(grow(menubar::dropdown_rect(&ctx, open), 3));
                    }
                    if let Some(open) = s.menu.open {
                        damage.add(grow(menubar::dropdown_rect(&ctx, open), 3));
                    }
                }
            }
            let over = dock_view::hovering(list, x, y) && !w.launcher.open && w.session.panel == Panel::None;
            let dock_pointer = over.then_some(x);
            let hovered = if over { dock_view::hit(list, x, y) } else { None };
            if dock_pointer != s.dock_pointer || hovered != s.dock_hovered {
                s.dock_pointer = dock_pointer;
                s.dock_hovered = hovered;
                let l = dock_view::layout(list, dock_pointer);
                damage.add(dock_damage(&l));
            }
            let lights = w.session.visible.is_some() && chrome::contains(chrome::lights_rect(w.session.layout().window), x, y);
            if lights != s.lights {
                s.lights = lights;
                damage.add(grow(chrome::lights_rect(w.session.layout().window), 4));
            }
        }
    }
    // Pointer shape.
    let (x, y) = s.pointer;
    let shape = if let Some(r) = s.resize {
        chrome::cursor_for(r.edge)
    } else if let Some(edge) = resize_zone(w, x, y) {
        chrome::cursor_for(edge)
    } else if w.files.loading || w.monitor.loading || w.notes.pending.is_some() {
        Shape::Wait
    } else if w.session.visible == Some(App::Notes) && window_active(w) && chrome::contains(crate::notes::BODY, x, y) {
        Shape::IBeam
    } else {
        Shape::Arrow
    };
    let _ = cursors::set(shape, (now / 100_000) as u8);
    if crate::layout::AQUA_BAR_DIRTY.swap(false, Ordering::AcqRel) {
        damage.add(BAR);
        damage.add(dock_view::REGION);
    }
    if let Some(r) = s.pending.take() {
        damage.add(r);
    }
    if s.locked || s.about.is_some() {
        // Overlays repaint only through `pending`; nothing else to do.
    }
}

fn grow(r: Rect, by: usize) -> Rect {
    Rect::new(r.x.saturating_sub(by), r.y.saturating_sub(by), r.width + 2 * by, r.height + 2 * by)
}

fn resize_zone(w: &Workspace, x: usize, y: usize) -> Option<Edge> {
    if w.session.visible.is_none() || !window_active(w) || y < menubar::BAR_HEIGHT + 2 {
        return None;
    }
    let window = w.session.layout().window;
    let edge = chrome::zone(window, x, y)?;
    // The Dock owns its own region; the title bar's top edge stays draggable.
    if y >= dock_view::SHELF_Y {
        return None;
    }
    Some(edge)
}

fn control(w: &mut Workspace, c: Control) -> Command {
    if let Some(app) = w.session.control(c) {
        return w.open(app);
    }
    Command::Paint
}

fn run(w: &mut Workspace, cmd: Cmd) -> Command {
    let s = shell();
    match cmd {
        Cmd::None | Cmd::Restart | Cmd::Shutdown => Command::Paint,
        Cmd::About => {
            s.about = Some(b"VeridianOS");
            invalidate(ABOUT);
            Command::Paint
        }
        Cmd::AppAbout => {
            s.about = Some(context(w).app_name);
            invalidate(ABOUT);
            Command::Paint
        }
        Cmd::Settings => w.handle(Event::Open(App::Preferences)),
        Cmd::ControlCentre => {
            crate::personalization::activate(w, crate::workbench::Tool::ControlCentre);
            Command::Paint
        }
        Cmd::Overview => w.handle(Event::Overview),
        Cmd::Lock => {
            s.locked = true;
            invalidate(Rect::new(0, 0, WIDTH, HEIGHT));
            Command::Paint
        }
        Cmd::Hide | Cmd::Minimize => control(w, Control::Minimize),
        Cmd::Quit | Cmd::CloseWindow => control(w, Control::Close),
        Cmd::Zoom => control(w, Control::Maximize),
        Cmd::Launcher => w.handle(Event::Launcher),
        Cmd::Files => w.handle(Event::Files),
        Cmd::Terminal => w.handle(Event::Terminal),
        Cmd::Save => w.handle(Event::Key(19)),
        Cmd::NewTab => w.handle(Event::Key(20)),
        Cmd::CloseTab => w.handle(Event::Key(23)),
        Cmd::NextTheme => Command::NextTheme,
        Cmd::Workbench => {
            w.terminal_search = false;
            w.workbench.show();
            Command::Paint
        }
        Cmd::Help => w.handle(Event::Open(App::Help)),
        Cmd::Activity => w.handle(Event::Activity),
        Cmd::Open(id) => match actions::app_from_value(id) {
            Some(App::Files) => w.handle(Event::Files),
            Some(App::Terminal) => w.handle(Event::Terminal),
            Some(app) => w.handle(Event::Open(app)),
            None => Command::Paint,
        },
    }
}

fn menu_changed(ctx: &Context, before: MenuState, after: MenuState) {
    invalidate(BAR);
    for open in [before.open, after.open].into_iter().flatten() {
        invalidate(grow(menubar::dropdown_rect(ctx, open), 3));
    }
}

const ABOUT: Rect = Rect::new(250, 150, 300, 230);

/// Input routed to the shell first. None = not ours.
pub fn intercept(w: &mut Workspace, event: Event) -> Option<Command> {
    if !enabled() {
        return None;
    }
    let s = shell();
    if s.locked {
        let unlock = match event {
            Event::Key(b'\n') | Event::Key(b'\r') | Event::Key(b' ') | Event::Key(27) => true,
            Event::Pointer(i) => i.phase == Phase::Start,
            Event::Click(..) => true,
            _ => false,
        };
        if unlock {
            s.locked = false;
            invalidate(Rect::new(0, 0, WIDTH, HEIGHT));
        }
        return Some(Command::Paint);
    }
    if s.about.is_some() {
        if matches!(event, Event::Key(_) | Event::Click(..)) || matches!(event, Event::Pointer(i) if i.phase == Phase::Start) {
            s.about = None;
            invalidate(grow(ABOUT, 12));
            return Some(Command::Paint);
        }
    }
    let ctx = context(w);
    // Keyboard while a menu is open.
    if let Some(open) = s.menu.open {
        let before = s.menu;
        let handled = match event {
            Event::Key(27) => {
                s.menu = MenuState::new();
                true
            }
            Event::Navigate(crate::keyboard::Navigation::Down) => {
                s.menu.hover = menubar::step(&ctx, open, s.menu.hover, true);
                true
            }
            Event::Navigate(crate::keyboard::Navigation::Up) => {
                s.menu.hover = menubar::step(&ctx, open, s.menu.hover, false);
                true
            }
            Event::Key(b'\n') | Event::Key(b'\r') => {
                let outcome = s.menu.activate(&ctx);
                menu_changed(&ctx, before, s.menu);
                if let Outcome::Run(cmd) = outcome {
                    return Some(run(w, cmd));
                }
                return Some(Command::Paint);
            }
            _ => false,
        };
        if handled {
            menu_changed(&ctx, before, s.menu);
            return Some(Command::Paint);
        }
    }
    let Event::Pointer(intent) = event else { return None };
    // An active resize gesture.
    if let Some(mut r) = s.resize.filter(|r| r.id == intent.id) {
        let old = chrome::preview(r.window, r.edge, r.start, r.now);
        r.now = (intent.x, intent.y);
        let new = chrome::preview(r.window, r.edge, r.start, r.now);
        invalidate(grow(old, 2));
        invalidate(grow(new, 2));
        if intent.phase == Phase::End {
            s.resize = None;
            invalidate(Rect::new(0, menubar::BAR_HEIGHT, WIDTH, HEIGHT - menubar::BAR_HEIGHT));
            if chrome::snap(r.window, new, r.maximized) != r.maximized {
                return Some(control(w, Control::Maximize));
            }
        } else {
            s.resize = Some(r);
        }
        return Some(Command::Paint);
    }
    if intent.phase != Phase::Start {
        return None;
    }
    let (x, y) = (intent.x, intent.y);
    // Menu bar and open dropdowns.
    if y < menubar::BAR_HEIGHT || s.menu.open.is_some() {
        let before = s.menu;
        let outcome = s.menu.press(&ctx, x, y);
        if before != s.menu {
            menu_changed(&ctx, before, s.menu);
        }
        match outcome {
            Outcome::Run(cmd) => return Some(run(w, cmd)),
            Outcome::Consumed => return Some(Command::Paint),
            Outcome::Pass => {}
        }
        if y < menubar::BAR_HEIGHT {
            let st = status(w, s, true);
            return Some(match menubar::status_at(&st, menubar::titles_end(&ctx), x, y) {
                Some(menubar::StatusKind::Bell) => w.handle(Event::Activity),
                Some(menubar::StatusKind::Search) => w.handle(Event::Launcher),
                Some(menubar::StatusKind::Control) => run(w, Cmd::ControlCentre),
                Some(menubar::StatusKind::Space) => w.handle(Event::Overview),
                _ => Command::None,
            });
        }
    }
    if w.launcher.open || w.session.panel != Panel::None || w.dialog.is_some() {
        return None;
    }
    let s = shell();
    let mut list = [Entry { id: 0, kind: Kind::Trash, label: b"", running: false }; dock_view::MAX_ENTRIES];
    let n = entries(w, crate::desktop_style::published(), &mut list);
    let list = &list[..n];
    if dock_view::hovering(list, x, y) {
        let Some(i) = dock_view::hit(list, x, y) else { return Some(Command::None) };
        let entry = list[i];
        if w.workbench.open {
            w.workbench.open = false;
        }
        return Some(match entry.kind {
            Kind::Trash => w.handle(Event::Files),
            _ => run(w, Cmd::Open(entry.id)),
        });
    }
    // Window edges and title bar.
    if let Some(edge) = resize_zone(w, x, y) {
        let layout = w.session.layout();
        s.resize = Some(Resize { id: intent.id, edge, start: (x, y), now: (x, y), window: layout.window, maximized: layout.window.x == 0 });
        return Some(Command::Paint);
    }
    if w.session.visible.is_some() && window_active(w) {
        let layout = w.session.layout();
        if chrome::in_title(layout.window, layout.title_height, x, y) && s.double.press(now_us(), x, y) {
            return Some(control(w, Control::Maximize));
        }
    }
    None
}

fn intersects(clip: (usize, usize, usize, usize), r: Rect) -> bool {
    let (l, t, rr, b) = clip;
    r.x < rr && r.x + r.width > l && r.y < b && r.y + r.height > t
}

fn dark(theme: &Theme) -> bool {
    let c = theme.palette.menu;
    ((c >> 16) & 255) + ((c >> 8) & 255) + (c & 255) < 3 * 128
}

/// Chrome + Dock: painted after the app scene, before launcher/panels.
pub fn paint_under(w: &Workspace, pixels: &mut dyn Pixels, theme: &Theme) {
    if !enabled() {
        return;
    }
    let s = shell();
    let clip = pixels.bounds();
    let p = &theme.palette;
    let layout = w.session.layout();
    if w.session.visible.is_some() && intersects(clip, Rect::new(layout.window.x, layout.window.y, layout.window.width, layout.title_height)) {
        let look = chrome::Look { title: theme.title(layout), ink: p.title_ink, inactive_ink: p.muted };
        let app = w.session.visible.map_or(0, |a| a as u8);
        chrome::paint(pixels, &look, layout.window, layout.title_height, app_name(app), window_active(w), s.lights, None);
    }
    if intersects(clip, dock_view::REGION) {
        let d = dark(theme);
        let shelf = if d { 0x2a2b30 } else { 0xf7f7f9 };
        let look = dock_view::Look {
            wallpaper: theme.wallpaper,
            shelf,
            shelf_alpha: if d { 170 } else { 150 },
            rim: if d { 0x55565c } else { 0xdcdde1 },
            dot: if d { 0xe8e8ea } else { 0x2a2a2d },
            tip: if d { 0x3a3b40 } else { 0xf2f2f4 },
            tip_ink: p.ink,
            separator: if d { 0x6a6b70 } else { 0xb8b9bd },
        };
        let mut list = [Entry { id: 0, kind: Kind::Trash, label: b"", running: false }; dock_view::MAX_ENTRIES];
        let n = entries(w, theme.dock_order, &mut list);
        let bouncing = s.bounce.and_then(|(id, start)| {
            let i = list[..n].iter().position(|e| e.id == id && matches!(e.kind, Kind::App(_)))?;
            Some((i, dock_view::bounce(now_us().saturating_sub(start))))
        });
        let frame = dock_view::Frame { pointer: s.dock_pointer, hovered: s.dock_hovered, bouncing };
        dock_view::paint(pixels, &look, &list[..n], &frame);
    }
}

fn menu_look(theme: &Theme) -> menubar::Look {
    let p = &theme.palette;
    let d = dark(theme);
    let menu = if d { 0x2c2d31 } else { 0xf5f5f7 };
    menubar::Look {
        wallpaper: theme.wallpaper,
        bar: p.menu,
        bar_alpha: 200,
        ink: p.ink,
        muted: p.muted,
        accent: p.accent,
        ready: p.ready,
        waiting: p.waiting,
        highlight: blend(p.ink, p.menu, 38),
        menu,
        menu_border: if d { 0x56575c } else { 0xc8c8cc },
        selected_ink: 0xffffff,
        disabled: blend(p.ink, menu, 105),
        separator: blend(p.ink, menu, 32),
    }
}

/// Menu bar, dropdown, resize outline and modal overlays: painted last.
pub fn paint_over(w: &Workspace, pixels: &mut dyn Pixels, theme: &Theme, ready: bool) {
    if !enabled() {
        return;
    }
    let s = shell();
    let clip = pixels.bounds();
    if s.locked {
        paint_lock(pixels, theme, s);
        return;
    }
    let ctx = context(w);
    let look = menu_look(theme);
    if intersects(clip, BAR) {
        menubar::paint_bar(pixels, &look, &ctx, &s.menu, &status(w, s, ready));
    }
    if let Some(open) = s.menu.open {
        if intersects(clip, grow(menubar::dropdown_rect(&ctx, open), 3)) {
            menubar::paint_dropdown(pixels, &look, &ctx, &s.menu);
        }
    }
    if let Some(r) = s.resize {
        chrome::paint_outline(pixels, chrome::preview(r.window, r.edge, r.start, r.now), theme.palette.accent);
    }
    if let Some(name) = s.about {
        if intersects(clip, grow(ABOUT, 12)) {
            paint_about(pixels, theme, name);
        }
    }
}

fn paint_about(pixels: &mut dyn Pixels, theme: &Theme, name: &[u8]) {
    let p = &theme.palette;
    let r = ABOUT;
    let paper = Paint::Solid(p.paper);
    crate::canvas::rounded(pixels, r.x - 1, r.y - 1, r.width + 2, r.height + 2, 13, Paint::Solid(p.window_border), Paint::Wallpaper(theme.wallpaper));
    crate::canvas::rounded(pixels, r.x, r.y, r.width, r.height, 12, paper, Paint::Solid(p.window_border));
    let _ = crate::icons::draw(pixels, r.x + r.width / 2 - 28, r.y + 22, 56, crate::icons::Symbol::Logo, p.accent, paper);
    crate::text::draw_in(pixels, r.x, r.y + 92, r.width, name, crate::text::HEADLINE, crate::text::Align::Center, p.ink, paper);
    crate::text::draw_in(pixels, r.x, r.y + 122, r.width, "Microkernel em Rust · ambiente Aqua".as_bytes(), crate::text::BODY, crate::text::Align::Center, p.muted, paper);
    crate::text::draw_in(pixels, r.x, r.y + 142, r.width, "Ecrã 800 × 600 · x86_64".as_bytes(), crate::text::BODY, crate::text::Align::Center, p.muted, paper);
    crate::text::draw_in(pixels, r.x, r.y + 190, r.width, "Clique para fechar".as_bytes(), crate::text::CAPTION, crate::text::Align::Center, p.muted, paper);
}

fn paint_lock(pixels: &mut dyn Pixels, theme: &Theme, s: &Shell) {
    let dim = Paint::Layers(theme.wallpaper, [crate::canvas::Tint { colour: 0x101820, alpha: 110 }, crate::canvas::Tint::NONE]);
    crate::canvas::rect(pixels, 0, 0, WIDTH, HEIGHT, dim);
    let big = crate::text::Style::new(crate::text::Weight::Semibold, 72);
    crate::text::draw_in(pixels, 0, 120, WIDTH, &s.clock, big, crate::text::Align::Center, 0xffffff, dim);
    crate::text::draw_in(pixels, 0, 96, WIDTH, "Sessão bloqueada".as_bytes(), crate::text::HEADLINE, crate::text::Align::Center, 0xf0f0f0, dim);
    let (cx, cy) = (WIDTH / 2, 380);
    crate::canvas::rounded(pixels, cx - 32, cy - 32, 64, 64, 32, Paint::Solid(0xd8dade), dim);
    let _ = crate::icons::draw(pixels, cx - 20, cy - 22, 40, crate::icons::Symbol::Person, 0x6b6f76, Paint::Solid(0xd8dade));
    crate::text::draw_in(pixels, 0, cy + 44, WIDTH, b"Utilizador", crate::text::HEADLINE, crate::text::Align::Center, 0xffffff, dim);
    crate::text::draw_in(pixels, 0, cy + 72, WIDTH, "Clique ou prima Enter para desbloquear".as_bytes(), crate::text::BODY, crate::text::Align::Center, 0xe6e6e6, dim);
}
