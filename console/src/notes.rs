//! Native note model/view. Saving copies a revision; later edits remain dirty.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    document::{Document, LINES},
    fonts::MONO,
    keyboard::{Edit, Navigation},
    layout::Rect,
    theme::Theme,
};
pub const NEW: Rect = Rect::new(486, 144, 124, 30);
pub const SAVE: Rect = Rect::new(622, 144, 128, 30);
pub const BODY: Rect = Rect::new(56, 204, 688, 232);
#[derive(Clone, Copy)]
enum Action {
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Find,
}
const TOOLS: [(Rect, &[u8], Action); 6] = [
    (Rect::new(56, 178, 100, 21), b"Desfazer", Action::Undo),
    (Rect::new(164, 178, 100, 21), b"Refazer", Action::Redo),
    (Rect::new(272, 178, 100, 21), b"Copiar", Action::Copy),
    (Rect::new(380, 178, 100, 21), b"Cortar", Action::Cut),
    (Rect::new(488, 178, 100, 21), b"Colar", Action::Paste),
    (Rect::new(596, 178, 148, 21), b"Pesquisar", Action::Find),
];
pub const QUERY: Rect = Rect::new(56, 470, 304, 26);
pub const PREVIOUS: Rect = Rect::new(458, 470, 96, 26);
pub const NEXT: Rect = Rect::new(562, 470, 88, 26);
pub const CLOSE: Rect = Rect::new(658, 470, 86, 26);
pub const ADD_TAB: Rect = Rect::new(704, 108, 40, 28);
pub const REPLACE: Rect = Rect::new(652, 440, 92, 24);
pub const DUPLICATE_LINE: Rect = Rect::new(56, 470, 148, 26);
pub const DELETE_LINE: Rect = Rect::new(212, 470, 148, 26);
pub const TEXT_Y: usize = 212;
pub fn tab(row: usize) -> Rect {
    Rect::new(48 + row * 162, 108, 156, 28)
}
pub fn tab_close(row: usize) -> Rect {
    Rect::new(48 + row * 162 + 132, 112, 20, 20)
}
pub struct Notes {
    pub recovery: crate::recovery::Recovery,
    pub locked: u8,
    pub clips: crate::clipboard::Clips,
    pub tools: crate::text_tools::Panel,
    pub notebook: crate::notebook::Notebook,
    pub completion_notice: Option<&'static str>,
    pub document: Document,
    pub revision: u64,
    next_revision: u64,
    pub anchor: Option<usize>,
    clipboard: crate::buffer::Buffer<1024>,
    pub history: crate::edit_history::History,
    pub search: crate::text_search::Search,
    pub saved_revision: u64,
    pub name: [u8; 32],
    pub pending: Option<usize>,
    pub status: Option<&'static str>,
}
impl Notes {
    pub fn is_locked(&self) -> bool {
        self.locked & (1 << self.notebook.active) != 0
    }
    pub fn writable(&mut self) -> bool {
        if self.is_locked() {
            self.status = Some("Documento protegido contra edicao.");
            false
        } else {
            true
        }
    }
    /// Shared mutation entry for workbench tools. A failed preflight leaves history intact.
    pub fn apply_bytes(&mut self, bytes: &[u8], whole: bool) -> Result<(), &'static str> {
        if !self.writable() {
            return Err("Documento protegido contra edicao.");
        }
        Document::validate(bytes)?;
        let (a, b) = if whole {
            (0, self.document.text.len)
        } else {
            self.range()
        };
        if bytes.len() > 1024 - (self.document.text.len - (b - a)) {
            return Err("Limite de 1024 bytes; texto mantido.");
        }
        self.replace(a, b, bytes);
        Ok(())
    }
    pub fn paste_clip(&mut self, index: usize) -> Result<(), &'static str> {
        if !self.writable() {
            return Err("Documento protegido contra edicao.");
        }
        if index >= self.clips.len {
            return Err("A area de transferencia esta vazia.");
        }
        self.clipboard = self.clips.entries[index];
        let (a, b) = self.range();
        if self.clipboard.len > 1024 - (self.document.text.len - (b - a)) {
            return Err("Limite de 1024 bytes; texto mantido.");
        }
        self.action(Action::Paste);
        Ok(())
    }
    pub const fn new() -> Self {
        Self {
            recovery: crate::recovery::Recovery::new(),
            locked: 0,
            clips: crate::clipboard::Clips::new(),
            tools: crate::text_tools::Panel::new(),
            notebook: crate::notebook::Notebook::new(),
            completion_notice: None,
            document: Document::new(),
            revision: 1,
            next_revision: 1,
            anchor: None,
            clipboard: crate::buffer::Buffer::new(),
            history: crate::edit_history::History::new(),
            search: crate::text_search::Search::new(),
            saved_revision: 1,
            name: [0; 32],
            pending: None,
            status: None,
        }
    }
    fn swap_slot(&mut self, index: usize) {
        let d = &mut self.notebook.slots[index];
        self.document.swap_storage(&mut d.document);
        core::mem::swap(&mut self.revision, &mut d.revision);
        core::mem::swap(&mut self.next_revision, &mut d.next_revision);
        core::mem::swap(&mut self.anchor, &mut d.anchor);
        core::mem::swap(&mut self.search, &mut d.search);
        core::mem::swap(&mut self.saved_revision, &mut d.saved_revision);
        core::mem::swap(&mut self.name, &mut d.name);
        core::mem::swap(&mut self.pending, &mut d.pending);
        core::mem::swap(&mut self.status, &mut d.status);
    }
    pub fn switch_tab(&mut self, index: usize) -> Result<(), crate::notebook::Refusal> {
        if index >= crate::notebook::CAPACITY || !self.notebook.live[index] {
            return Err(crate::notebook::Refusal::Invalid);
        }
        if index == self.notebook.active {
            return Ok(());
        }
        self.history.sync(&self.document, self.revision);
        self.swap_slot(index);
        self.notebook.slots.activate(self.notebook.active, index);
        self.notebook.active = index;
        self.history.select(index, &self.document, self.revision);
        Ok(())
    }
    pub fn new_tab(&mut self) -> Result<(), crate::notebook::Refusal> {
        let index = self
            .notebook
            .live
            .iter()
            .position(|&live| !live)
            .ok_or(crate::notebook::Refusal::Full)?;
        self.notebook.labels[index] = self.notebook.next_label;
        self.notebook.next_label = self.notebook.next_label.saturating_add(1);
        self.notebook.live[index] = true;
        self.switch_tab(index)?;
        self.reset();
        self.search.query.clear();
        Ok(())
    }
    pub fn open_copy(&mut self, data: &crate::file_preview::Data) -> Result<(), &'static str> {
        if data.error.is_some() || !data.valid() || data.total != data.len as u64 || !data.text() {
            return Err("Apenas texto ASCII completo ate 1024 bytes.");
        }
        Document::validate(&data.bytes[..data.len])?;
        self.new_tab().map_err(|e| e.message())?;
        self.import(data)
    }
    pub fn dirty_count(&self) -> usize {
        usize::from(self.dirty())
            + (0..crate::notebook::CAPACITY)
                .filter(|&i| {
                    i != self.notebook.active
                        && self.notebook.live[i]
                        && self.notebook.slots[i].dirty()
                })
                .count()
    }
    pub fn pending_count(&self) -> usize {
        usize::from(self.pending.is_some())
            + (0..crate::notebook::CAPACITY)
                .filter(|&i| {
                    i != self.notebook.active
                        && self.notebook.live[i]
                        && self.notebook.slots[i].pending.is_some()
                })
                .count()
    }
    pub fn close_tab(&mut self) -> Result<(), crate::notebook::Refusal> {
        if self.pending.is_some() {
            return Err(crate::notebook::Refusal::Pending);
        }
        if self.document.text.len != 0 && self.checkpoint().is_err() {
            return Err(crate::notebook::Refusal::Recovery);
        }
        if self.notebook.count() == 1 {
            self.reset();
            self.search.query.clear();
            self.status = Some("Documento fechado. Nova nota pronta.");
            return Ok(());
        }
        let old = self.notebook.active;
        let next = self.notebook.next(false);
        self.switch_tab(next)?;
        self.notebook.live[old] = false;
        self.history.forget(old);
        Ok(())
    }
    pub fn any_dirty(&self) -> bool {
        self.dirty()
            || (0..crate::notebook::CAPACITY).any(|i| {
                i != self.notebook.active && self.notebook.live[i] && self.notebook.slots[i].dirty()
            })
    }
    pub fn checkpoint(&mut self) -> Result<(), &'static str> {
        self.recovery.remember(
            self.document.text.value(),
            self.name,
            self.notebook.labels[self.notebook.active],
        )
    }
    pub fn restore_checkpoint(&mut self, index: usize) -> Result<(), &'static str> {
        if index >= self.recovery.len {
            return Err("Ponto de recuperacao indisponivel.");
        }
        self.new_tab().map_err(|e| e.message())?;
        self.history.sync(&self.document, self.revision);
        let result = self
            .document
            .replace(0, 0, self.recovery.entries[index].text.value());
        self.edited(result);
        self.status = Some("Ponto recuperado numa nova nota; origem preservada.");
        Ok(())
    }
    pub fn copy_external(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        Document::validate(bytes)?;
        if bytes.len() > 1024 {
            return Err("Area de transferencia: maximo de 1024 bytes.");
        }
        self.clipboard.clear();
        self.clipboard.insert(bytes);
        self.clips.push(bytes);
        Ok(())
    }
    pub fn tab_hit(&self, x: usize, y: usize) -> Option<(usize, bool)> {
        let mut row = 0;
        for i in 0..crate::notebook::CAPACITY {
            if self.notebook.live[i] {
                if controls::contains(tab(row), x, y) {
                    return Some((i, controls::contains(tab_close(row), x, y)));
                }
                row += 1;
            }
        }
        None
    }
    pub fn tab_name(&self, index: usize) -> &[u8] {
        let name = if index == self.notebook.active {
            &self.name
        } else {
            &self.notebook.slots[index].name
        };
        let len = name.iter().position(|&b| b == 0).unwrap_or(32);
        if len == 0 { b"Sem nome" } else { &name[..len] }
    }
    fn paint_tabs(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        let mut row = 0;
        for i in 0..crate::notebook::CAPACITY {
            if self.notebook.live[i] {
                let active = i == self.notebook.active;
                let area = tab(row);
                let bg = if active { p.accent } else { p.menu };
                let ink = if active { p.paper } else { p.ink };
                canvas::rounded(
                    pixels,
                    area.x,
                    area.y,
                    area.width,
                    area.height,
                    6,
                    Paint::Solid(bg),
                    Paint::Solid(p.paper),
                );
                let dirty = if active {
                    self.dirty()
                } else {
                    self.notebook.slots[i].dirty()
                };
                let pending = if active {
                    self.pending.is_some()
                } else {
                    self.notebook.slots[i].pending.is_some()
                };
                if self.tab_name(i) == b"Sem nome" {
                    let mut digits = [0u8; 20];
                    canvas::label(
                        pixels,
                        area.x + 8,
                        area.y + 5,
                        b"Nota",
                        crate::fonts::UI,
                        ink,
                        Paint::Solid(bg),
                    );
                    canvas::label(
                        pixels,
                        area.x + 42,
                        area.y + 5,
                        crate::files::number(self.notebook.labels[i], &mut digits),
                        crate::fonts::UI,
                        ink,
                        Paint::Solid(bg),
                    );
                } else {
                    controls::name_label(
                        pixels,
                        area.x + 8,
                        area.y + 5,
                        self.tab_name(i),
                        105,
                        ink,
                        Paint::Solid(bg),
                    );
                }
                canvas::label(
                    pixels,
                    area.x + 116,
                    area.y + 5,
                    if pending {
                        b"~"
                    } else if dirty {
                        b"*"
                    } else {
                        b" "
                    },
                    crate::fonts::UI,
                    ink,
                    Paint::Solid(bg),
                );
                canvas::label(
                    pixels,
                    area.x + 136,
                    area.y + 5,
                    b"x",
                    crate::fonts::UI,
                    ink,
                    Paint::Solid(bg),
                );
                row += 1;
            }
        }
        controls::button(pixels, theme, ADD_TAB, b"+", false);
    }
    pub fn tool_navigate(&mut self, key: Navigation) {
        if !self.tools.outline {
            return;
        }
        let count = crate::outline::entries(self.document.text.value()).count();
        let distance = if matches!(key, Navigation::PageUp | Navigation::PageDown) {
            8
        } else {
            1
        };
        self.tools.selected = if matches!(key, Navigation::Down | Navigation::PageDown) {
            self.tools
                .selected
                .saturating_add(distance)
                .min(count.saturating_sub(1))
        } else {
            self.tools.selected.saturating_sub(distance)
        };
    }
    pub fn tool_key(&mut self, byte: u8) {
        if self.tools.outline {
            if byte == 27 {
                self.tools.open = false;
                return;
            }
            let entry = crate::outline::entries(self.document.text.value())
                .nth(self.tools.selected)
                .map(|e| (e.start, e.task));
            if let Some((start, task)) = entry {
                if byte == b'\n' || byte == b'\r' {
                    self.document.text.cursor = start;
                    self.anchor = None;
                    self.document.sync_cursor();
                    self.tools.open = false;
                } else if byte == b' ' {
                    if let Some(at) = task {
                        let b = if self.document.text.bytes[at] == b' ' {
                            b'x'
                        } else {
                            b' '
                        };
                        self.replace(at, at + 1, &[b]);
                    }
                }
            }
            return;
        }
        self.tools.error = None;
        match byte {
            27 => self.tools.open = false,
            b'\n' | b'\r' => {
                let line = self
                    .tools
                    .line
                    .value()
                    .iter()
                    .fold(0usize, |v, &b| v * 10 + (b - b'0') as usize);
                match crate::text_tools::jump(&mut self.document, line) {
                    Ok(()) => {
                        self.anchor = None;
                        self.tools.open = false;
                    }
                    Err(error) => self.tools.error = Some(error),
                }
            }
            b'0'..=b'9' | 8 | 127 => {
                self.tools.line.key(byte);
            }
            _ => {}
        }
    }
    pub fn tool_click(&mut self, x: usize, y: usize) {
        use crate::text_tools as tools;
        if self.tools.outline {
            if controls::contains(tools::CLOSE, x, y) {
                self.tools.open = false;
            } else if controls::contains(crate::outline::TOGGLE, x, y) {
                self.tool_key(b' ');
            } else {
                let top = self.tools.selected / 8 * 8;
                for i in 0..8 {
                    if controls::contains(crate::outline::row(i), x, y)
                        && crate::outline::entries(self.document.text.value())
                            .nth(top + i)
                            .is_some()
                    {
                        self.tools.selected = top + i;
                        self.tool_key(b'\n');
                        break;
                    }
                }
            }
            return;
        }
        if controls::contains(tools::CLOSE, x, y) {
            self.tools.open = false;
        } else if controls::contains(tools::GO, x, y) {
            self.tool_key(b'\n');
        } else {
            for &(area, _, op) in &tools::TOOLS {
                if controls::contains(area, x, y) {
                    self.tool_transform(op);
                    break;
                }
            }
        }
    }
    pub fn tool_transform(&mut self, operation: crate::text_tools::Transform) {
        if !self.writable() {
            return;
        }
        self.history.sync(&self.document, self.revision);
        let selection = self.selection();
        match crate::text_tools::apply(&mut self.document, selection, operation) {
            Ok(report) => {
                self.edited(Ok(report.changed));
                if report.changed {
                    self.anchor = Some(report.start);
                }
                self.tools.error = None;
            }
            Err(error) => self.tools.error = Some(error),
        }
    }
    pub fn finish_transcript(&mut self) {
        self.document.sync_cursor();
        self.edited(Ok(self.document.text.len != 0));
        self.status = Some("Copia de ate 10 linhas visiveis do Terminal.");
    }
    pub fn dirty(&self) -> bool {
        self.revision != self.saved_revision
    }
    pub fn reset(&mut self) {
        self.locked &= !(1 << self.notebook.active);
        self.document = Document::new();
        self.advance_revision();
        self.clear_edit_state();
        self.saved_revision = self.revision;
        self.name = [0; 32];
        self.status = None;
    }
    pub fn import(&mut self, data: &crate::file_preview::Data) -> Result<(), &'static str> {
        if !self.writable() {
            return Err("Documento protegido contra edicao.");
        }
        if self.pending.is_some() {
            return Err("Espera pela gravacao.");
        }
        if data.error.is_some() || !data.valid() || data.total != data.len as u64 || !data.text() {
            return Err("Apenas texto ASCII completo ate 1024 bytes.");
        }
        self.document.load(&data.bytes[..data.len])?;
        self.advance_revision();
        self.clear_edit_state();
        self.saved_revision = 0;
        self.name = [0; 32];
        self.status = Some("Copia aberta. Guarda com um novo nome na RAM.");
        Ok(())
    }
    fn advance_revision(&mut self) {
        self.next_revision = self.next_revision.wrapping_add(1).max(1);
        self.revision = self.next_revision;
    }
    fn clear_edit_state(&mut self) {
        self.anchor = None;
        self.search.replace.open = false;
        self.search.open = false;
        self.search.editing = false;
        self.history.clear(&self.document, self.revision);
    }
    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        let b = self.document.text.cursor;
        (a != b).then_some((a.min(b), a.max(b)))
    }
    pub fn clipboard_len(&self) -> usize {
        self.clipboard.len
    }
    pub fn clear_clips(&mut self) {
        self.clips.clear();
        self.clipboard.bytes.fill(0);
        self.clipboard.clear();
    }
    fn range(&self) -> (usize, usize) {
        self.selection()
            .unwrap_or((self.document.text.cursor, self.document.text.cursor))
    }
    fn edited(&mut self, result: Result<bool, &'static str>) {
        match result {
            Ok(true) => {
                self.advance_revision();
                self.history.record(&self.document, self.revision);
                self.anchor = None;
                if self.pending.is_none() {
                    self.status = None;
                }
            }
            Ok(false) => {}
            Err(message) => self.status = Some(message),
        }
    }
    fn replace(&mut self, start: usize, end: usize, bytes: &[u8]) {
        if !self.writable() {
            return;
        }
        self.history.sync(&self.document, self.revision);
        let result = self.document.replace(start, end, bytes);
        self.edited(result);
    }
    fn copy(&mut self) -> bool {
        if let Some((start, end)) = self.selection() {
            self.clipboard.len = end - start;
            self.clipboard.cursor = self.clipboard.len;
            self.clipboard.bytes[..self.clipboard.len]
                .copy_from_slice(&self.document.text.bytes[start..end]);
            self.clips.push(self.clipboard.value());
            self.status = Some(self.clips.notice.map_or(
                "Texto copiado para a area de transferencia da sessao.",
                |r| r.message(),
            ));
            true
        } else {
            self.status = Some("Seleciona texto por arrasto, Shift+setas ou Ctrl+A.");
            false
        }
    }
    #[inline(never)]
    fn action(&mut self, action: Action) {
        if matches!(
            action,
            Action::Undo | Action::Redo | Action::Cut | Action::Paste
        ) && !self.writable()
        {
            return;
        }
        match action {
            Action::Undo | Action::Redo => {
                self.history.sync(&self.document, self.revision);
                let changed = match action {
                    Action::Undo => self.history.undo(&mut self.document, &mut self.revision),
                    _ => self.history.redo(&mut self.document, &mut self.revision),
                };
                if changed {
                    self.anchor = None;
                    self.search.editing = false;
                }
                self.status = Some(if changed {
                    "Historico aplicado."
                } else {
                    "Sem mais passos no historico."
                });
            }
            Action::Copy => {
                self.copy();
            }
            Action::Cut => {
                if self.copy() {
                    let (start, end) = self.range();
                    self.replace(start, end, &[]);
                }
            }
            Action::Paste => {
                if self.clipboard.len == 0 {
                    self.status = Some("A area de transferencia esta vazia.");
                    return;
                }
                let (start, end) = self.range();
                self.history.sync(&self.document, self.revision);
                let result = self.document.replace(start, end, self.clipboard.value());
                self.edited(result);
                self.search.editing = false;
            }
            Action::Find => {
                self.search.open = true;
                self.search.editing = true;
                self.status = None;
            }
        }
    }
    pub fn find(&mut self, reverse: bool, from_start: bool) {
        let boundary = if from_start {
            0
        } else if let Some((start, _)) = self.selection() {
            if reverse { start } else { start + 1 }
        } else {
            self.document.text.cursor
        };
        if let Some(at) = self
            .search
            .next(self.document.text.value(), boundary, reverse)
        {
            self.anchor = Some(at);
            self.document.text.cursor = at + self.search.query.len;
            self.document.sync_cursor();
        } else {
            self.anchor = None;
        }
    }
    pub fn escape(&mut self) -> bool {
        if self.tools.open {
            self.tools.open = false;
            return true;
        }
        if self.search.replace.open {
            self.search.replace.open = false;
            return true;
        }
        if self.search.open {
            self.search.open = false;
            self.search.editing = false;
            self.anchor = None;
            true
        } else {
            self.anchor.take().is_some()
        }
    }
    #[inline(never)]
    pub fn key(&mut self, byte: u8) {
        if byte == 15 && !self.search.replace.open {
            self.tools.open = true;
            self.tools.outline = true;
            self.tools.selected = 0;
            return;
        }
        if byte == 7 && !self.search.replace.open {
            self.tools.outline = false;
            self.tools.open = true;
            self.tools.line.clear();
            self.tools.error = None;
            return;
        }
        if byte == 18 && !self.search.replace.open {
            self.search.replace.open = true;
            self.search.replace.replacement_focus = false;
            self.search.replace.error = None;
            self.search.open = false;
            return;
        }
        if self.search.replace.open {
            match byte {
                27 => self.search.replace.open = false,
                b'\t' => {
                    self.search.replace.replacement_focus = !self.search.replace.replacement_focus
                }
                b'\n' | b'\r' => self.replace_matches(false),
                18 => self.replace_matches(true),
                _ => {
                    if self.search.replace.replacement_focus {
                        self.search.replace.value.key(byte);
                    } else {
                        self.search.query.key(byte);
                    }
                    self.search.replace.error = None;
                }
            }
            return;
        }
        let action = match byte {
            26 => Some(Action::Undo),
            25 => Some(Action::Redo),
            3 => Some(Action::Copy),
            24 => Some(Action::Cut),
            22 => Some(Action::Paste),
            6 => Some(Action::Find),
            _ => None,
        };
        if let Some(action) = action {
            self.action(action);
            return;
        }
        if self.search.open && self.search.editing {
            if byte == b'\n' || byte == 7 {
                self.find(false, false);
                self.search.editing = false;
            } else if self.search.query.key(byte) {
                self.find(false, true);
            }
            return;
        }
        if byte == 4 || byte == 11 {
            self.line_action(byte == 4);
            return;
        }
        if byte == 1 {
            self.anchor = Some(0);
            self.document.text.cursor = self.document.text.len;
            self.document.sync_cursor();
            return;
        }
        if byte == 7 && self.search.open {
            self.find(false, false);
            return;
        }
        let (mut start, mut end) = self.range();
        match byte {
            8 | 127 => {
                if start == end {
                    if byte == 8 {
                        start = start.saturating_sub(1);
                    } else {
                        end = (end + 1).min(self.document.text.len);
                    }
                }
                self.replace(start, end, &[]);
            }
            b'\t' => {
                let mut col = 0;
                self.document.visit(|i, _, c, _| {
                    if i == start {
                        col = c;
                    }
                });
                self.replace(start, end, &b"    "[..4 - col % 4]);
            }
            b'\n' | 32..=126 => self.replace(start, end, &[byte]),
            _ => {}
        }
    }
    fn line_action(&mut self, duplicate: bool) {
        if !self.writable() {
            return;
        }
        self.history.sync(&self.document, self.revision);
        let result = if duplicate {
            crate::text_navigation::duplicate(&mut self.document)
        } else {
            crate::text_navigation::delete_line(&mut self.document)
        };
        self.edited(result);
    }
    pub fn text_command(&mut self, command: crate::text_navigation::Command, select: bool) {
        use crate::text_navigation::{self as nav, Command as C};
        if self.search.replace.open || self.search.open && self.search.editing {
            return;
        }
        let cursor = self.document.text.cursor;
        let target = match command {
            C::WordLeft | C::DeleteBefore => nav::left(self.document.text.value(), cursor),
            C::WordRight | C::DeleteAfter => nav::right(self.document.text.value(), cursor),
            C::Start => 0,
            C::End => self.document.text.len,
        };
        if matches!(command, C::DeleteBefore | C::DeleteAfter) {
            let (start, end) = self
                .selection()
                .unwrap_or((cursor.min(target), cursor.max(target)));
            self.replace(start, end, &[]);
        } else {
            if select {
                self.anchor.get_or_insert(cursor);
            } else {
                self.anchor = None;
            }
            self.document.text.cursor = target;
            self.document.sync_cursor();
        }
    }
    pub fn replace_matches(&mut self, all: bool) {
        if !self.writable() {
            return;
        }
        let boundary = self
            .selection()
            .filter(|&(a, b)| {
                b - a == self.search.query.len && self.search.matches(self.document.text.value(), a)
            })
            .map(|(a, _)| a)
            .unwrap_or(self.document.text.cursor);
        self.history.sync(&self.document, self.revision);
        match crate::text_replace::apply(
            &mut self.document,
            self.search.query.value(),
            self.search.replace.value.value(),
            all,
            boundary,
        ) {
            Ok(report) => {
                self.search.replace.count = report.matches;
                self.search.replace.error = if report.matches == 0 {
                    Some("Nenhuma ocorrencia encontrada.")
                } else {
                    None
                };
                if report.changed {
                    self.edited(Ok(true));
                }
                self.anchor = None;
            }
            Err(error) => self.search.replace.error = Some(error),
        }
    }
    pub fn edit(&mut self, key: Edit) {
        if self.search.replace.open {
            if self.search.replace.replacement_focus {
                self.search.replace.value.edit(key);
            } else {
                self.search.query.edit(key);
            }
            return;
        }
        if self.search.open && self.search.editing {
            self.search.query.edit(key);
            return;
        }
        if let Some((start, end)) = self.selection() {
            if matches!(key, Edit::Left | Edit::Right) {
                self.document.text.cursor = if key == Edit::Left { start } else { end };
                self.document.sync_cursor();
                self.anchor = None;
                return;
            }
        }
        self.anchor = None;
        self.document.edit(key);
    }
    pub fn navigate(&mut self, key: Navigation) {
        if self.search.replace.open {
            return;
        }
        self.search.editing = false;
        self.anchor = None;
        self.document.navigate(key);
    }
    pub fn select_edit(&mut self, key: Edit) {
        if self.search.replace.open {
            self.edit(key);
            return;
        }
        if self.search.open && self.search.editing {
            self.search.query.edit(key);
            return;
        }
        self.anchor.get_or_insert(self.document.text.cursor);
        self.document.edit(key);
    }
    pub fn select_navigate(&mut self, key: Navigation) {
        if self.search.replace.open {
            return;
        }
        self.search.editing = false;
        self.anchor.get_or_insert(self.document.text.cursor);
        self.document.navigate(key);
    }
    #[inline(never)]
    pub fn click(&mut self, x: usize, y: usize) {
        if controls::contains(crate::outline::OPEN, x, y) && !self.search.open {
            self.key(15);
            return;
        }
        if self.tools.open {
            self.tool_click(x, y);
            return;
        }
        if controls::contains(crate::text_tools::OPEN, x, y)
            && !self.search.open
            && !self.search.replace.open
            && self.status.is_none()
        {
            self.key(7);
            return;
        }
        if self.search.replace.open {
            use crate::text_replace as r;
            if controls::contains(r::QUERY, x, y) {
                self.search.replace.replacement_focus = false;
            }
            if controls::contains(r::VALUE, x, y) {
                self.search.replace.replacement_focus = true;
            }
            if controls::contains(r::ONE, x, y) {
                self.replace_matches(false);
            }
            if controls::contains(r::ALL, x, y) {
                self.replace_matches(true);
            }
            if controls::contains(r::CLOSE, x, y) {
                self.search.replace.open = false;
            }
            return;
        }
        if controls::contains(REPLACE, x, y) {
            self.key(18);
            return;
        }
        if !self.search.open && self.status.is_none() {
            if controls::contains(DUPLICATE_LINE, x, y) {
                self.line_action(true);
                return;
            }
            if controls::contains(DELETE_LINE, x, y) {
                self.line_action(false);
                return;
            }
        }
        for &(area, _, action) in &TOOLS {
            if controls::contains(area, x, y) {
                self.action(action);
                return;
            }
        }
        if self.search.open {
            if controls::contains(QUERY, x, y) {
                self.search.editing = true;
                return;
            }
            if controls::contains(PREVIOUS, x, y) {
                self.find(true, false);
                return;
            }
            if controls::contains(NEXT, x, y) {
                self.find(false, false);
                return;
            }
            if controls::contains(CLOSE, x, y) {
                self.escape();
                return;
            }
        }
        if controls::contains(BODY, x, y) {
            self.anchor = None;
            self.search.editing = false;
            self.document.point(
                self.document.top + y.saturating_sub(TEXT_Y) / 16,
                x.saturating_sub(64) / 8,
            );
        }
    }
    pub fn complete(&mut self, completion: crate::document_ops::Completion) -> bool {
        if crate::notebook::complete(
            completion,
            self.revision,
            &mut self.pending,
            &mut self.name,
            &mut self.saved_revision,
            &mut self.status,
        ) {
            self.completion_notice = self.status;
            return true;
        }
        for i in 0..crate::notebook::CAPACITY {
            if i != self.notebook.active
                && self.notebook.live[i]
                && self.notebook.slots[i].complete(completion)
            {
                self.completion_notice = self.notebook.slots[i].status;
                return true;
            }
        }
        false
    }

    #[inline(never)]
    pub fn paint(&self, pixels: &mut impl Pixels, theme: &Theme) {
        let p = &theme.palette;
        canvas::rect(pixels, 32, 100, 736, 400, Paint::Solid(p.paper));
        self.paint_tabs(pixels, theme);
        let len = self.name.iter().position(|&b| b == 0).unwrap_or(32);
        controls::name_label(
            pixels,
            56,
            150,
            if len == 0 {
                b"Sem nome"
            } else {
                &self.name[..len]
            },
            290,
            p.ink,
            Paint::Solid(p.paper),
        );
        controls::text(
            pixels,
            theme,
            368,
            150,
            if self.is_locked() {
                b"Protegido"
            } else if self.dirty() {
                b"Alterado"
            } else {
                b"Sem alteracoes"
            },
            true,
        );
        controls::button(pixels, theme, NEW, b"Limpar", false);
        controls::button(
            pixels,
            theme,
            SAVE,
            if self.pending.is_some() {
                b"A guardar..."
            } else {
                b"Guardar como"
            },
            false,
        );
        for &(area, label, action) in &TOOLS {
            let selected = matches!(action, Action::Find) && self.search.open;
            controls::button(pixels, theme, area, label, selected);
        }
        canvas::rect(pixels, 56, 201, 688, 1, Paint::Solid(p.window_rule));
        if self.document.text.len == 0 {
            controls::text(
                pixels,
                theme,
                64,
                TEXT_Y,
                b"Escreve aqui a tua nota...",
                true,
            );
        }
        let selection = self.selection();
        self.document.visit(|index, row, col, byte| {
            if byte.is_some()
                && selection.is_some_and(|(a, b)| (a..b).contains(&index))
                && row >= self.document.top
                && row < self.document.top + LINES
            {
                canvas::rect(
                    pixels,
                    64 + col * 8,
                    TEXT_Y + (row - self.document.top) * 16,
                    8,
                    16,
                    Paint::Solid(p.accent),
                );
            }
        });
        self.document.visit(|index, row, col, byte| {
            if row >= self.document.top && row < self.document.top + LINES {
                if let Some(byte @ 32..=126) = byte {
                    let selected = selection.is_some_and(|(a, b)| (a..b).contains(&index));
                    canvas::label(
                        pixels,
                        64 + col * 8,
                        TEXT_Y + (row - self.document.top) * 16,
                        &[byte],
                        MONO,
                        if selected { p.paper } else { p.ink },
                        Paint::Solid(if selected { p.accent } else { p.paper }),
                    );
                }
            }
        });
        let (row, col) = self.document.position();
        if !self.search.editing && row >= self.document.top && row < self.document.top + LINES {
            canvas::rect(
                pixels,
                64 + col * 8,
                TEXT_Y + (row - self.document.top) * 16,
                crate::accessibility::caret_width(theme),
                14,
                Paint::Solid(p.accent),
            );
        }
        controls::text(pixels, theme, 56, 446, b"Bytes", true);
        controls::number(pixels, theme, 104, 446, self.document.text.len as u64);
        controls::text(pixels, theme, 240, 446, b"Linha", true);
        controls::number(pixels, theme, 288, 446, (row + 1) as u64);
        controls::text(pixels, theme, 368, 446, b"Coluna", true);
        controls::number(pixels, theme, 424, 446, (col + 1) as u64);
        if let Some((start, end)) = selection {
            controls::text(pixels, theme, 532, 446, b"Selecao", true);
            controls::number(pixels, theme, 600, 446, (end - start) as u64);
        }
        controls::button(
            pixels,
            theme,
            REPLACE,
            b"Substituir",
            self.search.replace.open,
        );
        if self.search.replace.open {
            self.search
                .replace
                .paint(pixels, theme, self.search.query.value());
            return;
        }
        if self.search.open {
            controls::button(pixels, theme, QUERY, b"", self.search.editing);
            let (ink, bg) = if self.search.editing {
                (p.paper, p.accent)
            } else {
                (p.ink, p.menu)
            };
            canvas::label(
                pixels,
                64,
                475,
                if self.search.query.len == 0 {
                    b"Pesquisar texto..."
                } else {
                    self.search.query.value()
                },
                crate::fonts::UI,
                ink,
                Paint::Solid(bg),
            );
            if self.search.editing {
                let x = 64
                    + crate::fonts::UI
                        .measure(&self.search.query.value()[..self.search.query.cursor]);
                canvas::rect(
                    pixels,
                    x,
                    475,
                    crate::accessibility::caret_width(theme),
                    14,
                    Paint::Solid(p.paper),
                );
            }
            controls::number(
                pixels,
                theme,
                374,
                475,
                self.search.count(self.document.text.value()) as u64,
            );
            controls::text(pixels, theme, 398, 475, b"vezes", true);
            controls::button(pixels, theme, PREVIOUS, b"Anterior", false);
            controls::button(pixels, theme, NEXT, b"Seguinte", false);
            controls::button(pixels, theme, CLOSE, b"Fechar", false);
            return;
        }
        if self.status.is_none() {
            controls::button(
                pixels,
                theme,
                crate::text_tools::OPEN,
                b"Ferramentas",
                false,
            );
            controls::button(pixels, theme, DUPLICATE_LINE, b"Duplicar (Ctrl+D)", false);
            controls::button(pixels, theme, DELETE_LINE, b"Apagar (Ctrl+K)", false);
            controls::text(pixels, theme, 382, 476, b"Ctrl+G", true);
            controls::button(pixels, theme, crate::outline::OPEN, b"Estrutura", false);
            return;
        }
        controls::text(
            pixels,
            theme,
            56,
            476,
            self.status
                .unwrap_or("Arrasta para selecionar. Ctrl+Z/Y desfaz/refaz. Ctrl+F pesquisa.")
                .as_bytes(),
            true,
        );
    }
}
