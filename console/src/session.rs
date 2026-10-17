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
pub struct Session {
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
    pub const fn new() -> Self {
        Self {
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
        self.states[index(app)]
    }
    pub fn open(&mut self, app: App) {
        self.states[index(app)] = State::Open;
        let at = self.recent.iter().position(|&a| a == app).unwrap();
        self.recent.copy_within(0..at, 1);
        self.recent[0] = app;
        self.visible = Some(app);
        self.panel = Panel::None;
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
