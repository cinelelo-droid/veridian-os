extern crate std;
use super::*;
use std::vec::Vec;

const PROMPT: &[u8] = b"veridian> ";

/// Minimal terminal: one row, overwrite mode, BS moves left, CRLF
/// starts a fresh row (history kept), `ESC[2J ESC[H` clears.
struct Term {
    rows: Vec<Vec<u8>>,
    col: usize,
    bells: usize,
}

impl Term {
    fn new() -> Self {
        Term { rows: std::vec![Vec::new()], col: 0, bells: 0 }
    }
    fn put(&mut self, b: u8) {
        let row = self.rows.last_mut().unwrap();
        while row.len() < self.col {
            row.push(b' ');
        }
        if self.col < row.len() {
            row[self.col] = b;
        } else {
            row.push(b);
        }
        self.col += 1;
    }
    fn feed(&mut self, bytes: &[u8]) {
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 0x1b && bytes[i..].starts_with(b"\x1b[2J\x1b[H") {
                self.rows = std::vec![Vec::new()];
                self.col = 0;
                i += 7;
                continue;
            }
            match b {
                0x08 => self.col = self.col.saturating_sub(1),
                0x07 => self.bells += 1,
                b'\r' => self.col = 0,
                b'\n' => {
                    self.rows.push(Vec::new());
                    self.col = 0;
                }
                0x20..=0x7e => self.put(b),
                other => panic!("raw control byte reached the wire: {other:#x}"),
            }
            i += 1;
        }
    }
    fn screen_line(&self) -> std::string::String {
        let r = self.rows.last().unwrap();
        std::string::String::from_utf8(r.clone()).unwrap().trim_end().into()
    }
}

/// Console + shell wired together as on the guest: the console echoes
/// first, then the shell edits. Returns (events, line, term).
/// Bounded ring with absolute entry numbers, like the shell's.
struct Ring {
    cap: usize,
    items: Vec<Vec<u8>>,
    total: usize,
}

impl Ring {
    fn new(cap: usize) -> Self {
        Ring { cap, items: Vec::new(), total: 0 }
    }
    fn record(&mut self, line: &[u8]) {
        if !should_record(self, line) {
            return;
        }
        if self.items.len() == self.cap {
            self.items.remove(0);
        }
        self.items.push(line.to_vec());
        self.total += 1;
    }
}

impl Entries for Ring {
    fn total(&self) -> usize {
        self.total
    }
    fn oldest(&self) -> usize {
        if self.total > self.cap { self.total - self.cap + 1 } else { 1 }
    }
    fn get(&self, e: usize) -> Option<&[u8]> {
        if e == 0 || e > self.total || e < self.oldest() {
            return None;
        }
        Some(&self.items[e - self.oldest()])
    }
}

struct Session {
    hist: Ring,
    echo: EchoState,
    ed: LineEditor,
    buf: [u8; 128],
    term: Term,
}

impl Session {
    fn new() -> Self {
        let mut term = Term::new();
        term.feed(PROMPT);
        Session { hist: Ring::new(4), echo: EchoState::new(), ed: LineEditor::new(PROMPT, 0), buf: [0; 128], term }
    }
    fn send(&mut self, bytes: &[u8]) -> Vec<Event> {
        let mut evs = Vec::new();
        for &b in bytes {
            let mut o = Out::new();
            self.echo.echo(b, &mut o);
            self.term.feed(o.as_slice());
            let mut o = Out::new();
            let ev = self.ed.feed_h(&mut self.buf, b, &mut o, &self.hist);
            self.term.feed(o.as_slice());
            if ev != Event::Pending {
                evs.push(ev);
            }
        }
        evs
    }
    fn line(&self) -> std::string::String {
        std::string::String::from_utf8(self.buf[..self.ed.len()].to_vec()).unwrap()
    }
    /// screen (after prompt) must equal the line the shell holds
    fn assert_synced(&self) {
        let s = self.term.screen_line();
        assert_eq!(s, std::format!("veridian> {}", self.line()).trim_end());
        assert_eq!(self.term.col, PROMPT.len() + self.ed.cursor());
    }
}

