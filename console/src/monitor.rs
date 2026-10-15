//! Read-only process model/view. No IPC, global renderer or terminal commands.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    keyboard::Navigation,
    layout::Rect,
    theme::Theme,
};
use userland_rt::process_snapshot::{Error, Row, Snapshot};
pub const PAGE: usize = 6;
pub const ALL: Rect = Rect::new(56, 214, 120, 30);
pub const LIVE: Rect = Rect::new(184, 214, 120, 30);
pub const REFRESH: Rect = Rect::new(650, 108, 104, 30);
pub const PREVIOUS: Rect = Rect::new(648, 460, 44, 28);
pub const NEXT: Rect = Rect::new(704, 460, 44, 28);
pub type Completion = crate::exchange::Completion<Result<Snapshot, Error>>;
pub static EXCHANGE: crate::exchange::Exchange<(), Result<Snapshot, Error>> =
    crate::exchange::Exchange::with_initial(());

pub struct Monitor {
    pub data: Snapshot,
    pub loading: bool,
    pub error: Option<&'static str>,
    pub live_only: bool,
    pub selected: Option<u64>,
    pub page: usize,
    token: usize,
}
impl Monitor {
    pub const fn new() -> Self {
        Self {
            data: Snapshot::EMPTY,
            loading: false,
            error: None,
            live_only: false,
            selected: None,
            page: 0,
            token: 0,
        }
    }
    pub fn requested(&self) -> bool {
        self.token != 0 || self.error.is_some()
    }
    pub fn begin(&mut self, token: usize) {
        self.token = token;
        self.loading = true;
        self.error = None;
        self.data = Snapshot::EMPTY;
    }
    pub fn complete(&mut self, result: Completion) -> bool {
        if result.token != self.token || !self.loading {
            return false;
        }
        self.loading = false;
        match result.content {
            Ok(data) if data.len <= data.rows.len() => {
                self.data = data;
            }
            Ok(_) => {
                self.error = Some("too-large");
            }
            Err(error) => {
                self.error = Some(error.name());
            }
        }
        if !self.visible().any(|row| Some(row.pid) == self.selected) {
            self.selected = None;
        }
        self.page = self.page.min(self.pages() - 1);
        true
    }
    fn visible(&self) -> impl Iterator<Item = &Row> {
        self.data
            .rows
            .iter()
            .take(self.data.len)
            .filter(|row| !self.live_only || row.live())
    }
    pub fn count(&self) -> usize {
        self.visible().count()
    }
    pub fn pages(&self) -> usize {
        self.count().div_ceil(PAGE).max(1)
    }
    fn filter(&mut self, live: bool) {
        self.live_only = live;
        self.selected = None;
        self.page = 0;
    }
    pub fn key(&mut self, byte: u8) -> bool {
        match byte {
            b'a' | b'A' => {
                self.filter(false);
                true
            }
            b'v' | b'V' => {
                self.filter(true);
                true
            }
            _ => false,
        }
    }
    pub fn navigate(&mut self, key: Navigation) -> bool {
        let len = self.count();
        if len == 0 {
            return false;
        }
        let old = self
            .visible()
            .position(|row| Some(row.pid) == self.selected);
        let index = match (old, key) {
            (None, _) => 0,
            (Some(i), Navigation::Up) => i.saturating_sub(1),
            (Some(i), Navigation::Down) => (i + 1).min(len - 1),
            (Some(i), Navigation::PageUp) => i.saturating_sub(PAGE),
            (Some(i), Navigation::PageDown) => (i + PAGE).min(len - 1),
        };
        let selected = self.visible().nth(index).map(|row| row.pid);
        self.selected = selected;
        self.page = index / PAGE;
        true
    }
    pub fn click(&mut self, x: usize, y: usize) -> bool {
        if controls::contains(ALL, x, y) {
            self.filter(false);
        } else if controls::contains(LIVE, x, y) {
            self.filter(true);
        } else if controls::contains(PREVIOUS, x, y) && self.page > 0 {
            self.page -= 1;
        } else if controls::contains(NEXT, x, y) && self.page + 1 < self.pages() {
            self.page += 1;
        } else if controls::contains(Rect::new(48, 286, 704, PAGE * 25), x, y) {
            let index = self.page * PAGE + (y - 286) / 25;
            let selected = self.visible().nth(index).map(|row| row.pid);
            self.selected = selected;
        } else {
            return false;
        }
        true
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        canvas::rect(pixels, 32, 100, 736, 400, Paint::Solid(p.paper));
        controls::text(pixels, theme, 56, 112, b"Atividade do sistema", false);
        controls::text(
            pixels,
            theme,
            56,
            140,
            b"Processos observados no gestor nativo",
            true,
        );
        controls::button(pixels, theme, REFRESH, b"Atualizar", false);
        for (x, label, value) in [
            (56, b"Processos" as &[u8], self.data.len as u64),
            (
                248,
                b"Ativos",
                self.data
                    .rows
                    .iter()
                    .take(self.data.len)
                    .filter(|r| r.live())
                    .count() as u64,
            ),
            (440, b"Observado (s)", self.data.observed_us / 1_000_000),
        ] {
            controls::text(pixels, theme, x, 172, label, true);
            controls::number(pixels, theme, x, 191, value);
        }
        controls::button(pixels, theme, ALL, b"A Todos", !self.live_only);
        controls::button(pixels, theme, LIVE, b"V Ativos", self.live_only);
        for (x, label) in [
            (56, b"PID" as &[u8]),
            (132, b"Aplicacao"),
            (460, b"Estado"),
            (660, b"Codigo"),
        ] {
            controls::text(pixels, theme, x, 260, label, true);
        }
        if self.loading {
            controls::text(pixels, theme, 56, 300, b"A consultar processos...", true);
        } else if let Some(error) = self.error {
            controls::text(
                pixels,
                theme,
                56,
                300,
                b"Nao foi possivel atualizar:",
                false,
            );
            controls::text(pixels, theme, 56, 324, error.as_bytes(), true);
        } else if self.count() == 0 {
            controls::text(
                pixels,
                theme,
                56,
                300,
                b"Nenhum processo neste filtro.",
                true,
            );
        } else {
            for (index, row) in self.visible().skip(self.page * PAGE).take(PAGE).enumerate() {
                let y = 289 + index * 25;
                if Some(row.pid) == self.selected {
                    canvas::rect(pixels, 48, y - 3, 3, 24, Paint::Solid(p.accent));
                }
                controls::number(pixels, theme, 56, y, row.pid);
                controls::name_label(
                    pixels,
                    132,
                    y,
                    row.name(),
                    300,
                    p.ink,
                    Paint::Solid(p.paper),
                );
                controls::text(pixels, theme, 460, y, row.state_name(), false);
                controls::number(pixels, theme, 660, y, u64::from(row.code));
            }
        }
        if let Some(row) = self.visible().find(|row| Some(row.pid) == self.selected) {
            controls::name_label(
                pixels,
                56,
                462,
                row.name(),
                310,
                p.ink,
                Paint::Solid(p.paper),
            );
        }
        controls::text(pixels, theme, 392, 462, b"Pagina", true);
        controls::number(pixels, theme, 444, 462, (self.page + 1) as u64);
        controls::text(pixels, theme, 466, 462, b"de", true);
        controls::number(pixels, theme, 490, 462, self.pages() as u64);
        controls::button(pixels, theme, PREVIOUS, b"<", false);
        controls::button(pixels, theme, NEXT, b">", false);
    }
}
