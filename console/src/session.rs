//! Bounded view lifecycle. Closing a view retains its application model.
use crate::{
    actions::App,
    layout::{self, Layout, Rect},
};

pub const APPS: [App; 7] = [
    App::Terminal,
    App::Files,
    App::Processes,
    App::Help,
    App::Preferences,
    App::Notes,
    App::Calculator,
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Closed,
    Open,
    Minimized,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    None,
    Overview,
    Activity,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Close,
    Minimize,
    Maximize,
}
/// View placement only. Application models, documents and I/O are never captured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrangement {
    pub(crate) space: usize,
    pub(crate) homes: [usize; 7],
    pub(crate) focus: [Option<App>; 4],
    pub(crate) states: [State; 7],
    pub(crate) maximized: [bool; 7],
    pub(crate) recent: [App; 7],
    pub(crate) visible: Option<App>,
}
impl Arrangement {
    pub fn space(&self) -> usize {
        self.space
    }
    pub fn view(&self, app: App) -> (usize, State, bool) {
        let i = index(app);
        (self.homes[i], self.states[i], self.maximized[i])
    }
}
pub struct Session {
    pub space: usize,
    homes: [usize; 7],
    focus: [Option<App>; 4],
    pub names: [crate::buffer::Buffer<24>; 4],
    states: [State; 7],
    maximized: [bool; 7],
    recent: [App; 7],
    pub visible: Option<App>,
    pub panel: Panel,
    pub selected: usize,
}
fn index(app: App) -> usize {
    APPS.iter()
        .position(|&a| a == app)
        .expect("registered view")
}
impl Session {
    pub fn capture_arrangement(&self) -> Arrangement {
        Arrangement {
            space: self.space,
            homes: self.homes,
            focus: self.focus,
            states: self.states,
            maximized: self.maximized,
            recent: self.recent,
            visible: self.visible,
        }
    }
    pub fn restore_arrangement(&mut self, a: &Arrangement) -> Result<(), &'static str> {
        if a.space >= 4
            || a.homes.iter().any(|&s| s >= 4)
            || a.visible.is_some_and(|app| {
                a.homes[index(app)] != a.space || a.states[index(app)] != State::Open
            })
        {
            return Err("Layout invalido.");
        }
        for (i, app) in a.recent.iter().enumerate() {
            if a.recent[..i].contains(app) {
                return Err("Ordem de vistas invalida.");
            }
        }
        self.space = a.space;
        self.homes = a.homes;
        self.focus = a.focus;
        self.states = a.states;
        self.maximized = a.maximized;
        self.recent = a.recent;
        self.visible = a.visible;
        self.panel = Panel::None;
        self.selected = 0;
        Ok(())
    }
    pub const fn new() -> Self {
        Self {
            space: 0,
            homes: [0; 7],
            focus: [Some(App::Terminal), None, None, None],
            names: [crate::buffer::Buffer::new(); 4],
            states: [
                State::Open,
                State::Closed,
                State::Closed,
                State::Closed,
                State::Closed,
                State::Closed,
                State::Closed,
            ],
            maximized: [false; 7],
            recent: APPS,
            visible: Some(App::Terminal),
            panel: Panel::None,
            selected: 0,
        }
    }
    pub fn state(&self, app: App) -> State {
        if self.homes[index(app)] == self.space {
            self.states[index(app)]
        } else {
            State::Closed
        }
    }
    /// Seven exact five-bit placements; all fields are bounded by this model.
    pub fn presentation_key(&self) -> u64 {
        (0..7).fold(0, |key, i| {
            key | ((self.homes[i] as u64
                | ((self.states[i] as u64) << 2)
                | (u64::from(self.maximized[i]) << 4))
                << (5 * i))
        })
    }
    pub fn open(&mut self, app: App) {
        if self.states[index(app)] != State::Closed && self.homes[index(app)] != self.space {
            self.switch_space(self.homes[index(app)]);
        }
        self.homes[index(app)] = self.space;
        self.states[index(app)] = State::Open;
        let at = self.recent.iter().position(|&a| a == app).unwrap();
        self.recent.copy_within(0..at, 1);
        self.recent[0] = app;
        self.visible = Some(app);
        self.panel = Panel::None;
    }
    pub fn home(&self, app: App) -> usize {
        self.homes[index(app)]
    }
    pub fn space_count(&self, space: usize) -> usize {
        APPS.iter()
            .filter(|&&a| self.homes[index(a)] == space && self.states[index(a)] != State::Closed)
            .count()
    }
    pub fn space_name(&self, space: usize) -> &[u8] {
        if space >= 4 {
            return b"";
        }
        if self.names[space].len != 0 {
            return self.names[space].value();
        }
        [b"Principal" as &[u8], b"Trabalho", b"Estudo", b"Livre"][space]
    }
    pub fn rename_space(&mut self, space: usize, name: &[u8]) -> Result<(), &'static str> {
        if space >= 4
            || name.is_empty()
            || name.len() > 24
            || name.iter().all(|&b| b == b' ')
            || name.iter().any(|b| !(32..=126).contains(b))
        {
            return Err("Nome: 1 a 24 caracteres ASCII visiveis.");
        }
        self.names[space].clear();
        self.names[space].insert(name);
        Ok(())
    }
    fn fallback(&self) -> Option<App> {
        self.recent
            .iter()
            .copied()
            .find(|&a| self.state(a) == State::Open)
    }
    pub fn switch_space(&mut self, space: usize) -> bool {
        if space >= 4 {
            return false;
        }
        self.focus[self.space] = self.visible;
        self.space = space;
        self.visible = self.focus[space]
            .filter(|&a| self.state(a) == State::Open)
            .or_else(|| self.fallback());
        self.panel = Panel::None;
        self.selected = 0;
        true
    }
    pub fn move_app(&mut self, app: App, space: usize) -> bool {
        let i = index(app);
        if space >= 4 || self.states[i] == State::Closed {
            return false;
        }
        self.homes[i] = space;
        for focus in &mut self.focus {
            if *focus == Some(app) {
                *focus = None;
            }
        }
        if self.visible == Some(app) && space != self.space {
            self.visible = self.fallback();
        }
        if space == self.space && self.states[i] == State::Open {
            self.visible = Some(app);
        }
        true
    }
    pub fn control(&mut self, control: Control) -> Option<App> {
        let Some(app) = self.visible else { return None };
        let i = index(app);
        match control {
            Control::Maximize => self.maximized[i] = !self.maximized[i],
            Control::Close | Control::Minimize => {
                self.states[i] = if control == Control::Close {
                    State::Closed
                } else {
                    State::Minimized
                };
                self.visible = self
                    .recent
                    .iter()
                    .copied()
                    .find(|&a| self.state(a) == State::Open);
            }
        }
        self.visible
    }
    pub fn show(&mut self, panel: Panel) {
        self.panel = panel;
        self.selected = 0;
    }
    pub fn layout(&self) -> &'static Layout {
        if self.visible.is_some_and(|a| self.maximized[index(a)]) {
            &layout::MAXIMIZED
        } else {
            &layout::NATIVE
        }
    }
    pub fn count(&self) -> usize {
        self.recent
            .iter()
            .filter(|&&a| self.state(a) != State::Closed)
            .count()
    }
    pub fn at(&self, row: usize) -> Option<App> {
        self.recent
            .iter()
            .copied()
            .filter(|&a| self.state(a) != State::Closed)
            .nth(row)
    }
    pub fn hit_control(&self, x: usize, y: usize) -> Option<Control> {
        self.visible?;
        let window = self.layout().window;
        [Control::Close, Control::Minimize, Control::Maximize]
            .into_iter()
            .enumerate()
            .find_map(|(i, c)| {
                crate::controls::contains(
                    Rect::new(window.x + 12 + i * 19, window.y + 11, 19, 19),
                    x,
                    y,
                )
                .then_some(c)
            })
    }
}
