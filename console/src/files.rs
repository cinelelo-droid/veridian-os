//! Flat native file-browser model, geometry and palette-based presentation.
use crate::canvas::{Paint, Pixels, blend, label, rect, rounded};
use crate::file_preview::{Data, Preview};
use crate::fonts::UI;
use crate::keyboard::Navigation;
use crate::layout::Rect;
use crate::theme::Theme;

pub const MAX: usize = 16;
const PAGE: usize = 8;
pub const DISK: Rect = Rect::new(44, 145, 116, 34);
pub const RAM: Rect = Rect::new(44, 187, 116, 34);
pub const REFRESH: Rect = Rect::new(656, 108, 104, 30);
pub const PREVIOUS: Rect = Rect::new(640, 426, 48, 26);
pub const NEXT: Rect = Rect::new(704, 426, 48, 26);
pub const OPEN: Rect = Rect::new(656, 466, 104, 28);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    Disk,
    Ram,
}
impl Root {
    pub fn path(self) -> &'static str {
        match self {
            Self::Disk => "blk:",
            Self::Ram => "tmp:",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Row {
    pub name: [u8; 32],
    pub size: u64,
    pub directory: bool,
    pub executable: bool,
}
impl Row {
    pub const EMPTY: Self = Self {
        name: [0; 32],
        size: 0,
        directory: false,
        executable: false,
    };
    pub fn name(&self) -> &[u8] {
        &self.name[..self.name.iter().position(|&b| b == 0).unwrap_or(32)]
    }
}

#[derive(Clone, Copy)]
pub struct Snapshot {
    pub rows: [Row; MAX],
    pub len: usize,
    pub error: Option<&'static str>,
}
impl Snapshot {
    pub const EMPTY: Self = Self {
        rows: [Row::EMPTY; MAX],
        len: 0,
        error: None,
    };
    pub fn failed(error: &'static str) -> Self {
        Self {
            error: Some(error),
            ..Self::EMPTY
        }
    }
}

pub enum Change {
    None,
    Paint,
    Load(Root),
    Read([u8; 32]),
    Terminal,
}
pub struct Browser {
    pub root: Root,
    pub loading: bool,
    pub snapshot: Snapshot,
    pub selected: Option<usize>,
    pub page: usize,
    pub preview: Option<Preview>,
    token: usize,
}
impl Browser {
    pub const fn new() -> Self {
        Self {
            root: Root::Disk,
            loading: false,
            snapshot: Snapshot::EMPTY,
            selected: None,
            page: 0,
            preview: None,
            token: 0,
        }
    }
    pub fn begin(&mut self, root: Root, token: usize) {
        self.root = root;
        self.token = token;
        self.loading = true;
        self.snapshot = Snapshot::EMPTY;
        self.selected = None;
        self.page = 0;
        self.preview = None;
    }
    /// Old completions never replace a newer root/refresh. Partial rows are hidden.
    pub fn complete(&mut self, token: usize, snapshot: Snapshot) -> bool {
        if !self.loading || token != self.token || self.preview.is_some() {
            return false;
        }
        self.snapshot = if snapshot.len > MAX {
            Snapshot::failed("too-large")
        } else if let Some(error) = snapshot.error {
            Snapshot::failed(error)
        } else {
            snapshot
        };
        self.loading = false;
        true
    }
    pub fn begin_preview(&mut self, name: [u8; 32], token: usize) {
        self.token = token;
        self.preview = Some(Preview::new(name));
    }
    pub fn complete_preview(&mut self, token: usize, data: Data) -> bool {
        if token != self.token {
            return false;
        }
        let Some(preview) = self.preview.as_mut() else {
            return false;
        };
        if !preview.loading {
            return false;
        }
        preview.apply(data);
        true
    }
    fn open(&self) -> Change {
        match self
            .selected
            .and_then(|index| self.snapshot.rows.get(index))
        {
            Some(row) if !row.directory && !self.loading && self.snapshot.error.is_none() => {
                Change::Read(row.name)
            }
            _ => Change::None,
        }
    }
    pub fn navigate(&mut self, key: Navigation) -> Change {
        if let Some(preview) = self.preview.as_mut() {
            return if preview.advance(matches!(key, Navigation::Down | Navigation::PageDown)) {
                Change::Paint
            } else {
                Change::None
            };
        }
        if self.loading || self.snapshot.error.is_some() || self.snapshot.len == 0 {
            return Change::None;
        }
        let current = self.selected.unwrap_or(0);
        let forward = matches!(key, Navigation::Down | Navigation::PageDown);
        let distance = if matches!(key, Navigation::PageUp | Navigation::PageDown) {
            PAGE
        } else {
            1
        };
        let next = if self.selected.is_none() {
            0
        } else if forward {
            current.saturating_add(distance).min(self.snapshot.len - 1)
        } else {
            current.saturating_sub(distance)
        };
        self.selected = Some(next);
        self.page = next / PAGE;
        Change::Paint
    }
    pub fn click(&mut self, x: usize, y: usize) -> Change {
        if inside(DISK, x, y) {
            return Change::Load(Root::Disk);
        }
        if inside(RAM, x, y) {
            return Change::Load(Root::Ram);
        }
        if self.preview.is_some() {
            if inside(REFRESH, x, y) {
                return self.key(27);
            }
            if inside(PREVIOUS, x, y) {
                return self.navigate(Navigation::PageUp);
            }
            if inside(NEXT, x, y) {
                return self.navigate(Navigation::PageDown);
            }
            return Change::None;
        }
        if inside(REFRESH, x, y) {
            return Change::Load(self.root);
        }
        if self.loading || self.snapshot.error.is_some() {
            return Change::None;
        }
        if inside(OPEN, x, y) {
            return self.open();
        }
        if inside(PREVIOUS, x, y) && self.page > 0 {
            self.page -= 1;
            return Change::Paint;
        }
        if inside(NEXT, x, y) && (self.page + 1) * PAGE < self.snapshot.len {
            self.page += 1;
            return Change::Paint;
        }
        if inside(Rect::new(188, 175, 568, PAGE * 30), x, y) {
            let index = self.page * PAGE + (y - 175) / 30;
            if index < self.snapshot.len {
                self.selected = Some(index);
                return Change::Paint;
            }
        }
        Change::None
    }
    pub fn key(&mut self, byte: u8) -> Change {
        if byte == 27 {
            return if self.preview.take().is_some() {
                self.token = 0;
                Change::Paint
            } else {
                Change::Terminal
            };
        }
        if byte == b'r' || byte == b'R' {
            self.preview
                .as_ref()
                .map(|preview| Change::Read(preview.name))
                .unwrap_or(Change::Load(self.root))
        } else if byte == b'\n' && self.preview.is_none() {
            self.open()
        } else {
            Change::None
        }
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        let paper = Paint::Solid(p.paper);
        rect(pixels, 32, 100, 736, 400, paper);
        rect(pixels, 32, 100, 140, 400, Paint::Solid(p.menu));
        rect(pixels, 172, 100, 1, 400, Paint::Solid(p.window_rule));
        label(
            pixels,
            48,
            112,
            b"Locais",
            UI,
            p.muted,
            Paint::Solid(p.menu),
        );
        button(pixels, DISK, b"Disco", self.root == Root::Disk, theme);
        button(pixels, RAM, b"RAM", self.root == Root::Ram, theme);
        label(
            pixels,
            48,
            244,
            b"F4 Terminal",
            UI,
            p.muted,
            Paint::Solid(p.menu),
        );
        label(
            pixels,
            48,
            264,
            b"Esc volta",
            UI,
            p.muted,
            Paint::Solid(p.menu),
        );
        label(
            pixels,
            192,
            114,
            self.root.path().as_bytes(),
            UI,
            p.ink,
            paper,
        );
        button(
            pixels,
            REFRESH,
            if self.preview.is_some() {
                b"Voltar"
            } else {
                b"Atualizar"
            },
            false,
            theme,
        );
        if let Some(preview) = self.preview.as_ref() {
            preview.paint(pixels, theme);
            return;
        }
        label(pixels, 224, 151, b"Nome", UI, p.muted, paper);
        label(pixels, 520, 151, b"Tipo", UI, p.muted, paper);
        label(pixels, 685, 151, b"Bytes", UI, p.muted, paper);
        rect(pixels, 188, 172, 568, 1, Paint::Solid(p.window_rule));
        if self.loading {
            label(
                pixels,
                224,
                192,
                b"A ler os ficheiros...",
                UI,
                p.muted,
                paper,
            );
        } else if let Some(error) = self.snapshot.error {
            label(
                pixels,
                224,
                192,
                b"Nao foi possivel listar:",
                UI,
                p.ink,
                paper,
            );
            label(pixels, 224, 216, error.as_bytes(), UI, p.muted, paper);
            label(
                pixels,
                224,
                246,
                b"Use Atualizar para tentar de novo.",
                UI,
                p.muted,
                paper,
            );
        } else if self.snapshot.len == 0 {
            label(
                pixels,
                224,
                192,
                b"Este local esta vazio.",
                UI,
                p.muted,
                paper,
            );
        } else {
            for index in self.page * PAGE..((self.page + 1) * PAGE).min(self.snapshot.len) {
                let row = &self.snapshot.rows[index];
                let y = 175 + (index % PAGE) * 30;
                let bg = if self.selected == Some(index) {
                    blend(p.accent, p.paper, 28)
                } else {
                    p.paper
                };
                let behind = Paint::Solid(bg);
                rect(pixels, 188, y, 568, 30, behind);
                rounded(
                    pixels,
                    198,
                    y + 8,
                    13,
                    15,
                    2,
                    Paint::Solid(p.accent),
                    behind,
                );
                name_label(pixels, 224, y + 5, row.name(), 276, p.ink, behind);
                label(
                    pixels,
                    520,
                    y + 5,
                    if row.directory { b"Pasta" } else { b"Ficheiro" },
                    UI,
                    p.muted,
                    behind,
                );
                let mut digits = [0; 20];
                let number = number(row.size, &mut digits);
                label(
                    pixels,
                    744 - UI.measure(number),
                    y + 5,
                    number,
                    UI,
                    p.muted,
                    behind,
                );
            }
        }
        let mut digits = [0; 20];
        label(
            pixels,
            192,
            429,
            number(self.snapshot.len as u64, &mut digits),
            UI,
            p.muted,
            paper,
        );
        label(pixels, 214, 429, b"itens", UI, p.muted, paper);
        if self.snapshot.len > PAGE {
            button(pixels, PREVIOUS, b"<", false, theme);
            button(pixels, NEXT, b">", false, theme);
            label(
                pixels,
                695,
                429,
                if self.page == 0 { b"1" } else { b"2" },
                UI,
                p.muted,
                paper,
            );
        }
        rect(pixels, 188, 464, 568, 1, Paint::Solid(p.window_rule));
        if let Some(row) = self.selected.and_then(|at| self.snapshot.rows.get(at)) {
            if !row.directory {
                button(pixels, OPEN, b"Ler", false, theme);
            }
            name_label(pixels, 192, 474, row.name(), 360, p.ink, paper);
            label(
                pixels,
                574,
                474,
                if row.executable {
                    b"Executavel"
                } else {
                    b"Dados"
                },
                UI,
                p.muted,
                paper,
            );
        } else {
            label(
                pixels,
                192,
                474,
                b"Selecione um ficheiro para ver os detalhes.",
                UI,
                p.muted,
                paper,
            );
        }
    }
}
fn inside(area: Rect, x: usize, y: usize) -> bool {
    x >= area.x && y >= area.y && x < area.x + area.width && y < area.y + area.height
}
pub(crate) fn name_label(
    pixels: &mut impl Pixels,
    x: usize,
    y: usize,
    text: &[u8],
    width: usize,
    ink: u32,
    paper: Paint,
) {
    if UI.measure(text) <= width {
        label(pixels, x, y, text, UI, ink, paper);
        return;
    }
    let mut len = text.len();
    let dots = UI.measure(b"...");
    while len > 0 && UI.measure(&text[..len]) + dots > width {
        len -= 1;
    }
    label(pixels, x, y, &text[..len], UI, ink, paper);
    label(
        pixels,
        x + UI.measure(&text[..len]),
        y,
        b"...",
        UI,
        ink,
        paper,
    );
}
pub(crate) fn button(
    pixels: &mut impl Pixels,
    area: Rect,
    text: &[u8],
    selected: bool,
    theme: &Theme,
) {
    let p = &theme.palette;
    let bg = if selected { p.accent } else { p.menu };
    let behind = if area.x < 172 { p.menu } else { p.paper };
    rounded(
        pixels,
        area.x,
        area.y,
        area.width,
        area.height,
        6,
        Paint::Solid(bg),
        Paint::Solid(behind),
    );
    label(
        pixels,
        area.x + (area.width - UI.measure(text)) / 2,
        area.y + (area.height - 20) / 2,
        text,
        UI,
        if selected { p.paper } else { p.ink },
        Paint::Solid(bg),
    );
}
pub fn number(mut value: u64, buffer: &mut [u8; 20]) -> &[u8] {
    let mut start = buffer.len();
    loop {
        start -= 1;
        buffer[start] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    &buffer[start..]
}
