//! Structured editing controller. Plans are sealed to a note identity and revision.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    actions::App,
    block_edit::{self, Op, Range},
    buffer::Buffer,
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    note_guard::{self, Seal},
    workbench::{BACK, FIELD, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const VALUE: Rect = Rect::new(128, 202, 544, 30);
pub const PAGE: usize = 3;
pub fn row(i: usize) -> Rect {
    Rect::new(128, 240 + i * 48, 544, 44)
}
pub struct Suite {
    pub source: Seal,
    pub captured: Range,
    pub cursor: usize,
    pub result: Range,
    pub ready: bool,
    pub analyzed: bool,
    pub input: Buffer<64>,
    pub value: Buffer<64>,
    pub option: usize,
    pub field: bool,
    pub scan: crate::delimiter_scan::Scan,
    pub marks: crate::note_marks::Marks,
    pub selected: Option<u64>,
    pub armed: u8,
    pub armed_id: u64,
    pub applied: usize,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            source: Seal::EMPTY,
            captured: Range { start: 0, end: 0 },
            cursor: 0,
            result: Range { start: 0, end: 0 },
            ready: false,
            analyzed: false,
            input: Buffer::new(),
            value: Buffer::new(),
            option: 0,
            field: false,
            scan: crate::delimiter_scan::Scan::new(),
            marks: crate::note_marks::Marks::new(),
            selected: None,
            armed: 0,
            armed_id: 0,
            applied: 0,
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Indent | Tool::LineArrange | Tool::Comments | Tool::Delimiters | Tool::NoteMarks
    )
}
pub fn transforming(t: Tool) -> bool {
    matches!(t, Tool::Indent | Tool::LineArrange | Tool::Comments)
}
pub fn options(t: Tool) -> &'static [&'static [u8]] {
    match t {
        Tool::Indent => &[
            b"Acrescentar 2 espacos",
            b"Acrescentar 4 espacos",
            b"Retirar ate 2 espacos",
            b"Retirar ate 4 espacos",
        ],
        Tool::LineArrange => &[
            b"Mover bloco para cima",
            b"Mover bloco para baixo",
            b"Juntar linhas com espacos",
            b"Cortar na posicao do cursor",
        ],
        Tool::Comments => &[b"Alternar #", b"Alternar //", b"Alternar --"],
        Tool::Delimiters => &[b"Aspas duplas (JSON)", b"Aspas e comentarios (codigo)"],
        _ => &[],
    }
}
pub fn count(w: &Workspace, t: Tool) -> usize {
    if t == Tool::NoteMarks {
        w.editing.marks.len
    } else if t == Tool::Delimiters {
        if w.editing.analyzed {
            w.editing.scan.count()
        } else {
            0
        }
    } else {
        options(t).len()
    }
}
fn select(w: &mut Workspace, t: Tool, at: usize) {
    let count = count(w, t);
    w.workbench.selected = at.min(count.saturating_sub(1));
    w.workbench.top = w.workbench.selected / PAGE * PAGE;
    w.editing.selected = if t == Tool::NoteMarks {
        w.editing.marks.entries[w.workbench.selected].map(|m| m.id)
    } else {
        None
    };
    w.editing.armed = 0;
    w.workbench.status = None;
    if transforming(t) {
        w.editing.option = w.workbench.selected;
        w.editing.ready = false;
    }
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    let _ = w.open(App::Notes);
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.status = None;
    w.workbench.hub.help = false;
    w.editing.input.clear();
    w.editing.value.clear();
    w.editing.ready = false;
    w.editing.analyzed = false;
    w.editing.option = 0;
    w.editing.field = false;
    w.editing.source = Seal::capture(&w.notes, w.notes.notebook.active).unwrap_or(Seal::EMPTY);
    let (a, z) = w
        .notes
        .selection()
        .unwrap_or((w.notes.document.text.cursor, w.notes.document.text.cursor));
    w.editing.captured = block_edit::scope(w.notes.document.text.value(), a, z)
        .unwrap_or(Range { start: 0, end: 0 });
    w.editing.cursor = w.notes.document.text.cursor;
    if t == Tool::NoteMarks {
        w.editing.input.insert(b"Leitura");
    }
    select(w, t, 0);
}
fn checked_source(s: Seal, n: &crate::notes::Notes) -> Result<(), &'static str> {
    if s.label == u64::MAX || s.revision == u64::MAX {
        return Err("Identidades de notas esgotadas.");
    }
    s.check(n)
}
fn confirm(w: &mut Workspace, kind: u8, id: u64) -> Result<(), &'static str> {
    if w.editing.armed == kind && w.editing.armed_id == id {
        w.editing.armed = 0;
        Ok(())
    } else {
        w.editing.armed = kind;
        w.editing.armed_id = id;
        Err("Repete a acao para confirmar.")
    }
}
#[inline(never)]
pub fn prepare(w: &mut Workspace, t: Tool) -> Result<(), &'static str> {
    w.editing.ready = false;
    checked_source(w.editing.source, &w.notes)?;
    let b = note_guard::bytes(&w.notes, w.editing.source.tab);
    let r = if w.editing.input.len == 0 {
        w.editing.captured
    } else {
        let (a, z) = block_edit::fields(w.editing.input.value())?;
        block_edit::lines(b, a, z)?
    };
    let op = match (t, w.editing.option) {
        (Tool::Indent, 0) => Op::Indent(2),
        (Tool::Indent, 1) => Op::Indent(4),
        (Tool::Indent, 2) => Op::Outdent(2),
        (Tool::Indent, 3) => Op::Outdent(4),
        (Tool::LineArrange, 0) => Op::Up,
        (Tool::LineArrange, 1) => Op::Down,
        (Tool::LineArrange, 2) => Op::Join,
        (Tool::LineArrange, 3) => Op::Split(w.editing.cursor),
        (Tool::Comments, i) => Op::Comment(i),
        _ => return Err("Operacao indisponivel."),
    };
    w.editing.result = block_edit::prepare(b, r, op, &mut w.workbench.scratch)?;
    w.editing.ready = true;
    w.workbench.status = Some("Previa pronta; Aplicar confirma uma etapa de desfazer.");
    Ok(())
}
#[inline(never)]
pub fn apply(w: &mut Workspace) -> Result<(), &'static str> {
    if !w.editing.ready {
        return Err("Prepara primeiro a previa.");
    }
    let source = w.editing.source;
    checked_source(source, &w.notes)?;
    source.writable(&w.notes)?;
    if source.tab != w.notes.notebook.active {
        return Err("Abre a nota de origem antes de aplicar.");
    }
    if w.notes.document.text.value() == w.workbench.scratch.value() {
        return Err("A previa nao altera o texto.");
    }
    w.notes.apply_bytes(w.workbench.scratch.value(), true)?;
    let r = w.editing.result;
    w.notes.document.text.cursor = r.end.min(w.notes.document.text.len);
    w.notes.anchor = (r.start != r.end).then_some(r.start);
    w.notes.document.sync_cursor();
    w.notes.history.sync(&w.notes.document, w.notes.revision);
    w.editing.ready = false;
    w.editing.applied = w.editing.applied.saturating_add(1);
    w.workbench.open = false;
    Ok(())
}
fn jump(w: &mut Workspace, source: Seal, offset: usize) -> Result<(), &'static str> {
    checked_source(source, &w.notes)?;
    if offset > note_guard::bytes(&w.notes, source.tab).len() {
        return Err("Posicao indisponivel.");
    }
    w.notes.switch_tab(source.tab).map_err(|e| e.message())?;
    w.notes.anchor = None;
    w.notes.document.text.cursor = offset;
    w.notes.document.sync_cursor();
    w.workbench.open = false;
    let _ = w.open(App::Notes);
    Ok(())
}
fn mark(w: &mut Workspace, replace: Option<u64>) -> Result<(), &'static str> {
    let source = Seal::capture(&w.notes, w.notes.notebook.active)?;
    let at = if w.editing.value.len == 0 {
        w.notes.document.text.cursor
    } else {
        let (row, col) = block_edit::fields(w.editing.value.value())?;
        block_edit::position(w.notes.document.text.value(), row, col)?
    };
    if let Some(id) = replace {
        confirm(w, 2, id)?;
    }
    let id = w
        .editing
        .marks
        .save(&w.notes, w.editing.input.value(), source, at, replace)?;
    w.editing.selected = Some(id);
    w.workbench.status = Some("Marcador guardado nesta revisao da nota.");
    Ok(())
}
#[inline(never)]
pub fn action(w: &mut Workspace, t: Tool, a: usize) -> Result<(), &'static str> {
    if transforming(t) {
        return match a {
            0 => prepare(w, t),
            1 => apply(w),
            2 => {
                w.editing.ready = false;
                w.workbench.scratch.clear();
                w.workbench.status = Some("Previa retirada; origem conservada.");
                Ok(())
            }
            _ => {
                activate(w, t);
                Ok(())
            }
        };
    }
    if t == Tool::Delimiters {
        match a {
            0 => {
                w.editing.analyzed = false;
                checked_source(w.editing.source, &w.notes)?;
                crate::delimiter_scan::scan(
                    note_guard::bytes(&w.notes, w.editing.source.tab),
                    w.editing.option == 1,
                    &mut w.editing.scan,
                );
                w.editing.analyzed = true;
                select(w, t, 0);
                w.workbench.status = Some(w.editing.scan.error.map_or(
                    "Delimitadores equilibrados; nao valida a linguagem.",
                    |(_, s)| s,
                ));
            }
            1 | 2 => {
                if !w.editing.analyzed {
                    return Err("Analisa primeiro a nota.");
                }
                let at = w
                    .editing
                    .scan
                    .at(w.workbench.selected, a == 2)
                    .ok_or("Sem delimitador para abrir.")?;
                jump(w, w.editing.source, at)?;
            }
            _ => {
                w.editing.option ^= 1;
                w.editing.analyzed = false;
                w.editing.scan.len = 0;
                w.editing.scan.error = None;
                w.workbench.status = Some("Modo alterado; volta a analisar.");
            }
        }
        return Ok(());
    }
    match a {
        0 => mark(w, None)?,
        1 => {
            let m = *w
                .editing
                .marks
                .by_id(w.editing.selected.ok_or("Escolhe um marcador.")?)
                .ok_or("Marcador retirado.")?;
            jump(w, m.source, m.offset)?;
        }
        2 => {
            let id = w.editing.selected.ok_or("Escolhe um marcador.")?;
            confirm(w, 1, id)?;
            w.editing.marks.remove(id)?;
            w.editing.selected = None;
            w.workbench.status = Some("Marcador retirado.");
        }
        _ => mark(w, Some(w.editing.selected.ok_or("Escolhe um marcador.")?))?,
    }
    Ok(())
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    let r = match e {
        Event::Key(27) => {
            w.workbench.show();
            Ok(())
        }
        Event::Key(10 | 13) => action(w, t, 1),
        Event::Key(9) => {
            w.editing.field = !w.editing.field;
            w.editing.armed = 0;
            Ok(())
        }
        Event::Navigate(k) => {
            let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
                PAGE
            } else {
                1
            };
            let at = if matches!(k, Navigation::Up | Navigation::PageUp) {
                w.workbench.selected.saturating_sub(step)
            } else {
                w.workbench.selected + step
            };
            select(w, t, at);
            Ok(())
        }
        Event::Edit(k) => {
            if t == Tool::NoteMarks && w.editing.field {
                w.editing.value.edit(k)
            } else {
                w.editing.input.edit(k)
            }
            Ok(())
        }
        Event::Key(b) => {
            if t == Tool::NoteMarks && w.editing.field {
                w.editing.value.key(b);
            } else {
                w.editing.input.key(b);
            }
            w.editing.armed = 0;
            w.editing.ready = false;
            w.workbench.status = None;
            Ok(())
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
                Ok(())
            } else if controls::contains(RUN, x, y) {
                action(w, t, 1)
            } else if controls::contains(AUX, x, y) {
                w.editing.input.clear();
                w.editing.value.clear();
                w.editing.ready = false;
                w.editing.armed = 0;
                Ok(())
            } else if controls::contains(SECOND, x, y) {
                activate(w, t);
                Ok(())
            } else if controls::contains(VALUE, x, y) && t == Tool::NoteMarks {
                w.editing.field = true;
                Ok(())
            } else if controls::contains(FIELD, x, y) {
                w.editing.field = false;
                Ok(())
            } else if let Some(a) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, a)
            } else {
                if let Some(v) = (0..PAGE).find(|v| controls::contains(row(*v), x, y)) {
                    if w.workbench.top + v < count(w, t) {
                        select(w, t, w.workbench.top + v);
                    }
                }
                Ok(())
            }
        }
        _ => Ok(()),
    };
    if let Err(s) = r {
        w.workbench.status = Some(s);
    }
    Command::Paint
}
