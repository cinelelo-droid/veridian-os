//! Controller for five desktop settings surfaces. Only the provider owns this state.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    buffer::Buffer,
    controls,
    desktop_events::Event,
    desktop_style::{self, Style},
    keyboard::Navigation,
    layout::Rect,
    note_guard::Seal,
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const MENU: Rect = Rect::new(436, 0, 56, 27);
pub const PAGE: usize = 4;
pub fn row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 40, 544, 36)
}
pub const ROLES: [&[u8]; 4] = [b"Fundo", b"Texto", b"Realce", b"Texto secundario"];
pub const WALL_ROLES: [&[u8]; 4] = [b"Topo", b"Base", b"Luz azul", b"Luz quente"];
pub const CONTROL_NAMES: [&[u8]; 7] = [
    b"Tema claro / escuro",
    b"Cor de realce",
    b"Alto contraste",
    b"Cursor destacado",
    b"Silenciar avisos",
    b"Proximo fundo",
    b"Tema personalizado",
];
pub struct Suite {
    pub live: Style,
    pub draft: Style,
    pub previous: Option<Style>,
    pub revision: u64,
    pub input: Buffer<6>,
    pub wall_role: usize,
    pub imported: Option<Style>,
    pub source: Option<Seal>,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            live: Style::new(),
            draft: Style::new(),
            previous: None,
            revision: 0,
            input: Buffer::new(),
            wall_role: 0,
            imported: None,
            source: None,
        }
    }
    pub fn apply(&mut self, style: Style) -> Result<(), &'static str> {
        style.validate()?;
        if style == self.live {
            self.draft = style;
            return Ok(());
        }
        let next = self
            .revision
            .checked_add(1)
            .filter(|n| *n <= (u64::MAX >> 2))
            .ok_or("Identidades de personalizacao esgotadas.")?;
        self.previous = Some(self.live);
        self.live = style;
        self.draft = style;
        self.revision = next;
        Ok(())
    }
    pub fn revert(&mut self) -> Result<(), &'static str> {
        self.apply(
            self.previous
                .ok_or("Sem personalizacao anterior para repor.")?,
        )
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Wallpaper
            | Tool::Dock
            | Tool::ThemeEditor
            | Tool::ControlCentre
            | Tool::StyleExchange
    )
}
pub fn count(t: Tool) -> usize {
    match t {
        Tool::Wallpaper | Tool::Dock | Tool::ControlCentre => 7,
        Tool::ThemeEditor | Tool::StyleExchange => 4,
        _ => 0,
    }
}
fn load(w: &mut Workspace, t: Tool) {
    let s = &mut w.personal;
    let value = if t == Tool::ThemeEditor {
        s.draft.colours[w.workbench.selected.min(3)]
    } else {
        s.draft.wall_colours[s.wall_role]
    };
    s.input.clear();
    s.input.insert(&desktop_style::hex_text(value));
}
fn select(w: &mut Workspace, t: Tool, i: usize) {
    w.workbench.selected = i.min(count(t).saturating_sub(1));
    w.workbench.top = w.workbench.selected / PAGE * PAGE;
    w.workbench.status = None;
    if t == Tool::ThemeEditor {
        load(w, t);
    }
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.hub.help = false;
    w.workbench.hub.help_top = 0;
    w.launcher.close();
    w.session.panel = crate::session::Panel::None;
    select(
        w,
        t,
        if t == Tool::Wallpaper {
            w.personal.draft.wallpaper as usize
        } else {
            0
        },
    );
    load(w, t);
}
fn save_colour(w: &mut Workspace, t: Tool) -> Result<(), &'static str> {
    let c = desktop_style::hex(w.personal.input.value())?;
    if t == Tool::ThemeEditor {
        w.personal.draft.colours[w.workbench.selected.min(3)] = c;
    } else {
        w.personal.draft.wall_colours[w.personal.wall_role] = c;
        w.personal.draft.wallpaper = 6;
    }
    Ok(())
}
pub fn validate_note(w: &mut Workspace) -> Result<(), &'static str> {
    // Invalidate a previous candidate even when the next parse fails.
    w.personal.imported = None;
    w.personal.source = None;
    let seal = Seal::capture(&w.notes, w.notes.notebook.active)?;
    let s = crate::style_exchange::parse(w.notes.document.text.value())?;
    w.personal.imported = Some(s);
    w.personal.source = Some(seal);
    Ok(())
}
pub fn apply_import(w: &mut Workspace) -> Result<(), &'static str> {
    let source = w
        .personal
        .source
        .ok_or("Valida primeiro uma nota de configuracao.")?;
    source.check(&w.notes)?;
    w.personal
        .apply(w.personal.imported.ok_or("Sem configuracao validada.")?)?;
    w.personal.source = None;
    w.personal.imported = None;
    Ok(())
}
pub fn export_note(w: &mut Workspace) -> Result<(), &'static str> {
    if w.notes.notebook.count() >= 4 {
        return Err("Caderno cheio; liberta um separador antes de exportar.");
    }
    crate::style_exchange::export(w.personal.live, &mut w.workbench.scratch)?;
    crate::document::Document::validate(w.workbench.scratch.value())?;
    w.notes.new_tab().map_err(|e| e.message())?;
    w.notes.apply_bytes(w.workbench.scratch.value(), true)
}
fn control(w: &mut Workspace) -> Result<Command, &'static str> {
    match w.workbench.selected {
        0 => {
            return Ok(Command::Theme(
                (w.preferences.theme_index + 1) % crate::theme::THEMES.len(),
            ));
        }
        1 => w.preferences.accent = (w.preferences.accent + 1) % crate::appearance::COUNT as u8,
        2 => w.preferences.access.contrast = !w.preferences.access.contrast,
        3 => w.preferences.access.caret = !w.preferences.access.caret,
        4 => {
            w.activity.quiet = !w.activity.quiet;
            if w.activity.quiet {
                w.activity.toast = None;
            }
        }
        5 => {
            let mut s = w.personal.live;
            s.wallpaper = (s.wallpaper + 1) % 7;
            w.personal.apply(s)?;
        }
        6 => {
            let mut s = w.personal.live;
            s.custom_theme = !s.custom_theme;
            w.personal.apply(s)?;
        }
        _ => return Err("Controlo indisponivel."),
    }
    Ok(Command::Paint)
}
#[inline(never)]
pub fn action(w: &mut Workspace, t: Tool, a: usize) -> Result<Command, &'static str> {
    let i = w.workbench.selected;
    match t {
        Tool::Wallpaper => match a {
            0 => w.personal.draft.wallpaper = i as u8,
            1 => save_colour(w, t)?,
            2 => {
                w.personal.wall_role = (w.personal.wall_role + 1) % 4;
                load(w, t);
            }
            3 => w.personal.draft.wallpaper = 0,
            _ => {}
        },
        Tool::Dock => match a {
            0 => w.personal.draft.dock.toggle(i)?,
            1 | 2 => {
                let next = w.personal.draft.dock.move_by(i, a == 2)?;
                select(w, t, next);
            }
            3 => w.personal.draft.dock = desktop_style::Dock::new(),
            _ => {}
        },
        Tool::ThemeEditor => match a {
            0 => save_colour(w, t)?,
            1 => w.personal.draft.custom_theme = true,
            2 => w.personal.draft.custom_theme = false,
            3 => {
                w.personal.draft.colours = Style::new().colours;
                load(w, t);
            }
            _ => {}
        },
        Tool::ControlCentre => {
            activate(
                w,
                [
                    Tool::Wallpaper,
                    Tool::Dock,
                    Tool::ThemeEditor,
                    Tool::StyleExchange,
                ][a.min(3)],
            );
            return Ok(Command::Paint);
        }
        Tool::StyleExchange => match a {
            0 => {
                export_note(w)?;
                w.workbench.status = Some("Configuracao atual exportada numa nova nota.");
            }
            1 => {
                validate_note(w)?;
                w.workbench.status = Some("Nota validada; reve a captura antes de aplicar.");
            }
            2 => {
                apply_import(w)?;
                w.workbench.status = Some("Configuracao importada e aplicada.");
            }
            3 => {
                w.personal.imported = None;
                w.personal.source = None;
            }
            _ => {}
        },
        _ => {}
    }
    Ok(Command::Paint)
}
fn run(w: &mut Workspace, t: Tool) -> Result<Command, &'static str> {
    if t == Tool::ControlCentre {
        return control(w);
    }
    if t == Tool::StyleExchange {
        return action(w, t, if w.personal.imported.is_some() { 2 } else { 1 });
    }
    w.personal.apply(w.personal.draft)?;
    w.workbench.status = Some("Personalizacao aplicada nesta sessao.");
    Ok(Command::Paint)
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    let result = match e {
        Event::Key(27) => {
            w.workbench.show();
            Ok(Command::Paint)
        }
        Event::Key(b'\n' | b'\r') => run(w, t),
        Event::Key(b' ') if t == Tool::Dock => action(w, t, 0),
        Event::Key(b' ') if t == Tool::ControlCentre => control(w),
        Event::Key(b'\t') if t == Tool::Wallpaper => action(w, t, 2),
        Event::Key(b'\t') => {
            select(w, t, (w.workbench.selected + 1) % count(t));
            Ok(Command::Paint)
        }
        Event::Navigate(k) => {
            let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
                PAGE
            } else {
                1
            };
            let next = if matches!(k, Navigation::Up | Navigation::PageUp) {
                w.workbench.selected.saturating_sub(step)
            } else {
                w.workbench.selected.saturating_add(step)
            };
            select(w, t, next);
            Ok(Command::Paint)
        }
        Event::Edit(k) if matches!(t, Tool::Wallpaper | Tool::ThemeEditor) => {
            w.personal.input.edit(k);
            w.workbench.status = None;
            Ok(Command::Paint)
        }
        Event::Key(b) if matches!(t, Tool::Wallpaper | Tool::ThemeEditor) => {
            w.personal.input.key(b);
            w.workbench.status = None;
            Ok(Command::Paint)
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
                Ok(Command::Paint)
            } else if controls::contains(RUN, x, y) {
                run(w, t)
            } else if controls::contains(SECOND, x, y) {
                w.personal.revert().map(|_| {
                    load(w, t);
                    w.workbench.status = Some("Personalizacao anterior reposta.");
                    Command::Paint
                })
            } else if controls::contains(AUX, x, y) {
                w.personal.draft = w.personal.live;
                load(w, t);
                w.workbench.status = Some("Rascunho reposto a partir do ambiente atual.");
                Ok(Command::Paint)
            } else if let Some(a) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                w.workbench.status = None;
                action(w, t, a)
            } else {
                if let Some(v) = (0..PAGE).find(|v| controls::contains(row(*v), x, y)) {
                    let at = w.workbench.top + v;
                    if at < count(t) {
                        select(w, t, at);
                    }
                }
                Ok(Command::Paint)
            }
        }
        _ => Ok(Command::Paint),
    };
    match result {
        Ok(c) => c,
        Err(e) => {
            w.workbench.status = Some(e);
            Command::Paint
        }
    }
}
