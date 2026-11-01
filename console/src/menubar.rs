//! AQ07: macOS-style menu bar. Pure model + geometry + painter.
//!
//! The bar is one row of titles (system logo menu, the active app's bold
//! name, then its menus) and a right-aligned status area laid out right to
//! left from measured widths, so no two items can overlap (the old fixed
//! "F11 00" counter sat under the readiness rectangle). Dropdowns are real
//! menus: hover highlight, separators, right-aligned shortcuts, disabled
//! items and check marks. No IPC, no framebuffer reads; the provider glue
//! (`aqua_shell`) owns state changes, damage and command execution.
use crate::canvas::{self, Paint, Pixels, Tint, Wallpaper};
use crate::icons::{self, Symbol};
use crate::layout::{Rect, WIDTH};
use crate::text::{self, Align, BODY, EMPHASIS};

pub const BAR_HEIGHT: usize = 28;
pub const ITEM_HEIGHT: usize = 22;
pub const SEPARATOR_HEIGHT: usize = 9;
pub const MENU_PAD: usize = 5;
pub const MAX_ITEMS: usize = 14;
pub const TITLES: usize = 7;
/// Logo (system menu) hit box.
pub const LOGO: Rect = Rect::new(6, 0, 34, BAR_HEIGHT);
const TEXT_Y: usize = 6;

/// What a menu entry asks the provider to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    None,
    About,
    Settings,
    Overview,
    ControlCentre,
    Lock,
    Restart,
    Shutdown,
    AppAbout,
    Hide,
    Quit,
    CloseWindow,
    Minimize,
    Zoom,
    Launcher,
    Files,
    Terminal,
    Save,
    NewTab,
    CloseTab,
    NextTheme,
    Workbench,
    Help,
    Activity,
    /// Focus/open the app with this id.
    Open(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item {
    pub label: &'static [u8],
    /// Appended to `label` (e.g. the app name in "Ocultar Notas").
    pub suffix: &'static [u8],
    pub shortcut: &'static [u8],
    pub cmd: Cmd,
    pub enabled: bool,
    pub checked: bool,
}

impl Item {
    pub const SEPARATOR: Self = Self { label: b"", suffix: b"", shortcut: b"", cmd: Cmd::None, enabled: false, checked: false };
    pub const fn new(label: &'static [u8], shortcut: &'static [u8], cmd: Cmd) -> Self {
        Self { label, suffix: b"", shortcut, cmd, enabled: true, checked: false }
    }
    pub const fn off(label: &'static [u8], shortcut: &'static [u8]) -> Self {
        Self { label, suffix: b"", shortcut, cmd: Cmd::None, enabled: false, checked: false }
    }
    pub const fn with(self, suffix: &'static [u8]) -> Self {
        Self { suffix, ..self }
    }
    pub fn separator(&self) -> bool {
        self.label.is_empty()
    }
    pub fn height(&self) -> usize {
        if self.separator() { SEPARATOR_HEIGHT } else { ITEM_HEIGHT }
    }
}

/// One open view known to the session (for the Window menu).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View {
    pub id: u8,
    pub name: &'static [u8],
    pub minimized: bool,
}

/// Everything the menus depend on, supplied by the provider glue.
#[derive(Clone, Copy)]
pub struct Context {
    /// Active app id (0 = desktop, nothing focused).
    pub app: u8,
    pub app_name: &'static [u8],
    pub has_window: bool,
    pub maximized: bool,
    pub notes: bool,
    pub views: [Option<View>; 7],
}

impl Context {
    pub const fn desktop() -> Self {
        Self { app: 0, app_name: b"Finder", has_window: false, maximized: false, notes: false, views: [None; 7] }
    }
}

pub const MENU_NAMES: [&[u8]; TITLES - 2] = [b"Ficheiro", b"Editar", b"Ver", b"Janela", b"Ajuda"];

/// Title text of menu `index` (0 = logo, which has no text).
pub fn title(ctx: &Context, index: usize) -> &'static [u8] {
    match index {
        0 => b"",
        1 => ctx.app_name,
        i if i < TITLES => MENU_NAMES[i - 2],
        _ => b"",
    }
}

