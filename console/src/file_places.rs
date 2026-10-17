//! Session-only file references. Opening always asks the filesystem again.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    files::Root,
    layout::Rect,
    theme::Theme,
};
pub const CAPACITY: usize = 8;
pub const FAVORITES: Rect = Rect::new(44, 232, 116, 28);
pub const RECENT: Rect = Rect::new(44, 266, 116, 28);
pub const PIN: Rect = Rect::new(252, 108, 112, 28);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub root: Root,
    pub name: [u8; 32],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Directory,
    Favorites,
    Recent,
}
pub struct Places {
    favorites: [Option<Place>; CAPACITY],
    recent: [Option<Place>; CAPACITY],
    pub mode: Mode,
    pub selected: Option<usize>,
    pub notice: Option<&'static str>,
}
impl Places {
    pub const fn new() -> Self {
        Self {
            favorites: [None; CAPACITY],
            recent: [None; CAPACITY],
            mode: Mode::Directory,
            selected: None,
            notice: None,
        }
    }
    pub fn contains(&self, place: Place) -> bool {
        self.favorites.contains(&Some(place))
    }
    pub fn toggle(&mut self, place: Place) -> Result<bool, &'static str> {
        if let Some(i) = self.favorites.iter().position(|p| *p == Some(place)) {
            self.favorites.copy_within(i + 1..CAPACITY, i);
            self.favorites[CAPACITY - 1] = None;
            self.selected = None;
            return Ok(false);
        }
        let i = self
            .favorites
            .iter()
            .position(Option::is_none)
            .ok_or("Maximo de 8 favoritos.")?;
        self.favorites[i] = Some(place);
        Ok(true)
    }
    pub fn record(&mut self, place: Place) {
        let at = self
            .recent
            .iter()
            .position(|p| *p == Some(place))
            .unwrap_or(CAPACITY - 1);
        self.recent.copy_within(0..at, 1);
        self.recent[0] = Some(place);
    }
    pub fn at(&self, index: usize) -> Option<Place> {
        match self.mode {
            Mode::Favorites => self.favorites.get(index),
            Mode::Recent => self.recent.get(index),
            Mode::Directory => None,
        }
        .copied()
        .flatten()
    }
    pub fn count(&self) -> usize {
        (0..CAPACITY).filter(|&i| self.at(i).is_some()).count()
    }
    pub fn recent_count(&self) -> usize {
        self.recent.iter().flatten().count()
    }
    pub fn favorite_count(&self) -> usize {
        self.favorites.iter().flatten().count()
    }
    pub fn show(&mut self, mode: Mode) {
        self.mode = mode;
        self.selected = None;
        self.notice = None;
    }
    pub fn row(index: usize) -> Rect {
        Rect::new(192, 174 + index * 34, 552, 30)
    }
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        controls::text(
            pixels,
            theme,
            192,
            142,
            if self.mode == Mode::Favorites {
                b"Favoritos da sessao"
            } else {
                b"Ficheiros recentes"
            },
            false,
        );
        for i in 0..self.count() {
            if let Some(place) = self.at(i) {
                let r = Self::row(i);
                controls::button(pixels, theme, r, b"", self.selected == Some(i));
                let p = &theme.palette;
                let (ink, bg) = if self.selected == Some(i) {
                    (p.paper, p.accent)
                } else {
                    (p.ink, p.menu)
                };
                let len = place.name.iter().position(|&b| b == 0).unwrap_or(32);
                canvas::label(
                    pixels,
                    202,
                    r.y + 7,
                    place.root.path().as_bytes(),
                    crate::fonts::UI,
                    ink,
                    Paint::Solid(bg),
                );
                canvas::label(
                    pixels,
                    248,
                    r.y + 7,
                    &place.name[..len],
                    crate::fonts::UI,
                    ink,
                    Paint::Solid(bg),
                );
            }
        }
        if self.count() == 0 {
            controls::text(
                pixels,
                theme,
                192,
                190,
                b"Ainda nao ha ficheiros nesta lista.",
                true,
            );
        }
        controls::text(
            pixels,
            theme,
            192,
            466,
            b"Enter abre. Delete retira o favorito. Esc volta.",
            true,
        );
    }
}
