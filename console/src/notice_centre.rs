//! Searchable notification metadata. Selection and deletion use sequence identities.
use crate::{
    activity::{Activity, Notice},
    buffer::Buffer,
    canvas::{Paint, Pixels},
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    session::Panel,
    session_view::{CLEAR, CLOSE, MARK, PANEL},
    theme::Theme,
    workspace::{Command, Workspace},
};
pub const FIELD: Rect = Rect::new(152, 120, 404, 26);
pub const FILTER: Rect = Rect::new(330, 96, 76, 24);
pub const QUIET: Rect = Rect::new(416, 96, 140, 24);
pub const DETAIL: Rect = Rect::new(424, 472, 100, 28);
pub const DELETE: Rect = Rect::new(536, 472, 112, 28);
const PAGE: usize = 6;
pub struct Centre {
    pub query: Buffer<32>,
    pub filter: u8,
    pub preview: bool,
    pub top: usize,
    pub armed: Option<u64>,
    pub status: Option<&'static str>,
}
impl Centre {
    pub const fn new() -> Self {
        Self {
            query: Buffer::new(),
            filter: 0,
            preview: false,
            top: 0,
            armed: None,
            status: None,
        }
    }
    pub fn accepts(&self, n: &Notice) -> bool {
        (self.filter == 0 || self.filter == 1 && !n.read || self.filter == 2 && !n.success)
            && self
                .query
                .value()
                .split(u8::is_ascii_whitespace)
                .filter(|q| !q.is_empty())
                .all(|q| {
                    [n.title, n.detail.as_bytes(), name(n)]
                        .iter()
                        .any(|b| crate::desktop_hub::matches(b, q))
                })
    }
    pub fn at_ref<'a>(&self, a: &'a Activity, row: usize) -> Option<&'a Notice> {
        (0..a.len)
            .filter_map(|i| a.by_row(i))
            .filter(|n| self.accepts(n))
            .nth(row)
    }
    pub fn at(&self, a: &Activity, row: usize) -> Option<Notice> {
        self.at_ref(a, row).copied()
    }
    pub fn count(&self, a: &Activity) -> usize {
        (0..a.len)
            .filter_map(|i| a.at(i))
            .filter(|n| self.accepts(n))
            .count()
    }
    pub fn show(&mut self) {
        self.query.clear();
        self.filter = 0;
        self.preview = false;
        self.top = 0;
        self.armed = None;
        self.status = None;
    }
}
fn name(n: &Notice) -> &[u8] {
    &n.name[..n.name.iter().position(|&b| b == 0).unwrap_or(32)]
}
fn refresh(w: &mut Workspace) {
    w.activity.selected = w.portal.notices.at(&w.activity, 0).map(|n| n.sequence);
    w.portal.notices.armed = None;
    w.portal.notices.status = None;
    w.portal.notices.top = 0;
}
fn selected(w: &Workspace) -> Option<&Notice> {
    w.activity
        .selected
        .and_then(|id| w.activity.get(id))
        .filter(|n| w.portal.notices.accepts(n))
}
fn select(w: &mut Workspace, row: usize) {
    w.activity.selected = w.portal.notices.at(&w.activity, row).map(|n| n.sequence);
    w.session.selected = row;
    w.portal.notices.armed = None;
    w.portal.notices.status = None;
    w.portal.notices.top = 0;
}
fn current_row(w: &Workspace) -> Option<usize> {
    (0..w.portal.notices.count(&w.activity)).find(|&i| {
        w.portal
            .notices
            .at(&w.activity, i)
            .is_some_and(|n| Some(n.sequence) == w.activity.selected)
    })
}
fn activate(w: &mut Workspace) -> Command {
    if let Some(n) = selected(w) {
        let (id, app) = (n.sequence, n.app);
        w.activity.mark(id);
        w.open(app)
    } else {
        w.portal.notices.status = Some("Aviso indisponivel; seleciona novamente.");
        Command::Paint
    }
}
fn paragraphs(n: &Notice) -> [&[u8]; 3] {
    [n.title, name(n), n.detail.as_bytes()]
}
#[inline(never)]
pub fn handle(w: &mut Workspace, e: Event) -> Command {
    match e {
        Event::Key(27) => w.session.panel = Panel::None,
        Event::Key(10 | 13) => return activate(w),
        Event::Key(9) => {
            w.portal.notices.filter = (w.portal.notices.filter + 1) % 3;
            w.portal.notices.preview = false;
            refresh(w);
        }
        Event::Key(32) if w.portal.notices.query.len == 0 => {
            if let Some(n) = selected(w) {
                let id = n.sequence;
                w.activity.mark(id);
                w.portal.notices.armed = None;
                if w.activity
                    .get(id)
                    .is_some_and(|n| !w.portal.notices.accepts(n))
                {
                    refresh(w);
                }
            }
        }
        Event::Key(b) => {
            if w.portal.notices.query.key(b) {
                w.portal.notices.preview = false;
                refresh(w);
            } else if (32..=126).contains(&b) {
                w.portal.notices.status = Some("Filtro: maximo de 32 caracteres.");
            }
        }
        Event::Edit(k) => w.portal.notices.query.edit(k),
        Event::Navigate(k) => {
            w.portal.notices.armed = None;
            if w.portal.notices.preview && matches!(k, Navigation::PageUp | Navigation::PageDown) {
                let end = selected(w).map_or(0, |n| {
                    paragraphs(n)
                        .iter()
                        .map(|b| crate::context_help::line_count(b, 472) + 1)
                        .sum::<usize>()
                        .saturating_sub(13)
                });
                w.portal.notices.top = if k == Navigation::PageUp {
                    w.portal.notices.top.saturating_sub(12)
                } else {
                    (w.portal.notices.top + 12).min(end)
                };
            } else {
                let row = current_row(w).unwrap_or(0);
                let step = if matches!(k, Navigation::PageUp | Navigation::PageDown) {
                    PAGE
                } else {
                    1
                };
                let next = if matches!(k, Navigation::Down | Navigation::PageDown) {
                    (row + step).min(w.portal.notices.count(&w.activity).saturating_sub(1))
                } else {
                    row.saturating_sub(step)
                };
                select(w, next);
            }
        }
        Event::Click(x, y) => {
            if controls::contains(CLOSE, x, y) || !controls::contains(PANEL, x, y) {
                w.session.panel = Panel::None;
            } else if controls::contains(FILTER, x, y) {
                w.portal.notices.filter = (w.portal.notices.filter + 1) % 3;
                w.portal.notices.preview = false;
                refresh(w);
            } else if controls::contains(QUIET, x, y) {
                w.activity.quiet = !w.activity.quiet;
                if w.activity.quiet {
                    w.activity.toast = None;
                }
                w.portal.notices.armed = None;
            } else if controls::contains(MARK, x, y) {
                w.activity.mark_all();
                w.portal.notices.armed = None;
                if selected(w).is_none() {
                    refresh(w);
                }
            } else if controls::contains(CLEAR, x, y) {
                w.activity.clear_read();
                refresh(w);
            } else if controls::contains(DETAIL, x, y) {
                w.portal.notices.preview = !w.portal.notices.preview;
                w.portal.notices.top = 0;
                w.portal.notices.armed = None;
            } else if controls::contains(DELETE, x, y) {
                if let Some(n) = selected(w) {
                    if w.portal.notices.armed == Some(n.sequence) {
                        w.activity.remove(n.sequence);
                        refresh(w);
                    } else {
                        w.portal.notices.armed = Some(n.sequence);
                        w.portal.notices.status =
                            Some("Apagar novamente confirma; navegar cancela.");
                    }
                } else {
                    w.portal.notices.status = Some("Aviso indisponivel; seleciona novamente.");
                }
            } else if !w.portal.notices.preview
                && (152..648).contains(&x)
                && (148..448).contains(&y)
            {
                let row = current_row(w).unwrap_or(0) / PAGE * PAGE + (y - 148) / 50;
                if row < w.portal.notices.count(&w.activity) {
                    select(w, row);
                    return activate(w);
                }
            }
        }
        _ => {}
    }
    Command::Paint
}
#[inline(never)]
pub fn paint(w: &Workspace, p: &mut dyn Pixels, t: &Theme) {
    let c = &w.portal.notices;
    let bg = Paint::Solid(t.palette.paper);
    crate::canvas::rounded(
        p,
        PANEL.x,
        PANEL.y,
        PANEL.width,
        PANEL.height,
        12,
        bg,
        Paint::Solid(t.palette.window_border),
    );
    controls::text(p, t, 152, 100, b"Notificacoes - F11", false);
    controls::button(p, t, CLOSE, b"Fechar", false);
    controls::button(
        p,
        t,
        FILTER,
        match c.filter {
            1 => b"Nao lidas",
            2 => b"Falhas",
            _ => b"Todas",
        },
        false,
    );
    controls::button(
        p,
        t,
        QUIET,
        if w.activity.quiet {
            b"Silencio: sim"
        } else {
            b"Silencio: nao"
        },
        false,
    );
    crate::input_field::paint(p, t, FIELD, &c.query, true);
    if c.preview {
        if let Some(n) = selected(w) {
            let mut line = 0;
            for bytes in paragraphs(n) {
                crate::context_help::lines(bytes, 472, &mut |_, b| {
                    if line >= c.top && line < c.top + 12 {
                        controls::name_label(
                            p,
                            164,
                            156 + (line - c.top) * 22,
                            b,
                            472,
                            t.palette.ink,
                            bg,
                        );
                    }
                    line += 1;
                });
                line += 1;
            }
        } else {
            controls::text(
                p,
                t,
                164,
                182,
                b"Aviso indisponivel; seleciona novamente.",
                true,
            );
        }
    } else {
        let row = current_row(w);
        let top = row.unwrap_or(0) / PAGE * PAGE;
        let total = c.count(&w.activity);
        if total == 0 {
            controls::text(
                p,
                t,
                164,
                182,
                b"Sem operacoes registadas nesta colecao.",
                true,
            );
        }
        for i in top..(top + PAGE).min(total) {
            let n = c.at_ref(&w.activity, i).unwrap();
            let y = 148 + (i - top) * 50;
            let active = Some(n.sequence) == w.activity.selected;
            let fill = Paint::Solid(if active {
                t.palette.accent
            } else {
                t.palette.paper
            });
            let ink = if active {
                t.palette.paper
            } else {
                t.palette.ink
            };
            crate::canvas::rounded(p, 152, y, 496, 46, 6, fill, bg);
            controls::name_label(p, 164, y + 2, n.title, 192, ink, fill);
            controls::name_label(p, 366, y + 2, name(n), 208, ink, fill);
            controls::name_label(p, 164, y + 23, n.detail.as_bytes(), 464, ink, fill);
            controls::name_label(
                p,
                588,
                y + 2,
                if n.read { b"Lida" } else { b"Nova" },
                56,
                ink,
                fill,
            );
        }
    }
    if let Some(status) = c.status {
        controls::name_label(p, 152, 450, status.as_bytes(), 496, t.palette.muted, bg);
    } else {
        controls::name_label(
            p,
            152,
            450,
            b"Tab filtra. Enter abre. Fora do historico:",
            344,
            t.palette.muted,
            bg,
        );
        let mut digits = [0; 20];
        let mut at = 20;
        let mut value = w.activity.dropped;
        loop {
            at -= 1;
            digits[at] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                break;
            }
        }
        controls::name_label(p, 500, 450, &digits[at..], 140, t.palette.muted, bg);
    }
    controls::button(p, t, MARK, b"Marcar lidas", false);
    controls::button(p, t, CLEAR, b"Limpar lidas", false);
    controls::button(
        p,
        t,
        DETAIL,
        if c.preview { b"Lista" } else { b"Detalhes" },
        false,
    );
    controls::button(p, t, DELETE, b"Apagar", false);
}