fn title_style(index: usize) -> text::Style {
    if index == 1 { EMPHASIS } else { BODY }
}

/// Hit/highlight box of title `index` in the bar.
pub fn title_rect(ctx: &Context, index: usize) -> Rect {
    if index == 0 {
        return LOGO;
    }
    let mut x = LOGO.x + LOGO.width;
    for i in 1..TITLES {
        let w = text::measure(title_style(i), title(ctx, i)) + 18;
        if i == index {
            return Rect::new(x, 3, w, BAR_HEIGHT - 6);
        }
        x += w;
    }
    Rect::new(x, 3, 0, BAR_HEIGHT - 6)
}

/// Right edge of the title strip (the status area must start after it).
pub fn titles_end(ctx: &Context) -> usize {
    let r = title_rect(ctx, TITLES - 1);
    r.x + r.width
}

pub fn title_at(ctx: &Context, x: usize, y: usize) -> Option<usize> {
    if y >= BAR_HEIGHT {
        return None;
    }
    (0..TITLES).find(|&i| {
        let r = title_rect(ctx, i);
        x >= r.x && x < r.x + r.width
    })
}

/// Bounded list of items of one menu.
#[derive(Clone, Copy)]
pub struct Built {
    pub items: [Item; MAX_ITEMS],
    pub len: usize,
}

impl Built {
    const fn empty() -> Self {
        Self { items: [Item::SEPARATOR; MAX_ITEMS], len: 0 }
    }
    fn push(&mut self, item: Item) {
        if self.len < MAX_ITEMS {
            self.items[self.len] = item;
            self.len += 1;
        }
    }
    pub fn items(&self) -> &[Item] {
        &self.items[..self.len]
    }
}

/// The items of menu `index` for this context.
pub fn build(ctx: &Context, index: usize) -> Built {
    let mut m = Built::empty();
    let window = ctx.has_window;
    let gate = |item: Item, on: bool| if on { item } else { Item { enabled: false, ..item } };
    match index {
        0 => {
            m.push(Item::new("Acerca do VeridianOS".as_bytes(), b"", Cmd::About));
            m.push(Item::SEPARATOR);
            m.push(Item::new("Definições do Sistema…".as_bytes(), b"F6", Cmd::Settings));
            m.push(Item::new("Centro de Controlo".as_bytes(), b"", Cmd::ControlCentre));
            m.push(Item::new(b"Vista geral", b"F10", Cmd::Overview));
            m.push(Item::SEPARATOR);
            m.push(Item::new("Bloquear ecrã".as_bytes(), b"Ctrl+Q", Cmd::Lock));
            m.push(Item::SEPARATOR);
            // No power-management capability is granted to the console.
            m.push(Item::off("Reiniciar…".as_bytes(), b""));
            m.push(Item::off("Desligar…".as_bytes(), b""));
        }
        1 => {
            m.push(Item::new(b"Acerca de ", b"", Cmd::AppAbout).with(ctx.app_name));
            m.push(Item::SEPARATOR);
            m.push(gate(Item::new("Definições…".as_bytes(), b"F6", Cmd::Settings), true));
            m.push(Item::SEPARATOR);
            m.push(gate(Item::new(b"Ocultar ", b"Ctrl+H", Cmd::Hide).with(ctx.app_name), window));
            m.push(gate(Item::new(b"Encerrar ", b"Ctrl+W", Cmd::Quit).with(ctx.app_name), window && ctx.app != 4));
        }
        2 => {
            if ctx.notes {
                m.push(Item::new(b"Novo separador", b"Ctrl+T", Cmd::NewTab));
                m.push(Item::new(b"Guardar", b"Ctrl+S", Cmd::Save));
                m.push(Item::new(b"Fechar separador", b"Ctrl+W", Cmd::CloseTab));
                m.push(Item::SEPARATOR);
            }
            m.push(Item::new(b"Abrir Ficheiros", b"F2", Cmd::Files));
            m.push(Item::new(b"Novo Terminal", b"F4", Cmd::Terminal));
            m.push(Item::new("Pesquisar…".as_bytes(), b"F8", Cmd::Launcher));
            m.push(Item::SEPARATOR);
            m.push(gate(Item::new(b"Fechar janela", b"", Cmd::CloseWindow), window));
        }
        3 => {
            // The console exposes no generic undo/clipboard intents outside Notes.
            m.push(Item::off(b"Desfazer", b"Ctrl+Z"));
            m.push(Item::off(b"Refazer", b"Ctrl+Y"));
            m.push(Item::SEPARATOR);
            m.push(Item::off(b"Cortar", b"Ctrl+X"));
            m.push(Item::off(b"Copiar", b"Ctrl+C"));
            m.push(Item::off(b"Colar", b"Ctrl+V"));
            m.push(Item::SEPARATOR);
            m.push(Item::new("Pesquisar…".as_bytes(), b"F8", Cmd::Launcher));
        }
        4 => {
            m.push(Item::new(b"Vista geral", b"F10", Cmd::Overview));
            m.push(Item::new(b"Mudar tema", b"F5", Cmd::NextTheme));
            m.push(Item::new("Centro de notificações".as_bytes(), b"F11", Cmd::Activity));
            m.push(Item::new(b"Painel de ferramentas", b"", Cmd::Workbench));
            m.push(Item::SEPARATOR);
            let zoom = if ctx.maximized { "Sair do ecrã completo".as_bytes() } else { "Entrar em ecrã completo".as_bytes() };
            m.push(gate(Item::new(zoom, b"", Cmd::Zoom), window));
        }
        5 => {
            m.push(gate(Item::new(b"Minimizar", b"Ctrl+M", Cmd::Minimize), window));
            m.push(gate(Item::new(b"Zoom", b"", Cmd::Zoom), window));
            m.push(Item::SEPARATOR);
            m.push(Item::new(b"Vista geral", b"F10", Cmd::Overview));
            let mut first = true;
            for view in ctx.views.iter().flatten() {
                if first {
                    m.push(Item::SEPARATOR);
                    first = false;
                }
                let mut item = Item::new(view.name, b"", Cmd::Open(view.id));
                item.checked = view.id == ctx.app;
                if view.minimized {
                    item.suffix = " (minimizada)".as_bytes();
                }
                m.push(item);
            }
        }
        6 => {
            m.push(Item::new(b"Ajuda do VeridianOS", b"F1", Cmd::Help));
            m.push(Item::new(b"Atalhos de teclado", b"F1", Cmd::Help));
        }
        _ => {}
    }
    m
}

