//! Immutable semantic themes. Add a descriptor here; painters and input stay unchanged.
use crate::canvas::{Paint, Tint, Wallpaper};
use crate::layout::Layout;

#[derive(Clone, Copy)]
pub struct Palette {
    pub menu: u32,
    pub paper: u32,
    pub ink: u32,
    pub muted: u32,
    pub accent: u32,
    pub menu_border: u32,
    pub window_border: u32,
    pub window_rule: u32,
    pub title_top: u32,
    pub title_bottom: u32,
    pub title_ink: u32,
    pub hint: u32,
    pub dock: Tint,
    pub selection: Tint,
    pub dock_ink: u32,
    pub dock_muted: u32,
    pub ready: u32,
    pub waiting: u32,
    pub frame_markers: [u32; 3],
    pub shadow: u32,
}

#[derive(Clone, Copy)]
pub struct IconPalette {
    pub faces: [(u32, u32); 7],
    pub ink: u32,
    pub terminal_line: u32,
    pub folder_tab: u32,
    pub folder_top: u32,
    pub folder_bottom: u32,
    pub folder_line: u32,
    pub process_grid: u32,
    pub process_line: u32,
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dock_order: [u8; 7],
    pub strong_caret: bool,
    pub name: &'static [u8],
    pub palette: Palette,
    pub wallpaper: Wallpaper,
    pub icons: IconPalette,
}

impl Theme {
    pub fn dock(&self) -> Paint {
        Paint::Layers(self.wallpaper, [self.palette.dock, Tint::NONE])
    }

    pub fn selection(&self) -> Paint {
        Paint::Layers(self.wallpaper, [self.palette.dock, self.palette.selection])
    }

    pub fn title(&self, layout: &Layout) -> Paint {
        Paint::Split(
            self.palette.title_top,
            self.palette.title_bottom,
            layout.window.y,
            layout.title_height,
            self.palette.paper,
        )
    }
}

const ICONS: IconPalette = IconPalette {
    faces: [
        (0x46516a, 0x222a3b),
        (0x62c3ff, 0x287bef),
        (0x434a62, 0x242c40),
        (0xa496fb, 0x7061e5),
        (0x91a1b6, 0x56657d),
        (0xf7ce68, 0xd89b32),
        (0x6a9ec7, 0x346490),
    ],
    ink: 0xffffff,
    terminal_line: 0xcad6ef,
    folder_tab: 0xdff4ff,
    folder_top: 0xffffff,
    folder_bottom: 0xcfeaff,
    folder_line: 0x9fcbf7,
    process_grid: 0x4c566e,
    process_line: 0x7de7c2,
};

pub const LIGHT: Theme = Theme {
    dock_order: [4, 2, 3, 1, 6, 7, 12],
    strong_caret: false,
    name: b"Claro",
    palette: Palette {
        menu: 0xf6f4fa,
        paper: 0xfdfdff,
        ink: 0x303443,
        muted: 0x797889,
        accent: 0x6366ec,
        menu_border: 0xe4e1ed,
        window_border: 0xd7d4e2,
        window_rule: 0xe5e3ec,
        title_top: 0xfdfcff,
        title_bottom: 0xf0eff5,
        title_ink: 0x666574,
        hint: 0x77758e,
        dock: Tint {
            colour: 0xffffff,
            alpha: 198,
        },
        selection: Tint {
            colour: 0x7978f2,
            alpha: 38,
        },
        dock_ink: 0x454359,
        dock_muted: 0x787687,
        ready: 0x65af8a,
        waiting: 0xb7accd,
        frame_markers: [0xfa6b64, 0xf5c14f, 0x60c68c],
        shadow: 0x37314d,
    },
    wallpaper: Wallpaper {
        top: 0xcac8ef,
        bottom: 0xf4dbeb,
        blue: 0xafc5f5,
        peach: 0xffdcc8,
    },
    icons: ICONS,
};

pub const DARK: Theme = Theme {
    dock_order: [4, 2, 3, 1, 6, 7, 12],
    strong_caret: false,
    name: b"Escuro",
    palette: Palette {
        menu: 0x232332,
        paper: 0x242631,
        ink: 0xebeaf4,
        muted: 0xb1adc3,
        accent: 0xa69bff,
        menu_border: 0x454255,
        window_border: 0x514c65,
        window_rule: 0x464354,
        title_top: 0x3e3b50,
        title_bottom: 0x302e40,
        title_ink: 0xe2deef,
        hint: 0xc5bed9,
        dock: Tint {
            colour: 0x242232,
            alpha: 225,
        },
        selection: Tint {
            colour: 0xa69bff,
            alpha: 62,
        },
        dock_ink: 0xf4eeff,
        dock_muted: 0xc4bdd8,
        ready: 0x80d1a8,
        waiting: 0x938aa9,
        frame_markers: [0xfa6b64, 0xf5c14f, 0x60c68c],
        shadow: 0x0b0916,
    },
    wallpaper: Wallpaper {
        top: 0x25233f,
        bottom: 0x493248,
        blue: 0x30486c,
        peach: 0x65454c,
    },
    icons: ICONS,
};

pub const THEMES: &[Theme] = &[LIGHT, DARK];
const _: () = assert!(!THEMES.is_empty());

pub fn at_generation(generation: usize) -> &'static Theme {
    &THEMES[generation % THEMES.len()]
}