#[test]
fn plain_typing_and_enter() {
    let mut s = Session::new();
    assert!(s.send(b"ps").is_empty());
    s.assert_synced();
    assert_eq!(s.send(b"\r"), [Event::Done(2)]);
    assert_eq!(s.line(), "ps");
}

#[test]
fn left_arrow_inserts_at_cursor_d1() {
    let mut s = Session::new();
    s.send(b"ps\x1b[DX");
    assert_eq!(s.line(), "pXs");
    s.assert_synced();
    assert_eq!(s.send(b"\n"), [Event::Done(3)]);
}

#[test]
fn right_home_end_delete() {
    let mut s = Session::new();
    s.send(b"abcdef");
    s.send(b"\x1b[H"); // home
    assert_eq!(s.ed.cursor(), 0);
    s.assert_synced();
    s.send(b"\x1b[C\x1b[C"); // right x2
    assert_eq!(s.ed.cursor(), 2);
    s.send(b"\x1b[3~"); // delete 'c'
    assert_eq!(s.line(), "abdef");
    s.assert_synced();
    s.send(b"\x1b[F"); // end
    assert_eq!(s.ed.cursor(), 5);
    s.send(b"\x1bOH"); // SS3 home
    assert_eq!(s.ed.cursor(), 0);
    s.send(b"\x1b[4~");
    assert_eq!(s.ed.cursor(), 5);
    s.send(b"\x01\x05"); // ^A ^E
    assert_eq!(s.ed.cursor(), 5);
    s.assert_synced();
}

#[test]
fn arrow_edges_do_not_move_or_corrupt() {
    let mut s = Session::new();
    s.send(b"\x1b[D\x1b[Cab\x1b[C"); // left/right on empty, right at end
    assert_eq!(s.line(), "ab");
    s.assert_synced();
    s.send(b"\x1b[A\x1b[B\x1b[5~\x1b[15~\x1bOP"); // up/down/pgup/F5/F1 consumed
    assert_eq!(s.line(), "ab");
    s.assert_synced();
}

#[test]
fn backspace_mid_line_redraws_tail() {
    let mut s = Session::new();
    s.send(b"abcd\x1b[D\x1b[D\x7f");
    assert_eq!(s.line(), "acd");
    assert_eq!(s.ed.cursor(), 1);
    s.assert_synced();
    s.send(b"\x1b[D\x7f\x7f"); // underflow at 0 is a no-op
    assert_eq!(s.line(), "acd");
    s.assert_synced();
}

#[test]
fn control_bytes_never_reach_the_wire_d2() {
    // Term::feed panics on any raw control byte.
    let mut s = Session::new();
    s.send(b"px\x7fs");
    assert_eq!(s.line(), "ps");
    s.send(b"\x08\x08\x7f\x7f"); // erase beyond empty
    assert_eq!(s.line(), "");
    s.send(b"junk\x15");
    assert_eq!(s.line(), "");
    s.assert_synced();
    s.send(b"\t\x00\x80\xff\x02\x04");
    assert_eq!(s.line(), "");
    s.assert_synced();
}

#[test]
fn ctrl_c_aborts_and_echoes_caret() {
    let mut s = Session::new();
    s.send(b"garbage");
    assert_eq!(s.send(b"\x03"), [Event::Abort]);
    assert_eq!(s.term.rows[s.term.rows.len() - 2].as_slice(), b"veridian> garbage^C");
}

#[test]
fn kill_line_mid_cursor() {
    let mut s = Session::new();
    s.send(b"hello world\x1b[D\x1b[D\x1b[D");
    s.send(b"\x15");
    assert_eq!(s.line(), "");
    s.assert_synced();
    assert_eq!(s.term.screen_line(), "veridian>");
}

#[test]
fn repaint_keeps_line_and_cursor() {
    let mut s = Session::new();
    s.send(b"ps -a\x1b[D\x1b[D");
    s.send(b"\x0c");
    assert_eq!(s.line(), "ps -a");
    s.assert_synced();
    assert_eq!(s.term.rows.len(), 1);
}

