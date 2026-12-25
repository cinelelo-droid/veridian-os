use crate::esc::{Esc, EscParser, Key};
use crate::complete::Matcher;
use crate::history::{Entries, Nav, NoEntries};
use crate::out::Out;

/// What one input byte did to the line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// Line still being edited; flush `out`.
    Pending,
    /// Enter on an accepted line of this length.
    Done(usize),
    /// Enter on a line that had refused (over-cap) bytes: the caller
    /// prints `line too long` and treats the line as refused.
    Refuse,
    /// Tab: the caller gathers candidates for [`LineEditor::word`] and
    /// calls [`LineEditor::complete`]; `second` is a repeated Tab
    /// (nothing changed in between).
    Complete { second: bool },
    /// ^C: the caller re-prompts. `out` already carries `^C\r\n`.
    Abort,
}

/// Single-line editor with a cursor. The terminal cursor is assumed
/// to sit at `cur` between calls and the console to have already
/// echoed printable bytes at that position (that echo is why an
/// insert needs a tail redraw and a refused byte needs an un-echo).
pub struct LineEditor {
    len: usize,
    cur: usize,
    over: bool,
    esc: EscParser,
    last_term: u8,
    prompt: &'static [u8],
    nav: Nav,
    tab_armed: bool,
}

const BS: u8 = 0x08;

impl LineEditor {
    /// `last_term` is the previous line's terminator (0 if none):
    /// the tail of a CRLF/LFCR pair ends no second line.
    pub fn new(prompt: &'static [u8], last_term: u8) -> Self {
        LineEditor { len: 0, cur: 0, over: false, esc: EscParser::new(), last_term, prompt, nav: Nav::new(), tab_armed: false }
    }

    pub fn last_term(&self) -> u8 {
        self.last_term
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn cursor(&self) -> usize {
        self.cur
    }

    fn erase_tail(&self, buf: &[u8], from: usize, out: &mut Out) {
        // terminal cursor at `from`; line already shifted: redraw the
        // tail, blank the stale last cell, return to `from`.
        out.extend(&buf[from..self.len]);
        out.push(b' ');
        out.repeat(BS, self.len - from + 1);
    }

    fn delete_at(&mut self, buf: &mut [u8], at: usize) {
        buf.copy_within(at + 1..self.len, at);
        self.len -= 1;
        self.over = false;
    }

    fn goto_end(&mut self, buf: &[u8], out: &mut Out) {
        out.extend(&buf[self.cur..self.len]);
        self.cur = self.len;
    }

    pub fn feed(&mut self, buf: &mut [u8], byte: u8, out: &mut Out) -> Event {
        self.feed_h(buf, byte, out, &NoEntries)
    }

    /// Replace the whole line with `new` (truncated to the buffer),
    /// cursor at the end; the terminal cursor is assumed at `cur`.
    fn replace_line(&mut self, buf: &mut [u8], new: &[u8], out: &mut Out) {
        let n = new.len().min(buf.len());
        out.repeat(BS, self.cur);
        out.extend(&new[..n]);
        if self.len > n {
            out.repeat(b' ', self.len - n);
            out.repeat(BS, self.len - n);
        }
        buf[..n].copy_from_slice(&new[..n]);
        self.len = n;
        self.cur = n;
        self.over = false;
    }

    fn recall<E: Entries + ?Sized>(&mut self, buf: &mut [u8], k: Key, hist: &E, out: &mut Out) {
        let mut tmp = [0u8; crate::history::STASH_CAP];
        let target = if k == Key::Up {
            match self.nav.up(hist) {
                Some(e) => Some(e),
                None => return,
            }
        } else {
            match self.nav.down(hist) {
                Some(Some(e)) => Some(e),
                Some(None) => None,
                None => return,
            }
        };
        if self.nav.pos == 0 {
            self.nav.stash(&buf[..self.len]);
        }
        let n = match target {
            Some(e) => {
                let t = hist.get(e).unwrap_or(&[]);
                let n = t.len().min(tmp.len());
                tmp[..n].copy_from_slice(&t[..n]);
                self.nav.pos = e;
                n
            }
            None => {
                let t = self.nav.stashed();
                let n = t.len();
                tmp[..n].copy_from_slice(t);
                self.nav.pos = 0;
                n
            }
        };
        self.replace_line(buf, &tmp[..n], out);
    }

    /// `feed` with command history: Up/Down recall entries of `hist`;
    /// the unfinished line is restored when Down walks past the newest.
    pub fn feed_h<E: Entries + ?Sized>(
        &mut self,
        buf: &mut [u8],
        byte: u8,
        out: &mut Out,
        hist: &E,
    ) -> Event {
        match self.esc.feed(byte) {
            Esc::Eaten => return Event::Pending,
            Esc::Key(k) => {
                self.tab_armed = false;
                if k == Key::Up || k == Key::Down {
                    self.recall(buf, k, hist, out);
                } else {
                    self.key(buf, k, out);
                }
                return Event::Pending;
            }
            Esc::Pass => {}
        }
        let second = self.tab_armed;
        self.tab_armed = false;
        if byte == 0x09 {
            return Event::Complete { second };
        }
        // The tail of a `\r\n` / `\n\r` pair ends no second line.
        if self.len == 0 {
            let t = self.last_term;
            if (t == b'\r' && byte == b'\n') || (t == b'\n' && byte == b'\r') {
                self.last_term = 0;
                return Event::Pending;
            }
        }
        if byte == b'\r' || byte == b'\n' {
            self.last_term = byte;
        }
        match byte {
            b'\r' | b'\n' => {
                if self.over {
                    return Event::Refuse;
                }
                return Event::Done(self.len);
            }
            0x08 | 0x7f => {
                if self.cur > 0 {
                    let at = self.cur - 1;
                    self.delete_at(buf, at);
                    self.cur = at;
                    out.push(BS);
                    self.erase_tail(buf, at, out);
                }
            }
            0x03 => {
                out.extend(b"^C\r\n");
                return Event::Abort;
            }
            0x15 => {
                // ^U: kill the whole line.
                self.goto_end(buf, out);
                while self.len > 0 {
                    self.len -= 1;
                    out.extend(b"\x08 \x08");
                }
                self.cur = 0;
                self.over = false;
            }
            0x0c => {
                out.extend(b"\x1b[2J\x1b[H");
                self.redraw(buf, out);
            }
            0x01 => self.key(buf, Key::Home, out),
            0x05 => self.key(buf, Key::End, out),
            0x20..=0x7e => self.insert(buf, byte, out),
            _ => {}
        }
        Event::Pending
    }

    /// Prompt + line, terminal cursor back at `cur` (the caller has
    /// left the terminal at the start of a fresh row).
    pub fn redraw(&self, buf: &[u8], out: &mut Out) {
        out.extend(self.prompt);
        out.extend(&buf[..self.len]);
        out.repeat(BS, self.len - self.cur);
    }

    /// The word before the cursor: `(start, context)` -- see
    /// [`crate::context`].
    pub fn word<'a>(&self, buf: &'a [u8]) -> (&'a [u8], crate::Ctx) {
        let (start, ctx) = crate::complete::context(&buf[..self.len], self.cur);
        (&buf[start..self.cur], ctx)
    }

