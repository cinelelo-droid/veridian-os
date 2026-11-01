//! One bounded catalog for native keyboard actions, titles and dock entries.
//! Entries describe intent; the provider/console executes it, never the painter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Terminal,
    Files,
    Processes,
    Help,
    Preferences,
    Notes,
    Calculator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum App {
    Help = 1,
    Files = 2,
    Processes = 3,
    Terminal = 4,
    Preferences = 6,
    Notes = 7,
    Calculator = 12,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    #[allow(dead_code)] // Optional terminal actions remain supported by the catalogue.
    Input(&'static [u8]),
    CycleTheme,
    Launcher,
    Previous,
    Overview,
    Activity,
    Files,
    Terminal,
    Open(App),
}

#[derive(Clone, Copy)]
pub struct DockEntry {
    pub label: &'static [u8],
    pub icon: Icon,
}

#[derive(Clone, Copy)]
pub struct Action {
    pub id: u8,
    pub scan_code: u8,
    pub title: &'static [u8],
    pub dock: Option<DockEntry>,
    pub effect: Effect,
}

pub const TERMINAL: u8 = 4;
pub const ACTIONS: &[Action] = &[
    Action {
        id: TERMINAL,
        scan_code: 0x3e,
        title: b"Terminal",
        dock: Some(DockEntry {
            label: b"F4 Terminal",
            icon: Icon::Terminal,
        }),
        effect: Effect::Terminal,
    },
    Action {
        id: 2,
        scan_code: 0x3c,
        title: b"Ficheiros",
        dock: Some(DockEntry {
            label: b"F2 Ficheiros",
            icon: Icon::Files,
        }),
        effect: Effect::Files,
    },
    Action {
        id: 3,
        scan_code: 0x3d,
        title: b"Processos",
        dock: Some(DockEntry {
            label: b"F3 Processos",
            icon: Icon::Processes,
        }),
        effect: Effect::Open(App::Processes),
    },
    Action {
        id: 1,
        scan_code: 0x3b,
        title: b"Ajuda",
        dock: Some(DockEntry {
            label: b"F1 Ajuda",
            icon: Icon::Help,
        }),
        effect: Effect::Open(App::Help),
    },
    Action {
        id: 6,
        scan_code: 0x40,
        title: b"Definicoes",
        dock: Some(DockEntry {
            label: b"F6 Ajustes",
            icon: Icon::Preferences,
        }),
        effect: Effect::Open(App::Preferences),
    },
    Action {
        id: 7,
        scan_code: 0x41,
        title: b"Notas",
        dock: Some(DockEntry {
            label: b"F7 Notas",
            icon: Icon::Notes,
        }),
        effect: Effect::Open(App::Notes),
    },
    Action {
        id: 12,
        scan_code: 0x58,
        title: b"Calculadora",
        dock: Some(DockEntry {
            label: "F12 Cálculo".as_bytes(),
            icon: Icon::Calculator,
        }),
        effect: Effect::Open(App::Calculator),
    },
    Action {
        id: 8,
        scan_code: 0x42,
        title: b"Pesquisar",
        dock: None,
        effect: Effect::Launcher,
    },
    Action {
        id: 9,
        scan_code: 0x43,
        title: b"Ultima app",
        dock: None,
        effect: Effect::Previous,
    },
    Action {
        id: 5,
        scan_code: 0x3f,
        title: b"Tema",
        dock: None,
        effect: Effect::CycleTheme,
    },
    Action {
        id: 10,
        scan_code: 0x44,
        title: b"Vista geral",
        dock: None,
        effect: Effect::Overview,
    },
    Action {
        id: 11,
        scan_code: 0x57,
        title: b"Notificacoes",
        dock: None,
        effect: Effect::Activity,
    },
];

pub fn app(effect: Effect) -> Option<App> {
    match effect {
        Effect::Files => Some(App::Files),
        Effect::Terminal => Some(App::Terminal),
        Effect::Open(app) => Some(app),
        _ => None,
    }
}
pub fn app_from_value(value: u8) -> Option<App> {
    ACTIONS
        .iter()
        .filter_map(|a| app(a.effect))
        .find(|&app| app as u8 == value)
}
pub const SEARCH_MENU: crate::layout::Rect = crate::layout::Rect::new(266, 0, 96, 27);
pub const OVERVIEW_MENU: crate::layout::Rect = crate::layout::Rect::new(122, 0, 124, 27);
pub const ACTIVITY_MENU: crate::layout::Rect = crate::layout::Rect::new(640, 0, 44, 27);
/// Configuration mistakes fail the build before a label or input packet can overflow.
pub const fn valid_catalog(catalog: &[Action]) -> bool {
    let mut index = 0;
    let mut dock_count = 0;
    let mut terminal = false;
    while index < catalog.len() {
        let action = &catalog[index];
        if action.id == 0
            || action.title.is_empty()
            || action.title.len() > 16
            || !(action.scan_code >= 0x3b && action.scan_code <= 0x44
                || action.scan_code == 0x57
                || action.scan_code == 0x58)
        {
            return false;
        }
        if let Some(entry) = &action.dock {
            dock_count += 1;
            if entry.label.is_empty() || entry.label.len() > 12 {
                return false;
            }
            if action.id == TERMINAL {
                terminal = true;
            }
        }
        if let Effect::Input(bytes) = action.effect {
            if bytes.is_empty() || bytes.len() > 255 {
                return false;
            }
        }
        let mut other = 0;
        while other < index {
            if catalog[other].id == action.id || catalog[other].scan_code == action.scan_code {
                return false;
            }
            other += 1;
        }
        index += 1;
    }
    terminal && dock_count <= crate::layout::NATIVE.dock_capacity()
}

const _: () = assert!(valid_catalog(ACTIONS));

pub fn by_id(id: u8) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.id == id)
}

