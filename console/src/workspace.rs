//! Provider-owned application routing. Models survive focus changes; effects are explicit.
//! This module never performs IPC or accesses the framebuffer.
use crate::{
    actions::App, canvas::Pixels, controls, desktop_events::Event, files, help::Help,
    monitor::Monitor, preferences::Preferences, theme::Theme,
};
pub enum Command {
    None,
    Paint,
    File(files::Change),
    RefreshMonitor,
    Theme(usize),
}
pub struct Workspace {
    pub active: App,
    pub files: files::Browser,
    pub monitor: Monitor,
    pub preferences: Preferences,
    pub help: Help,
    files_requested: bool,
}
impl Workspace {
    pub const fn new() -> Self {
        Self {
            active: App::Terminal,
            files: files::Browser::new(),
            monitor: Monitor::new(),
            preferences: Preferences::new(),
            help: Help::new(),
            files_requested: false,
        }
    }
    pub fn open(&mut self, app: App) -> Command {
        self.active = app;
        match app {
            App::Files if !self.files_requested => {
                self.files_requested = true;
                Command::File(files::Change::Load(self.files.root))
            }
            App::Processes if !self.monitor.requested() => Command::RefreshMonitor,
            _ => Command::Paint,
        }
    }
    pub fn handle(&mut self, event: Event) -> Command {
        match event {
            Event::Files => return self.open(App::Files),
            Event::Terminal => return self.open(App::Terminal),
            Event::Open(app) => return self.open(app),
            Event::Key(27) if self.active != App::Files => return self.open(App::Terminal),
            _ => {}
        }
        match self.active {
            App::Files => {
                let change = match event {
                    Event::Click(x, y) => self.files.click(x, y),
                    Event::Key(byte) => self.files.key(byte),
                    Event::Navigate(key) => self.files.navigate(key),
                    _ => files::Change::None,
                };
                if matches!(change, files::Change::Terminal) {
                    return self.open(App::Terminal);
                }
                Command::File(change)
            }
            App::Processes => {
                match event {
                    Event::Key(b'r' | b'R') => return Command::RefreshMonitor,
                    Event::Click(x, y) if controls::contains(crate::monitor::REFRESH, x, y) => {
                        return Command::RefreshMonitor;
                    }
                    Event::Click(x, y) => {
                        self.monitor.click(x, y);
                    }
                    Event::Key(byte) => {
                        self.monitor.key(byte);
                    }
                    Event::Navigate(key) => {
                        self.monitor.navigate(key);
                    }
                    _ => {}
                }
                Command::Paint
            }
            App::Preferences => {
                let choice = match event {
                    Event::Key(byte) => self.preferences.key(byte),
                    Event::Click(x, y) => self.preferences.click(x, y),
                    Event::Navigate(key) => {
                        self.preferences.navigate(key);
                        None
                    }
                    _ => None,
                };
                choice.map(Command::Theme).unwrap_or(Command::Paint)
            }
            App::Help => {
                match event {
                    Event::Click(x, y) => {
                        if let Some(app) = self.help.click(x, y) {
                            return self.open(app);
                        }
                    }
                    Event::Key(byte) => self.help.key(byte),
                    Event::Navigate(key) => self.help.navigate(key),
                    _ => {}
                }
                Command::Paint
            }
            App::Terminal => Command::None,
        }
    }
    pub fn hint(&self) -> &'static [u8] {
        match self.active {
            App::Files if self.files.preview.is_some() => {
                b"Esc volta a lista. R rele. Setas mudam de pagina."
            }
            App::Files => b"Enter le o ficheiro selecionado. R atualiza. Esc volta.",
            App::Processes => b"R atualiza. A todos. V ativos. Setas selecionam. Esc volta.",
            App::Preferences => b"Tab muda de pagina. 1 Claro. 2 Escuro. Esc volta.",
            App::Help => b"Tab ou setas mudam de pagina. Esc volta ao terminal.",
            App::Terminal => b"Ctrl+L limpa. Ctrl+U apaga a linha.",
        }
    }
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        crate::components::scene_with_hint(pixels, theme, &crate::layout::NATIVE, self.hint());
        match self.active {
            App::Files => self.files.paint(pixels, theme),
            App::Processes => self.monitor.paint(pixels, theme),
            App::Preferences => self.preferences.paint(pixels, theme),
            App::Help => self.help.paint(pixels, theme),
            App::Terminal => {}
        }
    }
}
