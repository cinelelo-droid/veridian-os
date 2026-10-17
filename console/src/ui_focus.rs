//! Pure focus words: low byte is app/overlay; higher bits version accepted input requests.
use crate::{actions::App, desktop_events::Event};
const OVERLAY: usize = 128;
pub fn captured(word: usize) -> bool {
    word & 255 != App::Terminal as usize
}
pub fn destination(app: App, overlay: bool) -> usize {
    app as usize | if overlay { OVERLAY } else { 0 }
}
pub fn requested(old: usize, event: Event) -> Option<usize> {
    let low = match event {
        Event::Key(5 | 6) if old & 255 == App::Terminal as usize => App::Terminal as usize | OVERLAY,
        Event::Pointer(intent) if intent.phase == crate::pointer_events::Phase::Start => {
            (old & 127) | OVERLAY
        }
        Event::Launcher | Event::Overview | Event::Activity | Event::Click(_, _) => {
            (old & 127) | OVERLAY
        }
        Event::Open(app) => app as usize,
        Event::Files => App::Files as usize,
        Event::Terminal => App::Terminal as usize,
        _ => return None,
    };
    Some((old.wrapping_add(256) & !255) | low)
}
