//! Event adapter for five native tools. Pure models own drafts; the provider owns effects.
use crate::{
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    workbench::{BACK, FIELD, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const VALUE: Rect = Rect::new(128, 216, 544, 30);
pub const AUX: Rect = Rect::new(262, 466, 124, 28);
pub const ACTIONS: [Rect; 4] = [
    Rect::new(128, 410, 124, 28),
    Rect::new(262, 410, 124, 28),
    Rect::new(394, 410, 144, 28),
    Rect::new(548, 410, 124, 28),
];
pub fn row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 30, 544, 28)
}
pub struct Suite {
    pub tasks: crate::task_board::Board,
    pub json: crate::json_tree::Explorer,
    pub merge: crate::note_merge::Merge,
    pub replace: crate::notebook_replace::Replace,
    pub preset: crate::desktop_preset::Exchange,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            tasks: crate::task_board::Board::new(),
            json: crate::json_tree::Explorer::new(),
            merge: crate::note_merge::Merge::new(),
            replace: crate::notebook_replace::Replace::new(),
            preset: crate::desktop_preset::Exchange::new(),
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Tasks | Tool::Json | Tool::Merge | Tool::Replace | Tool::Preset
    )
}
fn outcome(w: &mut Workspace, r: Result<(), &'static str>, ok: &'static str) {
    w.workbench.status = Some(r.err().unwrap_or(ok));
}
fn next_reference(w: &Workspace) -> Option<usize> {
    (1..=4)
        .map(|d| (w.productivity.merge.other + d) % 4)
        .find(|&i| i != w.notes.notebook.active && w.notes.notebook.live[i])
}
pub fn activate(w: &mut Workspace, t: Tool) {
    if t != Tool::Preset {
        let _ = w.open(crate::actions::App::Notes);
    }
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.top = 0;
    w.workbench.selected = 0;
    let r = match t {
        Tool::Tasks => w.productivity.tasks.load(&w.notes),
        Tool::Json => w.productivity.json.load(&w.notes),
        Tool::Merge => {
            w.productivity.merge.ready = false;
            let other = next_reference(w);
            other
                .ok_or("Abre outra nota para comparar.")
                .and_then(|i| w.productivity.merge.load(&w.notes, i))
        }
        Tool::Replace => {
            w.productivity.replace.ready = false;
            Ok(())
        }
        Tool::Preset => {
            w.productivity.preset.preset = None;
            let mut text = crate::buffer::Buffer::new();
            let r = crate::desktop_preset::export(w, &mut text);
            if r.is_err() {
                text.clear();
            }
            w.productivity.preset.text = text;
            r
        }
        _ => Ok(()),
    };
    w.workbench.status = r.err();
}
fn apply(w: &mut Workspace, t: Tool) -> Command {
    let r = match t {
        Tool::Tasks => w.productivity.tasks.apply(&mut w.notes),
        Tool::Json => w.productivity.json.apply(&mut w.notes),
        Tool::Merge => w.productivity.merge.apply(&mut w.notes),
        Tool::Replace => w.productivity.replace.apply(&mut w.notes),
        Tool::Preset => {
            if let Some(p) = w.productivity.preset.preset.take() {
                let r = crate::desktop_preset::apply(&p, w);
                w.productivity.preset.preset = Some(p);
                match r {
                    Ok(theme) => {
                        w.workbench.status =
                            Some("Configuracao importada; vistas e documentos preservados.");
                        return Command::Theme(theme);
                    }
                    Err(e) => Err(e),
                }
            } else {
                Err("Le primeiro uma configuracao valida da nota atual.")
            }
        }
        _ => Ok(()),
    };
    outcome(
        w,
        r,
        "Alteracoes aplicadas; Ctrl+Z desfaz em cada nota alterada.",
    );
    Command::Paint
}
fn action(w: &mut Workspace, t: Tool, i: usize) {
    if t == Tool::Tasks && w.productivity.tasks.editing {
        w.workbench.status = Some("Confirma ou cancela o titulo em edicao.");
        return;
    }
    let r = match t {
        Tool::Tasks => match i {
            0 => w.productivity.tasks.toggle(),
            1 => w.productivity.tasks.begin(),
            2 => w.productivity.tasks.remove(),
            _ => {
                let b = &mut w.productivity.tasks;
                b.filter = (b.filter + 1) % 3;
                b.selected = 0;
                Ok(())
            }
        },
        Tool::Json => match i {
            0 => w.productivity.json.format(true),
            1 => w.productivity.json.format(false),
            2 => {
                let j = &w.productivity.json;
                if !j.ready {
                    Err("Carrega primeiro JSON valido.")
                } else {
                    w.notes.copy_external(if j.preview {
                        j.output.value()
                    } else {
                        j.value(j.selected)
                    })
                }
            }
            _ => {
                let r = w.productivity.json.reveal(&mut w.notes);
                if r.is_ok() {
                    w.workbench.open = false;
                }
                r
            }
        },
        Tool::Merge => match i {
            0 => w.productivity.merge.accept(),
            1 => {
                let m = &mut w.productivity.merge;
                if !m.ready || m.len == 0 {
                    Err("Nao existe diferenca selecionada.")
                } else {
                    m.detail = !m.detail;
                    m.top = 0;
                    Ok(())
                }
            }
            _ => Ok(()),
        },
        Tool::Replace => {
            let r = &mut w.productivity.replace;
            r.case_sensitive = !r.case_sensitive;
            r.ready = false;
            Ok(())
        }
        Tool::Preset => match i {
            0 => {
                let mut text = crate::buffer::Buffer::new();
                let r = crate::desktop_preset::export(w, &mut text);
                if r.is_err() {
                    text.clear();
                }
                w.productivity.preset.text = text;
                w.productivity.preset.preset = None;
                r
            }
            1 => {
                w.productivity.preset.preset = None;
                match crate::desktop_preset::parse(w.notes.document.text.value()) {
                    Ok(p) => {
                        w.productivity.preset.preset = Some(p);
                        Ok(())
                    }
                    Err(e) => Err(e),
                }
            }
            2 => {
                if w.productivity.preset.text.len == 0 {
                    Err("Exporta primeiro uma configuracao valida.")
                } else {
                    w.notes.copy_external(w.productivity.preset.text.value())
                }
            }
            _ => {
                if w.productivity.preset.text.len == 0 {
                    Err("Exporta primeiro a configuracao.")
                } else {
                    match w.notes.new_tab() {
                        Err(e) => Err(e.message()),
                        Ok(()) => w
                            .notes
                            .apply_bytes(w.productivity.preset.text.value(), true),
                    }
                }
            }
        },
        _ => Ok(()),
    };
    outcome(
        w,
        r,
        match t {
            Tool::Json => "Operacao preparada; formatar nao altera a nota.",
            Tool::Merge => "Diferenca integrada no rascunho; aplica quando estiver pronto.",
            Tool::Preset => "Configuracao preparada; Guardar nas Notas usa apenas RAM.",
            _ => "Rascunho atualizado; a nota ainda nao foi alterada.",
        },
    );
}
fn reload(w: &mut Workspace, t: Tool) {
    let r = match t {
        Tool::Tasks => w.productivity.tasks.load(&w.notes),
        Tool::Json => w.productivity.json.load(&w.notes),
        Tool::Merge => {
            w.productivity.merge.ready = false;
            next_reference(w)
                .ok_or("Abre outra nota para comparar.")
                .and_then(|i| w.productivity.merge.load(&w.notes, i))
        }
        Tool::Replace => w.productivity.replace.plan(&w.notes),
        Tool::Preset => {
            action(w, t, 1);
            return;
        }
        _ => Ok(()),
    };
    outcome(w, r, "Pre-visualizacao preparada; origem preservada.");
}
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    if t == Tool::Tasks && w.productivity.tasks.editing && matches!(e, Event::Navigate(_)) {
        w.workbench.status = Some("Confirma ou cancela o titulo em edicao.");
        return Command::Paint;
    }
    match e {
        Event::Key(27) => {
            if t == Tool::Tasks && w.productivity.tasks.editing {
                w.productivity.tasks.editing = false;
                w.productivity.tasks.input.clear();
            } else {
                w.workbench.mode = Mode::Catalog;
                w.workbench.selected = 0;
                w.workbench.top = 0;
                w.workbench.query.clear();
            }
            w.workbench.status = None;
        }
        Event::Key(19) => return apply(w, t),
        Event::Key(15) => reload(w, t),
        Event::Key(9) if t == Tool::Replace => {
            w.productivity.replace.value_focus = !w.productivity.replace.value_focus
        }
        Event::Key(10 | 13) => match t {
            Tool::Tasks => {
                let b = &mut w.productivity.tasks;
                let r = b.commit(!b.editing);
                outcome(w, r, "Tarefa guardada no rascunho.");
            }
            Tool::Replace => reload(w, t),
            _ => return apply(w, t),
        },
        Event::Key(b) if t == Tool::Tasks => {
            if !w.productivity.tasks.input.key(b) && matches!(b, 32..=126) {
                w.workbench.status = Some("Titulo: maximo de 128 bytes.");
            }
        }
        Event::Key(b) if t == Tool::Replace => {
            let r = &mut w.productivity.replace;
            r.ready = false;
            let changed = if r.value_focus {
                r.value.key(b)
            } else {
                r.query.key(b)
            };
            if !changed && matches!(b, 32..=126) {
                w.workbench.status = Some("Limite do campo atingido.");
            }
        }
        Event::Edit(key) if t == Tool::Tasks => w.productivity.tasks.input.edit(key),
        Event::Edit(key) if t == Tool::Replace => {
            let r = &mut w.productivity.replace;
            if r.value_focus {
                r.value.edit(key)
            } else {
                r.query.edit(key)
            }
        }
        Event::Navigate(n) => {
            if t == Tool::Merge && w.productivity.merge.detail {
                let m = &mut w.productivity.merge;
                let h = m.hunks[m.selected];
                let count = m.target.bytes[h.a..h.end_a]
                    .split(|&b| b == b'\n')
                    .count()
                    .max(
                        m.reference.bytes[h.b..h.end_b]
                            .split(|&b| b == b'\n')
                            .count(),
                    );
                m.top = if matches!(n, Navigation::Up | Navigation::PageUp) {
                    m.top.saturating_sub(6)
                } else {
                    (m.top + 6).min(count.saturating_sub(1))
                };
                return Command::Paint;
            }
            if t == Tool::Json && w.productivity.json.preview {
                let j = &mut w.productivity.json;
                let count = j.output.value().split(|&b| b == b'\n').count();
                j.top = if matches!(n, Navigation::Up | Navigation::PageUp) {
                    j.top.saturating_sub(6)
                } else {
                    (j.top + 6).min(count.saturating_sub(1))
                };
                return Command::Paint;
            }
            let (selected, count) = match t {
                Tool::Tasks => {
                    let count = w.productivity.tasks.visible();
                    (&mut w.productivity.tasks.selected, count)
                }
                Tool::Json => (&mut w.productivity.json.selected, w.productivity.json.len),
                Tool::Merge => (&mut w.productivity.merge.selected, w.productivity.merge.len),
                _ => return Command::Paint,
            };
            let step = if matches!(n, Navigation::PageUp | Navigation::PageDown) {
                6
            } else {
                1
            };
            *selected = match n {
                Navigation::Up | Navigation::PageUp => selected.saturating_sub(step),
                _ => selected.saturating_add(step).min(count.saturating_sub(1)),
            };
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                return handle(w, t, Event::Key(27));
            }
            if controls::contains(RUN, x, y) {
                return apply(w, t);
            }
            if controls::contains(SECOND, x, y) {
                reload(w, t);
                return Command::Paint;
            }
            if t == Tool::Json && controls::contains(AUX, x, y) {
                w.productivity.json.preview =
                    !w.productivity.json.preview && w.productivity.json.formatted;
                return Command::Paint;
            }
            if t == Tool::Tasks && controls::contains(AUX, x, y) {
                let r = w.productivity.tasks.commit(true);
                outcome(w, r, "Tarefa adicionada ao rascunho.");
                return Command::Paint;
            }
            for (i, area) in ACTIONS.iter().enumerate() {
                if controls::contains(*area, x, y) {
                    action(w, t, i);
                    return Command::Paint;
                }
            }
            if t == Tool::Replace {
                if controls::contains(FIELD, x, y) {
                    w.productivity.replace.value_focus = false;
                }
                if controls::contains(VALUE, x, y) {
                    w.productivity.replace.value_focus = true;
                }
            }
            if t == Tool::Tasks && w.productivity.tasks.editing {
                return Command::Paint;
            }
            if t == Tool::Merge && w.productivity.merge.detail {
                return Command::Paint;
            }
            if t == Tool::Json && w.productivity.json.preview {
                return Command::Paint;
            }
            let (selected, count) = match t {
                Tool::Tasks => {
                    let count = w.productivity.tasks.visible();
                    (&mut w.productivity.tasks.selected, count)
                }
                Tool::Json => (&mut w.productivity.json.selected, w.productivity.json.len),
                Tool::Merge => (&mut w.productivity.merge.selected, w.productivity.merge.len),
                _ => return Command::Paint,
            };
            let top = (*selected / 6) * 6;
            for r in 0..6 {
                if controls::contains(row(r), x, y) && top + r < count {
                    *selected = top + r;
                    break;
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
pub fn paint(
    w: &Workspace,
    t: Tool,
    p: &mut dyn crate::canvas::Pixels,
    theme: &crate::theme::Theme,
) {
    crate::productivity_view::paint(w, t, p, theme);
}
