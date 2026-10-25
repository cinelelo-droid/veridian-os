//! Provider-owned discovery workflows. Only existing LIST/READ intents reach I/O.
use crate::{
    actions::App,
    buffer::Buffer,
    controls,
    desktop_events::Event,
    file_index::{self as model, Index},
    file_places::Place,
    files::{self, Root},
    keyboard::Navigation,
    layout::Rect,
    saved_file_search::Library,
    workbench::{BACK, Mode, RUN, SECOND, Tool},
    workspace::{Command, Workspace},
};
pub const PAGE: usize = 3;
pub const AUX: Rect = Rect::new(262, 466, 124, 28);
pub const QUERY: Rect = Rect::new(128, 206, 544, 30);
pub const ACTIONS: [Rect; 4] = [
    Rect::new(128, 410, 124, 28),
    Rect::new(262, 410, 124, 28),
    Rect::new(394, 410, 144, 28),
    Rect::new(548, 410, 124, 28),
];
pub fn row(n: usize) -> Rect {
    Rect::new(128, 244 + n * 48, 544, 44)
}
pub struct Suite {
    pub index: Index,
    pub searches: Library,
    pub input: Buffer<64>,
    pub name: Buffer<24>,
    pub selected: Option<u64>,
    pub loaded: Option<(u64, u64)>,
    pub scope: u8,
    pub field: bool,
    pub compared: Option<u64>,
    pub planned: Option<u64>,
    pub report_scope: usize,
    pub page: usize,
    pub armed: u8,
    pub armed_id: u64,
    pub armed_version: u64,
}
impl Suite {
    pub const fn new() -> Self {
        Self {
            index: Index::new(),
            searches: Library::new(),
            input: Buffer::new(),
            name: Buffer::new(),
            selected: None,
            loaded: None,
            scope: 0,
            field: false,
            compared: None,
            planned: None,
            report_scope: 0,
            page: 0,
            armed: 0,
            armed_id: 0,
            armed_version: 0,
        }
    }
}
pub fn supported(t: Tool) -> bool {
    matches!(
        t,
        Tool::FileIndex
            | Tool::SavedFileSearch
            | Tool::DirectoryCompare
            | Tool::StorageSummary
            | Tool::FileInventory
    )
}
fn invalidate(w: &mut Workspace) {
    w.discovery.planned = None;
    w.discovery.armed = 0;
    w.workbench.status = None;
}
pub fn count(w: &Workspace, t: Tool) -> usize {
    let s = &w.discovery;
    match t {
        Tool::FileIndex => s.index.count(s.input.value(), s.scope),
        Tool::SavedFileSearch => s.searches.len,
        Tool::DirectoryCompare if s.compared == Some(s.index.epoch) => {
            s.index.delta_count(s.input.value(), s.scope)
        }
        Tool::StorageSummary => 2,
        Tool::FileInventory => 4,
        _ => 0,
    }
}
fn select(w: &mut Workspace, t: Tool, at: usize) {
    let len = count(w, t);
    w.workbench.selected = at.min(len.saturating_sub(1));
    w.workbench.top = w.workbench.selected / PAGE * PAGE;
    w.discovery.armed = 0;
    w.discovery.selected = match t {
        Tool::FileIndex => w
            .discovery
            .index
            .at(
                w.discovery.input.value(),
                w.discovery.scope,
                w.workbench.selected,
            )
            .map(|(_, e)| e.id),
        Tool::SavedFileSearch => w
            .discovery
            .searches
            .entries
            .get(w.workbench.selected)
            .and_then(|e| e.map(|e| e.id)),
        _ => None,
    };
    if t == Tool::FileInventory {
        w.discovery.report_scope = w.workbench.selected;
        w.discovery.planned = None;
        w.discovery.page = 0;
    }
}
#[inline(never)]
pub fn accept(w: &mut Workspace, token: usize) {
    let root = w.files.root;
    let i = model::root_index(root);
    match w.discovery.index.observe(root, token, &w.files.snapshot) {
        Ok(changed) => {
            w.discovery.index.errors[i] = None;
            if changed {
                invalidate(w);
                w.discovery.compared = None;
                if w.workbench.mode == Mode::Tool(Tool::FileIndex) {
                    let id = w.discovery.selected;
                    let position = (0..w
                        .discovery
                        .index
                        .count(w.discovery.input.value(), w.discovery.scope))
                        .find(|n| {
                            w.discovery
                                .index
                                .at(w.discovery.input.value(), w.discovery.scope, *n)
                                .is_some_and(|(_, e)| Some(e.id) == id)
                        });
                    if let Some(n) = position {
                        select(w, Tool::FileIndex, n);
                    } else {
                        w.discovery.selected = None;
                        w.workbench.selected = 0;
                        w.workbench.top = 0;
                    }
                }
            }
        }
        Err(e) => w.discovery.index.errors[i] = Some(e),
    }
}
#[inline(never)]
pub fn activate(w: &mut Workspace, t: Tool) {
    w.workbench.open = true;
    w.workbench.mode = Mode::Tool(t);
    w.workbench.hub.help = false;
    w.workbench.hub.help_top = 0;
    w.workbench.query.clear();
    invalidate(w);
    w.discovery.input.clear();
    w.discovery.name.clear();
    w.discovery.scope = 0;
    w.discovery.field = false;
    w.discovery.loaded = None;
    w.discovery.page = 0;
    w.discovery.report_scope = 0;
    w.launcher.close();
    w.session.panel = crate::session::Panel::None;
    w.pointer_capture = None;
    if t == Tool::FileInventory {
        w.workbench.scratch.clear();
    }
    select(w, t, 0);
}
fn confirm(w: &mut Workspace, kind: u8, id: u64, version: u64) -> Result<(), &'static str> {
    let s = &mut w.discovery;
    if s.armed == kind && s.armed_id == id && s.armed_version == version {
        s.armed = 0;
        Ok(())
    } else {
        s.armed = kind;
        s.armed_id = id;
        s.armed_version = version;
        Err("Repete a acao nesta revisao para confirmar.")
    }
}
#[inline(never)]
pub fn open(w: &mut Workspace) -> Result<Command, &'static str> {
    let id = w
        .discovery
        .selected
        .ok_or("Escolhe uma referencia atual.")?;
    let (root, e) = w
        .discovery
        .index
        .lookup(id)
        .ok_or("A referencia saiu do indice; escolhe novamente.")?;
    if !model::scope(root, w.discovery.scope)
        || !crate::preview_tools::matches(&e.row, w.discovery.input.value())
    {
        return Err("A referencia ja nao pertence ao filtro.");
    }
    if e.row.directory {
        return Err("Esta entrada e um diretorio; nao e um ficheiro legivel.");
    }
    let place = Place {
        root,
        name: e.row.name,
    };
    let _ = w.open(App::Files);
    Ok(Command::File(files::Change::ReadAt(place)))
}
#[inline(never)]
pub fn save_search(w: &mut Workspace, replace: bool) -> Result<(), &'static str> {
    let id = if replace {
        let (id, version) = w
            .discovery
            .loaded
            .ok_or("Carrega primeiro a pesquisa a editar.")?;
        if version != w.discovery.searches.version {
            return Err("A biblioteca mudou; carrega novamente.");
        }
        confirm(w, 1, id, version)?;
        Some(id)
    } else {
        None
    };
    let s = &mut w.discovery;
    let id = s
        .searches
        .save(s.name.value(), s.input.value(), s.scope, id)?;
    s.selected = Some(id);
    s.loaded = Some((id, s.searches.version));
    s.armed = 0;
    w.workbench.selected = s.searches.entries[..s.searches.len]
        .iter()
        .position(|e| e.is_some_and(|e| e.id == id))
        .unwrap();
    w.workbench.top = w.workbench.selected / PAGE * PAGE;
    w.workbench.status = Some("Pesquisa guardada; os ficheiros nao foram copiados.");
    Ok(())
}
#[inline(never)]
pub fn load_search(w: &mut Workspace) -> Result<(), &'static str> {
    let id = w
        .discovery
        .selected
        .ok_or("Escolhe uma pesquisa guardada.")?;
    let e = w.discovery.searches.at(id).ok_or("Pesquisa retirada.")?;
    w.discovery.input = e.query;
    w.discovery.name = e.name;
    w.discovery.scope = e.scope;
    w.discovery.loaded = Some((id, w.discovery.searches.version));
    invalidate(w);
    Ok(())
}
#[inline(never)]
pub fn use_search(w: &mut Workspace) -> Result<(), &'static str> {
    load_search(w)?;
    w.workbench.mode = Mode::Tool(Tool::FileIndex);
    select(w, Tool::FileIndex, 0);
    w.workbench.status = Some("Filtro aplicado as ultimas listagens; Atualizar consulta a origem.");
    Ok(())
}
#[inline(never)]
pub fn plan(w: &mut Workspace) -> Result<(), &'static str> {
    w.discovery.planned = None;
    let s = &w.discovery;
    let epoch = crate::file_inventory::prepare(
        &s.index,
        s.report_scope,
        s.input.value(),
        s.scope,
        s.page,
        &mut w.workbench.scratch,
    )?;
    w.discovery.planned = Some(epoch);
    w.workbench.status = Some("Inventario preparado; Nova nota conserva estas leituras.");
    Ok(())
}
#[inline(never)]
pub fn export(w: &mut Workspace) -> Result<(), &'static str> {
    if w.discovery.planned != Some(w.discovery.index.epoch) {
        return Err("Prepara um inventario na revisao atual.");
    }
    if w.notes.notebook.count() == 4 || w.notes.notebook.next_label == u64::MAX {
        return Err("Sem lugar ou identidade para uma nova nota.");
    }
    w.notes.new_tab().map_err(|e| e.message())?;
    w.notes.apply_bytes(w.workbench.scratch.value(), true)?;
    w.workbench.status = Some("Inventario copiado para uma nova nota.");
    Ok(())
}
#[inline(never)]
pub fn action(w: &mut Workspace, t: Tool, a: usize) -> Result<Command, &'static str> {
    if matches!(t, Tool::FileIndex | Tool::StorageSummary) && a < 2 {
        invalidate(w);
        w.discovery.compared = None;
        return Ok(Command::File(files::Change::Load(if a == 0 {
            Root::Disk
        } else {
            Root::Ram
        })));
    }
    match t {
        Tool::FileIndex => {
            if a == 2 {
                return open(w);
            } else {
                w.workbench.mode = Mode::Tool(Tool::SavedFileSearch);
                w.discovery.name.clear();
                w.discovery.loaded = None;
                w.discovery.field = false;
                select(w, Tool::SavedFileSearch, 0);
            }
        }
        Tool::SavedFileSearch => match a {
            0 => use_search(w)?,
            1 => save_search(w, false)?,
            2 => load_search(w)?,
            _ => {
                let id = w.discovery.selected.ok_or("Escolhe uma pesquisa.")?;
                confirm(w, 2, id, w.discovery.searches.version)?;
                w.discovery.searches.remove(id)?;
                w.discovery.loaded = None;
                select(w, t, 0);
                w.workbench.status = Some("Pesquisa retirada; ficheiros preservados.");
            }
        },
        Tool::DirectoryCompare => match a {
            0 => {
                if w.files.loading {
                    return Err("Aguarda a leitura pendente.");
                }
                if w.discovery.index.base_ready {
                    confirm(w, 3, 0, w.discovery.index.epoch)?;
                }
                w.discovery.index.pin()?;
                invalidate(w);
                w.discovery.compared = None;
                w.workbench.status = Some("Base fixada com duas leituras independentes.");
            }
            1 => {
                model::query_valid(w.discovery.input.value(), w.discovery.scope)?;
                if !w.discovery.index.base_ready {
                    return Err("Fixa primeiro uma base de Disco e RAM.");
                }
                w.discovery.compared = Some(w.discovery.index.epoch);
                select(w, t, 0);
                w.workbench.status = Some("Comparacao de metadados preparada.");
            }
            2 => {
                confirm(w, 4, 0, w.discovery.index.epoch)?;
                w.discovery.index.clear_base()?;
                invalidate(w);
                w.discovery.compared = None;
            }
            _ => {
                inventory(w, 1);
            }
        },
        Tool::StorageSummary => {
            if a == 2 {
                w.workbench.selected = (w.workbench.selected + 1) % 2;
            } else {
                inventory(w, 2);
            }
        }
        Tool::FileInventory => match a {
            0 => plan(w)?,
            1 => export(w)?,
            2 => {
                invalidate(w);
                w.discovery.page = w.discovery.page.saturating_sub(1);
            }
            _ => {
                invalidate(w);
                let s = &w.discovery;
                let pages = crate::file_inventory::pages(
                    &s.index,
                    s.report_scope,
                    s.input.value(),
                    s.scope,
                );
                if w.discovery.page + 1 < pages {
                    w.discovery.page += 1;
                }
            }
        },
        _ => return Err("Ferramenta de ficheiros indisponivel."),
    }
    Ok(Command::Paint)
}
fn inventory(w: &mut Workspace, scope: usize) {
    w.workbench.mode = Mode::Tool(Tool::FileInventory);
    invalidate(w);
    w.discovery.report_scope = scope;
    w.workbench.selected = scope;
    w.discovery.page = 0;
    w.workbench.scratch.clear();
}
#[inline(never)]
pub fn handle(w: &mut Workspace, t: Tool, e: Event) -> Command {
    let result = match e {
        Event::Key(27) => {
            invalidate(w);
            w.workbench.show();
            Ok(Command::Paint)
        }
        Event::Key(10 | 13) => {
            if t == Tool::SavedFileSearch {
                save_search(w, false).map(|_| Command::Paint)
            } else {
                action(
                    w,
                    t,
                    if t == Tool::FileIndex {
                        2
                    } else if t == Tool::DirectoryCompare {
                        1
                    } else {
                        0
                    },
                )
            }
        }
        Event::Key(9) if t == Tool::SavedFileSearch => {
            w.discovery.field = !w.discovery.field;
            w.discovery.armed = 0;
            Ok(Command::Paint)
        }
        Event::Navigate(k) => {
            let n = w.workbench.selected;
            select(
                w,
                t,
                if matches!(k, Navigation::Up | Navigation::PageUp) {
                    n.saturating_sub(1)
                } else {
                    n + 1
                },
            );
            Ok(Command::Paint)
        }
        Event::Edit(k) => {
            if t == Tool::SavedFileSearch && !w.discovery.field {
                w.discovery.name.edit(k);
            } else {
                w.discovery.input.edit(k);
            }
            Ok(Command::Paint)
        }
        Event::Key(b) => {
            let changed = if t == Tool::SavedFileSearch && !w.discovery.field {
                w.discovery.name.key(b)
            } else {
                w.discovery.input.key(b)
            };
            if changed {
                invalidate(w);
                w.discovery.page = 0;
                if t != Tool::SavedFileSearch && t != Tool::FileInventory {
                    select(w, t, 0);
                }
                if let Err(e) = model::query_valid(w.discovery.input.value(), w.discovery.scope) {
                    w.workbench.status = Some(e);
                }
            }
            Ok(Command::Paint)
        }
        Event::Click(x, y) => {
            if controls::contains(BACK, x, y) {
                invalidate(w);
                w.workbench.show();
                Ok(Command::Paint)
            } else if controls::contains(AUX, x, y) {
                invalidate(w);
                w.discovery.input.clear();
                w.discovery.name.clear();
                w.discovery.page = 0;
                select(w, t, 0);
                Ok(Command::Paint)
            } else if controls::contains(SECOND, x, y) {
                invalidate(w);
                w.discovery.scope = (w.discovery.scope + 1) % 3;
                w.discovery.page = 0;
                if t != Tool::FileInventory {
                    select(w, t, 0);
                }
                Ok(Command::Paint)
            } else if controls::contains(RUN, x, y) {
                if t == Tool::SavedFileSearch {
                    save_search(w, true).map(|_| Command::Paint)
                } else {
                    activate(
                        w,
                        match t {
                            Tool::FileIndex => Tool::DirectoryCompare,
                            Tool::DirectoryCompare => Tool::StorageSummary,
                            Tool::StorageSummary => Tool::FileInventory,
                            _ => Tool::FileIndex,
                        },
                    );
                    Ok(Command::Paint)
                }
            } else if let Some(a) = ACTIONS.iter().position(|r| controls::contains(*r, x, y)) {
                action(w, t, a)
            } else if t == Tool::SavedFileSearch && controls::contains(QUERY, x, y) {
                w.discovery.field = true;
                w.discovery.armed = 0;
                Ok(Command::Paint)
            } else if t == Tool::SavedFileSearch
                && controls::contains(crate::workbench::FIELD, x, y)
            {
                w.discovery.field = false;
                w.discovery.armed = 0;
                Ok(Command::Paint)
            } else if t == Tool::FileInventory && w.discovery.planned.is_none() {
                if let Some(i) =
                    (0..4).find(|i| controls::contains(Rect::new(128, 240 + i * 34, 544, 30), x, y))
                {
                    select(w, t, i);
                }
                Ok(Command::Paint)
            } else {
                if let Some(i) = (0..PAGE).find(|i| controls::contains(row(*i), x, y)) {
                    select(w, t, w.workbench.top + i);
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