fn label_width(item: &Item) -> usize {
    text::measure(BODY, item.label) + text::measure(BODY, item.suffix)
}

/// Geometry of the dropdown of menu `index`.
pub fn dropdown_rect(ctx: &Context, index: usize) -> Rect {
    let built = build(ctx, index);
    let mut width = 0;
    let mut height = MENU_PAD * 2;
    for item in built.items() {
        let shortcut = if item.shortcut.is_empty() { 0 } else { text::measure(BODY, item.shortcut) + 28 };
        width = width.max(label_width(item) + shortcut);
        height += item.height();
    }
    let width = (width + 22 + 16).clamp(180, 320);
    let anchor = title_rect(ctx, index).x;
    let x = anchor.min(WIDTH - width - 2);
    Rect::new(x, BAR_HEIGHT, width, height)
}

/// Item under (x, y) in the open dropdown; separators never hit.
pub fn item_at(ctx: &Context, index: usize, x: usize, y: usize) -> Option<usize> {
    let r = dropdown_rect(ctx, index);
    if x < r.x + 2 || x >= r.x + r.width - 2 || y < r.y + MENU_PAD {
        return None;
    }
    let built = build(ctx, index);
    let mut top = r.y + MENU_PAD;
    for (i, item) in built.items().iter().enumerate() {
        if y >= top && y < top + item.height() {
            return (!item.separator()).then_some(i);
        }
        top += item.height();
    }
    None
}

/// Next selectable item for keyboard navigation (wraps).
pub fn step(ctx: &Context, index: usize, from: Option<usize>, down: bool) -> Option<usize> {
    let built = build(ctx, index);
    let n = built.len;
    if n == 0 {
        return None;
    }
    let mut i = match (from, down) {
        (None, true) => n - 1,
        (None, false) => 0,
        (Some(i), _) => i,
    };
    for _ in 0..n {
        i = if down { (i + 1) % n } else { (i + n - 1) % n };
        if built.items[i].enabled {
            return Some(i);
        }
    }
    None
}

