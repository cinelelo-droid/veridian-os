//! Presentation differences, independent of devices, IPC and event transport.
//! New applications get a conservative content repaint; global layers get a full one.
use crate::{actions::App, damage::Damage, layout::Rect, workspace::Workspace};

const CONTENT: Rect = Rect::new(32, 100, 736, 400);
const MODAL: Rect = Rect::new(108, 104, 584, 400);

struct ModalView {
    mode: crate::workbench::Mode,
    help: bool,
    epoch: u64,
    cursor: usize,
    selected: usize,
    top: usize,
    status: Option<&'static str>,
}
impl ModalView {
    fn new(w: &Workspace) -> Self {
        let p = &w.workbench;
        Self {
            mode: p.mode,
            help: p.hub.help,
            epoch: p.index.epoch,
            cursor: p.query.cursor,
            selected: p.selected,
            top: p.top,
            status: p.status,
        }
    }
    fn invalidate(self, w: &Workspace, d: &mut Damage) {
        let p = &w.workbench;
        if self.mode != crate::workbench::Mode::Catalog
            || p.mode != self.mode
            || self.help
            || p.hub.help
        {
            d.add(MODAL);
            return;
        }
        if self.epoch != p.index.epoch {
            d.add(Rect::new(128, 160, 544, 288));
            d.add(Rect::new(128, 440, 544, 56));
            return;
        }
        if self.cursor != p.query.cursor {
            d.add(crate::workbench::FIELD);
        }
        if self.top != p.top {
            d.add(Rect::new(128, 208, 544, 240));
        } else if self.selected != p.selected {
            for row in [self.selected, p.selected] {
                if row >= p.top && row < p.top + 8 {
                    d.add(crate::workbench::row(row - p.top));
                }
            }
        }
        if self.status != p.status {
            d.add(Rect::new(128, 440, 544, 24));
        }
    }
}

pub struct Before {
    space: usize,
    app: App,
    visible: Option<App>,
    overlay: bool,
    maximized: bool,
    toast: Option<u64>,
    hint: &'static [u8],
    notes: Option<NoteView>,
    modal: Option<ModalView>,
}
impl Before {
    pub fn new(w: &Workspace) -> Self {
        Self {
            // Four spaces use two bits; the style owner caps revisions at 2^62-1.
            space: w.session.space | ((w.personal.revision as usize) << 2),
            app: w.active,
            visible: w.session.visible,
            overlay: obscured(w),
            maximized: w.session.layout().window.x == 0,
            toast: w.activity.toast,
            hint: w.hint(),
            notes: (w.session.visible == Some(App::Notes) && !obscured(w))
                .then(|| NoteView::new(&w.notes)),
            modal: w.workbench.open.then(|| ModalView::new(w)),
        }
    }
    #[inline(never)]
    pub fn invalidate(self, w: &Workspace, damage: &mut Damage) {
        if self.app != w.active
            || self.space != (w.session.space | ((w.personal.revision as usize) << 2))
            || self.visible != w.session.visible
            || self.overlay
            || obscured(w)
            || self.maximized != (w.session.layout().window.x == 0)
            || self.toast != w.activity.toast
            || self.hint != w.hint()
        {
            damage.full();
        } else {
            if self.modal.is_some() || w.workbench.open {
                if let Some(before) = self.modal.filter(|_| w.workbench.open) {
                    before.invalidate(w, damage);
                } else {
                    damage.add(MODAL);
                }
            }
            if let Some(before) = self.notes {
                before.invalidate(&w.notes, damage);
            } else if w.session.visible.is_some() && w.active != App::Terminal {
                damage.add(CONTENT);
            }
        }
    }
}
fn obscured(w: &Workspace) -> bool {
    if w.active == App::Notes && w.notes.tools.open {
        return true;
    }
    w.launcher.open
        || w.dialog.is_some()
        || w.session.panel != crate::session::Panel::None
        || (w.active == App::Notes && w.notes.search.replace.open)
}

/// Exact small presentation state: no text copies, hashes or model-sized temporaries.
struct NoteView {
    active: usize,
    live: [bool; crate::notebook::CAPACITY],
    labels: [u64; crate::notebook::CAPACITY],
    dirty: [bool; crate::notebook::CAPACITY],
    pending: [bool; crate::notebook::CAPACITY],
    name: [u8; 32],
    revision: u64,
    top: usize,
    selection: Option<(usize, usize)>,
    position: (usize, usize),
    length: usize,
    rows: usize,
    query: crate::buffer::Buffer<32>,
    search_open: bool,
    search_editing: bool,
    status: Option<&'static str>,
}
impl NoteView {
    fn new(n: &crate::notes::Notes) -> Self {
        let active = n.notebook.active;
        Self {
            active,
            live: n.notebook.live,
            labels: n.notebook.labels,
            dirty: core::array::from_fn(|i| {
                if i == active {
                    n.dirty()
                } else {
                    n.notebook.slots[i].dirty()
                }
            }),
            pending: core::array::from_fn(|i| {
                if i == active {
                    n.pending.is_some()
                } else {
                    n.notebook.slots[i].pending.is_some()
                }
            }),
            name: n.name,
            revision: n.revision,
            top: n.document.top,
            selection: n.selection(),
            position: n.document.position(),
            length: n.document.text.len,
            rows: n.document.rows(),
            query: n.search.query,
            search_open: n.search.open,
            search_editing: n.search.editing,
            status: n.status,
        }
    }
    fn caret(&self) -> Option<Rect> {
        let (row, col) = self.position;
        (!self.search_editing && row >= self.top && row < self.top + crate::document::LINES).then(
            || {
                Rect::new(
                    64 + col * 8,
                    crate::notes::TEXT_Y + (row - self.top) * 16,
                    4,
                    14,
                )
            },
        )
    }
    fn invalidate(self, n: &crate::notes::Notes, damage: &mut Damage) {
        let after = Self::new(n);
        let switched = self.active != after.active || self.labels != after.labels;
        if switched
            || self.live != after.live
            || self.dirty != after.dirty
            || self.pending != after.pending
            || self.name != after.name
        {
            damage.add(Rect::new(32, 100, 736, 44));
        }
        if switched
            || self.name != after.name
            || self.dirty[self.active] != after.dirty[after.active]
            || self.pending[self.active] != after.pending[after.active]
        {
            damage.add(Rect::new(32, 144, 736, 32));
        }
        if self.search_open != after.search_open {
            damage.add(Rect::new(56, 176, 688, 28));
        }
        if switched || self.top != after.top || self.rows != after.rows {
            damage.add(crate::scrollbar::NOTES);
        }
        if switched
            || self.revision != after.revision
            || self.top != after.top
            || self.selection != after.selection
        {
            damage.add(crate::notes::BODY);
        } else if self.position != after.position || self.search_editing != after.search_editing {
            if let Some(area) = self.caret() {
                damage.add(area);
            }
            if let Some(area) = after.caret() {
                damage.add(area);
            }
        }
        if switched
            || self.length != after.length
            || self.selection != after.selection
            || self.position != after.position
            || self.query != after.query
            || self.search_open != after.search_open
            || self.search_editing != after.search_editing
            || self.status != after.status
            || self.revision != after.revision
        {
            damage.add(Rect::new(56, 440, 688, 60));
        }
    }
}
