//! Provider-owned command collections, note management and stable clipboard selections.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    note_guard::{self, Seal},
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub struct State {
    pub help: bool,
    pub help_top: usize,
    pub clip: Option<u64>,
    pub preview_top: usize,
    pub note: Seal,
    pub armed: u8,
    pub armed_id: u64,
}
impl State {
    pub const fn new() -> Self {
        Self {
            help: false,
            help_top: 0,
            clip: None,
            preview_top: 0,
            note: Seal::EMPTY,
            armed: 0,
            armed_id: 0,
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(t, Tool::Clips | Tool::Documents)
}
pub fn matches(bytes: &[u8], query: &[u8]) -> bool {
    query.is_empty()
        || bytes
            .windows(query.len())
            .any(|b| b.eq_ignore_ascii_case(query))
}
pub fn clip_at(w: &Workspace, row: usize) -> Option<usize> {
    (0..w.notes.clips.len)
        .filter(|&i| matches(w.notes.clips.entries[i].value(), w.workbench.query.value()))
        .nth(row)
}
pub fn note_at(w: &Workspace, row: usize) -> Option<usize> {
    (0..4)
        .filter(|&i| {
            w.notes.notebook.live[i]
                && (matches(w.notes.tab_name(i), w.workbench.query.value())
                    || matches(note_guard::bytes(&w.notes, i), w.workbench.query.value()))
        })
        .nth(row)
}
pub(crate) fn select(w: &mut Workspace, t: Tool, row: usize) {
    w.workbench.selected = row;
    w.workbench.hub.armed = 0;
    w.workbench.hub.preview_top = 0;
    if t == Tool::Clips {
        w.workbench.hub.clip = clip_at(w, row).map(|i| w.notes.clips.ids[i]);
    } else {
        w.workbench.hub.note = note_at(w, row)
            .and_then(|i| Seal::capture(&w.notes, i).ok())
            .unwrap_or(Seal::EMPTY);
    }
}
pub fn activate(w: &mut Workspace, t: Tool) {
    let _ = w.open(crate::actions::App::Notes);
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.status = None;
    select(w, t, 0);
    if t == Tool::Clips {
        w.workbench.hub.note =
            Seal::capture(&w.notes, w.notes.notebook.active).unwrap_or(Seal::EMPTY);
    }
}
fn result(w: &mut Workspace, r: Result<(), &'static str>, ok: &'static str) {
    w.workbench.status = Some(r.err().unwrap_or(ok));
}
fn selected_clip(w: &Workspace) -> Result<usize, &'static str> {
    w.workbench
        .hub
        .clip
        .and_then(|id| w.notes.clips.index(id))
        .ok_or("Texto retirado do historico; seleciona novamente.")
}
fn selected_note(w: &Workspace) -> Result<usize, &'static str> {
    w.workbench.hub.note.check(&w.notes)?;
    Ok(w.workbench.hub.note.tab)
}
fn confirm(w: &mut Workspace, kind: u8, id: u64) -> Result<(), &'static str> {
    if w.workbench.hub.armed == kind && w.workbench.hub.armed_id == id {
        w.workbench.hub.armed = 0;
        Ok(())
    } else {
        w.workbench.hub.armed = kind;
        w.workbench.hub.armed_id = id;
        Err("Ativa novamente para confirmar; navegar cancela.")
    }
}
fn scratch_note(w: &mut Workspace) -> Result<(), &'static str> {
    crate::document::Document::validate(w.workbench.scratch.value())?;
    w.notes.new_tab().map_err(|e| e.message())?;
    w.notes.apply_bytes(w.workbench.scratch.value(), true)
}
#[inline(never)]
fn run(w: &mut Workspace, t: Tool) {
    let r = if t == Tool::Documents {
        selected_note(w).and_then(|i| w.notes.switch_tab(i).map_err(|e| e.message()))
    } else {
        selected_clip(w).and_then(|i| {
            let seal = w.workbench.hub.note;
            seal.writable(&w.notes)?;
            if seal.tab != w.notes.notebook.active {
                return Err("Abre o separador de destino antes de colar.");
            }
            w.notes.paste_clip(i)
        })
    };
    if r.is_ok() {
        w.workbench.open = false;
    }
    result(w, r, "Documento aberto.");
}
#[inline(never)]
fn action(w: &mut Workspace, t: Tool, i: usize) -> Result<(), &'static str> {
    if t == Tool::Documents {
        if i == 3 {
            w.notes.new_tab().map_err(|e| e.message())?;
            w.workbench.query.clear();
            let row = (0..4)
                .filter(|&i| w.notes.notebook.live[i])
                .position(|i| i == w.notes.notebook.active)
                .unwrap_or(0);
            select(w, t, row);
            return Ok(());
        }
        let tab = selected_note(w)?;
        match i {
            0 => {
                w.workbench.scratch.clear();
                w.workbench.scratch.insert(note_guard::bytes(&w.notes, tab));
                scratch_note(w)?;
                w.workbench.query.clear();
                let row = (0..4)
                    .filter(|&i| w.notes.notebook.live[i])
                    .position(|i| i == w.notes.notebook.active)
                    .unwrap_or(0);
                select(w, t, row);
            }
            1 => {
                w.notes.locked ^= 1 << tab;
                w.workbench.hub.armed = 0;
            }
            2 => {
                let pending = if tab == w.notes.notebook.active {
                    w.notes.pending
                } else {
                    w.notes.notebook.slots[tab].pending
                };
                if pending.is_some() {
                    return Err("Espera pela gravacao deste documento.");
                }
                confirm(w, 3, w.workbench.hub.note.label)?;
                w.notes.switch_tab(tab).map_err(|e| e.message())?;
                w.notes.close_tab().map_err(|e| e.message())?;
                select(w, t, 0);
            }
            _ => {}
        }
    } else {
        let at = selected_clip(w)?;
        let id = w.notes.clips.ids[at];
        match i {
            0 => {
                w.notes.clips.pinned[at] = !w.notes.clips.pinned[at];
                w.workbench.hub.armed = 0;
            }
            1 => {
                confirm(w, 1, id)?;
                w.notes.clips.remove(id);
                select(w, t, 0);
            }
            2 => {
                w.workbench.scratch = w.notes.clips.entries[at];
                w.notes.copy_external(w.workbench.scratch.value())?;
            }
            _ => {}
        }
    }
    Ok(())
}
pub fn catalog(w: &mut Workspace, e: Event) -> Command {
    match e {
        Event::Key(27) => w.workbench.open = false,
        Event::Key(9) => {
            w.workbench.index.cycle();
            refresh(w);
        }
        Event::Key(4) => star(w),
        Event::Key(10 | 13) => crate::workbench::execute_catalog(w),
        Event::Key(b) => {
            if w.workbench.query.key(b) {
                refresh(w);
            } else if (32..=126).contains(&b) {
                w.workbench.status = Some("Pesquisa limitada a 64 caracteres.");
            }
        }
        Event::Edit(k) => w.workbench.query.edit(k),
        Event::Navigate(k) => {
            let step = if matches!(k, Navigation::PageDown | Navigation::PageUp) {
                8
            } else {
                1
            };
            w.workbench.selected = if matches!(k, Navigation::Down | Navigation::PageDown) {
                (w.workbench.selected + step).min(w.workbench.index.len.saturating_sub(1))
            } else {
                w.workbench.selected.saturating_sub(step)
            };
            w.workbench.top = w.workbench.selected / 8 * 8;
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.open = false;
            } else if controls::contains(RUN, x, y) {
                crate::workbench::execute_catalog(w);
            } else if controls::contains(AUX, x, y) {
                star(w);
            } else if controls::contains(SECOND, x, y) {
                w.workbench.index.cycle();
                refresh(w);
            } else if (128..672).contains(&x) && (208..448).contains(&y) {
                let row = w.workbench.top + (y - 208) / 30;
                if row < w.workbench.index.len {
                    w.workbench.selected = row;
                    crate::workbench::execute_catalog(w);
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
fn refresh(w: &mut Workspace) {
    w.workbench.index.rebuild(w.workbench.query.value());
    w.workbench.selected = 0;
    w.workbench.top = 0;
    w.workbench.status = None;
}
fn star(w: &mut Workspace) {
    if let Some(id) = w.workbench.index.at(w.workbench.selected) {
        w.workbench.index.toggle(id);
        w.workbench.index.rebuild(w.workbench.query.value());
        w.workbench.selected = (0..w.workbench.index.len)
            .find(|&i| w.workbench.index.at(i) == Some(id))
            .unwrap_or(0);
        w.workbench.top = w.workbench.selected / 8 * 8;
        w.workbench.status = None;
    }
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    match e {
        Event::Key(27) => w.workbench.show(),
        Event::Key(10 | 13) => run(w, t),
        Event::Key(b) => {
            if w.workbench.query.key(b) {
                select(w, t, 0);
                w.workbench.status = None;
            } else if (32..=126).contains(&b) {
                w.workbench.status = Some("Filtro limitado a 64 caracteres.");
            }
        }
        Event::Edit(k) => w.workbench.query.edit(k),
        Event::Navigate(k) => {
            if t == Tool::Clips && matches!(k, Navigation::PageUp | Navigation::PageDown) {
                w.workbench.hub.preview_top = if k == Navigation::PageUp {
                    w.workbench.hub.preview_top.saturating_sub(6)
                } else {
                    (w.workbench.hub.preview_top + 6).min(selected_clip(w).map_or(0, |i| {
                        crate::context_help::line_count(w.notes.clips.entries[i].value(), 278)
                            .saturating_sub(6)
                    }))
                };
                w.workbench.hub.armed = 0;
            } else {
                let count = (0..4)
                    .filter(|&i| {
                        if t == Tool::Clips {
                            clip_at(w, i).is_some()
                        } else {
                            note_at(w, i).is_some()
                        }
                    })
                    .count();
                let at = if matches!(k, Navigation::Down | Navigation::PageDown) {
                    (w.workbench.selected + 1).min(count.saturating_sub(1))
                } else {
                    w.workbench.selected.saturating_sub(1)
                };
                select(w, t, at);
            }
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
            } else if controls::contains(RUN, x, y) {
                run(w, t);
            } else if controls::contains(AUX, x, y) {
                if t == Tool::Documents {
                    crate::workbench::activate(w, Tool::Recovery);
                } else {
                    let r = selected_clip(w).and_then(|i| {
                        w.workbench.scratch = w.notes.clips.entries[i];
                        scratch_note(w)
                    });
                    result(w, r, "Texto aberto numa nova nota.");
                }
            } else if controls::contains(SECOND, x, y) {
                if t == Tool::Documents {
                    select(w, t, w.workbench.selected);
                    w.workbench.status = Some("Selecao atualizada.");
                } else {
                    let r = confirm(w, 2, 0).map(|()| {
                        w.notes.clips.clear_unpinned();
                        select(w, t, 0);
                    });
                    result(w, r, "Textos livres retirados; fixados preservados.");
                }
            } else if let Some(i) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                let r = action(w, t, i);
                result(w, r, "Operacao concluida nesta sessao.");
            } else if (208..384).contains(&y)
                && (128..if t == Tool::Clips { 372 } else { 672 }).contains(&x)
            {
                let row = (y - 208) / 44;
                if (if t == Tool::Clips {
                    clip_at(w, row)
                } else {
                    note_at(w, row)
                })
                .is_some()
                {
                    select(w, t, row);
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
pub fn clip_selected(w: &Workspace) -> Option<usize> {
    selected_clip(w).ok()
}