/// Open-menu state (provider owned).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MenuState {
    pub open: Option<usize>,
    pub hover: Option<usize>,
}

impl MenuState {
    pub const fn new() -> Self {
        Self { open: None, hover: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Not a menu-bar interaction.
    Pass,
    /// Menu state changed or the click was swallowed.
    Consumed,
    Run(Cmd),
}

impl MenuState {
    /// Pointer moved. Returns true when anything visible changed.
    pub fn pointer(&mut self, ctx: &Context, x: usize, y: usize) -> bool {
        let Some(open) = self.open else { return false };
        let before = *self;
        if let Some(title) = title_at(ctx, x, y) {
            if title != open {
                self.open = Some(title);
                self.hover = None;
            }
        } else {
            self.hover = item_at(ctx, open, x, y).filter(|&i| build(ctx, open).items[i].enabled);
        }
        *self != before
    }

    /// Mouse press.
    pub fn press(&mut self, ctx: &Context, x: usize, y: usize) -> Outcome {
        if let Some(title) = title_at(ctx, x, y) {
            self.open = if self.open == Some(title) { None } else { Some(title) };
            self.hover = None;
            return Outcome::Consumed;
        }
        let Some(open) = self.open else {
            return if y < BAR_HEIGHT { Outcome::Pass } else { Outcome::Pass };
        };
        let hit = item_at(ctx, open, x, y);
        let r = dropdown_rect(ctx, open);
        let inside = x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        if let Some(i) = hit {
            let item = build(ctx, open).items[i];
            if !item.enabled {
                return Outcome::Consumed;
            }
            *self = Self::new();
            return Outcome::Run(item.cmd);
        }
        if inside {
            return Outcome::Consumed;
        }
        // Click outside closes the menu and is swallowed, as on macOS.
        *self = Self::new();
        Outcome::Consumed
    }

    pub fn activate(&mut self, ctx: &Context) -> Outcome {
        let (Some(open), Some(i)) = (self.open, self.hover) else { return Outcome::Consumed };
        let item = build(ctx, open).items[i];
        *self = Self::new();
        if item.enabled { Outcome::Run(item.cmd) } else { Outcome::Consumed }
    }
}

/// Status items, right to left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StatusKind {
    Clock,
    Bell,
    Battery,
    Wifi,
    Search,
    Control,
    Keyboard,
    Space,
    Ready,
}

pub const STATUS_ORDER: [StatusKind; 9] = [
    StatusKind::Clock,
    StatusKind::Bell,
    StatusKind::Control,
    StatusKind::Search,
    StatusKind::Wifi,
    StatusKind::Battery,
    StatusKind::Ready,
    StatusKind::Space,
    StatusKind::Keyboard,
];

#[derive(Clone, Copy)]
pub struct Status<'a> {
    pub clock: &'a [u8],
    pub unread: usize,
    pub ready: bool,
    pub space: usize,
    pub keyboard: &'static [u8],
}

const SYMBOL: usize = 16;

fn ready_text(ready: bool) -> &'static [u8] {
    if ready { b"Pronto" } else { b"A iniciar" }
}

fn status_width(kind: StatusKind, s: &Status) -> usize {
    match kind {
        StatusKind::Clock => text::measure(BODY, s.clock) + 8,
        StatusKind::Bell => SYMBOL + 8 + if s.unread > 0 { 12 } else { 0 },
        StatusKind::Battery => SYMBOL + 12,
        StatusKind::Wifi | StatusKind::Search | StatusKind::Control => SYMBOL + 8,
        StatusKind::Keyboard => text::measure(BODY, s.keyboard) + 10,
        StatusKind::Space => 20,
        StatusKind::Ready => text::measure(BODY, ready_text(s.ready)) + 22,
    }
}

