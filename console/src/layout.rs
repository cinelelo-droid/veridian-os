//! Native geometry in one place. This is the admitted800x600 layout, not a mode negotiator.
pub const WIDTH: usize = 800;
pub const HEIGHT: usize = 600;
pub const COLS: usize = 92;
pub const ROWS: usize = 25;
pub const CELL_WIDTH: usize = 8;
pub const CELL_HEIGHT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    pub const fn new(x: usize, y: usize, width: usize, height: usize) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn inset(self, amount: usize) -> Self {
        Self::new(
            self.x + amount,
            self.y + amount,
            self.width.saturating_sub(amount * 2),
            self.height.saturating_sub(amount * 2),
        )
    }
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub menu: Rect,
    pub window: Rect,
    pub window_radius: usize,
    pub title_height: usize,
    pub terminal: Rect,
    pub active_menu: Rect,
    pub window_title: Rect,
    pub readiness: Rect,
    pub brand: (usize, usize),
    pub keyboard: (usize, usize),
    pub theme_label: (usize, usize),
    pub hint_y: usize,
    pub dock_y: usize,
    pub dock_height: usize,
    pub dock_radius: usize,
    pub dock_padding: usize,
    pub dock_slot: usize,
    pub icon_size: usize,
    pub icon_radius: usize,
}

impl Layout {
    pub fn dock(&self, entries: usize) -> Rect {
        assert!(entries <= self.dock_capacity(), "dock capacity");
        let width = entries * self.dock_slot + self.dock_padding * 2;
        Rect::new((WIDTH - width) / 2, self.dock_y, width, self.dock_height)
    }

    pub fn icon_x(&self, dock: Rect, index: usize) -> usize {
        dock.x + self.dock_padding + index * self.dock_slot + (self.dock_slot - self.icon_size) / 2
    }

    pub const fn dock_capacity(&self) -> usize {
        (self.window.width - self.dock_padding * 2) / self.dock_slot
    }
}

pub const NATIVE: Layout = Layout {
    menu: Rect::new(0, 0, WIDTH, 28),
    window: Rect::new(24, 58, 752, 450),
    window_radius: 14,
    title_height: 38,
    terminal: Rect::new(32, 100, COLS * CELL_WIDTH, ROWS * CELL_HEIGHT),
    active_menu: Rect::new(122, 0, 124, 27),
    window_title: Rect::new(296, 65, 208, 24),
    readiness: Rect::new(576, 0, 102, 27),
    brand: (39, 4),
    keyboard: (693, 4),
    theme_label: (497, 4),
    hint_y: 510,
    dock_y: 530,
    dock_height: 62,
    dock_radius: 18,
    dock_padding: 12,
    dock_slot: 88,
    icon_size: 36,
    icon_radius: 9,
};

/// The fixed application viewport stays centered; the session frame uses the work area.
pub const MAXIMIZED: Layout = Layout {
    window: Rect::new(0, 28, WIDTH, 502),
    window_radius: 1,
    window_title: Rect::new(296, 35, 208, 24),
    ..NATIVE
};

/// AQ07-09: the Aqua shell (menu bar, Dock, window chrome) replaces the
/// legacy bar/Dock painting. Off in host test builds so the inherited Track U
/// gates keep their fixed pixels; AQ tests switch it on explicitly.
static AQUA_SHELL: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(!cfg!(test));
pub fn aqua_shell() -> bool {
    AQUA_SHELL.load(core::sync::atomic::Ordering::Relaxed)
}
#[allow(dead_code)]
pub fn set_aqua_shell(on: bool) {
    AQUA_SHELL.store(on, core::sync::atomic::Ordering::Relaxed);
}
/// Set by legacy painters that were skipped (readiness, toolbar) so the
/// shell repaints its bar on the next compose step.
pub static AQUA_BAR_DIRTY: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
/// Top of the magnified Dock hit region (dock_view::ICON_BOTTOM - MAX).
pub const AQUA_DOCK_TOP: usize = 525;

/// Workspace indicator occupies the gap between the app and Search menus.
pub const SPACE_BADGE: Rect = Rect::new(246, 4, 18, 19);
