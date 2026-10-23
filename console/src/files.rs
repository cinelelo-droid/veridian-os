//! Flat native file-browser model, geometry and palette-based presentation.
use crate::canvas::{Paint, Pixels, blend, label, rect, rounded};
use crate::file_preview::{Data, Preview};
use crate::fonts::UI;
use crate::keyboard::Navigation;
use crate::layout::Rect;
use crate::theme::Theme;

pub const SEARCH: Rect = Rect::new(44, 300, 116, 28);
pub const QUERY: Rect = Rect::new(44, 338, 116, 28);
pub const SORT: Rect = Rect::new(44, 382, 116, 28);
pub const NEW_NOTE: Rect = Rect::new(44, 426, 116, 28);
pub const REMOVE: Rect = Rect::new(44, 466, 116, 28);
pub const COPY: Rect = Rect::new(516, 108, 128, 28);
pub const MAX: usize = 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Size,
}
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
    ReadAt(crate::file_places::Place),
    Terminal,
    NewNote,
    Import,
    Remove([u8; 32]),
    Copy(crate::file_copy::Source),
    Inspect(Row),
}
pub struct Browser {
    pub history: crate::file_history::History,
    pub places: crate::file_places::Places,
    place_read: bool,
    pub root: Root,
    pub loading: bool,
    pub snapshot: Snapshot,
    pub selected: Option<usize>,
    pub page: usize,
    pub preview: Option<Preview>,
    pub inspection: Option<crate::file_inspect::Inspection>,
    token: usize,
    pub query: crate::buffer::Buffer<32>,
    pub searching: bool,
    pub sort: Sort,
    view: [usize; MAX],
    pub visible: usize,
}
impl Browser {
    pub const fn new() -> Self {
        Self {
            history: crate::file_history::History::new(),
            places: crate::file_places::Places::new(),
            place_read: false,
            root: Root::Disk,
            loading: false,
            snapshot: Snapshot::EMPTY,
            selected: None,
            page: 0,
            preview: None,
            inspection: None,
            token: 0,
            query: crate::buffer::Buffer::new(),
            searching: false,
            sort: Sort::Name,
            view: [0; MAX],
            visible: 0,
        }
    }
    pub fn begin(&mut self, root: Root, token: usize) {
        self.history
            .visit(crate::file_history::Location::Root(root));
        self.place_read = false;
        self.places.show(crate::file_places::Mode::Directory);
        self.inspection = None;
        self.root = root;
        self.token = token;
        self.loading = true;
        self.snapshot = Snapshot::EMPTY;
        self.selected = None;
        self.page = 0;
        self.preview = None;
        self.visible = 0;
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
        self.rebuild();
        true
    }
    pub fn open_place(&mut self, place: crate::file_places::Place) {
        self.root = place.root;
        self.snapshot = Snapshot::EMPTY;
        self.selected = None;
        self.visible = 0;
        self.page = 0;
        self.loading = false;
        self.query.clear();
        self.searching = false;
        self.places.show(crate::file_places::Mode::Directory);
        self.place_read = true;
    }
    pub fn begin_preview(&mut self, name: [u8; 32], token: usize) {
        self.history.visit(crate::file_history::Location::File(
            crate::file_places::Place {
                root: self.root,
                name,
            },
        ));
        self.inspection = None;
        self.token = token;
        self.preview = Some(Preview::new(name));
    }
    pub fn inspect(&self) -> Change {
        self.selected_row()
            .filter(|row| !row.directory)
            .map(|row| Change::Inspect(*row))
            .unwrap_or(Change::None)
    }
    pub fn begin_inspection(&mut self, row: Row, token: usize) {
        self.token = token;
        self.preview = None;
        self.inspection = Some(crate::file_inspect::Inspection::new(self.root, row, token));
    }
    pub fn complete_inspection(
        &mut self,
        token: usize,
        report: crate::file_inspect::Report,
    ) -> bool {
        self.inspection
            .as_mut()
            .is_some_and(|info| info.complete(token, report))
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
        if preview.data.error.is_none() && preview.data.valid() {
            self.places.record(crate::file_places::Place {
                root: self.root,
                name: preview.name,
            });
        }
        true
    }
    #[inline(never)]
    pub fn rebuild(&mut self) {
        self.visible = 0;
        for (index, row) in self
            .snapshot
            .rows
            .iter()
            .take(self.snapshot.len)
            .enumerate()
        {
            if crate::preview_tools::matches(row,self.query.value())
            {
                self.view[self.visible] = index;
                self.visible += 1;
            }
        }
        for i in 1..self.visible {
            let mut j = i;
            while j > 0 {
                let a = &self.snapshot.rows[self.view[j - 1]];
                let b = &self.snapshot.rows[self.view[j]];
                let after = match self.sort {
                    Sort::Name => a.name() > b.name(),
                    Sort::Size => a.size < b.size || a.size == b.size && a.name() > b.name(),
                };
                if !after {
                    break;
                }
                self.view.swap(j - 1, j);
                j -= 1;
            }
        }
        self.page = match self
            .selected
            .and_then(|row| self.view[..self.visible].iter().position(|&v| v == row))
        {
            Some(position) => position / PAGE,
            None => {
                self.selected = None;
                0
            }
        };
    }
    pub fn edit(&mut self, key: crate::keyboard::Edit) -> Change {
        if self.searching {
            self.query.edit(key);
            Change::Paint
        } else {
            Change::None
        }
    }
    pub fn selected_row(&self) -> Option<&Row> {
        if self.places.mode != crate::file_places::Mode::Directory {
            return None;
        }
        if self.loading || self.snapshot.error.is_some() {
            return None;
        }
        self.selected
            .filter(|row| self.view[..self.visible].contains(row))
            .and_then(|index| self.snapshot.rows.get(index))
    }
    fn open(&self) -> Change {
        match self.selected_row() {
            Some(row) if !row.directory => Change::Read(row.name),
            _ => Change::None,
        }
    }
    fn remove(&self) -> Change {
        match self.selected_row() {
            Some(row) if self.root == Root::Ram && !row.directory => Change::Remove(row.name),
            _ => Change::None,
        }
    }
    pub fn navigate(&mut self, key: Navigation) -> Change {
        if self.places.mode != crate::file_places::Mode::Directory && self.preview.is_none() {
            let n = self.places.count();
            if n == 0 {
                return Change::None;
            }
            self.places.selected = Some(match self.places.selected {
                None => 0,
                Some(i) => {
                    if matches!(key, Navigation::Down | Navigation::PageDown) {
                        (i + 1).min(n - 1)
                    } else {
                        i.saturating_sub(1)
                    }
                }
            });
            return Change::Paint;
        }
        if self.inspection.is_some() {
            return Change::None;
        }
        if let Some(preview) = self.preview.as_mut() {
            return if preview.advance(matches!(key, Navigation::Down | Navigation::PageDown)) {
                Change::Paint
            } else {
                Change::None
            };
        }
        if self.loading || self.snapshot.error.is_some() || self.visible == 0 {
            return Change::None;
        }
        let current = self
            .selected
            .and_then(|row| self.view[..self.visible].iter().position(|&v| v == row))
            .unwrap_or(0);
        let forward = matches!(key, Navigation::Down | Navigation::PageDown);
        let distance = if matches!(key, Navigation::PageUp | Navigation::PageDown) {
            PAGE
        } else {
            1
        };
        let next = if self.selected.is_none() {
            0
        } else if forward {
            current.saturating_add(distance).min(self.visible - 1)
        } else {
            current.saturating_sub(distance)
        };
        self.selected = Some(self.view[next]);
        self.page = next / PAGE;
        Change::Paint
    }
    pub fn travel(&mut self, forward: bool) -> Change {
        use crate::file_history::Location;
        match self.history.step(forward) {
            None => Change::None,
            Some(Location::Root(root)) => Change::Load(root),
            Some(Location::File(place)) => Change::ReadAt(place),
            Some(Location::Places(mode)) => {
                self.preview = None;
                self.inspection = None;
                self.token = 0;
                self.loading = false;
                self.places.show(mode);
                Change::Paint
            }
        }
    }
    #[inline(never)]
    pub fn click(&mut self, x: usize, y: usize) -> Change {
        for (area, forward) in [
            (crate::file_history::BACK, false),
            (crate::file_history::FORWARD, true),
        ] {
            if inside(area, x, y) {
                return self.travel(forward);
            }
        }
        use crate::file_places as places;
        for (area, mode) in [
            (places::FAVORITES, places::Mode::Favorites),
            (places::RECENT, places::Mode::Recent),
        ] {
            if inside(area, x, y) {
                self.preview = None;
                self.inspection = None;
                self.token = 0;
                self.loading = false;
                self.history
                    .visit(crate::file_history::Location::Places(mode));
                self.places.show(mode);
                return Change::Paint;
            }
        }
        if inside(places::PIN, x, y) {
            return self.key(2);
        }
        if self.places.mode != places::Mode::Directory && self.preview.is_none() {
            if inside(DISK, x, y) {
                return Change::Load(Root::Disk);
            }
            if inside(RAM, x, y) {
                return Change::Load(Root::Ram);
            }
            for i in 0..self.places.count() {
                if inside(places::Places::row(i), x, y) {
                    self.places.selected = Some(i);
                    return Change::Paint;
                }
            }
            return Change::None;
        }
        if self.inspection.is_some() {
            if inside(DISK, x, y) {
                return Change::Load(Root::Disk);
            }
            if inside(RAM, x, y) {
                return Change::Load(Root::Ram);
            }
            if inside(REFRESH, x, y) {
                return self.key(27);
            }
            if inside(crate::file_inspect::CLOSE, x, y) {
                return self.key(27);
            }
            if inside(crate::file_inspect::REFRESH, x, y) {
                return self.key(b'r');
            }
            return Change::None;
        }
        if inside(crate::file_inspect::OPEN, x, y) && self.preview.is_none() {
            return self.inspect();
        }
        if inside(COPY, x, y) && self.preview.is_none() {
            return self.copy();
        }
        if inside(DISK, x, y) {
            return Change::Load(Root::Disk);
        }
        if inside(RAM, x, y) {
            return Change::Load(Root::Ram);
        }
        if inside(NEW_NOTE, x, y) {
            return Change::NewNote;
        }
        if self.preview.is_some() {
            if inside(SEARCH, x, y) {
                return Change::Import;
            }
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
        if inside(SEARCH, x, y) || inside(QUERY, x, y) {
            self.searching = true;
            return Change::Paint;
        }
        if inside(SORT, x, y) {
            self.sort = if self.sort == Sort::Name {
                Sort::Size
            } else {
                Sort::Name
            };
            self.rebuild();
            return Change::Paint;
        }
        if inside(REMOVE, x, y) {
            return self.remove();
        }
        self.searching = false;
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
        if inside(NEXT, x, y) && (self.page + 1) * PAGE < self.visible {
            self.page += 1;
            return Change::Paint;
        }
        if inside(Rect::new(188, 175, 568, PAGE * 30), x, y) {
            let index = self.page * PAGE + (y - 175) / 30;
            if index < self.visible {
                self.selected = Some(self.view[index]);
                return Change::Paint;
            }
        }
        Change::None
    }
    pub fn copy(&self) -> Change {
        if self.loading || self.snapshot.error.is_some() {
            return Change::None;
        }
        match self.selected_row() {
            Some(row) if !row.directory => Change::Copy(crate::file_copy::Source {
                root: self.root,
                name: row.name,
                size: row.size,
            }),
            _ => Change::None,
        }
    }
    #[inline(never)]
    pub fn key(&mut self, byte: u8) -> Change {
        use crate::file_places::{Mode, Place};
        if byte == 2 && !self.searching {
            let place = self
                .preview
                .as_ref()
                .filter(|p| !p.loading && p.data.error.is_none())
                .map(|p| Place {
                    root: self.root,
                    name: p.name,
                })
                .or_else(|| {
                    self.selected_row().filter(|r| !r.directory).map(|r| Place {
                        root: self.root,
                        name: r.name,
                    })
                });
            if let Some(place) = place {
                self.places.notice = self.places.toggle(place).err();
                return Change::Paint;
            }
        }
        if self.places.mode != Mode::Directory && self.preview.is_none() {
            return match byte {
                27 => {
                    self.history
                        .visit(crate::file_history::Location::Root(self.root));
                    self.places.show(Mode::Directory);
                    if self.place_read {
                        Change::Load(self.root)
                    } else {
                        Change::Paint
                    }
                }
                b'\n' | b'\r' => self
                    .places
                    .selected
                    .and_then(|i| self.places.at(i))
                    .map(Change::ReadAt)
                    .unwrap_or(Change::None),
                127 if self.places.mode == Mode::Favorites => {
                    if let Some(p) = self.places.selected.and_then(|i| self.places.at(i)) {
                        let _ = self.places.toggle(p);
                    }
                    Change::Paint
                }
                _ => Change::None,
            };
        }
        if let Some(info) = self.inspection.as_ref() {
            return match byte {
                27 => {
                    self.inspection = None;
                    Change::Paint
                }
                b'r' | b'R' => Change::Inspect(info.row),
                _ => Change::None,
            };
        }
        if byte == 16 && !self.searching && self.preview.is_none() {
            return self.inspect();
        }
        if self.searching {
            if byte == 27 || byte == b'\n' {
                self.searching = false;
            } else {
                self.query.key(byte);
                self.rebuild();
            }
            return Change::Paint;
        }
        if byte == 6 && self.preview.is_none() {
            self.searching = true;
            return Change::Paint;
        }
        if byte == 4 && self.preview.is_none() {
            return self.copy();
        }
        if byte == 127 && self.preview.is_none() {
            return self.remove();
        }
        if byte == 27 {
            return if self.preview.take().is_some() {
                self.history
                    .visit(crate::file_history::Location::Root(self.root));
                self.token = 0;
                if self.place_read {
                    self.place_read = false;
                    Change::Load(self.root)
                } else {
                    Change::Paint
                }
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
    #[inline(never)]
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
        button(
            pixels,
            crate::file_history::BACK,
            b"<",
            self.history.can_step(false),
            theme,
        );
        button(
            pixels,
            crate::file_history::FORWARD,
            b">",
            self.history.can_step(true),
            theme,
        );
        button(pixels, DISK, b"Disco", self.root == Root::Disk, theme);
        button(pixels, RAM, b"RAM", self.root == Root::Ram, theme);
        button(
            pixels,
            crate::file_places::FAVORITES,
            b"Favoritos",
            self.places.mode == crate::file_places::Mode::Favorites,
            theme,
        );
        button(
            pixels,
            crate::file_places::RECENT,
            b"Recentes",
            self.places.mode == crate::file_places::Mode::Recent,
            theme,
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
            if self.preview.is_some() || self.inspection.is_some() {
                b"Voltar"
            } else {
                b"Atualizar"
            },
            false,
            theme,
        );
        if self.places.mode != crate::file_places::Mode::Directory && self.preview.is_none() {
            self.places.paint(pixels, theme);
            return;
        }
        let place = self
            .preview
            .as_ref()
            .filter(|p| !p.loading && p.data.error.is_none())
            .map(|p| crate::file_places::Place {
                root: self.root,
                name: p.name,
            })
            .or_else(|| {
                self.selected_row()
                    .filter(|r| !r.directory)
                    .map(|r| crate::file_places::Place {
                        root: self.root,
                        name: r.name,
                    })
            });
        if let Some(place) = place {
            button(
                pixels,
                crate::file_places::PIN,
                if self.places.contains(place) {
                    b"Retirar favorito"
                } else {
                    b"Favoritar"
                },
                self.places.contains(place),
                theme,
            );
        }
        if let Some(error) = self.places.notice {
            label(pixels, 192, 146, error.as_bytes(), UI, p.muted, paper);
        }
        if let Some(info) = self.inspection.as_ref() {
            info.paint(pixels, theme);
            return;
        }
        button(pixels, NEW_NOTE, b"Nova nota", false, theme);
        if self.preview.is_none() && matches!(self.inspect(), Change::Inspect(_)) {
            button(
                pixels,
                crate::file_inspect::OPEN,
                b"Propriedades",
                false,
                theme,
            );
        }
        if self.preview.is_none() && matches!(self.copy(), Change::Copy(_)) {
            button(pixels, COPY, b"Copiar p/ RAM", false, theme);
        }
        if self.preview.is_none() {
            button(pixels, SEARCH, b"Pesquisar", self.searching, theme);
            name_label(
                pixels,
                48,
                344,
                if self.query.len == 0 {
                    b"Ctrl+F"
                } else {
                    self.query.value()
                },
                108,
                p.ink,
                Paint::Solid(p.menu),
            );
            button(
                pixels,
                SORT,
                if self.sort == Sort::Name {
                    b"Ordem: nome"
                } else {
                    b"Ordem: bytes"
                },
                false,
                theme,
            );
            if matches!(self.remove(), Change::Remove(_)) {
                button(pixels, REMOVE, b"Remover", false, theme);
            }
        }
        if let Some(preview) = self.preview.as_ref() {
            if !preview.loading
                && preview.data.valid()
                && preview.data.error.is_none()
                && preview.data.text()
                && preview.data.total == preview.data.len as u64
            {
                button(pixels, SEARCH, b"Editar copia", false, theme);
            }
            button(pixels, crate::file_workflows::OPEN_WITH, b"Abrir com", false, theme);
            button(pixels, crate::file_workflows::LIBRARY, b"Biblioteca", false, theme);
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
        } else if self.visible == 0 {
            label(
                pixels,
                224,
                192,
                if self.snapshot.len == 0 {
                    b"Este local esta vazio."
                } else {
                    b"Sem resultados."
                },
                UI,
                p.muted,
                paper,
            );
        } else {
            for position in self.page * PAGE..((self.page + 1) * PAGE).min(self.visible) {
                let index = self.view[position];
                let row = &self.snapshot.rows[index];
                let y = 175 + (position % PAGE) * 30;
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
            number(self.visible as u64, &mut digits),
            UI,
            p.muted,
            paper,
        );
        label(pixels, 214, 429, b"itens", UI, p.muted, paper);
        if self.visible > PAGE {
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
pub(crate) use crate::controls::name_label;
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
