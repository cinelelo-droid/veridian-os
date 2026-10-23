//! Bounded session appearance. Validation and composition are independent of the UI.
use crate::{actions, canvas::Wallpaper, theme::Theme};
use core::sync::atomic::{AtomicU64, Ordering};
pub const DEFAULT_DOCK: [u8; 7] = [4, 2, 3, 1, 6, 7, 12];
pub const WALL_NAMES: [&[u8]; 7] = [
    b"Do tema",
    b"Oceano",
    b"Floresta",
    b"Amanhecer",
    b"Grafite",
    b"Papel",
    b"Personalizado",
];
pub const WALLS: [[u32; 4]; 5] = [
    [0x153654, 0x6ca9b4, 0x296eaa, 0xa6ded7],
    [0x1e4239, 0xa3b69b, 0x3c7964, 0xc6cb95],
    [0x694967, 0xf2c4ad, 0x858ac4, 0xf0a282],
    [0x222b37, 0x5a6270, 0x324859, 0x716a72],
    [0xded8c9, 0xf5efdf, 0xc8d7db, 0xe5cab3],
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dock {
    pub order: [u8; 7],
    pub visible: u8,
}
impl Dock {
    pub const fn new() -> Self {
        Self {
            order: DEFAULT_DOCK,
            visible: 127,
        }
    }
    pub fn valid(self) -> bool {
        self.visible & !127 == 0
            && self.visible & 1 != 0
            && DEFAULT_DOCK
                .iter()
                .all(|id| self.order.iter().filter(|a| *a == id).count() == 1)
    }
    pub fn shown(self, id: u8) -> bool {
        DEFAULT_DOCK
            .iter()
            .position(|a| *a == id)
            .is_some_and(|i| self.visible & (1 << i) != 0)
    }
    pub fn toggle(&mut self, at: usize) -> Result<(), &'static str> {
        let id = *self.order.get(at).ok_or("Entrada do Dock indisponivel.")?;
        if id == actions::TERMINAL {
            return Err("Terminal fica sempre acessivel no Dock.");
        }
        let bit = DEFAULT_DOCK
            .iter()
            .position(|a| *a == id)
            .ok_or("App desconhecida.")?;
        self.visible ^= 1 << bit;
        Ok(())
    }
    pub fn move_by(&mut self, at: usize, forward: bool) -> Result<usize, &'static str> {
        if at >= 7 {
            return Err("Entrada do Dock indisponivel.");
        }
        let other = if forward {
            (at + 1).min(6)
        } else {
            at.saturating_sub(1)
        };
        self.order.swap(at, other);
        Ok(other)
    }
    pub fn ids(self) -> [u8; 7] {
        let mut out = [0; 7];
        let mut n = 0;
        for id in self.order {
            if self.shown(id) {
                out[n] = id;
                n += 1;
            }
        }
        out
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub wallpaper: u8,
    pub wall_colours: [u32; 4],
    pub custom_theme: bool,
    /// Paper, ink, accent, secondary ink. All colours are RGB24.
    pub colours: [u32; 4],
    pub dock: Dock,
}
pub fn brightness(c: u32) -> u32 {
    (((c >> 16) & 255) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114) / 1000
}
impl Style {
    pub const fn new() -> Self {
        Self {
            wallpaper: 0,
            wall_colours: WALLS[0],
            custom_theme: false,
            colours: [0xfdfdff, 0x303443, 0x1644b5, 0x797889],
            dock: Dock::new(),
        }
    }
    pub fn validate(self) -> Result<(), &'static str> {
        if self.wallpaper > 6
            || !self.dock.valid()
            || self
                .wall_colours
                .iter()
                .chain(self.colours.iter())
                .any(|c| *c > 0xffffff)
        {
            return Err("Personalizacao invalida; ambiente mantido.");
        }
        let paper = brightness(self.colours[0]);
        if paper.abs_diff(brightness(self.colours[1])) < 100
            || paper.abs_diff(brightness(self.colours[2])) < 70
            || paper.abs_diff(brightness(self.colours[3])) < 60
        {
            return Err("Cores demasiado proximas: separa fundo, texto e realce.");
        }
        Ok(())
    }
    pub fn wall(self, fallback: Wallpaper) -> Wallpaper {
        let c = match self.wallpaper {
            1..=5 => WALLS[self.wallpaper as usize - 1],
            6 => self.wall_colours,
            _ => return fallback,
        };
        Wallpaper {
            top: c[0],
            bottom: c[1],
            blue: c[2],
            peach: c[3],
        }
    }
    #[inline(never)]
    pub fn compose(self, base: &Theme, access: crate::accessibility::Settings) -> Theme {
        let mut t = *base;
        t.wallpaper = self.wall(base.wallpaper);
        t.dock_order = self.dock.ids();
        if self.custom_theme {
            t.name = b"Pessoal";
            let [paper, ink, accent, muted] = self.colours;
            let p = &mut t.palette;
            p.paper = paper;
            p.ink = ink;
            p.accent = accent;
            p.muted = muted;
            p.menu = paper;
            p.menu_border = muted;
            p.window_border = muted;
            p.window_rule = crate::canvas::blend(muted, paper, 80);
            p.title_top = paper;
            p.title_bottom = paper;
            p.title_ink = ink;
            p.hint = ink;
            p.dock.colour = paper;
            p.dock.alpha = 235;
            p.dock_ink = ink;
            p.dock_muted = muted;
            p.selection.colour = accent;
            p.selection.alpha = 40;
            p.ready = accent;
            p.waiting = muted;
        }
        // Accessibility deliberately has the final say, including the wallpaper.
        crate::accessibility::apply(&t, access)
    }
}
pub fn hex(bytes: &[u8]) -> Result<u32, &'static str> {
    if bytes.len() != 6 {
        return Err("Cor: seis digitos hexadecimais RGB, sem #.");
    }
    let mut n = 0;
    for b in bytes {
        n = n * 16
            + match b {
                b'0'..=b'9' => u32::from(b - b'0'),
                b'a'..=b'f' => u32::from(b - b'a' + 10),
                b'A'..=b'F' => u32::from(b - b'A' + 10),
                _ => return Err("Cor hexadecimal invalida."),
            };
    }
    Ok(n)
}
pub fn hex_text(n: u32) -> [u8; 6] {
    let mut out = [b'0'; 6];
    for (i, c) in out.iter_mut().enumerate() {
        *c = b"0123456789ABCDEF"[((n >> ((5 - i) * 4)) & 15) as usize];
    }
    out
}
pub fn dock_actions(t: &Theme) -> impl Iterator<Item = &'static actions::Action> + '_ {
    t.dock_order
        .iter()
        .filter_map(|id| actions::by_id(*id))
        .filter(|a| a.dock.is_some())
}
const fn pack(ids: [u8; 7]) -> u64 {
    let mut n = 0;
    let mut i = 0;
    while i < 7 {
        n |= (ids[i] as u64) << (i * 4);
        i += 1;
    }
    n
}
static INPUT_DOCK: AtomicU64 = AtomicU64::new(pack(DEFAULT_DOCK));
pub fn publish(ids: [u8; 7]) {
    INPUT_DOCK.store(pack(ids), Ordering::Release);
}
pub fn published() -> [u8; 7] {
    let n = INPUT_DOCK.load(Ordering::Acquire);
    let mut ids = [0; 7];
    for (i, id) in ids.iter_mut().enumerate() {
        *id = ((n >> (i * 4)) & 15) as u8;
    }
    ids
}
pub fn dock_hit(ids: [u8; 7], x: usize, y: usize) -> Option<u8> {
    let count = ids.iter().filter(|id| **id != 0).count();
    let area = crate::layout::NATIVE.dock(count);
    for (i, id) in ids[..count].iter().enumerate() {
        let r = crate::layout::Rect::new(
            area.x + crate::layout::NATIVE.dock_padding + i * crate::layout::NATIVE.dock_slot,
            area.y + 1,
            crate::layout::NATIVE.dock_slot,
            area.height - 2,
        );
        if crate::controls::contains(r, x, y) {
            return Some(*id);
        }
    }
    None
}