pub fn by_scan_code(scan_code: u8) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.scan_code == scan_code)
}

pub fn dock() -> impl Iterator<Item = &'static Action> {
    ACTIONS.iter().filter(|action| action.dock.is_some())
}

pub fn title(active: u8) -> &'static [u8] {
    by_id(active)
        .filter(|action| action.dock.is_some())
        .or_else(|| by_id(TERMINAL))
        .expect("terminal catalog entry")
        .title
}

pub fn input(id: u8) -> &'static [u8] {
    match by_id(id).map(|action| action.effect) {
        Some(Effect::Input(bytes)) => bytes,
        _ => b"",
    }
}

/// The same catalog and admitted dock geometry define clickable hit regions.
pub fn hit_test(x: usize, y: usize) -> Option<u8> {
    use crate::layout::{NATIVE, Rect};
    fn inside(area: Rect, x: usize, y: usize) -> bool {
        x >= area.x && y >= area.y && x < area.x + area.width && y < area.y + area.height
    }
    // AQ07/AQ08: the Aqua menu bar and Dock are provider-side pointer targets
    // (menus, magnified hit boxes); deliver them as pointer gestures.
    if crate::layout::aqua_shell() && (y < NATIVE.menu.height || y >= crate::layout::AQUA_DOCK_TOP) {
        return None;
    }
    if let Some(action) = ACTIONS
        .iter()
        .find(|action| action.effect == Effect::CycleTheme)
    {
        if inside(
            Rect::new(
                NATIVE.theme_label.0 - 4,
                0,
                NATIVE.readiness.x - NATIVE.theme_label.0 - 8,
                NATIVE.menu.height,
            ),
            x,
            y,
        ) {
            return Some(action.id);
        }
    }
    if inside(SEARCH_MENU, x, y) {
        return ACTIONS
            .iter()
            .find(|a| a.effect == Effect::Launcher)
            .map(|a| a.id);
    }
    if inside(OVERVIEW_MENU, x, y) {
        return Some(10);
    }
    if inside(ACTIVITY_MENU, x, y) {
        return Some(11);
    }
    crate::desktop_style::dock_hit(crate::desktop_style::published(), x, y)
}
