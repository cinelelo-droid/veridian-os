//! File workflow controller. Admission uses the existing single-operation channel.
pub use crate::productivity::{ACTIONS, AUX};
pub use crate::recent_documents::READER_NAMES;
use crate::{
    actions::App,
    buffer::Buffer,
    controls,
    desktop_events::Event,
    file_copy::Source,
    file_jobs::{self, Operation, Queue},
    file_places::Place,
    files::{self, Root},
    keyboard::Navigation,
    layout::Rect,
    note_guard,
    recent_documents::{self, Library},
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const OPEN_WITH: Rect = Rect::new(44, 338, 116, 28);
pub const LIBRARY: Rect = Rect::new(44, 382, 116, 28);
pub const PAGE: usize = 4;
pub struct Suite {
    pub recent: Library,
    pub queue: Queue,
    pub input: Buffer<24>,
    pub sources: [Option<Source>; 16],
    pub source_len: usize,
    pub marked: u16,
    pub origin: Option<Place>,
    pub total: u64,
    pub reader: usize,
    pub selected: Option<u64>,
    pub filter: u8,
    pub armed: u8,
    pub armed_id: u64,
    pub library_notice: Option<&'static str>,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            recent: Library::new(),
            queue: Queue::new(),
            input: Buffer::new(),
            sources: [None; 16],
            source_len: 0,
            marked: 0,
            origin: None,
            total: 0,
            reader: 0,
            selected: None,
            filter: 0,
            armed: 0,
            armed_id: 0,
            library_notice: None,
        }
    }
    pub fn remember(&mut self, place: Place, bytes: u64) {
        self.library_notice = self.recent.visit(place, bytes).err();
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::OpenWith | Tool::RecentDocuments | Tool::SaveAll | Tool::CopyMany | Tool::Transfers
    )
}
pub fn row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 46, 544, 42)
}
pub fn recent_at(w: &Workspace, row: usize) -> Option<recent_documents::Entry> {
    w.fileflow.recent.entries[..w.fileflow.recent.len]
        .iter()
        .flatten()
        .filter(|&&e| {
            Library::matches(e, w.workbench.query.value(), w.fileflow.filter == 1)
                && (w.fileflow.filter != 2 || e.place.root == Root::Ram)
                && (w.fileflow.filter != 3 || e.place.root == Root::Disk)
        })
        .nth(row)
        .copied()
}
pub fn count(w: &Workspace, t: Tool) -> usize {
    match t {
        Tool::OpenWith => 5,
        Tool::RecentDocuments => (0..w.fileflow.recent.len)
            .filter(|&i| recent_at(w, i).is_some())
            .count(),
        Tool::SaveAll => w.notes.notebook.count(),
        Tool::CopyMany => w.fileflow.source_len,
        Tool::Transfers => w.fileflow.queue.len,
        _ => 0,
    }
}
fn select(w: &mut Workspace, t: Tool, row: usize) {
    w.workbench.selected = row;
    w.workbench.top = row / PAGE * PAGE;
    w.fileflow.armed = 0;
    w.workbench.status = None;
    if t == Tool::RecentDocuments {
        w.fileflow.selected = recent_at(w, row).map(|e| e.id);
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
    w.fileflow.armed = 0;
    w.fileflow.filter = 0;
    w.launcher.close();
    w.session.panel = crate::session::Panel::None;
    select(w, t, 0);
    match t {
        Tool::OpenWith => {
            w.fileflow.origin = None;
            w.workbench.scratch.clear();
            if let Some(p) = w
                .files
                .preview
                .as_ref()
                .filter(|p| !p.loading && p.data.error.is_none() && p.data.valid())
            {
                w.fileflow.origin = Some(Place {
                    root: w.files.root,
                    name: p.name,
                });
                w.fileflow.total = p.data.total;
                w.workbench.scratch.insert(&p.data.bytes[..p.data.len]);
                w.fileflow.reader = w
                    .fileflow
                    .recent
                    .place(w.fileflow.origin.unwrap())
                    .map_or(recent_documents::suggested(&p.name), |e| e.reader)
                    as usize;
                select(w, t, w.fileflow.reader);
            } else {
                w.workbench.status = Some("Abre um ficheiro e espera pela leitura completa.");
            }
        }
        Tool::SaveAll => {
            w.fileflow.input.clear();
            w.fileflow.input.insert(b"notas");
        }
        Tool::CopyMany => {
            w.fileflow.input.clear();
            w.fileflow.input.insert(b"c-");
            w.fileflow.marked = 0;
            w.fileflow.source_len = 0;
            w.fileflow.sources.fill(None);
            if w.files.loading || w.files.snapshot.error.is_some() {
                w.workbench.status = Some("Espera por uma listagem valida em Ficheiros.");
                return;
            }
            for r in &w.files.snapshot.rows[..w.files.snapshot.len.min(files::MAX)] {
                if !r.directory {
                    w.fileflow.sources[w.fileflow.source_len] = Some(Source {
                        root: w.files.root,
                        name: r.name,
                        size: r.size,
                    });
                    w.fileflow.source_len += 1;
                }
            }
        }
        _ => {}
    }
}
fn status(w: &mut Workspace, r: Result<(), &'static str>, message: &'static str) -> Command {
    w.workbench.status = Some(r.err().unwrap_or(message));
    Command::Paint
}
fn confirm(w: &mut Workspace, kind: u8, id: u64) -> Result<(), &'static str> {
    if w.fileflow.armed == kind && w.fileflow.armed_id == id {
        w.fileflow.armed = 0;
        Ok(())
    } else {
        w.fileflow.armed = kind;
        w.fileflow.armed_id = id;
        Err("Ativa novamente para confirmar; navegar cancela.")
    }
}
#[inline(never)]
fn open_with(w: &mut Workspace) -> Command {
    let r = (|| {
        let origin = w
            .fileflow
            .origin
            .ok_or("Sem captura de ficheiro; abre primeiro uma origem.")?;
        let p = w
            .files
            .preview
            .as_ref()
            .ok_or("A origem mudou; volta a abrir Abrir com.")?;
        if p.loading
            || p.data.error.is_some()
            || !p.data.valid()
            || p.name != origin.name
            || w.files.root != origin.root
            || p.data.total != w.fileflow.total
            || p.data.bytes[..p.data.len] != *w.workbench.scratch.value()
        {
            return Err("A origem mudou; volta a abrir Abrir com.");
        }
        let reader = w.workbench.selected;
        if reader >= READER_NAMES.len() {
            return Err("Leitor indisponivel.");
        }
        if reader == 4 {
            w.files.preview.as_mut().unwrap().hex = true;
            let _ = w.open(App::Files);
            return Ok(());
        }
        // open_copy validates all bytes and capacity before creating a new tab.
        w.notes.open_copy(&p.data)?;
        let _ = w.open(App::Notes);
        match reader {
            1 => crate::workbench::activate(w, Tool::Preview),
            2 => crate::workbench::activate(w, Tool::Table),
            3 => crate::workbench::activate(w, Tool::Json),
            _ => {}
        }
        // A parse diagnostic belongs to the new copy; never overwrite the previous document.
        Ok(())
    })();
    if r.is_err() {
        status(w, r, "")
    } else {
        Command::Paint
    }
}
fn open_recent(w: &mut Workspace) -> Command {
    let entry = w
        .fileflow
        .selected
        .and_then(|id| w.fileflow.recent.find(id))
        .and_then(|i| w.fileflow.recent.entries[i]);
    if let Some(e) = entry {
        let _ = w.open(App::Files);
        Command::File(files::Change::ReadAt(e.place))
    } else {
        status(w, Err("Documento retirado; seleciona novamente."), "")
    }
}
fn toggle(w: &mut Workspace) -> Result<(), &'static str> {
    let i = w.workbench.selected;
    if i >= w.fileflow.source_len {
        return Err("Sem ficheiro selecionado.");
    }
    let bit = 1u16 << i;
    if w.fileflow.marked & bit == 0 && w.fileflow.marked.count_ones() >= 4 {
        return Err("Fila de copia: maximo de quatro ficheiros.");
    }
    w.fileflow.marked ^= bit;
    Ok(())
}
#[inline(never)]
fn action(w: &mut Workspace, t: Tool, i: usize) -> Command {
    if t == Tool::OpenWith {
        return match i {
            0 => {
                select(w, t, (w.workbench.selected + 1) % 5);
                Command::Paint
            }
            1 => {
                activate(w, Tool::RecentDocuments);
                Command::Paint
            }
            2 => {
                let _ = w.open(App::Files);
                Command::Paint
            }
            _ => open_with(w),
        };
    }
    if t == Tool::SaveAll || t == Tool::CopyMany {
        if i == 1 {
            activate(w, Tool::Transfers);
            return Command::Paint;
        }
        if i == 2 {
            if t == Tool::CopyMany {
                w.fileflow.marked = 0;
            } else {
                w.fileflow.input.clear();
            }
            return Command::Paint;
        }
        if i == 0 && t == Tool::CopyMany {
            let r = toggle(w);
            return status(w, r, "Selecao atualizada.");
        }
        let r = if t == Tool::SaveAll {
            file_jobs::plan_notes(&mut w.fileflow.queue, &w.notes, w.fileflow.input.value())
        } else {
            file_jobs::plan_copies(
                &mut w.fileflow.queue,
                &w.fileflow.sources,
                w.fileflow.marked,
                w.fileflow.input.value(),
            )
        };
        if r.is_ok() {
            activate(w, Tool::Transfers);
        }
        return status(w, r, "Plano pronto. Iniciar confirma a gravacao na RAM.");
    }
    if t == Tool::RecentDocuments {
        if i < 2 {
            w.fileflow.armed = 0;
        }
        let id = w.fileflow.selected;
        let r = match i {
            0 => id
                .ok_or("Seleciona um documento.")
                .and_then(|id| w.fileflow.recent.pin(id)),
            1 => id
                .ok_or("Seleciona um documento.")
                .and_then(|id| w.fileflow.recent.reader(id)),
            2 => id.ok_or("Seleciona um documento.").and_then(|id| {
                confirm(w, 1, id)?;
                w.fileflow.recent.remove(id)?;
                select(w, t, 0);
                Ok(())
            }),
            _ => {
                let generation = w.fileflow.recent.generation;
                confirm(w, 2, generation).map(|()| {
                    w.fileflow.recent.clear_unpinned();
                    select(w, t, 0);
                })
            }
        };
        return status(
            w,
            r,
            "Biblioteca atualizada; os ficheiros foram preservados.",
        );
    }
    if t == Tool::Transfers {
        w.workbench.status = None;
        if i == 0 {
            w.fileflow.armed = 0;
            w.fileflow.queue.resume();
            return Command::Jobs;
        }
        if i == 1 {
            w.fileflow.armed = 0;
            w.fileflow.queue.pause();
            return Command::Paint;
        }
        let generation = w.fileflow.queue.generation;
        let r = if i == 2 {
            confirm(w, 3, generation).map(|()| w.fileflow.queue.cancel())
        } else if w.fileflow.queue.token.is_some() {
            Err("Espera pela operacao admitida antes de limpar.")
        } else if w.fileflow.queue.items[..w.fileflow.queue.len]
            .iter()
            .any(|j| j.state == file_jobs::State::Waiting)
        {
            Err("Cancela ou termina os trabalhos por iniciar.")
        } else {
            confirm(w, 4, generation).map(|()| {
                w.fileflow.queue.begin();
                w.fileflow.queue.status = Some("Historico limpo; ficheiros preservados.");
            })
        };
        return status(w, r, "Estado da fila atualizado.");
    }
    Command::Paint
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    match e {
        Event::Key(27) => w.workbench.show(),
        Event::Key(10 | 13) => {
            return match t {
                Tool::OpenWith => open_with(w),
                Tool::RecentDocuments => open_recent(w),
                Tool::Transfers => action(w, t, 0),
                _ => action(w, t, 3),
            };
        }
        Event::Key(9) if t == Tool::RecentDocuments => {
            w.fileflow.filter = (w.fileflow.filter + 1) % 4;
            select(w, t, 0);
        }
        Event::Key(9) if t == Tool::OpenWith => select(w, t, (w.workbench.selected + 1) % 5),
        Event::Key(32) if t == Tool::CopyMany => {
            let r = toggle(w);
            return status(w, r, "Selecao atualizada.");
        }
        Event::Key(b) if t == Tool::SaveAll || t == Tool::CopyMany => {
            w.fileflow.armed = 0;
            if !w.fileflow.input.key(b) && (32..=126).contains(&b) {
                w.workbench.status = Some("Prefixo demasiado longo.");
            }
        }
        Event::Key(b) if t == Tool::RecentDocuments => {
            if w.workbench.query.key(b) {
                select(w, t, 0);
            }
        }
        Event::Edit(k) => {
            if t == Tool::SaveAll || t == Tool::CopyMany {
                w.fileflow.input.edit(k);
            } else if t == Tool::RecentDocuments {
                w.workbench.query.edit(k);
            }
        }
        Event::Navigate(k) => {
            let count = count(w, t);
            let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
                PAGE
            } else {
                1
            };
            let row = if matches!(k, Navigation::Up | Navigation::PageUp) {
                w.workbench.selected.saturating_sub(step)
            } else {
                (w.workbench.selected + step).min(count.saturating_sub(1))
            };
            select(w, t, row);
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
                return Command::Paint;
            }
            if controls::contains(RUN, x, y) {
                return match t {
                    Tool::OpenWith => open_with(w),
                    Tool::RecentDocuments => open_recent(w),
                    Tool::Transfers => action(w, t, 0),
                    _ => action(w, t, 3),
                };
            }
            if controls::contains(AUX, x, y) {
                activate(w, Tool::RecentDocuments);
                return Command::Paint;
            }
            if controls::contains(SECOND, x, y) {
                activate(w, Tool::Transfers);
                return Command::Paint;
            }
            for i in 0..4 {
                if controls::contains(ACTIONS[i], x, y) {
                    return action(w, t, i);
                }
            }
            for i in 0..PAGE {
                if controls::contains(row(i), x, y) {
                    let at = w.workbench.top + i;
                    if at < count(w, t) {
                        select(w, t, at);
                    }
                    break;
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
/// Runs on the provider, outside paint; the worker still owns all service I/O.
#[inline(never)]
pub fn drive(w: &mut Workspace, channel: &crate::document_ops::Channel) -> bool {
    let Some(i) = w.fileflow.queue.pending() else {
        return false;
    };
    let item = w.fileflow.queue.items[i];
    let admission = match item.operation {
        Operation::Save(seal) => {
            let r = seal.check(&w.notes).and_then(|()| {
                if file_jobs::pending(&w.notes, seal.tab).is_none() {
                    Ok(())
                } else {
                    Err("A nota ja tem uma gravacao pendente.")
                }
            });
            if let Err(e) = r {
                w.fileflow.queue.refuse(i, e);
                return false;
            }
            channel.submit(
                item.kind(),
                item.destination,
                seal.revision,
                note_guard::bytes(&w.notes, seal.tab),
            )
        }
        Operation::Copy(_) => channel.submit(item.kind(), item.destination, 0, &[]),
    };
    let Ok(token) = admission else {
        w.fileflow.queue.active = false;
        w.fileflow.queue.status = Some("Servico ocupado; Continuar pede nova admissao explicita.");
        return false;
    };
    match item.operation {
        Operation::Save(s) => {
            if s.tab == w.notes.notebook.active {
                w.notes.pending = Some(token);
                w.notes.status = Some("A guardar uma copia na RAM...");
            } else {
                let d = &mut w.notes.notebook.slots[s.tab];
                d.pending = Some(token);
                d.status = Some("A guardar uma copia na RAM...");
            }
        }
        Operation::Copy(_) => {
            w.pending_copy = Some(token);
            w.file_notice = Some("A copiar para a RAM...");
        }
    }
    w.fileflow.queue.submitted(i, token);
    true
}