/// Right-to-left layout with measured widths; returns boxes in STATUS_ORDER.
/// Items that would collide with `left` (the end of the titles) are dropped
/// (zero width), so nothing can ever overlap.
pub fn status_layout(s: &Status, left: usize) -> [Rect; 9] {
    let mut out = [Rect::new(0, 0, 0, 0); 9];
    let mut right = WIDTH - 8;
    for (i, &kind) in STATUS_ORDER.iter().enumerate() {
        let w = status_width(kind, s);
        if right < left + w + 4 {
            right = left;
            continue;
        }
        right -= w;
        out[i] = Rect::new(right, 3, w, BAR_HEIGHT - 6);
        right -= 4;
    }
    out
}

pub fn status_at(s: &Status, left: usize, x: usize, y: usize) -> Option<StatusKind> {
    if y >= BAR_HEIGHT {
        return None;
    }
    let boxes = status_layout(s, left);
    STATUS_ORDER
        .iter()
        .zip(boxes.iter())
        .find(|(_, r)| r.width > 0 && x >= r.x && x < r.x + r.width)
        .map(|(k, _)| *k)
}

/// Colours of the bar and its menus.
#[derive(Clone, Copy)]
pub struct Look {
    pub wallpaper: Wallpaper,
    pub bar: u32,
    pub bar_alpha: u8,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    pub ready: u32,
    pub waiting: u32,
    pub highlight: u32,
    pub menu: u32,
    pub menu_border: u32,
    pub selected_ink: u32,
    pub disabled: u32,
    pub separator: u32,
}

impl Look {
    /// AQ04 vibrancy: the blurred, saturated, tinted menu-bar material
    /// from the compositor arena (`canvas::vibrant` -> `Paint::Backdrop`);
    /// without the arena (host proofs, serial fallback) a strong tint
    /// over the wallpaper.
    pub fn bar_paint(&self) -> Paint {
        canvas::vibrant(Paint::Layers(self.wallpaper, [Tint { colour: self.bar, alpha: self.bar_alpha }, Tint::NONE]))
    }
}

/// Paints the whole bar (titles + status). The dropdown is separate.
pub fn paint_bar(pixels: &mut dyn Pixels, look: &Look, ctx: &Context, state: &MenuState, status: &Status) {
    let bar = look.bar_paint();
    canvas::rect(pixels, 0, 0, WIDTH, BAR_HEIGHT - 1, bar);
    canvas::rect(pixels, 0, BAR_HEIGHT - 1, WIDTH, 1, Paint::Solid(canvas::blend(look.ink, look.bar, 30)));
    for i in 0..TITLES {
        let r = title_rect(ctx, i);
        let open = state.open == Some(i);
        let behind = if open { Paint::Solid(look.highlight) } else { bar };
        if open {
            canvas::rounded(pixels, r.x, r.y, r.width, r.height, 5, behind, bar);
        }
        if i == 0 {
            icons::draw(pixels, r.x + (r.width - SYMBOL) / 2, 6, SYMBOL, Symbol::Logo, look.ink, behind);
        } else {
            text::draw(pixels, r.x + 9, TEXT_Y, title(ctx, i), title_style(i), look.ink, behind);
        }
    }
    let boxes = status_layout(status, titles_end(ctx));
    for (kind, r) in STATUS_ORDER.iter().zip(boxes.iter()) {
        if r.width == 0 {
            continue;
        }
        let sy = 6;
        match kind {
            StatusKind::Clock => {
                text::draw(pixels, r.x + 4, TEXT_Y, status.clock, BODY, look.ink, bar);
            }
            StatusKind::Bell => {
                icons::draw(pixels, r.x + 4, sy, SYMBOL, Symbol::Bell, look.ink, bar);
                if status.unread > 0 {
                    let n = status.unread.min(9) as u8;
                    canvas::rounded(pixels, r.x + SYMBOL + 1, 7, 13, 13, 6, Paint::Solid(look.accent), bar);
                    let digit = [b'0' + n];
                    text::draw_in(pixels, r.x + SYMBOL + 1, 6, 13, &digit, text::CAPTION, Align::Center, 0xffffff, Paint::Solid(look.accent));
                }
            }
            StatusKind::Battery => {
                icons::draw(pixels, r.x + 4, sy, SYMBOL + 4, Symbol::Battery, look.ink, bar);
            }
            StatusKind::Wifi => {
                icons::draw(pixels, r.x + 4, sy, SYMBOL, Symbol::Wifi, look.ink, bar);
            }
            StatusKind::Search => {
                icons::draw(pixels, r.x + 4, sy, SYMBOL, Symbol::Magnifier, look.ink, bar);
            }
            StatusKind::Control => {
                icons::draw(pixels, r.x + 4, sy, SYMBOL, Symbol::Sliders, look.ink, bar);
            }
            StatusKind::Keyboard => {
                text::draw(pixels, r.x + 5, TEXT_Y, status.keyboard, BODY, look.muted, bar);
            }
            StatusKind::Space => {
                let pill = Paint::Solid(canvas::blend(look.ink, look.bar, 36));
                canvas::rounded(pixels, r.x + 2, 6, 16, 16, 4, pill, bar);
                let digit = [b'1' + (status.space.min(8)) as u8];
                text::draw_in(pixels, r.x + 2, TEXT_Y - 1, 16, &digit, text::CAPTION, Align::Center, look.ink, pill);
            }
            StatusKind::Ready => {
                canvas::rounded(pixels, r.x + 6, 11, 7, 7, 3, Paint::Solid(if status.ready { look.ready } else { look.waiting }), bar);
                text::draw(pixels, r.x + 18, TEXT_Y, ready_text(status.ready), BODY, look.muted, bar);
            }
        }
    }
}

