//! Provider-owned captures. Later input and fresh snapshots cancel stale targets.
use crate::{
    actions::App,
    controls,
    layout::Rect,
    pointer_events::{Intent, Phase},
    scrollbar::{self, Scroll},
    workspace::{Command, Workspace},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Notes,
    Files,
    Preview,
    Monitor,
}
#[derive(Clone, Copy)]
pub enum Capture {
    Text {
        id: usize,
        anchor: usize,
        tab: usize,
    },
    Bar {
        id: usize,
        target: Target,
        grab: usize,
    },
}
impl Capture {
    pub fn id(self) -> usize {
        match self {
            Self::Text { id, .. } | Self::Bar { id, .. } => id,
        }
    }
}
pub fn scroll(w: &Workspace, target: Target) -> Scroll {
    match target {
        Target::Notes => Scroll::new(
            w.notes.document.rows(),
            crate::document::LINES,
            w.notes.document.top,
        ),
        Target::Files => Scroll::new(w.files.visible.div_ceil(8).max(1), 1, w.files.page),
        Target::Preview => w
            .files
            .preview
            .as_ref()
            .map(|p| Scroll::new(p.pages(), 1, p.page))
            .unwrap_or(Scroll::new(0, 1, 0)),
        Target::Monitor => Scroll::new(w.monitor.pages(), 1, w.monitor.page),
    }
}
pub fn area(target: Target) -> Rect {
    match target {
        Target::Notes => scrollbar::NOTES,
        Target::Files => scrollbar::FILES,
        Target::Preview => scrollbar::PREVIEW,
        Target::Monitor => scrollbar::MONITOR,
    }
}
fn set(w: &mut Workspace, target: Target, top: usize) {
    let top = top.min(scroll(w, target).limit());
    match target {
        Target::Notes => w.notes.document.top = top,
        Target::Files => w.files.page = top,
        Target::Preview => {
            if let Some(p) = w.files.preview.as_mut() {
                p.page = top;
            }
        }
        Target::Monitor => w.monitor.page = top,
    }
}
pub fn target(w: &Workspace) -> Option<Target> {
    if w.workbench.open { return None; }
    match w.active {
        App::Notes if w.notes.tools.open => None,
        App::Notes => Some(Target::Notes),
        App::Files
            if w.files.places.mode != crate::file_places::Mode::Directory
                && w.files.preview.is_none() =>
        {
            None
        }
        App::Files if w.files.inspection.is_some() => None,
        App::Files if w.files.preview.is_some() => Some(Target::Preview),
        App::Files => Some(Target::Files),
        App::Processes => Some(Target::Monitor),
        _ => None,
    }
}
pub fn paint(w: &Workspace, pixels: &mut impl crate::canvas::Pixels, theme: &crate::theme::Theme) {
    if let Some(target) = target(w) {
        scrollbar::paint(pixels, theme, area(target), scroll(w, target));
    }
}
pub fn handle(w: &mut Workspace, intent: Intent) -> Command {
    if intent.id == 0 || intent.id <= w.pointer_cancelled {
        return Command::None;
    }
    let enabled = w.session.visible == Some(w.active)
        && !w.workbench.open
        && w.dialog.is_none()
        && !(w.active == App::Notes && (w.notes.search.replace.open || w.notes.tools.open))
        && !w.launcher.open
        && w.session.panel == crate::session::Panel::None;
    if intent.phase == Phase::Start {
        w.pointer_capture = None;
        if enabled {
            if let Some(target) = target(w) {
                let model = scroll(w, target);
                let track = area(target);
                if model.limit() > 0 && controls::contains(track, intent.x, intent.y) {
                    let (top, grab) = model.press(track, intent.y);
                    set(w, target, top);
                    w.pointer_capture = grab.map(|grab| Capture::Bar {
                        id: intent.id,
                        target,
                        grab,
                    });
                    return Command::Paint;
                }
            }
        }
        let text = enabled
            && w.active == App::Notes
            && controls::contains(crate::notes::BODY, intent.x, intent.y);
        let command = w.handle(crate::desktop_events::Event::Click(intent.x, intent.y));
        if text {
            let anchor = w.notes.document.text.cursor;
            w.pointer_capture = Some(Capture::Text {
                id: intent.id,
                anchor,
                tab: w.notes.notebook.active,
            });
        }
        return command;
    }
    let Some(capture) = w.pointer_capture.filter(|c| c.id() == intent.id) else {
        return Command::None;
    };
    if !enabled {
        w.pointer_capture = None;
        return Command::None;
    }
    match capture {
        Capture::Text { anchor, tab, .. }
            if w.active == App::Notes && tab == w.notes.notebook.active =>
        {
            let doc = &mut w.notes.document;
            if intent.y < crate::notes::TEXT_Y {
                doc.top = doc.top.saturating_sub(1);
            } else if intent.y >= crate::notes::TEXT_Y + crate::document::LINES * 16 {
                doc.top = doc
                    .top
                    .saturating_add(1)
                    .min(doc.rows().saturating_sub(crate::document::LINES));
            }
            let row = doc.top
                + intent
                    .y
                    .saturating_sub(crate::notes::TEXT_Y)
                    .min(crate::document::LINES * 16 - 1)
                    / 16;
            let col = intent
                .x
                .saturating_sub(64)
                .min(crate::document::COLUMNS * 8)
                / 8;
            doc.point(row, col);
            w.notes.anchor = Some(anchor);
            w.notes.search.editing = false;
        }
        Capture::Bar { target, grab, .. } if Some(target) == self::target(w) => {
            let top = scroll(w, target).drag(area(target), intent.y, grab);
            set(w, target, top);
        }
        _ => {
            w.pointer_capture = None;
            return Command::None;
        }
    }
    if intent.phase == Phase::End {
        w.pointer_capture = None;
    }
    Command::Paint
}