    /// Insert `text` at the cursor (written to the terminal, tail
    /// redrawn). `false` (and a bell): it does not fit.
    fn insert_text(&mut self, buf: &mut [u8], text: &[u8], out: &mut Out) -> bool {
        if self.len + text.len() > buf.len() {
            out.push(0x07);
            return false;
        }
        buf.copy_within(self.cur..self.len, self.cur + text.len());
        buf[self.cur..self.cur + text.len()].copy_from_slice(text);
        self.len += text.len();
        self.cur += text.len();
        out.extend(text);
        out.extend(&buf[self.cur..self.len]);
        out.repeat(BS, self.len - self.cur);
        true
    }

    /// Apply a Tab. A single match completes the word (plus a space if
    /// it ends there); several extend it to their common prefix; when
    /// nothing can be added the first Tab rings the bell; either way,
    /// while the word stays ambiguous the next Tab returns `true`: the caller lists the candidates
    /// (then calls [`LineEditor::redraw`] on a fresh row).
    pub fn complete(&mut self, buf: &mut [u8], m: &Matcher, second: bool, out: &mut Out) -> bool {
        if m.count() == 0 {
            out.push(0x07);
            return false;
        }
        let mut ext = [0u8; crate::complete::NAME_CAP + 1];
        let mut n = m.extension().len();
        ext[..n].copy_from_slice(m.extension());
        if m.wants_space() && !(self.cur < self.len && buf[self.cur] == b' ') {
            ext[n] = b' ';
            n += 1;
        }
        if n > 0 {
            // Still ambiguous after extending: the next Tab lists.
            self.insert_text(buf, &ext[..n], out);
            self.tab_armed = m.count() > 1;
            return false;
        }
        if m.count() > 1 && second {
            return true;
        }
        out.push(0x07);
        self.tab_armed = m.count() > 1;
        false
    }

    fn insert(&mut self, buf: &mut [u8], byte: u8, out: &mut Out) {
        if self.len >= buf.len() {
            // Refused: the console already echoed the byte. Un-echo
            // it (overwriting the cell it hit), ring the bell, and
            // remember the line is not what the user typed.
            self.over = true;
            if self.cur == self.len {
                out.extend(b"\x08 \x08");
            } else {
                out.push(BS);
                out.push(buf[self.cur]);
                out.push(BS);
            }
            out.push(0x07);
            return;
        }
        buf.copy_within(self.cur..self.len, self.cur + 1);
        buf[self.cur] = byte;
        self.len += 1;
        self.cur += 1;
        if self.cur < self.len {
            out.extend(&buf[self.cur..self.len]);
            out.repeat(BS, self.len - self.cur);
        }
    }

    fn key(&mut self, buf: &mut [u8], k: Key, out: &mut Out) {
        match k {
            Key::Left => {
                if self.cur > 0 {
                    self.cur -= 1;
                    out.push(BS);
                }
            }
            Key::Right => {
                if self.cur < self.len {
                    out.push(buf[self.cur]);
                    self.cur += 1;
                }
            }
            Key::Home => {
                out.repeat(BS, self.cur);
                self.cur = 0;
            }
            Key::End => self.goto_end(buf, out),
            Key::Delete => {
                if self.cur < self.len {
                    let at = self.cur;
                    self.delete_at(buf, at);
                    self.erase_tail(buf, at, out);
                }
            }
            Key::Up | Key::Down | Key::Other => {}
        }
    }
}