fn check(pixels: &mut dyn Pixels, x: usize, y: usize, colour: u32, behind: Paint) {
    canvas::stroke(pixels, (x, y + 5), (x + 3, y + 8), 2, colour, behind);
    canvas::stroke(pixels, (x + 3, y + 8), (x + 9, y + 1), 2, colour, behind);
}

/// Paints the open dropdown (if any).
pub fn paint_dropdown(pixels: &mut dyn Pixels, look: &Look, ctx: &Context, state: &MenuState) {
    let Some(open) = state.open else { return };
    let r = dropdown_rect(ctx, open);
    let built = build(ctx, open);
    let menu = Paint::Solid(look.menu);
    // Square top under the bar, rounded bottom; hairline border + soft drop.
    canvas::rect(pixels, r.x + 2, r.y + r.height, r.width - 4, 1, Paint::Solid(canvas::blend(0, look.menu, 60)));
    canvas::rect(pixels, r.x + 4, r.y + r.height + 1, r.width - 8, 1, Paint::Solid(canvas::blend(0, look.menu, 30)));
    let border = Paint::Solid(look.menu_border);
    canvas::rounded(pixels, r.x, r.y, r.width, r.height, 7, border, menu);
    canvas::rounded(pixels, r.x + 1, r.y + 1, r.width - 2, r.height - 2, 6, menu, border);
    canvas::rect(pixels, r.x + 1, r.y, r.width - 2, 7, menu);
    canvas::rect(pixels, r.x, r.y, 1, 7, border);
    canvas::rect(pixels, r.x + r.width - 1, r.y, 1, 7, border);
    let mut top = r.y + MENU_PAD;
    for (i, item) in built.items().iter().enumerate() {
        if item.separator() {
            canvas::rect(pixels, r.x + 10, top + 4, r.width - 20, 1, Paint::Solid(look.separator));
            top += SEPARATOR_HEIGHT;
            continue;
        }
        let hot = state.hover == Some(i) && item.enabled;
        let behind = if hot { Paint::Solid(look.accent) } else { menu };
        if hot {
            canvas::rounded(pixels, r.x + 5, top, r.width - 10, ITEM_HEIGHT, 4, behind, menu);
        }
        let ink = if hot { look.selected_ink } else if item.enabled { look.ink } else { look.disabled };
        if item.checked {
            check(pixels, r.x + 9, top + 6, ink, behind);
        }
        let x = r.x + 24;
        text::draw(pixels, x, top + 3, item.label, BODY, ink, behind);
        if !item.suffix.is_empty() {
            text::draw(pixels, x + text::measure(BODY, item.label), top + 3, item.suffix, BODY, ink, behind);
        }
        if !item.shortcut.is_empty() {
            let sc = if hot { look.selected_ink } else { look.disabled };
            text::draw_in(pixels, r.x + 12, top + 3, r.width - 26, item.shortcut, BODY, Align::Right, sc, behind);
        }
        top += ITEM_HEIGHT;
    }
}
