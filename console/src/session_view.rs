//! Shared session panels: bounded navigation, semantic colours, no service calls.
use crate::{
    actions::{self, App},
    canvas::{self, Paint, Pixels},
    controls,
    desktop_events::Event,
    keyboard::Navigation,
    layout::Rect,
    session::{Panel, State},
    theme::Theme,
    workspace::{Command, Workspace},
};
pub const PANEL: Rect = Rect::new(132, 78, 536, 438);
pub const CLOSE: Rect = Rect::new(576, 96, 72, 28);
pub const MARK: Rect = Rect::new(152, 472, 120, 28);
pub const CLEAR: Rect = Rect::new(288, 472, 120, 28);
pub const TOAST: Rect = Rect::new(448, 32, 328, 54);
pub const DISMISS: Rect = Rect::new(744, 38, 24, 24);
const ROW_Y: usize = 148;
const ROW_H: usize = 50;
const PAGE: usize = 6;

fn count(w: &Workspace) -> usize {
    if w.session.panel == Panel::Overview {
        w.session.count()
    } else {
        w.activity.len
    }
}
fn selected(w: &Workspace) -> usize {
    if w.session.panel == Panel::Activity {
        if let Some(seq) = w.activity.selected {
            return (0..w.activity.len)
                .find(|&i| w.activity.at(i).is_some_and(|n| n.sequence == seq))
                .unwrap_or(0);
        }
    }
    w.session.selected.min(count(w).saturating_sub(1))
}
fn select(w: &mut Workspace, row: usize) {
    w.session.selected = row;
    if w.session.panel == Panel::Activity {
        w.activity.selected = w.activity.at(row).map(|n| n.sequence);
    }
}
fn activate(w: &mut Workspace) -> Command {
    let row = selected(w);
    if w.session.panel == Panel::Overview {
        if let Some(app) = w.session.at(row) {
            return w.open(app);
        }
        w.session.panel = Panel::None;
        w.launcher.show();
    } else if let Some(notice) = w.activity.at(row) {
        w.activity.mark(notice.sequence);
        return w.open(notice.app);
    }
    Command::Paint
}
/// A panel consumes every intent, including clicks outside it.
pub fn handle(w: &mut Workspace, event: Event) -> Command {
    if w.session.panel == Panel::Activity {
        return crate::notice_centre::handle(w, event);
    }
    let row = selected(w);
    let total = count(w);
    match event {
        Event::Key(27) => w.session.panel = Panel::None,
        Event::Key(b'\n') => return activate(w),
        Event::Key(b'\t') => select(w, if total == 0 { 0 } else { (row + 1) % total }),
        Event::Navigate(key) => select(
            w,
            match key {
                Navigation::Up => row.saturating_sub(1),
                Navigation::Down => (row + 1).min(total.saturating_sub(1)),
                Navigation::PageUp => row.saturating_sub(PAGE),
                Navigation::PageDown => (row + PAGE).min(total.saturating_sub(1)),
            },
        ),
        Event::Key(b' ') if w.session.panel == Panel::Activity => {
            if let Some(n) = w.activity.at(row) {
                w.activity.mark(n.sequence);
            }
        }
        Event::Click(x, y)
            if controls::contains(CLOSE, x, y) || !controls::contains(PANEL, x, y) =>
        {
            w.session.panel = Panel::None
        }
        Event::Click(x, y)
            if w.session.panel == Panel::Activity && controls::contains(MARK, x, y) =>
        {
            w.activity.mark_all()
        }
        Event::Click(x, y)
            if w.session.panel == Panel::Activity && controls::contains(CLEAR, x, y) =>
        {
            w.activity.clear_read();
            select(w, 0);
        }
        Event::Click(x, y)
            if (152..648).contains(&x) && (ROW_Y..ROW_Y + PAGE * ROW_H).contains(&y) =>
        {
            let top = row / PAGE * PAGE;
            let index = top + (y - ROW_Y) / ROW_H;
            if index < total {
                select(w, index);
                return activate(w);
            }
        }
        _ => {}
    }
    Command::Paint
}