#[test]
fn over_cap_refuses_byte_and_enter_d4() {
    let mut s = Session::new();
    let long = [b'a'; 140];
    s.send(&long);
    assert_eq!(s.ed.len(), 128);
    s.assert_synced(); // screen never shows refused bytes
    assert_eq!(s.term.bells, 12);
    assert_eq!(s.send(b"\r"), [Event::Refuse]);
}

#[test]
fn over_cap_recovers_after_erase() {
    let mut s = Session::new();
    s.send(&[b'a'; 140]);
    s.send(&[0x7f; 15]);
    s.assert_synced();
    assert_eq!(s.send(b"\r"), [Event::Done(113)]);
}

#[test]
fn over_cap_midline_insert_refused_cleanly() {
    let mut s = Session::new();
    s.send(&[b'a'; 128]);
    s.send(b"\x1b[D\x1b[DX");
    assert_eq!(s.ed.len(), 128);
    s.assert_synced();
}

#[test]
fn crlf_and_lfcr_pairs_dispatch_once() {
    for term in [&b"\r\n"[..], b"\n\r", b"\r", b"\n"] {
        let mut buf = [0u8; 128];
        let mut o = Out::new();
        let mut ed1 = LineEditor::new(PROMPT, 0);
        let mut evs = Vec::new();
        for &b in b"ps".iter().chain(&term[..1]) {
            let ev = ed1.feed(&mut buf, b, &mut o);
            if ev != Event::Pending {
                evs.push(ev);
            }
        }
        // next line starts with the pair tail (if any) then `ls\n`
        let mut ed2 = LineEditor::new(PROMPT, ed1.last_term());
        let mut e2 = Vec::new();
        for &b in term[1..].iter().chain(b"ls\n") {
            let ev = ed2.feed(&mut buf, b, &mut o);
            if ev != Event::Pending {
                e2.push(ev);
            }
        }
        assert_eq!(evs, [Event::Done(2)], "first line for {term:?}");
        assert_eq!(e2, [Event::Done(2)], "second line for {term:?}");
    }
}

#[test]
fn pair_echo_draws_one_break_both_orders() {
    for (inp, breaks) in [(&b"\r\n"[..], 1), (b"\n\r", 1), (b"\r", 1), (b"\n", 1), (b"\r\r", 2), (b"\n\n", 2)] {
        let mut e = EchoState::new();
        let mut o = Out::new();
        for &b in inp {
            e.echo(b, &mut o);
        }
        assert_eq!(o.as_slice().len(), 2 * breaks, "{inp:?}");
    }
}

#[test]
fn lone_esc_does_not_swallow_enter() {
    let mut s = Session::new();
    s.send(b"ps\x1b");
    assert_eq!(s.send(b"\r"), [Event::Done(2)]);
    let mut s = Session::new();
    s.send(b"ps\x1b[1;");
    assert_eq!(s.send(b"\r"), [Event::Done(2)]);
    assert_eq!(s.line(), "ps");
}

#[test]
fn alt_key_and_double_esc_dropped() {
    let mut s = Session::new();
    s.send(b"a\x1bxb\x1b\x1b[Dc");
    assert_eq!(s.line(), "acb");
    s.assert_synced();
}

#[test]
fn paste_burst_through_ring_model_d3() {
    // Model the console ring: echo only what the ring accepts, so the
    // screen can never show a byte the shell did not receive.
    const CAP: usize = 16;
    let mut ring: Vec<u8> = Vec::new();
    let mut echo = EchoState::new();
    let mut term = Term::new();
    term.feed(PROMPT);
    let paste = b"echo 0123456789abcdef";
    let mut accepted = Vec::new();
    for &b in paste {
        if ring.len() < CAP {
            let mut o = Out::new();
            echo.echo(b, &mut o);
            term.feed(o.as_slice());
            ring.push(b);
            accepted.push(b);
        }
    }
    // shell drains the ring afterwards
    let mut ed = LineEditor::new(PROMPT, 0);
    let mut buf = [0u8; 128];
    let mut o = Out::new();
    for &b in &ring {
        ed.feed(&mut buf, b, &mut o);
    }
    term.feed(o.as_slice());
    assert_eq!(&buf[..ed.len()], &accepted[..]);
    assert_eq!(term.screen_line().as_bytes(), [PROMPT.trim_ascii_end(), b" ", &accepted[..]].concat());
}

