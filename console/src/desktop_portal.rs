//! Provider-owned desktop navigation. Models are bounded; targets retain identities.
pub use crate::productivity::{ACTIONS, AUX};
use crate::{
    actions::{self, App},
    buffer::Buffer,
    controls,
    desktop_events::Event,
    desktop_links::{Kind, Library, Target},
    desktop_navigation::Trail,
    keyboard::Navigation,
    layout::Rect,
    session::Panel,
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const HOME_MENU: Rect = Rect::new(8, 0, 105, 27);
pub const PAGE: usize = 4;
pub const SOURCES: usize = 4
    + 4
    + 4
    + crate::activity::CAPACITY
    + crate::session::APPS.len()
    + crate::workbench::CATALOG.len();
const _: () = assert!(SOURCES <= 128);
pub struct State {
    pub links: Library,
    pub history: Trail,
    pub notices: crate::notice_centre::Centre,
    pub target: Option<Target>,
    pub link: Option<u64>,
    pub name: Buffer<24>,
    pub editing: bool,
    pub filter: u8,
    pub armed: u8,
    pub armed_id: u64,
    pub trail_generation: u64,
}
impl State {
    pub const fn new() -> Self {
        Self {
            links: Library::new(),
            history: Trail::new(),
            notices: crate::notice_centre::Centre::new(),
            target: None,
            link: None,
            name: Buffer::new(),
            editing: false,
            filter: 0,
            armed: 0,
            armed_id: 0,
            trail_generation: 0,
        }
    }
}
pub struct Item<'a> {
    pub target: Target,
    pub label: &'a [u8],
    pub detail: &'a [u8],
    pub body: &'a [u8],
}
pub fn kind(k: Kind) -> &'static [u8] {
    match k {
        Kind::Note => b"Nota",
        Kind::Clip => b"Texto copiado",
        Kind::Recovery => b"Recuperacao",
        Kind::Notice => b"Notificacao",
        Kind::App => b"Aplicacao",
        Kind::Tool => b"Comando",
    }
}
fn name(b: &[u8; 32]) -> &[u8] {
    &b[..b.iter().position(|&c| c == 0).unwrap_or(32)]
}
pub fn resolve(w: &Workspace, t: Target) -> Option<Item<'_>> {
    let i = usize::from(t.slot);
    let (label, detail, body) = match t.kind {
        Kind::Note => {
            if i >= 4 || !w.notes.notebook.live[i] || w.notes.notebook.labels[i] != t.identity {
                return None;
            }
            (
                w.notes.tab_name(i),
                b"Nota nesta sessao" as &[u8],
                crate::note_guard::bytes(&w.notes, i),
            )
        }
        Kind::Clip => {
            let i = w.notes.clips.index(t.identity)?;
            let b = w.notes.clips.entries[i].value();
            (
                b.split(|&b| b == b'\n').next().unwrap_or(b),
                b"Area de transferencia" as &[u8],
                b,
            )
        }
        Kind::Recovery => {
            let e = w.notes.recovery.entries[..w.notes.recovery.len]
                .iter()
                .find(|e| e.sequence == t.identity)?;
            let label = name(&e.name);
            (
                if label.is_empty() {
                    b"Ponto sem nome"
                } else {
                    label
                },
                b"Ponto de recuperacao" as &[u8],
                e.text.value(),
            )
        }
        Kind::Notice => {
            let n = w.activity.get(t.identity)?;
            (n.title, name(&n.name), n.detail.as_bytes())
        }
        Kind::App => {
            let action = actions::by_id(t.slot)?;
            actions::app(action.effect)?;
            (
                action.title,
                crate::launcher::description(action.effect),
                b"Aplicacao" as &[u8],
            )
        }
        Kind::Tool => {
            let e = crate::workbench::CATALOG.get(i)?;
            (e.title, e.detail, b"Comando" as &[u8])
        }
    };
    Some(Item {
        target: t,
        label,
        detail,
        body,
    })
}
fn source(w: &Workspace, mut i: usize) -> Option<Target> {
    if i < 4 {
        return w.notes.notebook.live[i]
            .then(|| Target::new(Kind::Note, i, w.notes.notebook.labels[i]));
    }
    i -= 4;
    if i < 4 {
        return (i < w.notes.clips.len).then(|| Target::new(Kind::Clip, 0, w.notes.clips.ids[i]));
    }
    i -= 4;
    if i < 4 {
        return (i < w.notes.recovery.len)
            .then(|| Target::new(Kind::Recovery, 0, w.notes.recovery.entries[i].sequence));
    }
    i -= 4;
    if i < crate::activity::CAPACITY {
        return w
            .activity
            .at(i)
            .map(|n| Target::new(Kind::Notice, 0, n.sequence));
    }
    i -= crate::activity::CAPACITY;
    if i < crate::session::APPS.len() {
        return Some(Target::new(Kind::App, crate::session::APPS[i] as usize, 0));
    }
    i -= crate::session::APPS.len();
    (i < crate::workbench::CATALOG.len()).then(|| Target::new(Kind::Tool, i, 0))
}
fn matches(parts: [&[u8]; 3], query: &[u8]) -> bool {
    query
        .split(u8::is_ascii_whitespace)
        .filter(|q| !q.is_empty())
        .all(|q| parts.iter().any(|b| crate::desktop_hub::matches(b, q)))
}
fn score(w: &Workspace, t: Target) -> Option<u8> {
    if w.portal.filter == 1 && matches!(t.kind, Kind::App | Kind::Tool)
        || w.portal.filter == 2 && !matches!(t.kind, Kind::App | Kind::Tool)
    {
        return None;
    }
    let item = resolve(w, t)?;
    let q = w.workbench.query.value();
    if !matches([item.label, item.detail, item.body], q) {
        return None;
    }
    Some(if item.label.eq_ignore_ascii_case(q) {
        0
    } else if matches([item.label, b"", b""], q) {
        1
    } else {
        2
    })
}
pub fn search_at(w: &Workspace, row: usize) -> Option<Item<'_>> {
    let mut at = 0;
    for rank in 0..3 {
        for n in 0..SOURCES {
            if let Some(t) = source(w, n) {
                if score(w, t) == Some(rank) {
                    if at == row {
                        return resolve(w, t);
                    }
                    at += 1;
                }
            }
        }
    }
    None
}
pub fn search_count(w: &Workspace) -> usize {
    (0..SOURCES)
        .filter_map(|i| source(w, i))
        .filter(|&t| score(w, t).is_some())
        .count()
}
pub fn link_at(w: &Workspace, row: usize) -> Option<crate::desktop_links::Link> {
    w.portal.links.entries[..w.portal.links.len]
        .iter()
        .flatten()
        .filter(|e| {
            let label = resolve(w, e.target).map_or(b"" as &[u8], |i| i.label);
            matches(
                [e.name.value(), label, kind(e.target.kind)],
                w.workbench.query.value(),
            )
        })
        .nth(row)
        .copied()
}
pub fn count(w: &Workspace, t: Tool) -> usize {
    match t {
        Tool::Search => search_count(w),
        Tool::Links => (0..w.portal.links.len)
            .filter(|&i| link_at(w, i).is_some())
            .count(),
        Tool::Trail => w.portal.history.len,
        _ => 0,
    }
}
pub fn row(i: usize) -> Rect {
    Rect::new(128, 208 + i * 46, 544, 42)
}
pub fn card(i: usize) -> Rect {
    Rect::new(128 + i % 2 * 278, 208 + i / 2 * 46, 266, 42)
}
fn select(w: &mut Workspace, t: Tool, row: usize) {
    w.workbench.selected = row;
    w.workbench.top = row / PAGE * PAGE;
    w.portal.armed = 0;
    w.workbench.status = None;
    if t == Tool::Search {
        w.portal.target = search_at(w, row).map(|i| i.target);
    }
    if t == Tool::Links {
        w.portal.link = link_at(w, row).map(|e| e.identity);
    }
    if t == Tool::Trail {
        w.portal.trail_generation = w.portal.history.generation;
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::Home | Tool::Search | Tool::Links | Tool::Trail | Tool::Notices
    )
}
pub fn activate(w: &mut Workspace, t: Tool) {
    w.workbench.mode = Mode::Tool(t);
    w.workbench.open = true;
    w.workbench.query.clear();
    w.workbench.status = None;
    w.workbench.hub.help = false;
    w.workbench.hub.help_top = 0;
    w.workbench.selected = 0;
    w.workbench.top = 0;
    w.portal.filter = 0;
    w.portal.editing = false;
    w.portal.armed = 0;
    w.launcher.close();
    w.session.panel = Panel::None;
    if t == Tool::Notices {
        w.workbench.open = false;
        w.session.show(Panel::Activity);
        w.portal.notices.show();
        w.activity.selected = w.portal.notices.at(&w.activity, 0).map(|n| n.sequence);
        w.activity.toast = None;
    } else {
        let row = if t == Tool::Trail {
            w.portal.history.len - 1 - w.portal.history.cursor
        } else {
            0
        };
        select(w, t, row);
    }
}
fn error(w: &mut Workspace, message: &'static str) -> Command {
    w.workbench.status = Some(message);
    Command::Paint
}
fn confirm(w: &mut Workspace, kind: u8, id: u64) -> Result<(), &'static str> {
    if w.portal.armed == kind && w.portal.armed_id == id {
        w.portal.armed = 0;
        Ok(())
    } else {
        w.portal.armed = kind;
        w.portal.armed_id = id;
        Err("Ativa novamente para confirmar; navegar cancela.")
    }
}
#[inline(never)]
pub fn open(w: &mut Workspace, t: Target) -> Command {
    if resolve(w, t).is_none() {
        return error(w, "Origem indisponivel; o atalho foi preservado.");
    }
    match t.kind {
        Kind::App => w.open(actions::app_from_value(t.slot).unwrap()),
        Kind::Tool => {
            crate::workbench::activate(w, crate::workbench::CATALOG[usize::from(t.slot)].tool);
            Command::Paint
        }
        Kind::Note => {
            if let Err(e) = w.notes.switch_tab(usize::from(t.slot)) {
                return error(w, e.message());
            }
            w.open(App::Notes)
        }
        Kind::Clip => {
            let at = w.notes.clips.index(t.identity).unwrap();
            crate::workbench::activate(w, Tool::Clips);
            crate::desktop_hub::select(w, Tool::Clips, at);
            Command::Paint
        }
        Kind::Recovery => {
            let at = w.notes.recovery.entries[..w.notes.recovery.len]
                .iter()
                .position(|e| e.sequence == t.identity)
                .unwrap();
            crate::workbench::activate(w, Tool::Recovery);
            w.workbench.selected = at;
            Command::Paint
        }
        Kind::Notice => {
            activate(w, Tool::Notices);
            w.activity.selected = Some(t.identity);
            Command::Paint
        }
    }
}
#[inline(never)]
fn jump(w: &mut Workspace, index: usize) -> Command {
    if w.portal.trail_generation != w.portal.history.generation {
        return error(w, "Historico alterado; seleciona novamente.");
    }
    let Some(location) = w
        .portal
        .history
        .entries
        .get(index)
        .filter(|_| index < w.portal.history.len)
        .copied()
    else {
        return error(w, "Posicao de navegacao indisponivel.");
    };
    if w.session.home(location.app) != location.space {
        return error(w, "A vista mudou de espaco; escolhe outra posicao.");
    }
    w.session.switch_space(location.space);
    w.portal.history.cursor = index;
    w.portal.history.replaying = true;
    let command = w.open(location.app);
    w.portal.history.replaying = false;
    command
}
fn save_link(w: &mut Workspace) -> Result<(), &'static str> {
    let t = w.portal.target.ok_or("Seleciona primeiro um resultado.")?;
    let label = resolve(w, t)
        .ok_or("Origem indisponivel; pesquisa novamente.")?
        .label;
    let mut name = Buffer::<24>::new();
    name.insert(&label[..label.len().min(24)]);
    let id = w.portal.links.add(t, name.value())?;
    w.portal.link = Some(id);
    Ok(())
}
fn run(w: &mut Workspace, t: Tool) -> Command {
    if t == Tool::Home {
        activate(w, Tool::Search);
        return Command::Paint;
    }
    if t == Tool::Trail {
        return jump(
            w,
            w.portal
                .history
                .len
                .saturating_sub(1 + w.workbench.selected),
        );
    }
    if t == Tool::Links {
        let Some(link) = w
            .portal
            .link
            .and_then(|id| w.portal.links.find(id))
            .and_then(|i| w.portal.links.entries[i])
        else {
            return error(w, "Atalho retirado; seleciona novamente.");
        };
        if w.portal.editing {
            let result = w.portal.links.rename(link.identity, w.portal.name.value());
            if let Err(e) = result {
                return error(w, e);
            }
            w.portal.editing = false;
            w.workbench.query.clear();
            let row = w.portal.links.find(link.identity).unwrap();
            select(w, t, row);
            return error(w, "Nome do atalho atualizado.");
        }
        return open(w, link.target);
    }
    if let Some(target) = w.portal.target {
        return open(w, target);
    }
    error(w, "Sem resultado selecionado nesta colecao.")
}
fn home(w: &mut Workspace, i: usize) -> Command {
    match i {
        0 => open(
            w,
            Target::new(
                Kind::Note,
                w.notes.notebook.active,
                w.notes.notebook.labels[w.notes.notebook.active],
            ),
        ),
        1 => {
            activate(w, Tool::Search);
            Command::Paint
        }
        2 => {
            activate(w, Tool::Links);
            Command::Paint
        }
        3 => {
            activate(w, Tool::Notices);
            Command::Paint
        }
        4 => w.handle(Event::Overview),
        5 => {
            activate(w, Tool::Trail);
            Command::Paint
        }
        6 => {
            crate::workbench::activate(w, Tool::Recovery);
            Command::Paint
        }
        _ => {
            w.workbench.show();
            w.workbench.index.filter = crate::command_index::Filter::Favorites;
            w.workbench.index.rebuild(b"");
            Command::Paint
        }
    }
}
fn action(w: &mut Workspace, t: Tool, i: usize) -> Command {
    if t == Tool::Home {
        return match i {
            0 => {
                if let Err(e) = w.notes.new_tab() {
                    error(w, e.message())
                } else {
                    w.open(App::Notes)
                }
            }
            1 => {
                crate::workbench::activate(w, Tool::Documents);
                Command::Paint
            }
            2 => {
                crate::workbench::activate(w, Tool::Clips);
                Command::Paint
            }
            _ => w.handle(Event::Launcher),
        };
    }
    if t == Tool::Search {
        if i < 3 {
            w.portal.filter = i as u8;
            select(w, t, 0);
            return Command::Paint;
        }
        return match save_link(w) {
            Ok(()) => error(w, "Atalho guardado nesta sessao."),
            Err(e) => error(w, e),
        };
    }
    if t == Tool::Trail {
        if i < 2 {
            let index = if i == 0 {
                w.portal.history.previous()
            } else {
                w.portal.history.next()
            };
            return if let Some(index) = index {
                jump(w, index)
            } else {
                error(w, "Fim do historico nesta direcao.")
            };
        }
        if i == 2 {
            let generation = w.portal.history.generation;
            if let Err(e) = confirm(w, 2, generation) {
                return error(w, e);
            }
            w.portal.history.clear(w.active, w.session.space);
            select(w, t, 0);
            return error(w, "Historico limpo; aplicacoes preservadas.");
        }
        let row = w.portal.history.len - 1 - w.portal.history.cursor;
        select(w, t, row);
        return Command::Paint;
    }
    if i == 3 {
        activate(w, Tool::Search);
        return Command::Paint;
    }
    let Some(link) = w
        .portal
        .link
        .and_then(|id| w.portal.links.find(id))
        .and_then(|i| w.portal.links.entries[i])
    else {
        return error(w, "Seleciona um atalho disponivel.");
    };
    match i {
        0 => return run(w, t),
        1 => {
            w.portal.name = link.name;
            w.portal.editing = true;
            w.portal.armed = 0;
        }
        2 => {
            if let Err(e) = confirm(w, 1, link.identity) {
                return error(w, e);
            }
            if let Err(e) = w.portal.links.remove(link.identity) {
                return error(w, e);
            }
            select(w, t, 0);
        }
        _ => {}
    }
    Command::Paint
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    if w.portal.editing {
        match e {
            Event::Key(27) => {
                w.portal.editing = false;
                w.workbench.status = None;
            }
            Event::Key(10 | 13) => return run(w, t),
            Event::Key(b) => {
                if !w.portal.name.key(b) && (32..=126).contains(&b) {
                    w.workbench.status = Some("Nome: maximo de 24 caracteres.");
                }
            }
            Event::Edit(k) => w.portal.name.edit(k),
            Event::Click(x, y) if controls::contains(RUN, x, y) => return run(w, t),
            _ => w.workbench.status = Some("Confirma com Enter ou cancela com Esc."),
        }
        return Command::Paint;
    }
    match e {
        Event::Key(27) => w.workbench.show(),
        Event::Key(10 | 13) => return run(w, t),
        Event::Key(4) if t == Tool::Search => {
            return match save_link(w) {
                Ok(()) => error(w, "Atalho guardado nesta sessao."),
                Err(e) => error(w, e),
            };
        }
        Event::Key(9) if t == Tool::Search => {
            w.portal.filter = (w.portal.filter + 1) % 3;
            select(w, t, 0);
        }
        Event::Key(b) if matches!(t, Tool::Search | Tool::Links) => {
            if w.workbench.query.key(b) {
                select(w, t, 0);
            } else if (32..=126).contains(&b) {
                w.workbench.status = Some("Pesquisa: maximo de 64 caracteres.");
            }
        }
        Event::Edit(k) => w.workbench.query.edit(k),
        Event::Navigate(k) => {
            let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
                PAGE
            } else {
                1
            };
            let at = if matches!(k, Navigation::Down | Navigation::PageDown) {
                (w.workbench.selected + step).min(count(w, t).saturating_sub(1))
            } else {
                w.workbench.selected.saturating_sub(step)
            };
            select(w, t, at);
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                w.workbench.show();
            } else if controls::contains(RUN, x, y) {
                return run(w, t);
            } else if controls::contains(AUX, x, y) {
                return match t {
                    Tool::Search => match save_link(w) {
                        Ok(()) => error(w, "Atalho guardado nesta sessao."),
                        Err(e) => error(w, e),
                    },
                    Tool::Home => {
                        activate(w, Tool::Links);
                        Command::Paint
                    }
                    Tool::Links => {
                        activate(w, Tool::Search);
                        Command::Paint
                    }
                    _ => {
                        activate(w, Tool::Home);
                        Command::Paint
                    }
                };
            } else if controls::contains(SECOND, x, y) {
                if t == Tool::Home {
                    return w.handle(Event::Overview);
                }
                if t == Tool::Search {
                    w.portal.filter = (w.portal.filter + 1) % 3;
                } else if t == Tool::Trail {
                    activate(w, Tool::Search);
                    return Command::Paint;
                } else {
                    w.workbench.query.clear();
                }
                select(w, t, 0);
            } else if let Some(i) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                return action(w, t, i);
            } else if t == Tool::Home {
                if let Some(i) = (0..8).find(|&i| controls::contains(card(i), x, y)) {
                    return home(w, i);
                }
            } else if (128..672).contains(&x) && (208..392).contains(&y) {
                let at = w.workbench.top + (y - 208) / 46;
                if at < count(w, t) {
                    select(w, t, at);
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
