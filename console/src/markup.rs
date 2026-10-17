//! Read-only Markdown subset, derived directly from the current ASCII document.
use crate::{
    canvas::{self, Paint, Pixels},
    controls,
    theme::Theme,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Task(bool),
    Quote,
    Code,
    Body,
}
pub fn classify(line: &[u8], fenced: &mut bool) -> (Kind, usize) {
    if line.starts_with(b"```") {
        *fenced = !*fenced;
        return (Kind::Code, 3);
    }
    if *fenced {
        return (Kind::Code, 0);
    }
    let count = line.iter().take_while(|&&b| b == b'#').count();
    if (1..=6).contains(&count) && line.get(count) == Some(&b' ') {
        return (Kind::Heading, count + 1);
    }
    if line.starts_with(b"- [ ] ") || line.starts_with(b"* [ ] ") {
        return (Kind::Task(false), 6);
    }
    if line.starts_with(b"- [x] ") || line.starts_with(b"* [x] ") || line.starts_with(b"- [X] ") {
        return (Kind::Task(true), 6);
    }
    if line.starts_with(b"> ") {
        return (Kind::Quote, 2);
    }
    (Kind::Body, 0)
}
pub fn visit(bytes: &[u8], mut sink: impl FnMut(usize, Kind, &[u8])) -> usize {
    let (mut row, mut fenced) = (0, false);
    for line in bytes.split(|&b| b == b'\n') {
        let (kind, start) = classify(line, &mut fenced);
        let text = &line[start..];
        if text.is_empty() {
            sink(row, kind, text);
            row += 1;
        } else {
            for chunk in text.chunks(64) {
                sink(row, kind, chunk);
                row += 1;
            }
        }
    }
    row
}
pub fn paint(p: &mut dyn Pixels, t: &Theme, bytes: &[u8], top: usize) {
    visit(bytes, |row, kind, text| {
        if row < top || row >= top + 11 {
            return;
        }
        let y = 210 + (row - top) * 22;
        let colour = match kind {
            Kind::Heading => t.palette.accent,
            Kind::Quote => t.palette.muted,
            _ => t.palette.ink,
        };
        if let Kind::Task(done) = kind {
            controls::text(p, t, 136, y, if done { b"[x]" } else { b"[ ]" }, false);
        }
        canvas::label(
            p,
            176,
            y,
            text,
            crate::fonts::MONO,
            colour,
            Paint::Solid(t.palette.paper),
        );
    });
}