#[test]
fn pushback_is_fifo_and_bounded() {
    let mut p: Pushback<4> = Pushback::new();
    assert_eq!(p.take(), None);
    for b in b"abcd" {
        assert!(p.put(*b));
    }
    assert!(!p.put(b'e')); // full: refused, not overwritten
    assert_eq!(p.take(), Some(b'a'));
    assert!(p.put(b'e')); // wraps
    let mut got = Vec::new();
    while let Some(b) = p.take() {
        got.push(b);
    }
    assert_eq!(got, b"bcde");
    assert!(p.is_empty());
}

#[test]
fn type_ahead_survives_interrupt_poll() {
    // wait loop reads: 'p','s',^C,'l','s' -> ^C consumed, the rest
    // (in order) feeds the next line.
    let mut p: Pushback<16> = Pushback::new();
    let mut interrupted = false;
    for &b in b"ps\x03ls\n" {
        if b == 0x03 {
            interrupted = true;
        } else {
            p.put(b);
        }
    }
    assert!(interrupted);
    let mut ed = LineEditor::new(PROMPT, 0);
    let mut buf = [0u8; 128];
    let mut o = Out::new();
    let mut ev = Event::Pending;
    while let Some(b) = p.take() {
        ev = ed.feed(&mut buf, b, &mut o);
    }
    assert_eq!(ev, Event::Done(4));
    assert_eq!(&buf[..4], b"psls");
}

#[test]
fn smoke_leg4_burst_then_enter_is_refused_and_next_line_is_clean() {
    // The exact bytes of tools/check-boot-smoke.sh leg 4 (`echo ` +
    // 300 x `R` + LF) in ONE burst, then a second line: the terminator
    // must end the over-cap line (Refuse) and not be eaten.
    let mut s = Session::new();
    let mut burst = b"echo ".to_vec();
    burst.extend(core::iter::repeat(b'R').take(300));
    burst.push(b'\n');
    assert_eq!(s.send(&burst), [Event::Refuse]);
    // The shell builds a fresh editor per line, carrying `last_term`.
    s.ed = LineEditor::new(PROMPT, s.ed.last_term());
    assert_eq!(s.send(b"echo ok\n"), [Event::Done(7)]);
    assert_eq!(s.line(), "echo ok");
}

/// Type `line` + Enter and record it, as the shell's REPL does.
fn enter(s: &mut Session, line: &[u8]) {
    s.send(line);
    let ev = s.send(b"\r");
    assert_eq!(ev, [Event::Done(line.len())]);
    s.hist.record(line);
    s.ed = LineEditor::new(PROMPT, s.ed.last_term());
    s.term.feed(b"\r\n");
    s.term.feed(PROMPT);
}

const UP: &[u8] = b"\x1b[A";
const DOWN: &[u8] = b"\x1b[B";

#[test]
fn history_up_walks_back_and_stops_at_oldest() {
    let mut s = Session::new();
    for l in [&b"one"[..], b"two", b"three"] {
        enter(&mut s, l);
    }
    s.send(UP);
    assert_eq!(s.line(), "three");
    s.assert_synced();
    s.send(UP);
    assert_eq!(s.line(), "two");
    s.send(UP);
    assert_eq!(s.line(), "one");
    s.send(UP); // already at the oldest: stays
    assert_eq!(s.line(), "one");
    s.assert_synced();
    assert_eq!(s.send(b"\r"), [Event::Done(3)]);
}