#[inline(never)]
pub fn paint(w: &Workspace, pixels: &mut impl Pixels, theme: &Theme) {
    let p = &theme.palette;
    let bg = Paint::Solid(p.paper);
    let layout = w.session.layout();
    if !crate::layout::aqua_shell() {
    // Keep an explicit unread count even when the history is empty.
    canvas::rect(pixels, 640, 0, 44, 27, Paint::Solid(p.menu));
    canvas::label(
        pixels,
        642,
        4,
        b"F11",
        crate::fonts::UI,
        p.muted,
        Paint::Solid(p.menu),
    );
    canvas::label(
        pixels,
        666,
        4,
        &[
            b'0' + (w.activity.unread() / 10) as u8,
            b'0' + (w.activity.unread() % 10) as u8,
        ],
        crate::fonts::UI,
        if w.activity.unread() > 0 {
            p.accent
        } else {
            p.muted
        },
        Paint::Solid(p.menu),
    );
    let dock = layout.dock(crate::desktop_style::dock_actions(theme).count());
    for (i, action) in crate::desktop_style::dock_actions(theme).enumerate() {
        if let Some(app) = actions::app(action.effect) {
            let x = layout.icon_x(dock, i);
            canvas::rect(pixels, x + 13, dock.y + 41, 10, 4, theme.dock());
            match w.session.state(app) {
                State::Open => canvas::rect(
                    pixels,
                    x + 16,
                    dock.y + 42,
                    4,
                    2,
                    Paint::Solid(if w.session.visible == Some(app) {
                        p.accent
                    } else {
                        p.dock_ink
                    }),
                ),
                State::Minimized => canvas::rect(
                    pixels,
                    x + 14,
                    dock.y + 42,
                    8,
                    1,
                    Paint::Solid(p.dock_muted),
                ),
                State::Closed => {}
            }
        }
    }
    }
    if w.session.panel == Panel::None {
        if !w.launcher.open {
            if let Some(n) = w
                .activity
                .at(0)
                .filter(|n| Some(n.sequence) == w.activity.toast)
            {
                canvas::rounded(
                    pixels,
                    TOAST.x,
                    TOAST.y,
                    TOAST.width,
                    TOAST.height,
                    9,
                    bg,
                    Paint::Wallpaper(theme.wallpaper),
                );
                controls::name_label(
                    pixels,
                    460,
                    38,
                    n.title,
                    278,
                    if n.success { p.accent } else { p.ink },
                    bg,
                );
                let len = n.name.iter().position(|&b| b == 0).unwrap_or(32);
                controls::name_label(pixels, 460, 61, &n.name[..len], 278, p.muted, bg);
                controls::button(pixels, theme, DISMISS, b"x", false);
            }
        }
        return;
    }
    if w.session.panel == Panel::Activity {
        crate::notice_centre::paint(w, pixels, theme);
        return;
    }
    canvas::rounded(
        pixels,
        PANEL.x,
        PANEL.y,
        PANEL.width,
        PANEL.height,
        12,
        Paint::Solid(p.window_border),
        bg,
    );
    canvas::rounded(
        pixels,
        PANEL.x + 1,
        PANEL.y + 1,
        PANEL.width - 2,
        PANEL.height - 2,
        11,
        bg,
        Paint::Solid(p.window_border),
    );
    controls::text(
        pixels,
        theme,
        152,
        100,
        if w.session.panel == Panel::Overview {
            b"Vistas abertas - F10"
        } else {
            b"Notificacoes - F11"
        },
        false,
    );
    controls::button(pixels, theme, CLOSE, b"Fechar", false);
    let row = selected(w);
    let total = count(w);
    let top = row / PAGE * PAGE;
    if total == 0 {
        controls::text(
            pixels,
            theme,
            164,
            182,
            if w.session.panel == Panel::Overview {
                b"Sem vistas abertas. Enter pesquisa aplicacoes."
            } else {
                b"Sem operacoes registadas nesta sessao."
            },
            true,
        );
    }
    for i in top..(top + PAGE).min(total) {
        let y = ROW_Y + (i - top) * ROW_H;
        let selected = i == row;
        let (ink, muted, fill) = if selected {
            (p.paper, p.paper, Paint::Solid(p.accent))
        } else {
            (p.ink, p.muted, bg)
        };
        canvas::rounded(pixels, 152, y, 496, 46, 6, fill, bg);
        if w.session.panel == Panel::Overview {
            if let Some(app) = w.session.at(i) {
                if let Some(entry) = actions::by_id(app as u8).and_then(|a| a.dock) {
                    crate::components::icon(pixels, 160, y + 5, entry.icon, fill, theme, layout);
                }
                canvas::label(
                    pixels,
                    206,
                    y + 3,
                    actions::title(app as u8),
                    crate::fonts::UI,
                    ink,
                    fill,
                );
                canvas::label(
                    pixels,
                    206,
                    y + 23,
                    if app == App::Notes
                        && w.notes.any_dirty()
                        && w.session.state(app) == State::Minimized
                    {
                        b"Minimizada - rascunho com alteracoes"
                    } else if app == App::Notes && w.notes.any_dirty() {
                        b"Rascunho com alteracoes"
                    } else if w.session.state(app) == State::Minimized {
                        b"Minimizada - Enter restaura"
                    } else {
                        b"Aberta - Enter mostra"
                    },
                    crate::fonts::UI,
                    muted,
                    fill,
                );
            }
        } else if let Some(n) = w.activity.at(i) {
            canvas::label(pixels, 164, y + 2, n.title, crate::fonts::UI, ink, fill);
            let len = n.name.iter().position(|&b| b == 0).unwrap_or(32);
            controls::name_label(pixels, 366, y + 2, &n.name[..len], 208, ink, fill);
            controls::name_label(pixels, 164, y + 23, n.detail.as_bytes(), 464, muted, fill);
            canvas::label(
                pixels,
                588,
                y + 2,
                if n.read { b"Lida" } else { b"Nova" },
                crate::fonts::UI,
                ink,
                fill,
            );
        }
    }
    if w.session.panel == Panel::Activity {
        controls::button(pixels, theme, MARK, b"Marcar lidas", false);
        controls::button(pixels, theme, CLEAR, b"Limpar lidas", false);
        controls::number(pixels, theme, 426, 478, w.activity.dropped);
        controls::text(pixels, theme, 456, 478, b"fora do historico", true);
    } else {
        controls::text(
            pixels,
            theme,
            152,
            478,
            b"Fechar vistas preserva os dados das aplicacoes.",
            true,
        );
    }
    controls::text(
        pixels,
        theme,
        152,
        450,
        b"Setas escolhem. Enter abre. Esc regressa.",
        true,
    );
}
