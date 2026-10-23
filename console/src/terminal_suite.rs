//! Provider-owned terminal workflows. Effects receive the resident desktop explicitly.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    buffer::Buffer,
    controls,
    desktop::Desktop,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    terminal_memory::{Commands, Entry, Marks},
    terminal_reader::{self, Capture},
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const VALUE: Rect = Rect::new(128, 202, 544, 30);
pub const PAGE: usize = 3;
pub fn row(i: usize, saved: bool) -> Rect {
    Rect::new(128, if saved { 240 } else { 208 } + i * 48, 544, 44)
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Refresh,
    CaptureNote,
    Mark,
    Jump,
    Stage,
    RemoveHistory,
    ClearHistory,
}
pub struct Suite {
    pub history: Commands,
    pub saved: Commands,
    pub marks: Marks,
    pub input: Buffer<64>,
    pub value: Buffer<64>,
    pub selected: Option<u64>,
    pub editing: Option<u64>,
    pub pending: Option<Effect>,
    pub capture: Option<Capture>,
    pub previews: [Buffer<64>; 8],
    pub available: [bool; 8],
    pub total: usize,
    pub ready: bool,
    pub field: bool,
    pub armed: u8,
    pub armed_id: u64,
    pub staged: usize,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            history: Commands::new(),
            saved: Commands::new(),
            marks: Marks::new(),
            input: Buffer::new(),
            value: Buffer::new(),
            selected: None,
            editing: None,
            pending: None,
            capture: None,
            previews: [Buffer::new(); 8],
            available: [false; 8],
            total: 0,
            ready: false,
            field: false,
            armed: 0,
            armed_id: 0,
            staged: 0,
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::CommandHistory
            | Tool::SavedCommands
            | Tool::CommandComposer
            | Tool::TerminalCapture
            | Tool::TerminalMarks
    )
}
pub fn entry(w: &Workspace, t: Tool, at: usize) -> Option<&Entry> {
    let book = if t == Tool::CommandHistory {
        &w.term.history
    } else {
        &w.term.saved
    };
    book.rows[..book.len]
        .iter()
        .flatten()
        .filter(|e| {
            t != Tool::CommandHistory
                || w.term
                    .input
                    .value()
                    .split(u8::is_ascii_whitespace)
                    .filter(|b| !b.is_empty())
                    .all(|q| {
                        e.command
                            .value()
                            .windows(q.len())
                            .any(|b| b.eq_ignore_ascii_case(q))
                    })
        })
        .nth(at)
}
pub fn count(w: &Workspace, t: Tool) -> usize {
    match t {
        Tool::CommandHistory | Tool::SavedCommands => {
            (0..8).filter(|i| entry(w, t, *i).is_some()).count()
        }
        Tool::CommandComposer => 6,
        Tool::TerminalMarks => w.term.marks.len,
        _ => 0,
    }
}
fn select(w: &mut Workspace, t: Tool, at: usize) {
    w.workbench.selected = at.min(count(w, t).saturating_sub(1));
    w.workbench.top = w.workbench.selected / PAGE * PAGE;
    w.term.selected = if t == Tool::TerminalMarks {
        w.term
            .marks
            .rows
            .get(w.workbench.selected)
            .and_then(|m| m.map(|m| m.id))
    } else {
        entry(w, t, w.workbench.selected).map(|e| e.id)
    };
    w.term.armed = 0;
    if t == Tool::CommandComposer {
        w.term.ready = false;
    }
    w.workbench.status = None;
}
#[inline(never)]
pub fn sync(w: &mut Workspace, d: &Desktop) {
    w.term.history = d.commands;
    w.term.total = d.terminal_rows();
    for i in 0..8 {
        w.term.previews[i].clear();
        w.term.available[i] = false;
        if let Some(m) = w.term.marks.rows[i] {
            if let Some(at) = d.history.locate(m.row) {
                if let Some(line) = d.terminal_line(at) {
                    let n = line
                        .iter()
                        .rposition(|b| *b != b' ')
                        .map_or(0, |p| p + 1)
                        .min(64);
                    w.term.previews[i].insert(&line[..n]);
                    w.term.available[i] = true;
                }
            }
        }
    }
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.status = None;
    w.workbench.hub.help = false;
    w.workbench.hub.help_top = 0;
    w.launcher.close();
    w.session.panel = crate::session::Panel::None;
    w.term.input.clear();
    w.term.value.clear();
    w.term.ready = false;
    w.term.field = false;
    w.term.editing = None;
    w.term.pending = None;
    if t == Tool::TerminalCapture {
        w.term.capture = None;
        w.term.pending = Some(Effect::Refresh);
    }
    if t == Tool::TerminalMarks {
        w.term.input.insert(b"Leitura");
    }
    select(w, t, 0);
}
fn effect(w: &mut Workspace, e: Effect) -> Command {
    w.term.pending = Some(e);
    Command::TerminalWork
}
fn selected_command(w: &Workspace, t: Tool) -> Result<&Entry, &'static str> {
    let book = if t == Tool::CommandHistory {
        &w.term.history
    } else {
        &w.term.saved
    };
    book.by_id(w.term.selected.ok_or("Escolhe um comando.")?)
        .ok_or("O comando foi retirado; escolhe novamente.")
}
fn prepared(w: &Workspace) -> Result<(), &'static str> {
    if w.term.ready {
        Ok(())
    } else {
        Err("Prepara primeiro o comando.")
    }
}
fn save_prepared(w: &mut Workspace) -> Result<(), &'static str> {
    prepared(w)?;
    let n = w.term.value.len.min(24);
    w.term
        .saved
        .save(&w.term.value.value()[..n], w.term.value.value(), None)?;
    Ok(())
}
fn confirm(w: &mut Workspace, kind: u8, id: u64) -> Result<(), &'static str> {
    if w.term.armed == kind && w.term.armed_id == id {
        w.term.armed = 0;
        Ok(())
    } else {
        w.term.armed = kind;
        w.term.armed_id = id;
        Err("Repete a acao para confirmar.")
    }
}
#[inline(never)]
pub fn action(w: &mut Workspace, t: Tool, a: usize) -> Result<Command, &'static str> {
    match t {
        Tool::CommandHistory => match a {
            0 => {
                w.term.value = selected_command(w, t)?.command;
                return Ok(effect(w, Effect::Stage));
            }
            1 => {
                let command = selected_command(w, t)?.command;
                w.term.saved.save(
                    &command.value()[..command.len.min(24)],
                    command.value(),
                    None,
                )?;
                w.workbench.status = Some("Comando guardado na biblioteca.");
            }
            2 => {
                let id = w.term.selected.ok_or("Escolhe um comando.")?;
                confirm(w, 1, id)?;
                return Ok(effect(w, Effect::RemoveHistory));
            }
            3 => {
                confirm(w, 2, 0)?;
                return Ok(effect(w, Effect::ClearHistory));
            }
            _ => {}
        },
        Tool::SavedCommands => match a {
            0 => {
                if let Some(id) = w.term.editing {
                    confirm(w, 3, id)?;
                }
                let id = w.term.saved.save(
                    w.term.input.value(),
                    w.term.value.value(),
                    w.term.editing,
                )?;
                w.term.selected = Some(id);
                w.term.editing = Some(id);
                w.workbench.status = Some("Comando guardado.");
            }
            1 => {
                let e = selected_command(w, t)?;
                let (name, command, id) = (e.name, e.command, e.id);
                w.term.input.clear();
                w.term.input.insert(name.value());
                w.term.value = command;
                w.term.editing = Some(id);
                w.term.field = false;
            }
            2 => {
                let id = w.term.selected.ok_or("Escolhe um comando.")?;
                confirm(w, 4, id)?;
                w.term.saved.remove(id)?;
                w.term.editing = None;
                w.term.selected = None;
            }
            3 => {
                w.term.value = selected_command(w, t)?.command;
                return Ok(effect(w, Effect::Stage));
            }
            _ => {}
        },
        Tool::CommandComposer => match a {
            0 => {
                terminal_reader::compose(
                    w.workbench.selected,
                    w.term.input.value(),
                    &mut w.term.value,
                )?;
                w.term.ready = true;
                w.workbench.status = Some("Preparado; enviar ao Terminal nao inclui Enter.");
            }
            1 => {
                w.term.input.clear();
                w.term.ready = false;
            }
            2 => save_prepared(w)?,
            3 => {
                prepared(w)?;
                if w.notes.notebook.count() == 4 {
                    return Err("Caderno cheio.");
                }
                w.notes.new_tab().map_err(|e| e.message())?;
                w.notes.apply_bytes(w.term.value.value(), true)?;
            }
            _ => {}
        },
        Tool::TerminalCapture => {
            return Ok(effect(
                w,
                match a {
                    0 => Effect::Refresh,
                    1 => Effect::CaptureNote,
                    2 => Effect::Mark,
                    _ => {
                        w.term.capture = None;
                        w.workbench.scratch.clear();
                        return Ok(Command::Paint);
                    }
                },
            ));
        }
        Tool::TerminalMarks => match a {
            0 => return Ok(effect(w, Effect::Jump)),
            1 => {
                w.term.capture = None;
                return Ok(effect(w, Effect::Mark));
            }
            2 => {
                let id = w.term.selected.ok_or("Escolhe um marcador.")?;
                confirm(w, 5, id)?;
                w.term.marks.remove(id)?;
                w.term.selected = None;
            }
            3 => return Ok(effect(w, Effect::Refresh)),
            _ => {}
        },
        _ => {}
    }
    Ok(Command::Paint)
}
#[inline(never)]
pub fn perform(
    w: &mut Workspace,
    d: &mut Desktop,
    stage: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<(), &'static str> {
    let Some(e) = w.term.pending.take() else {
        return Ok(());
    };
    match e {
        Effect::Refresh => {
            if w.workbench.mode == Mode::Tool(Tool::TerminalMarks) {
                sync(w, d);
                return Ok(());
            }
            w.term.capture = None;
            let total = d.terminal_rows();
            let (a, z) = if w.term.input.len == 0 {
                (total.saturating_sub(3), total)
            } else {
                terminal_reader::range(w.term.input.value(), total)?
            };
            let c = terminal_reader::capture(d, a, z, &mut w.workbench.scratch)?;
            w.term.capture = Some(c);
            w.workbench.status = Some("Captura pronta; Nova nota conserva esta revisao.");
        }
        Effect::CaptureNote => {
            let c = w.term.capture.ok_or("Atualiza primeiro a captura.")?;
            if !terminal_reader::fresh(c, d) {
                return Err("A saida mudou; atualiza a captura.");
            }
            if w.notes.notebook.count() == 4 {
                return Err("Caderno cheio; captura mantida.");
            }
            w.notes.new_tab().map_err(|e| e.message())?;
            w.notes.apply_bytes(w.workbench.scratch.value(), true)?;
            w.workbench.status = Some("Captura copiada para uma nova nota.");
        }
        Effect::Mark => {
            let row = if let Some(c) = w.term.capture {
                if !terminal_reader::fresh(c, d) {
                    return Err("A saida mudou; atualiza a captura.");
                }
                c.first
            } else {
                d.terminal_token(d.history.len - d.history.offset)
                    .ok_or("Linha indisponivel.")?
            };
            let name = if w.workbench.mode == Mode::Tool(Tool::TerminalMarks) {
                w.term.input.value()
            } else {
                b"Captura"
            };
            w.term.marks.add(name, row)?;
            w.term.selected = w.term.marks.rows[w.term.marks.len - 1].map(|m| m.id);
            w.workbench.status = Some("Marcador criado para esta linha.");
        }
        Effect::Jump => {
            let m = w.term.marks.rows[..w.term.marks.len]
                .iter()
                .flatten()
                .find(|m| Some(m.id) == w.term.selected)
                .ok_or("Marcador retirado; escolhe novamente.")?;
            d.terminal_jump(m.row)?;
            w.workbench.open = false;
            w.open(crate::actions::App::Terminal);
        }
        Effect::Stage => {
            if !crate::terminal_memory::valid_command(w.term.value.value()) {
                return Err("Comando invalido.");
            }
            if !d.terminal_empty_prompt() {
                return Err("Terminal ocupado, com texto ou a consultar historico.");
            }
            if !stage(w.term.value.value()) {
                return Err("Entrada pendente; comando nao enviado.");
            }
            w.term.staged = w.term.staged.saturating_add(1);
            w.workbench.open = false;
            w.open(crate::actions::App::Terminal);
        }
        Effect::RemoveHistory => d
            .commands
            .remove(w.term.selected.ok_or("Escolhe um comando.")?)?,
        Effect::ClearHistory => d.commands.clear(),
    }
    Ok(())
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    let result = match e {
        Event::Key(27) => {
            w.workbench.show();
            Ok(Command::Paint)
        }
        Event::Key(b'\n' | b'\r') => {
            if t == Tool::CommandComposer {
                prepared(w).map(|_| effect(w, Effect::Stage))
            } else {
                action(
                    w,
                    t,
                    if t == Tool::TerminalCapture {
                        1
                    } else if t == Tool::SavedCommands {
                        3
                    } else {
                        0
                    },
                )
            }
        }
        Event::Key(b'\t') => {
            w.term.field = !w.term.field;
            w.term.armed = 0;
            Ok(Command::Paint)
        }
        Event::Navigate(k) => {
            let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
                PAGE
            } else {
                1
            };
            let n = if matches!(k, Navigation::Up | Navigation::PageUp) {
                w.workbench.selected.saturating_sub(step)
            } else {
                w.workbench.selected + step
            };
            select(w, t, n);
            Ok(Command::Paint)
        }
        Event::Edit(k) => {
            if t == Tool::SavedCommands && w.term.field {
                w.term.value.edit(k)
            } else {
                w.term.input.edit(k)
            }
            Ok(Command::Paint)
        }
        Event::Key(b) => {
            if t == Tool::SavedCommands && w.term.field {
                w.term.value.key(b);
            } else {
                w.term.input.key(b);
            }
            w.term.armed = 0;
            if t == Tool::CommandComposer {
                w.term.ready = false;
            }
            if t == Tool::TerminalCapture {
                w.term.capture = None;
            }
            if t == Tool::CommandHistory {
                select(w, t, 0);
            }
            Ok(Command::Paint)
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
                Ok(Command::Paint)
            } else if controls::contains(RUN, x, y) {
                return handle(w, t, Event::Key(10));
            } else if controls::contains(AUX, x, y) {
                w.term.editing = None;
                w.term.input.clear();
                w.term.value.clear();
                w.term.ready = false;
                Ok(Command::Paint)
            } else if controls::contains(SECOND, x, y) {
                activate(w, Tool::SavedCommands);
                Ok(Command::Paint)
            } else if controls::contains(VALUE, x, y) && t == Tool::SavedCommands {
                w.term.field = true;
                Ok(Command::Paint)
            } else if controls::contains(crate::workbench::FIELD, x, y) {
                w.term.field = false;
                Ok(Command::Paint)
            } else if let Some(a) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, a)
            } else {
                if let Some(v) =
                    (0..PAGE).find(|v| controls::contains(row(*v, t == Tool::SavedCommands), x, y))
                {
                    let at = w.workbench.top + v;
                    if at < count(w, t) {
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
