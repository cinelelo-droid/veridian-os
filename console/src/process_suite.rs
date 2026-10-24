//! Process diagnostic workflows. Only the existing refresh intent reaches the worker.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    actions::App,
    buffer::Buffer,
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    process_compare as cmp,
    process_journal::Journal,
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const PAGE: usize = 3;
pub fn row(i: usize) -> Rect {
    Rect::new(128, 240 + i * 48, 544, 44)
}
pub struct Suite {
    pub journal: Journal,
    pub input: Buffer<64>,
    pub selected: Option<u64>,
    pub detail: bool,
    pub filter: u8,
    pub compared: Option<(u64, u64)>,
    pub planned: Option<u64>,
    pub scope: usize,
    pub page: usize,
    pub armed: u8,
    pub armed_id: u64,
    pub armed_generation: u64,
    pub error: Option<&'static str>,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            journal: Journal::new(),
            input: Buffer::new(),
            selected: None,
            detail: false,
            filter: 0,
            compared: None,
            planned: None,
            scope: 0,
            page: 0,
            armed: 0,
            armed_id: 0,
            armed_generation: 0,
            error: None,
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::ProcessInspect
            | Tool::ProcessCompare
            | Tool::ProcessWatch
            | Tool::ProcessEvents
            | Tool::ProcessReport
    )
}
#[inline(never)]
pub fn accept(w: &mut Workspace) {
    if w.monitor.loading {
        return;
    }
    if let Some(e) = w.monitor.error {
        w.process.error = Some(e);
        return;
    }
    match w.process.journal.observe(&w.monitor.data) {
        Ok(changed) => {
            w.process.error = None;
            if changed {
                w.process.planned = None;
                w.process.compared = None;
                w.process.armed = 0;
            }
        }
        Err(e) => w.process.error = Some(e),
    }
}
pub fn process_at(w: &Workspace, at: usize) -> Option<&userland_rt::process_snapshot::Row> {
    let s = &w.process;
    journal_rows(s)
        .filter(|r| {
            cmp::matches(r.pid, &r.name, s.input.value())
                && (s.filter == 0 || s.filter == 1 && r.live() || s.filter == 2 && !r.live())
        })
        .nth(at)
}
fn journal_rows(s: &Suite) -> impl Iterator<Item = &userland_rt::process_snapshot::Row> {
    s.journal.last.rows[..s.journal.last.len]
        .iter()
        .filter(|_| s.journal.ready)
}
pub fn compared(w: &Workspace) -> bool {
    let s = &w.process;
    s.journal.base_ready
        && s.journal.ready
        && s.compared == Some((s.journal.base.observed_us, s.journal.last.observed_us))
}
pub fn delta_at(w: &Workspace, at: usize) -> Option<cmp::Delta> {
    if !compared(w) {
        return None;
    }
    let s = &w.process;
    (0..40)
        .filter_map(|n| cmp::nth(&s.journal.base, &s.journal.last, n))
        .filter(|d| cmp::matches(d.pid, &d.name, s.input.value()))
        .nth(at)
}
pub fn watch_at(w: &Workspace, at: usize) -> Option<&crate::process_journal::Watch> {
    let s = &w.process;
    s.journal.watches[..s.journal.watch_len]
        .iter()
        .flatten()
        .filter(|v| cmp::matches(v.pid, &v.name, s.input.value()))
        .nth(at)
}
pub fn event_at(w: &Workspace, at: usize) -> Option<&crate::process_journal::Event> {
    let s = &w.process;
    s.journal.events[..s.journal.event_len]
        .iter()
        .flatten()
        .filter(|v| cmp::matches(v.delta.pid, &v.delta.name, s.input.value()))
        .nth(at)
}
pub fn count(w: &Workspace, t: Tool) -> usize {
    match t {
        Tool::ProcessInspect => (0..20).filter(|i| process_at(w, *i).is_some()).count(),
        Tool::ProcessCompare => (0..40).filter(|i| delta_at(w, *i).is_some()).count(),
        Tool::ProcessWatch => (0..8).filter(|i| watch_at(w, *i).is_some()).count(),
        Tool::ProcessEvents => (0..16).filter(|i| event_at(w, *i).is_some()).count(),
        Tool::ProcessReport => 4,
        _ => 0,
    }
}
pub fn report_pages(w: &Workspace) -> usize {
    match w.process.scope {
        1 => journal_rows(&w.process)
            .filter(|r| cmp::matches(r.pid, &r.name, w.process.input.value()))
            .count()
            .div_ceil(PAGE)
            .max(1),
        3 => w.process.journal.events[..w.process.journal.event_len]
            .iter()
            .flatten()
            .filter(|e| cmp::matches(e.delta.pid, &e.delta.name, w.process.input.value()))
            .count()
            .div_ceil(PAGE)
            .max(1),
        _ => 1,
    }
}
fn select(w: &mut Workspace, t: Tool, at: usize) {
    let at = at.min(count(w, t).saturating_sub(1));
    w.workbench.selected = at;
    w.workbench.top = at / PAGE * PAGE;
    w.process.selected = match t {
        Tool::ProcessInspect => process_at(w, at).map(|r| r.pid),
        Tool::ProcessCompare => delta_at(w, at).map(|r| r.pid),
        Tool::ProcessWatch => watch_at(w, at).map(|r| r.id),
        Tool::ProcessEvents => event_at(w, at).map(|r| r.sequence),
        _ => None,
    };
    w.process.armed = 0;
    w.process.detail = false;
    w.workbench.status = None;
    if t == Tool::ProcessReport {
        w.process.scope = at;
        w.process.page = 0;
        w.process.planned = None;
    }
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    let _ = w.open(App::Processes);
    accept(w);
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.query.clear();
    w.workbench.status = None;
    w.workbench.hub.help = false;
    w.process.input.clear();
    w.process.detail = false;
    w.process.filter = 0;
    w.process.planned = None;
    w.process.scope = 0;
    w.process.page = 0;
    select(w, t, 0);
}
fn ready(w: &Workspace) -> Result<(), &'static str> {
    if w.process.journal.ready {
        Ok(())
    } else {
        Err("Atualiza primeiro os processos.")
    }
}
fn confirm(w: &mut Workspace, kind: u8, id: u64) -> Result<(), &'static str> {
    let s = &mut w.process;
    if s.armed == kind && s.armed_id == id && s.armed_generation == s.journal.generation {
        s.armed = 0;
        Ok(())
    } else {
        s.armed = kind;
        s.armed_id = id;
        s.armed_generation = s.journal.generation;
        Err("Repete a acao nesta revisao para confirmar.")
    }
}
fn target(w: &mut Workspace, pid: u64, name: [u8; 32]) -> Result<(), &'static str> {
    let r = cmp::by_pid(&w.process.journal.last, pid)
        .filter(|_| w.process.journal.ready)
        .ok_or("PID ausente na ultima captura.")?;
    if r.name != name {
        return Err("A identidade do PID mudou.");
    }
    activate(w, Tool::ProcessInspect);
    w.process.selected = Some(pid);
    w.process.detail = true;
    Ok(())
}
#[inline(never)]
pub fn plan(w: &mut Workspace) -> Result<(), &'static str> {
    w.process.planned = None;
    let generation = crate::process_report::prepare(
        &w.process.journal,
        w.process.scope,
        w.process.input.value(),
        w.process.page,
        &mut w.workbench.scratch,
    )?;
    w.process.planned = Some(generation);
    w.workbench.status = Some("Relatorio pronto; Nova nota conserva esta revisao.");
    Ok(())
}
#[inline(never)]
pub fn export(w: &mut Workspace) -> Result<(), &'static str> {
    let generation = w.process.planned.ok_or("Prepara primeiro o relatorio.")?;
    if generation != w.process.journal.generation {
        return Err("A observacao mudou; prepara novamente.");
    }
    if w.notes.notebook.count() == 4 {
        return Err("Caderno cheio; relatorio conservado.");
    }
    if w.notes.notebook.next_label == u64::MAX {
        return Err("Identidades de notas esgotadas.");
    }
    w.notes.new_tab().map_err(|e| e.message())?;
    w.notes.apply_bytes(w.workbench.scratch.value(), true)?;
    w.workbench.status = Some("Relatorio copiado para uma nova nota.");
    Ok(())
}
#[inline(never)]
pub fn action(w: &mut Workspace, t: Tool, a: usize) -> Result<Command, &'static str> {
    let refresh = t == Tool::ProcessInspect && a == 0
        || t == Tool::ProcessWatch && a == 2
        || t == Tool::ProcessEvents && a == 0;
    if refresh {
        w.process.error = None;
        w.process.armed = 0;
        return Ok(Command::RefreshMonitor);
    }
    if t == Tool::ProcessInspect {
        match a {
            1 => {
                let pid = w.process.selected.ok_or("Escolhe um PID.")?;
                let id = w.process.journal.add_watch(pid)?;
                activate(w, Tool::ProcessWatch);
                w.process.selected = Some(id);
                w.workbench.status = Some("PID adicionado ao acompanhamento.");
            }
            2 => {
                w.process.filter = (w.process.filter + 1) % 3;
                select(w, t, 0);
            }
            _ => {
                let pid = w.process.selected.ok_or("Escolhe um PID.")?;
                cmp::by_pid(&w.process.journal.last, pid).ok_or("PID ja nao esta na captura.")?;
                w.process.detail = !w.process.detail;
            }
        }
    } else if t == Tool::ProcessCompare {
        match a {
            0 => {
                ready(w)?;
                if w.process.journal.base_ready {
                    confirm(w, 1, w.process.journal.base.observed_us)?;
                }
                w.process.journal.pin()?;
                w.process.compared = None;
                w.process.planned = None;
                w.workbench.status = Some("Captura de referencia fixada.");
            }
            1 => {
                ready(w)?;
                if !w.process.journal.base_ready {
                    return Err("Fixa primeiro uma captura de referencia.");
                }
                w.process.compared = Some((
                    w.process.journal.base.observed_us,
                    w.process.journal.last.observed_us,
                ));
                select(w, t, 0);
                w.workbench.status = Some("Comparacao pronta entre as duas capturas.");
            }
            2 => activate(w, Tool::ProcessWatch),
            _ => {
                confirm(w, 2, 0)?;
                w.process.journal.clear_base()?;
                w.process.compared = None;
                w.process.planned = None;
                w.workbench.status = Some("Referencia retirada; observacao atual conservada.");
            }
        }
    } else if t == Tool::ProcessWatch {
        let id = w.process.selected;
        match a {
            0 => {
                w.process
                    .journal
                    .acknowledge(Some(id.ok_or("Escolhe uma referencia.")?))?;
                w.workbench.status = Some("Alerta reconhecido.");
            }
            1 => {
                let id = id.ok_or("Escolhe uma referencia.")?;
                confirm(w, 3, id)?;
                w.process.journal.remove_watch(id)?;
                w.process.selected = None;
            }
            _ => {
                confirm(w, 4, 0)?;
                w.process.journal.acknowledge(None)?;
                w.workbench.status = Some("Alertas reconhecidos nesta revisao.");
            }
        }
    } else if t == Tool::ProcessEvents {
        match a {
            1 => {
                let e = *w
                    .process
                    .journal
                    .event(w.process.selected.ok_or("Escolhe um evento.")?)
                    .ok_or("Evento expulso do historico.")?;
                target(w, e.delta.pid, e.delta.name)?;
            }
            2 => {
                let page = w.workbench.top / PAGE;
                let query = w.process.input;
                activate(w, Tool::ProcessReport);
                w.process.input = query;
                w.process.scope = 3;
                w.workbench.selected = 3;
                w.process.page = page;
                plan(w)?;
            }
            _ => {
                confirm(w, 5, 0)?;
                w.process.journal.clear_events()?;
                w.process.selected = None;
                w.process.planned = None;
                w.workbench.status = Some("Historico limpo; sequencias nao sao reutilizadas.");
            }
        }
    } else {
        match a {
            0 => plan(w)?,
            1 => export(w)?,
            2 => {
                w.process.page = w.process.page.saturating_sub(1);
                w.process.planned = None;
            }
            _ => {
                let pages = report_pages(w);
                if w.process.page + 1 < pages {
                    w.process.page += 1;
                }
                w.process.planned = None;
            }
        }
    }
    Ok(Command::Paint)
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    let r = match e {
        Event::Key(27) => {
            w.workbench.show();
            Ok(Command::Paint)
        }
        Event::Key(10 | 13) => action(
            w,
            t,
            if t == Tool::ProcessInspect {
                3
            } else if t == Tool::ProcessCompare {
                1
            } else if t == Tool::ProcessWatch {
                0
            } else {
                1
            },
        ),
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
            Ok(Command::Paint)
        }
        Event::Edit(k) => {
            w.process.input.edit(k);
            Ok(Command::Paint)
        }
        Event::Key(b) => {
            w.process.input.key(b);
            w.process.planned = None;
            w.process.page = 0;
            if t != Tool::ProcessReport {
                select(w, t, 0);
            } else {
                w.process.armed = 0;
                w.workbench.status = None;
            }
            Ok(Command::Paint)
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
                Ok(Command::Paint)
            } else if controls::contains(AUX, x, y) {
                w.process.input.clear();
                w.process.filter = 0;
                w.process.planned = None;
                select(w, t, 0);
                Ok(Command::Paint)
            } else if controls::contains(SECOND, x, y) {
                activate(
                    w,
                    if t == Tool::ProcessWatch {
                        Tool::ProcessCompare
                    } else if t == Tool::ProcessReport {
                        Tool::ProcessEvents
                    } else {
                        Tool::ProcessReport
                    },
                );
                Ok(Command::Paint)
            } else if controls::contains(RUN, x, y) {
                return handle(w, t, Event::Key(10));
            } else if let Some(a) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, a)
            } else {
                if let Some(v) = (0..PAGE).find(|v| controls::contains(row(*v), x, y)) {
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
    match r {
        Ok(c) => c,
        Err(e) => {
            w.workbench.status = Some(e);
            Command::Paint
        }
    }
}
