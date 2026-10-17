//! Logical text operations. Capacity is checked before any in-place line move.
use crate::document::{Document, MAX};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    WordLeft,
    WordRight,
    Start,
    End,
    DeleteBefore,
    DeleteAfter,
}
fn class(b: u8) -> u8 {
    if b.is_ascii_whitespace() {
        0
    } else if b.is_ascii_alphanumeric() || b == b'_' {
        1
    } else {
        2
    }
}
pub fn left(bytes: &[u8], cursor: usize) -> usize {
    let mut at = cursor.min(bytes.len());
    while at > 0 && class(bytes[at - 1]) == 0 {
        at -= 1;
    }
    if at > 0 {
        let kind = class(bytes[at - 1]);
        while at > 0 && class(bytes[at - 1]) == kind {
            at -= 1;
        }
    }
    at
}
pub fn right(bytes: &[u8], cursor: usize) -> usize {
    let mut at = cursor.min(bytes.len());
    if at < bytes.len() {
        let kind = class(bytes[at]);
        while at < bytes.len() && class(bytes[at]) == kind {
            at += 1;
        }
    }
    while at < bytes.len() && class(bytes[at]) == 0 {
        at += 1;
    }
    at
}
pub fn line(bytes: &[u8], cursor: usize) -> (usize, usize) {
    let cursor = cursor.min(bytes.len());
    let start = bytes[..cursor]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |at| at + 1);
    let end = bytes[cursor..]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(bytes.len(), |at| cursor + at + 1);
    (start, end)
}
pub fn duplicate(doc: &mut Document) -> Result<bool, &'static str> {
    let (start, end) = line(doc.text.value(), doc.text.cursor);
    let separator =
        usize::from(end == doc.text.len && (end == start || doc.text.bytes[end - 1] != b'\n'));
    let extra = end - start + separator;
    if extra > MAX - doc.text.len {
        return Err("Limite de 1024 bytes.");
    }
    let old = doc.text.len;
    doc.text.bytes.copy_within(end..old, end + extra);
    if separator != 0 {
        doc.text.bytes[end] = b'\n';
    }
    doc.text.bytes.copy_within(start..end, end + separator);
    doc.text.len += extra;
    doc.text.cursor += extra;
    doc.sync_cursor();
    Ok(extra != 0)
}
pub fn delete_line(doc: &mut Document) -> Result<bool, &'static str> {
    let (mut start, end) = line(doc.text.value(), doc.text.cursor);
    if end == doc.text.len && start > 0 && (end == start || doc.text.bytes[end - 1] != b'\n') {
        start -= 1;
    }
    doc.replace(start, end, &[])
}