#[test]
fn history_down_restores_the_unfinished_line() {
    let mut s = Session::new();
    enter(&mut s, b"ls tmp:");
    enter(&mut s, b"ps");
    s.send(b"cat ab");
    s.send(UP);
    assert_eq!(s.line(), "ps");
    s.send(UP);
    assert_eq!(s.line(), "ls tmp:");
    s.assert_synced();
    s.send(DOWN);
    assert_eq!(s.line(), "ps");
    s.send(DOWN);
    assert_eq!(s.line(), "cat ab");
    s.assert_synced();
    assert_eq!(s.ed.cursor(), 6);
    s.send(DOWN); // on the live line: nothing
    assert_eq!(s.line(), "cat ab");
    s.assert_synced();
}

#[test]
fn history_shorter_entry_blanks_the_old_tail() {
    let mut s = Session::new();
    enter(&mut s, b"ps");
    s.send(b"a long unfinished line");
    s.send(UP);
    assert_eq!(s.line(), "ps");
    s.assert_synced();
    s.send(DOWN);
    assert_eq!(s.line(), "a long unfinished line");
    s.assert_synced();
}

#[test]
fn history_recall_with_cursor_mid_line_and_edit_after() {
    let mut s = Session::new();
    enter(&mut s, b"echo hello");
    s.send(b"xyz\x1b[D");
    s.send(UP);
    assert_eq!(s.line(), "echo hello");
    assert_eq!(s.ed.cursor(), 10);
    s.send(b"\x1b[D\x1b[D!");
    assert_eq!(s.line(), "echo hel!lo");
    s.assert_synced();
    s.send(DOWN);
    assert_eq!(s.line(), "xyz");
    s.assert_synced();
}

#[test]
fn history_empty_ring_and_empty_live_line() {
    let mut s = Session::new();
    s.send(UP);
    s.send(DOWN);
    assert_eq!(s.line(), "");
    s.assert_synced();
    enter(&mut s, b"ps");
    s.send(UP);
    s.send(DOWN); // back to the empty live line
    assert_eq!(s.line(), "");
    s.assert_synced();
}

#[test]
fn history_consecutive_duplicates_and_blanks_collapse() {
    let mut s = Session::new();
    enter(&mut s, b"ps");
    enter(&mut s, b"ps");
    enter(&mut s, b"ls");
    enter(&mut s, b"ps"); // not consecutive with the first: kept
    assert_eq!(s.hist.total(), 3);
    s.hist.record(b"   ");
    assert_eq!(s.hist.total(), 3);
    s.send(UP);
    s.send(UP);
    assert_eq!(s.line(), "ls");
    s.send(UP);
    assert_eq!(s.line(), "ps");
    s.send(UP);
    assert_eq!(s.line(), "ps");
}

#[test]
fn history_ring_is_bounded_and_numbers_survive_eviction() {
    let mut s = Session::new();
    for l in [&b"a"[..], b"b", b"c", b"d", b"e", b"f"] {
        enter(&mut s, l);
    }
    assert_eq!((s.hist.oldest(), s.hist.total()), (3, 6));
    for _ in 0..10 {
        s.send(UP);
    }
    assert_eq!(s.line(), "c");
    s.assert_synced();
}

#[test]
fn history_recall_truncates_to_the_buffer() {
    let mut ed = LineEditor::new(PROMPT, 0);
    let mut buf = [0u8; 4];
    let mut ring = Ring::new(4);
    ring.record(b"abcdefgh");
    let mut o = Out::new();
    for &b in UP {
        ed.feed_h(&mut buf, b, &mut o, &ring);
    }
    assert_eq!(ed.len(), 4);
    assert_eq!(&buf, b"abcd");
}

#[test]
fn history_burst_of_ups_then_enter_runs_the_recalled_line() {
    let mut s = Session::new();
    enter(&mut s, b"run bye 7");
    enter(&mut s, b"ps");
    let mut bytes = Vec::new();
    bytes.extend_from_slice(UP);
    bytes.extend_from_slice(UP);
    bytes.push(b'\r');
    assert_eq!(s.send(&bytes), [Event::Done(9)]);
    assert_eq!(s.line(), "run bye 7");
}
