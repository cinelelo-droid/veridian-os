//! Provider-owned view organisation. Every placement mutation uses a sealed plan.
use crate::{
    actions::{self, App},
    arrangement_history::{History, Plan},
    buffer::Buffer,
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    note_guard::Seal,
    session::{APPS, State},
    view_arrangement::{self as model, Map},
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const PAGE: usize = 3;
pub const AUX: Rect = Rect::new(262, 466, 124, 28);
pub const ACTIONS: [Rect; 4] = [
    Rect::new(128, 410, 124, 28),
    Rect::new(262, 410, 124, 28),
    Rect::new(394, 410, 144, 28),
    Rect::new(548, 410, 124, 28),
];
pub fn row(i: usize) -> Rect {
    Rect::new(128, 240 + i * 48, 544, 44)
}
pub struct Suite {
    pub input: Buffer<64>,
    pub selected: Option<App>,
    pub mask: u8,
    pub destination: u8,
    pub filter: usize,
    pub plan: Option<Plan>,
    pub origin: Option<Seal>,
    pub history: History,
    pub armed: Option<u64>,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            input: Buffer::new(),
            selected: None,
            mask: 0,
            destination: 0,
            filter: 0,
            plan: None,
            origin: None,
            history: History::new(),
            armed: None,
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::ViewManager
            | Tool::MoveViews
            | Tool::FocusViews
            | Tool::LayoutHistory
            | Tool::LayoutExchange
    )
}
fn matches(name: &[u8], q: &[u8]) -> bool {
    q.split(|c| *c == b' ')
        .filter(|w| !w.is_empty())
        .all(|w| name.windows(w.len()).any(|p| p.eq_ignore_ascii_case(w)))
}
pub fn at(w: &Workspace, n: usize) -> Option<App> {
    APPS.iter()
        .copied()
        .filter(|app| {
            let a = w.session.capture_arrangement();
            let state = a.view(*app).1;
            matches(actions::title(*app as u8), w.arrange.input.value())
                && match w.arrange.filter {
                    1 => state == State::Open,
                    2 => state == State::Minimized,
                    3 => state == State::Closed,
                    _ => true,
                }
        })
        .nth(n)
}
pub fn count(w: &Workspace) -> usize {
    (0..7).filter(|i| at(w, *i).is_some()).count()
}
fn select(w: &mut Workspace, n: usize) {
    let len = count(w);
    w.workbench.selected = n.min(len.saturating_sub(1));
    w.workbench.top = w.workbench.selected / PAGE * PAGE;
    w.arrange.selected = at(w, w.workbench.selected);
    w.arrange.armed = None;
}
fn discard(w: &mut Workspace) {
    w.arrange.plan = None;
    w.arrange.origin = None;
    w.arrange.armed = None;
    w.workbench.status = None;
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    if t == Tool::LayoutExchange {
        w.workbench.scratch.clear();
    }
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.hub.help = false;
    w.workbench.query.clear();
    w.arrange.input.clear();
    w.arrange.filter = 0;
    discard(w);
    w.pointer_capture = None;
    select(w, 0);
}
#[inline(never)]
pub fn prepare(w: &mut Workspace, t: Tool, action: u8) -> Result<(), &'static str> {
    discard(w);
    let before = w.session.capture_arrangement();
    let mut map = Map::capture(&before);
    let kind = match t {
        Tool::ViewManager => {
            map.single(
                w.arrange.selected.ok_or("Escolhe uma vista.")?,
                action,
                &before,
            )?;
            1
        }
        Tool::MoveViews => {
            map.move_many(w.arrange.mask, w.arrange.destination, &before)?;
            2
        }
        Tool::FocusViews => {
            map.focus(w.arrange.mask, &before)?;
            3
        }
        _ => return Err("Plano de vistas indisponivel."),
    };
    if map == Map::capture(&before) {
        return Err("Sem alteracoes na disposicao.");
    }
    w.arrange.plan = Some(
        w.arrange
            .history
            .plan(&w.session, map.finish(&before)?, kind)?,
    );
    w.workbench.status = Some("Plano preparado; Aplicar verifica o ambiente inteiro.");
    Ok(())
}
#[inline(never)]
pub fn import(w: &mut Workspace) -> Result<(), &'static str> {
    discard(w);
    let seal = Seal::capture(&w.notes, w.notes.notebook.active)?;
    let map = crate::layout_exchange::parse(crate::note_guard::bytes(&w.notes, seal.tab))?;
    if map == model::current(&w.session) {
        return Err("O layout ja corresponde ao ambiente.");
    }
    let after = map.finish(&w.session.capture_arrangement())?;
    let plan = w.arrange.history.plan(&w.session, after, 4)?;
    w.arrange.origin = Some(seal);
    w.arrange.plan = Some(plan);
    w.workbench.status = Some("Layout validado; Aplicar verifica origem e ambiente.");
    Ok(())
}
#[inline(never)]
pub fn export(w: &mut Workspace) -> Result<(), &'static str> {
    if w.notes.notebook.count() == 4 || w.notes.notebook.next_label == u64::MAX {
        return Err("Sem lugar ou identidade para uma nova nota.");
    }
    crate::layout_exchange::write(&model::current(&w.session), &mut w.workbench.scratch)?;
    w.notes.new_tab().map_err(|e| e.message())?;
    w.notes.apply_bytes(w.workbench.scratch.value(), true)?;
    discard(w);
    w.workbench.status = Some("Layout exportado para uma nova nota.");
    Ok(())
}
#[inline(never)]
pub fn apply(w: &mut Workspace) -> Result<(), &'static str> {
    let p = w.arrange.plan.ok_or("Prepara primeiro um plano.")?;
    if let Some(origin) = w.arrange.origin {
        origin.check(&w.notes)?;
    }
    w.arrange.history.apply(&mut w.session, p)?;
    if let Some(app) = w.session.visible {
        w.active = app;
    }
    w.pointer_capture = None;
    w.launcher.close();
    w.terminal_search = false;
    discard(w);
    select(w, w.workbench.selected);
    w.workbench.status = Some("Plano aplicado; modelos das aplicacoes preservados.");
    Ok(())
}
fn toggle(w: &mut Workspace) -> Result<(), &'static str> {
    let app = w.arrange.selected.ok_or("Escolhe uma vista.")?;
    let i = model::index(app);
    if model::current(&w.session).states[i] == State::Closed {
        return Err("Abre primeiro esta vista.");
    }
    discard(w);
    w.arrange.mask ^= 1 << i;
    Ok(())
}
#[inline(never)]
pub fn travel(w: &mut Workspace, redo: bool) -> Result<(), &'static str> {
    discard(w);
    w.arrange.plan = Some(w.arrange.history.travel(&w.session, redo)?);
    w.workbench.status = Some("Historico preparado; Aplicar confirma a disposicao.");
    Ok(())
}
#[inline(never)]
pub fn action(w: &mut Workspace, t: Tool, a: usize) -> Result<Command, &'static str> {
    match t {
        Tool::ViewManager => match a {
            0 => {
                let app = w.arrange.selected.ok_or("Escolhe uma vista.")?;
                discard(w);
                return Ok(w.open(app));
            }
            1 | 2 => prepare(w, t, a as u8)?,
            _ => prepare(w, t, 3)?,
        },
        Tool::MoveViews | Tool::FocusViews => match a {
            0 => prepare(w, t, 0)?,
            1 => toggle(w)?,
            2 => {
                discard(w);
                if t == Tool::MoveViews {
                    w.arrange.destination = (w.arrange.destination + 1) % 4;
                } else {
                    w.arrange.mask = model::current(&w.session).active_mask()
                        & (0..7).fold(0, |m, i| {
                            m | if model::current(&w.session).homes[i] == w.session.space as u8 {
                                1 << i
                            } else {
                                0
                            }
                        });
                }
            }
            _ => {
                discard(w);
                w.arrange.mask = 0;
            }
        },
        Tool::LayoutHistory => match a {
            0 => travel(w, false)?,
            1 => {
                apply(w)?;
            }
            2 => travel(w, true)?,
            _ => {
                let version = w.arrange.history.version;
                if w.arrange.armed != Some(version) {
                    w.arrange.armed = Some(version);
                    return Err("Repete Limpar para confirmar o historico.");
                }
                w.arrange.history.clear()?;
                discard(w);
                w.workbench.status = Some("Historico limpo; ambiente conservado.");
            }
        },
        Tool::LayoutExchange => match a {
            0 => export(w)?,
            1 => import(w)?,
            2 => {
                apply(w)?;
            }
            _ => {
                discard(w);
                w.workbench.scratch.clear();
            }
        },
        _ => return Err("Ferramenta de ambiente indisponivel."),
    }
    Ok(Command::Paint)
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    let result = match e {
        Event::Key(27) => {
            discard(w);
            w.workbench.show();
            Ok(Command::Paint)
        }
        Event::Key(10 | 13) => {
            if w.arrange.plan.is_some() {
                apply(w).map(|_| Command::Paint)
            } else {
                action(
                    w,
                    t,
                    if t == Tool::ViewManager {
                        1
                    } else if t == Tool::LayoutExchange {
                        1
                    } else {
                        0
                    },
                )
            }
        }
        Event::Key(b' ') if matches!(t, Tool::MoveViews | Tool::FocusViews) => {
            toggle(w).map(|_| Command::Paint)
        }
        Event::Key(9) => {
            discard(w);
            w.arrange.filter = (w.arrange.filter + 1) % 4;
            select(w, 0);
            Ok(Command::Paint)
        }
        Event::Navigate(k) => {
            let n = w.workbench.selected;
            select(
                w,
                if matches!(k, Navigation::Up | Navigation::PageUp) {
                    n.saturating_sub(1)
                } else {
                    n + 1
                },
            );
            Ok(Command::Paint)
        }
        Event::Edit(k) => {
            w.arrange.input.edit(k);
            Ok(Command::Paint)
        }
        Event::Key(b) => {
            if w.arrange.input.key(b) {
                discard(w);
                select(w, 0);
            }
            Ok(Command::Paint)
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                discard(w);
                w.workbench.show();
                Ok(Command::Paint)
            } else if controls::contains(AUX, x, y) {
                discard(w);
                w.arrange.input.clear();
                w.arrange.filter = 0;
                select(w, 0);
                Ok(Command::Paint)
            } else if controls::contains(SECOND, x, y) {
                activate(
                    w,
                    if t == Tool::LayoutHistory {
                        Tool::LayoutExchange
                    } else {
                        Tool::LayoutHistory
                    },
                );
                Ok(Command::Paint)
            } else if controls::contains(RUN, x, y) {
                apply(w).map(|_| Command::Paint)
            } else if let Some(a) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, a)
            } else {
                if let Some(i) = (0..PAGE).find(|i| controls::contains(row(*i), x, y)) {
                    select(w, w.workbench.top + i);
                }
                Ok(Command::Paint)
            }
        }
        _ => Ok(Command::Paint),
    };
    result.unwrap_or_else(|e| {
        w.workbench.status = Some(e);
        Command::Paint
    })
}
