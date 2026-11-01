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
    NextTheme,
    TerminalByte(u8),
    TerminalScroll(i8),
    TerminalSearch(Event),
    Transcript,
    Jobs,
    TerminalWork,
    Save,
    Remove([u8; 32]),
    Copy(crate::file_copy::Source, [u8; 32]),
}
pub struct Workspace {
    pub discovery: crate::file_discovery::Suite,
    pub arrange: crate::arrangement_suite::Suite,
    pub process: crate::process_suite::Suite,
    pub editing: crate::editing_suite::Suite,
    pub term: crate::terminal_suite::Suite,
    pub personal: crate::personalization::Suite,
    pub fileflow: crate::file_workflows::Suite,
    pub portal: crate::desktop_portal::State,
    pub workflows: crate::workflow_suite::Suite,
    pub creative: crate::creative_suite::Suite,
    pub essentials: crate::essentials::Suite,
    pub productivity: crate::productivity::Suite,
    pub profiles: crate::visual_profiles::Profiles,
    pub table: crate::csv_table::Editor,
    pub comparison: crate::file_compare::Comparison,
    pub workbench: crate::workbench::Panel,
    pub calculator: crate::calculator::Calculator,
    pub(crate) pointer_capture: Option<crate::pointer_capture::Capture>,
    pub(crate) pointer_cancelled: usize,
    pub session: crate::session::Session,
    pub activity: crate::activity::Activity,
    pub active: App,
    pub launcher: crate::launcher::Launcher,
    pub files: files::Browser,
    pub monitor: Monitor,
    pub preferences: Preferences,
    pub help: Help,
    files_requested: bool,
    pub notes: crate::notes::Notes,
    pub dialog: Option<crate::dialogs::Dialog>,
    pub pending_remove: Option<usize>,
    pub pending_copy: Option<usize>,
    pub terminal_search: bool,
    pub file_notice: Option<&'static str>,
    files_invalid: bool,
}
impl Workspace {
    pub const fn new() -> Self {
        Self {
            discovery: crate::file_discovery::Suite::new(),
            arrange: crate::arrangement_suite::Suite::new(),
            process: crate::process_suite::Suite::new(),
            editing: crate::editing_suite::Suite::new(),
            term: crate::terminal_suite::Suite::new(),
            personal: crate::personalization::Suite::new(),
            fileflow: crate::file_workflows::Suite::new(),
            portal: crate::desktop_portal::State::new(),
            workflows: crate::workflow_suite::Suite::new(),
            creative: crate::creative_suite::Suite::new(),
            essentials: crate::essentials::Suite::new(),
            productivity: crate::productivity::Suite::new(),
            profiles: crate::visual_profiles::Profiles::new(),
            table: crate::csv_table::Editor::new(),
            comparison: crate::file_compare::Comparison::new(),
            workbench: crate::workbench::Panel::new(),
            calculator: crate::calculator::Calculator::new(),
            pointer_capture: None,
            pointer_cancelled: 0,
            session: crate::session::Session::new(),
            activity: crate::activity::Activity::new(),
            active: App::Terminal,
            launcher: crate::launcher::Launcher::new(),
            files: files::Browser::new(),
            monitor: Monitor::new(),
            preferences: Preferences::new(),
            help: Help::new(),
            files_requested: false,
            notes: crate::notes::Notes::new(),
            dialog: None,
            pending_remove: None,
            pending_copy: None,
            terminal_search: false,
            file_notice: None,
            files_invalid: false,
        }
    }
    pub fn open(&mut self, app: App) -> Command {
        self.workbench.open = false;
        self.notes.tools.open = false;
        self.terminal_search = false;
        self.pointer_capture = None;
        self.dialog = None;
        self.active = app;
        self.session.open(app);
        self.portal.history.record(app, self.session.space);
        self.launcher.close();
        self.launcher.visit(app);
        match app {
            App::Files
                if !self.files_requested
                    || self.files_invalid
                        && self.files.root == files::Root::Ram
                        && self.files.preview.is_none()
                        && self.files.inspection.is_none() =>
            {
                self.files_invalid = false;
                self.files_requested = true;
                Command::File(files::Change::Load(self.files.root))
            }
            App::Processes if !self.monitor.requested() => Command::RefreshMonitor,
            _ => Command::Paint,
        }
    }
    pub fn cancel_pointer_through(&mut self, id: usize) {
        self.pointer_cancelled = self.pointer_cancelled.max(id);
        if self
            .pointer_capture
            .is_some_and(|c| c.id() <= self.pointer_cancelled)
        {
            self.pointer_capture = None;
        }
    }
    pub fn terminal_key(&self, event: Event) -> bool {
        self.active == App::Terminal
            && self.session.visible == Some(App::Terminal)
            && self.session.panel == crate::session::Panel::None
            && !self.launcher.open
            && self.dialog.is_none()
            && !self.terminal_search
            && !self.workbench.open
            && event != Event::Key(6) && event != Event::Key(5)
            && matches!(event, Event::Key(_))
    }
    // Modal dispatch stays outside the application handler's large legacy frames.
    #[inline(never)]
    pub fn handle(&mut self,event:Event)->Command {
        // AQ07-09: menu bar, Dock, window edges/title get the first look.
        if let Some(command) = crate::aqua_shell::intercept(self, event) { return command; }
        if matches!(event,Event::Click(x,y) if controls::contains(crate::desktop_portal::HOME_MENU,x,y))
            && !self.workbench.open && self.dialog.is_none() && !self.launcher.open
            && self.session.panel == crate::session::Panel::None && !self.notes.tools.open && !self.notes.search.replace.open {
            crate::desktop_portal::activate(self,crate::workbench::Tool::Home);return Command::Paint;
        }
        if matches!(event,Event::Click(x,y) if controls::contains(crate::personalization::MENU,x,y))
            && self.dialog.is_none() && !self.launcher.open && self.session.panel==crate::session::Panel::None {
            crate::personalization::activate(self,crate::workbench::Tool::ControlCentre);return Command::Paint;
        }
        if self.workbench.open && event==Event::Open(App::Help) {
            self.workbench.hub.help=!self.workbench.hub.help;self.workbench.hub.help_top=0;return Command::Paint;
        }
        if self.workbench.open && !matches!(event,Event::Open(_)|Event::Files|Event::Terminal|Event::Launcher|Event::Overview|Event::Activity) {
            if let Event::Pointer(intent)=event{return crate::pointer_capture::handle(self,intent);}
            self.pointer_capture=None;
            return crate::workbench::handle(self,event);
        }
        self.handle_application(event)
    }
    #[inline(never)]
    fn handle_application(&mut self, event: Event) -> Command {
        if let Event::Pointer(intent) = event {
            return crate::pointer_capture::handle(self, intent);
        }
        self.pointer_capture = None;
        if self.workbench.open {
            match event {
                Event::Open(_) | Event::Files | Event::Terminal | Event::Launcher | Event::Overview | Event::Activity => self.workbench.open=false,
                _ => return crate::workbench::handle(self,event),
            }
        }
        if self.dialog.is_none() && !self.launcher.open && self.session.panel == crate::session::Panel::None
            && !self.notes.tools.open && !self.notes.search.replace.open
            && (event == Event::Key(5) || matches!(event,Event::Click(x,y) if controls::contains(crate::workbench::MENU,x,y))) {
            self.terminal_search=false;
            self.workbench.show();
            return Command::Paint;
        }
        match event {
            Event::Launcher => {
                self.session.panel = crate::session::Panel::None;
                self.launcher.show();
                return Command::Paint;
            }
            Event::Overview | Event::Activity => {
                self.launcher.close();
                self.session.show(if event == Event::Overview {
                    crate::session::Panel::Overview
                } else {
                    crate::session::Panel::Activity
                });
                self.portal.notices.show();
                self.activity.selected = self.activity.at(0).map(|n| n.sequence);
                self.activity.toast = None;
                return Command::Paint;
            }
            Event::Files => return self.open(App::Files),
            Event::Terminal => return self.open(App::Terminal),
            Event::Open(app) => return self.open(app),

            _ => {}
        }
        if self.launcher.open {
            match self.launcher.handle(event) {
                crate::launcher::Choice::None => return Command::Paint,
                crate::launcher::Choice::Action(id) => {
                    if let Some(action) = crate::actions::by_id(id) {
                        if let Some(app) = crate::actions::app(action.effect) {
                            return self.open(app);
                        }
                        if action.effect == crate::actions::Effect::CycleTheme {
                            self.launcher.close();
                            return Command::NextTheme;
                        }
                        if action.effect == crate::actions::Effect::Overview {
                            return self.handle(Event::Overview);
                        }
                        if action.effect == crate::actions::Effect::Activity {
                            return self.handle(Event::Activity);
                        }
                    }
                    return Command::Paint;
                }
            }
        }
        if self.session.panel != crate::session::Panel::None {
            return crate::session_view::handle(self, event);
        }
        if let Event::Click(x, y) = event {
            if self.activity.toast.is_some()
                && controls::contains(crate::session_view::DISMISS, x, y)
            {
                self.activity.toast = None;
                return Command::Paint;
            }
            if self.activity.toast.is_some() && controls::contains(crate::session_view::TOAST, x, y)
            {
                return self.handle(Event::Activity);
            }
            if self.dialog.is_none() {
                if let Some(control) = self.session.hit_control(x, y) {
                    if let Some(app) = self.session.control(control) {
                        return self.open(app);
                    }
                    return Command::Paint;
                }
            }
        }
        if self.session.visible.is_none() {
            return Command::None;
        }
        if self.dialog.is_some() {
            return self.modal(event);
        }
        if self.active == App::Terminal {
            let search_button = matches!(event,Event::Click(x,y) if controls::contains(crate::terminal_search::button(self.session.layout()),x,y));
            if event == Event::Key(6) || search_button {
                self.terminal_search = true;
            }
            if search_button {
                return Command::TerminalSearch(Event::Key(6));
            }
            if self.terminal_search {
                if event == Event::Key(27)
                    || matches!(event,Event::Click(x,y) if controls::contains(crate::terminal_search::CLOSE,x,y))
                {
                    self.terminal_search = false;
                }
                return Command::TerminalSearch(event);
            }
        }
        if event == Event::Key(27) && self.active == App::Notes && self.notes.escape() {
            return Command::Paint;
        }
        if event == Event::Key(27)
            && self.active == App::Help
            && (self.help.searching || self.help.query.len != 0)
        {
            self.help.clear();
            return Command::Paint;
        }
        if event == Event::Key(27) && self.active != App::Files {
            return self.open(App::Terminal);
        }
        if self.active==App::Files && self.files.preview.is_some() && self.files.inspection.is_none() {
            if let Event::Click(x,y)=event {
                if controls::contains(crate::file_workflows::OPEN_WITH,x,y){crate::workbench::activate(self,crate::workbench::Tool::OpenWith);return Command::Paint;}
                if controls::contains(crate::file_workflows::LIBRARY,x,y){crate::workbench::activate(self,crate::workbench::Tool::RecentDocuments);return Command::Paint;}
            }
        }
        if self.active == App::Notes && self.notes.tools.open {
            match event {
                Event::Navigate(key) => self.notes.tool_navigate(key),
                Event::Key(byte) => self.notes.tool_key(byte),
                Event::Click(x, y) => self.notes.tool_click(x, y),
                Event::Edit(key) => self.notes.tools.line.edit(key),
                _ => {}
            }
            return Command::Paint;
        }
        if self.active == App::Notes && self.notes.search.replace.open {
            match event {
                Event::Key(byte) => self.notes.key(byte),
                Event::Edit(key) | Event::SelectEdit(key) => self.notes.edit(key),
                Event::Click(x, y) => self.notes.click(x, y),
                _ => {}
            }
            return Command::Paint;
        }
        match self.active {
            App::Calculator => {
                match event {
                    Event::Key(byte) => self.calculator.key(byte),
                    Event::Navigate(key) => self.calculator.navigate(key),
                    Event::Edit(key) => self.calculator.edit(key),
                    Event::Click(x, y) => self.calculator.click(x, y),
                    _ => {}
                }
                Command::Paint
            }
            App::Notes => {
                match event {
                    Event::Key(20) => {
                        self.new_tab();
                    }
                    Event::Key(23) => return self.close_tab(),
                    Event::DocumentNext(reverse) => {
                        let next = self.notes.notebook.next(reverse);
                        let _ = self.notes.switch_tab(next);
                    }
                    Event::Click(x, y) if controls::contains(crate::notes::ADD_TAB, x, y) => {
                        self.new_tab();
                    }
                    Event::Click(x, y) if self.notes.tab_hit(x, y).is_some() => {
                        let (index, close) = self.notes.tab_hit(x, y).unwrap();
                        let _ = self.notes.switch_tab(index);
                        if close {
                            return self.close_tab();
                        }
                    }
                    Event::Key(19) => self.save_dialog(),
                    Event::Key(14) => return self.replace_note(false),
                    Event::Click(x, y) if controls::contains(crate::notes::SAVE, x, y) => {
                        self.save_dialog()
                    }
                    Event::Click(x, y) if controls::contains(crate::notes::NEW, x, y) => {
                        return self.replace_note(false);
                    }
                    Event::Click(x, y) => self.notes.click(x, y),
                    Event::Key(byte) => self.notes.key(byte),
                    Event::Edit(key) => self.notes.edit(key),
                    Event::Navigate(key) => self.notes.navigate(key),
                    Event::SelectEdit(key) => self.notes.select_edit(key),
                    Event::SelectNavigate(key) => self.notes.select_navigate(key),
                    Event::Text(command, select) => self.notes.text_command(command, select),
                    _ => {}
                }
                Command::Paint
            }
            App::Files => {
                if let Event::History(forward) = event {
                    return Command::File(self.files.travel(forward));
                }
                self.file_notice = None;
                let change = match event {
                    Event::Click(x, y) => self.files.click(x, y),
                    Event::Key(byte) => self.files.key(byte),
                    Event::Navigate(key) => self.files.navigate(key),
                    Event::Edit(key) => self.files.edit(key),
                    _ => files::Change::None,
                };
                if matches!(change, files::Change::Terminal) {
                    return self.open(App::Terminal);
                }
                match change {
                    files::Change::Copy(source) => {
                        if self.pending_copy.is_none() {
                            self.dialog = Some(crate::dialogs::Dialog::new(
                                crate::dialogs::Kind::Copy(source),
                                [0; 32],
                            ));
                        } else {
                            self.file_notice = Some("Espera pela copia em curso.");
                        }
                        Command::Paint
                    }
                    files::Change::NewNote => self.replace_note(false),
                    files::Change::Import => self.replace_note(true),
                    files::Change::Remove(name) => {
                        if self.pending_remove.is_none() {
                            self.dialog = Some(crate::dialogs::Dialog::new(
                                crate::dialogs::Kind::Remove,
                                name,
                            ));
                        } else {
                            self.file_notice = Some("Espera pela remocao.");
                        }
                        Command::Paint
                    }
                    _ => Command::File(change),
                }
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
                    Event::Edit(key) => self.help.edit(key),
                    Event::Navigate(key) => self.help.navigate(key),
                    _ => {}
                }
                Command::Paint
            }
            App::Terminal => {
                if matches!(event, Event::Click(x,y) if controls::contains(crate::transcript::button(self.session.layout()),x,y))
                {
                    return Command::Transcript;
                }
                if let Event::Navigate(key) = event {
                    return match key {
                        crate::keyboard::Navigation::PageUp => Command::TerminalScroll(1),
                        crate::keyboard::Navigation::PageDown => Command::TerminalScroll(-1),
                        _ => Command::None,
                    };
                }
                if let Event::Click(x, y) = event {
                    let row = self.session.layout().window.y + 8;
                    for (left, pages) in [(530, 1), (608, -1), (686, 0)] {
                        if controls::contains(crate::layout::Rect::new(left, row, 70, 24), x, y) {
                            return Command::TerminalScroll(pages);
                        }
                    }
                }
                if let Event::Key(byte) = event {
                    Command::TerminalByte(byte)
                } else {
                    Command::None
                }
            }
        }
    }
    pub fn capture_terminal(
        &mut self,
        desktop: &crate::desktop::Desktop,
    ) -> Result<usize, &'static str> {
        if let Err(error) = self.notes.new_tab() {
            self.notes.status = Some(error.message());
            return Err(error.message());
        }
        let lines = desktop.transcript(&mut self.notes.document.text);
        self.notes.finish_transcript();
        let _ = self.open(App::Notes);
        if lines == 0 {
            self.notes.status = Some("O Terminal nao tinha texto visivel.");
        }
        Ok(lines)
    }
    fn new_tab(&mut self) {
        if let Err(error) = self.notes.new_tab() {
            self.notes.status = Some(error.message());
        }
    }
    fn close_tab(&mut self) -> Command {
        if self.notes.pending.is_some() {
            self.notes.status = Some(crate::notebook::Refusal::Pending.message());
        } else if self.notes.dirty() {
            self.dialog = Some(crate::dialogs::Dialog::new(
                crate::dialogs::Kind::CloseTab,
                self.notes.name,
            ));
        } else if let Err(error) = self.notes.close_tab() {
            self.notes.status = Some(error.message());
        }
        Command::Paint
    }
    fn save_dialog(&mut self) {
        if self.notes.pending.is_none() {
            self.dialog = Some(crate::dialogs::Dialog::new(
                crate::dialogs::Kind::Save,
                self.notes.name,
            ));
        }
    }
    fn replace_note(&mut self, import: bool) -> Command {
        if import {
            if let Some(preview) = self.files.preview.as_ref().filter(|p| !p.loading) {
                if let Err(error) = self.notes.open_copy(&preview.data) {
                    self.file_notice = Some(error);
                    return Command::Paint;
                }
                return self.open(App::Notes);
            }
            self.file_notice = Some("Abre primeiro um ficheiro de texto completo.");
            return Command::Paint;
        }
        if self.notes.pending.is_some() {
            self.notes.status = Some("Espera pela gravacao.");
            return Command::Paint;
        }
        if self.notes.dirty() {
            self.dialog = Some(crate::dialogs::Dialog::new(
                crate::dialogs::Kind::New,
                [0; 32],
            ));
            return Command::Paint;
        }
        self.apply_replacement(import)
    }
    fn apply_replacement(&mut self, import: bool) -> Command {
        if import {
            if let Some(preview) = self.files.preview.as_ref() {
                if let Err(error) = self.notes.import(&preview.data) {
                    if let Some(dialog) = self.dialog.as_mut() {
                        dialog.error = Some(error);
                    } else {
                        self.file_notice = Some(error);
                    }
                    return Command::Paint;
                }
            } else {
                return Command::Paint;
            }
        } else {
            if self.notes.document.text.len != 0 {
                if let Err(error)=self.notes.checkpoint() {
                    self.notes.status=Some(error);
                    if let Some(d)=self.dialog.as_mut(){d.error=Some(error);}
                    return Command::Paint;
                }
            }
            self.notes.reset();
        }
        self.dialog = None;
        self.active = App::Notes;
        self.session.open(App::Notes);
        self.launcher.visit(App::Notes);
        Command::Paint
    }
    fn modal(&mut self, event: Event) -> Command {
        use crate::dialogs::{self, Kind};
        if event == Event::Key(27)
            || matches!(event,Event::Click(x,y) if controls::contains(dialogs::CANCEL,x,y))
        {
            self.dialog = None;
            return Command::Paint;
        }
        if event == Event::Key(b'\n')
            || matches!(event,Event::Click(x,y) if controls::contains(dialogs::CONFIRM,x,y))
        {
            let dialog = self.dialog.as_mut().unwrap();
            return match dialog.kind {
                Kind::Save | Kind::Copy(_) if !dialog.valid_name() => {
                    dialog.error = Some("Nome: letras, numeros, ponto, - ou _.");
                    Command::Paint
                }
                Kind::Save => Command::Save,
                Kind::Copy(source) => Command::Copy(source, dialog.name.bytes),
                Kind::Remove => Command::Remove(dialog.name.bytes),
                Kind::New => self.apply_replacement(false),
                Kind::Import => self.apply_replacement(true),
                Kind::CloseTab => {
                    self.dialog = None;
                    if let Err(error) = self.notes.close_tab() {
                        self.notes.status = Some(error.message());
                    }
                    Command::Paint
                }
            };
        }
        let dialog = self.dialog.as_mut().unwrap();
        match event {
            Event::Key(byte) => dialog.key(byte),
            Event::Edit(key) => dialog.edit(key),
            _ => {}
        }
        Command::Paint
    }
    #[inline(never)]
    pub fn preview_complete(&mut self, token:usize, data:crate::file_preview::Data)->bool {
        // Retain only metadata across completion; the preview payload has one owner.
        let valid=data.error.is_none() && data.valid();
        let total=data.total;
        let accepted=self.files.complete_preview(token,data);
        if accepted && valid {
            if let Some(p)=self.files.preview.as_ref() {
                self.fileflow.remember(crate::file_places::Place{root:self.files.root,name:p.name},total);
            }
        }
        accepted
    }
    /// Small metadata only. No service call, retry, or request payload on this stack.
    pub fn document_complete(&mut self, completion: crate::document_ops::Completion) -> bool {
        use crate::document_ops::{Kind, Outcome};
        let queued=self.fileflow.queue.matches(completion);
        if self.fileflow.queue.token==Some(completion.token) && !self.fileflow.queue.accepts(completion) {return false;}
        let accepted = match completion.kind {
            Kind::Copy(_) if self.pending_copy == Some(completion.token) => {
                self.pending_copy = None;
                self.file_notice = Some(match completion.outcome {
                    Outcome::Copied(_) => "Copia completa criada na RAM.",
                    Outcome::CopyFailed(error) => error.message(),
                    _ => "Resultado inesperado.",
                });
                true
            }
            Kind::Save => self.notes.complete(completion),
            Kind::Remove if self.pending_remove == Some(completion.token) => {
                self.pending_remove = None;
                self.file_notice = Some(match completion.outcome {
                    Outcome::Removed => "Ficheiro removido da RAM.",
                    Outcome::RemoveFailed(failure) => match failure.removal {
                        userland_rt::removal::Removal::NotRemoved => failure.error.name(),
                        _ => "Remocao incerta; atualiza a lista antes de agir.",
                    },
                    _ => "Resultado inesperado.",
                });
                true
            }
            _ => false,
        };
        if accepted {
            if queued {self.fileflow.queue.complete(completion);}
            if let Outcome::Saved(bytes)|Outcome::Copied(bytes)=completion.outcome {
                self.fileflow.remember(crate::file_places::Place{root:files::Root::Ram,name:completion.name},bytes);
            }
            self.files_invalid = true;
            self.activity.record(
                completion,
                match completion.kind {
                    Kind::Save => self
                        .notes
                        .completion_notice
                        .unwrap_or("Resultado da gravacao."),
                    Kind::Remove => self.file_notice.unwrap_or("Resultado da remocao."),
                    Kind::Copy(_) => self.file_notice.unwrap_or("Resultado da copia."),
                },
            );
        }
        accepted
    }
    pub fn refresh_after_document(&mut self) -> bool {
        if self.files_invalid
            && self.active == App::Files
            && self.files.root == files::Root::Ram
            && self.files.preview.is_none()
            && self.files.inspection.is_none()
            && self.files.places.mode == crate::file_places::Mode::Directory
        {
            self.files_invalid = false;
            true
        } else {
            false
        }
    }
    pub fn hint(&self) -> &'static [u8] {
        match self.active {
            App::Calculator => {
                b"Enter calcula. AC limpa. Historico: clica para reutilizar. Esc volta."
            }
            App::Files if self.files.preview.is_some() => {
                b"Esc volta a lista. R rele. Setas mudam de pagina."
            }
            App::Files => b"Enter le o ficheiro selecionado. R atualiza. Esc volta.",
            App::Processes => b"R atualiza. A todos. V ativos. Setas selecionam. Esc volta.",
            App::Preferences => b"Tab muda de pagina. 1 Claro. 2 Escuro. Esc volta.",
            App::Help => b"Ctrl+F pesquisa toda a ajuda. Setas percorrem resultados. Esc limpa.",
            App::Notes => b"Ctrl+R substitui. Ctrl+T novo. Ctrl+Tab alterna. Ctrl+S guarda.",
            App::Terminal => b"PageUp/PageDown: historico. Direto: saida atual. Escrever retoma.",
        }
    }
    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        if self.session.visible.is_none() {
            crate::components::base(pixels, theme, self.session.layout());
            crate::canvas::rounded(pixels,200,224,400,104,16,crate::canvas::Paint::Solid(theme.palette.paper),crate::canvas::Paint::Wallpaper(theme.wallpaper));
            controls::text(pixels, theme, 268, 260, b"A tua area de trabalho", false);
            controls::text(
                pixels,
                theme,
                224,
                290,
                b"F8 pesquisa aplicacoes. F10 mostra as vistas.",
                true,
            );
            if self.workbench.open { crate::workbench::paint(self,pixels,theme); }
            return;
        }
        crate::components::scene_with_hint(pixels, theme, self.session.layout(), self.hint());
        match self.active {
            App::Calculator => self.calculator.paint(pixels, theme),
            App::Files => self.files.paint(pixels, theme),
            App::Processes => self.monitor.paint(pixels, theme),
            App::Preferences => self.preferences.paint(pixels, theme),
            App::Help => self.help.paint(pixels, theme),
            App::Notes => {
                self.notes.paint(pixels, theme);
                if self.notes.tools.open {
                    self.notes
                        .tools
                        .paint(pixels, theme, self.notes.document.text.value());
                }
            }
            App::Terminal => {}
        }
        crate::pointer_capture::paint(self, pixels, theme);
        if self.active == App::Files {
            if let Some(notice) = self.file_notice {
                crate::canvas::rect(
                    pixels,
                    188,
                    464,
                    568,
                    36,
                    crate::canvas::Paint::Solid(theme.palette.paper),
                );
                controls::name_label(
                    pixels,
                    192,
                    474,
                    notice.as_bytes(),
                    556,
                    theme.palette.ink,
                    crate::canvas::Paint::Solid(theme.palette.paper),
                );
            }
        }
        if let Some(dialog) = self.dialog.as_ref() {
            dialog.paint(pixels, theme);
        }
        if self.workbench.open { crate::workbench::paint(self,pixels,theme); }
    }
}
