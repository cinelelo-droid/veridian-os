//! Shell line-editing + history keystroke model (Lane 1 Wave-4).
//!
//! Pure `core`-only logic with no guest dependencies so host tests can pin
//! it via `#[path]` import (same pattern as `kbd_map.rs` and
//! `shell_verify.rs`). Source of truth for the guest shell line reader.
//!
//! # Model
//!
//! [`LineEditor`] turns a raw keystroke byte stream into an edited line:
//!
//! - Printable ASCII (`0x20..=0x7E`) inserts at the cursor (append when the
//!   cursor is at the end). Input is silently dropped once the line holds
//!   [`LINE_MAX`] bytes, matching the guest `cmd_buf` capacity of 128.
//! - Backspace (`0x08` / `0x7F`) deletes the byte before the cursor and is
//!   a no-op when the cursor is at 0 (empty-safe).
//! - `Ctrl-C` (`0x03`) clears the line and reports [`KeyEvent::aborted`];
//!   it never commits to history.
//! - `Ctrl-L` (`0x0C`) reports [`KeyEvent::clear_screen`] and preserves the
//!   line bytes and cursor.
//! - `Ctrl-A` (`0x01`) / `Ctrl-E` (`0x05`) jump to start / end of line.
//! - Left (`ESC [ D`) / right (`ESC [ C`) arrows move the cursor, clamped
//!   to `0..=len`. The full CSI sequence is consumed by an internal state
//!   machine, so partial bytes are NEVER copied into the line buffer —
//!   including when a sequence arrives split across [`LineEditor::feed`]
//!   calls. `ESC O D` / `ESC O C` (SS3) are accepted as aliases.
//! - Up (`ESC [ A`) / down (`ESC [ B`, SS3 aliases accepted) recall history.
//! - `Enter` (`\n` / `\r`) reports [`KeyEvent::submitted`]; the submitted
//!   bytes are readable via [`LineEditor::submitted`] until the next submit.
//!   Non-empty lines are committed to history at submit time.
//! - Bytes outside these classes (other `C0` controls, `0x80..=0xFF`) are
//!   ignored: high bytes are dropped rather than emitted, so the buffer
//!   stays ASCII. A lone `ESC` followed by a non-CSI byte drops the `ESC`
//!   and processes the byte normally.
//!
//! # History
//!
//! Bounded ring with fixed capacity [`HISTORY_CAP`] (16 entries): `up`/`down`
//! recall, `up`/`down` on empty history are no-ops, and overflow drops the
//! oldest entry. Recalling an entry copies it into the live line; the first
//! content edit detaches the line, so submitting commits the EDITED line as
//! a new entry while the recalled original is preserved. `down` past the
//! newest entry restores the draft line that was live when browsing started
//! (empty if browsing started from an empty line). Empty submits and
//! `Ctrl-C` aborts never enter history.
//!
//! # Guest insertion point (NOT wired — `main.rs` untouched)
//!
//! The current guest reader is NOT fronted by a swappable function: it is the
//! inline `match key { ... }` inside `shell_main` (`init/src/main.rs`,
//! `while let Some(key_val) = shell_shmem_pop(shell_p2c)` loop, arms
//! `b'\n' | b'\r'`, `0x08 | 0x7F`, and `_`). Routing it through this model
//! needs cursor-aware redraw (left/right, `Ctrl-A`/`E`, history recall
//! repaint) that the echo-one-byte arms cannot express, i.e. restructuring.
//! Per the Lane 1 Wave-4 rule the guest stays as-is; the swap is: keep one
//! `LineEditor` + a redraw helper next to that loop, feed each `key` byte via
//! [`LineEditor::feed_byte`], and repaint the prompt line whenever
//! [`KeyEvent::line_changed`] is set, honouring [`KeyEvent::clear_screen`]
//! (repaint screen + preserved line), [`KeyEvent::aborted`] (repaint empty
//! prompt), and [`KeyEvent::submitted`] ([`LineEditor::submitted`] bytes go
//! to `execute_command` and enter history inside the model).
//!
//! # Invariants (pinned by host tests)
//!
//! After EVERY [`LineEditor::feed_byte`]: `0 <= cursor <= len <= LINE_MAX`,
//! and no `0x1B`/`0x5B` escape-framing byte ever appears in the line buffer.
#![allow(dead_code)]

/// Maximum line bytes. Matches the guest shell `cmd_buf` capacity (128).
pub const LINE_MAX: usize = 128;

/// Fixed history capacity. Full history holds exactly this many entries;
/// the next submit drops the oldest.
pub const HISTORY_CAP: usize = 16;

/// Outcome of one [`LineEditor::feed_byte`] call. Flags are per-byte: a
/// split CSI reports nothing until its final byte dispatches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    /// Visible line state changed (bytes or cursor moved): repaint needed.
    pub line_changed: bool,
    /// `Enter` completed a line; bytes at [`LineEditor::submitted`].
    pub submitted: bool,
    /// `Ctrl-C` cleared the line; repaint the empty prompt.
    pub aborted: bool,
    /// `Ctrl-L`: clear the screen, line bytes/cursor preserved.
    pub clear_screen: bool,
}

impl KeyEvent {
    const fn none() -> Self {
        KeyEvent {
            line_changed: false,
            submitted: false,
            aborted: false,
            clear_screen: false,
        }
    }

    fn or(self, other: Self) -> Self {
        KeyEvent {
            line_changed: self.line_changed || other.line_changed,
            submitted: self.submitted || other.submitted,
            aborted: self.aborted || other.aborted,
            clear_screen: self.clear_screen || other.clear_screen,
        }
    }
}

/// Escape-sequence parser state. Persists across [`LineEditor::feed`] calls
/// so a CSI split over several reads still yields one dispatch and emits no
/// partial bytes into the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EscState {
    Ground,
    Esc,
    Csi,
    Ss3,
}

/// Pure keystroke-to-line editing model with bounded history.
pub struct LineEditor {
    line: [u8; LINE_MAX],
    len: usize,
    cursor: usize,
    esc: EscState,
    // History: `entries[..count]` oldest -> newest.
    entries: [[u8; LINE_MAX]; HISTORY_CAP],
    entry_lens: [usize; HISTORY_CAP],
    count: usize,
    // Browsing state: index into `entries` while recalling, plus the draft
    // line stashed when browsing started.
    browse: Option<usize>,
    draft: [u8; LINE_MAX],
    draft_len: usize,
    // Last submitted line, valid while `submit_pending` is set.
    submit: [u8; LINE_MAX],
    submit_len: usize,
    submit_pending: bool,
}

impl LineEditor {
    /// Empty editor: blank line, no history, ground parser state.
    pub const fn new() -> Self {
        LineEditor {
            line: [0u8; LINE_MAX],
            len: 0,
            cursor: 0,
            esc: EscState::Ground,
            entries: [[0u8; LINE_MAX]; HISTORY_CAP],
            entry_lens: [0usize; HISTORY_CAP],
            count: 0,
            browse: None,
            draft: [0u8; LINE_MAX],
            draft_len: 0,
            submit: [0u8; LINE_MAX],
            submit_len: 0,
            submit_pending: false,
        }
    }

    /// Current line bytes (`len <= LINE_MAX` always).
    pub fn line(&self) -> &[u8] {
        &self.line[..self.len]
    }

    /// Current line length in bytes.
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when the line holds no bytes.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Cursor byte offset. Invariant: `0 <= cursor <= len` after every byte.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Number of history entries held (`0 <= n <= HISTORY_CAP`).
    pub fn history_len(&self) -> usize {
        self.count
    }

    /// Oldest-to-newest history entry `i`, or `None` when out of range.
    pub fn history_entry(&self, i: usize) -> Option<&[u8]> {
        if i < self.count {
            Some(&self.entries[i][..self.entry_lens[i]])
        } else {
            None
        }
    }

    /// True while a recalled entry is displayed (before the first edit).
    pub fn is_browsing(&self) -> bool {
        self.browse.is_some()
    }

    /// True when a partial escape sequence is still buffered (a lone `ESC`
    /// or an unterminated CSI awaiting its final byte).
    pub fn has_pending_escape(&self) -> bool {
        self.esc != EscState::Ground
    }

    /// Drop a buffered partial escape (treat a trailing lone `ESC` as a
    /// no-op). Normal feeds never need this; it exists for tests and for a
    /// guest idle-timeout flush.
    pub fn discard_pending_escape(&mut self) {
        self.esc = EscState::Ground;
    }

    /// Last submitted line bytes, while pending (until the next submit).
    pub fn submitted(&self) -> Option<&[u8]> {
        if self.submit_pending {
            Some(&self.submit[..self.submit_len])
        } else {
            None
        }
    }

    /// Debug invariant for tests: `cursor <= len <= LINE_MAX`.
    pub fn check_invariant(&self) -> bool {
        self.cursor <= self.len && self.len <= LINE_MAX
    }

    /// Feed one keystroke byte; returns its outcome.
    pub fn feed_byte(&mut self, b: u8) -> KeyEvent {
        match self.esc {
            EscState::Ground => self.feed_ground(b),
            EscState::Esc => self.feed_esc(b),
            EscState::Csi => self.feed_csi(b),
            EscState::Ss3 => self.feed_ss3(b),
        }
    }

    /// Feed a byte slice (a partial CSI may span calls); returns the OR of
    /// the per-byte outcomes.
    pub fn feed(&mut self, bytes: &[u8]) -> KeyEvent {
        let mut acc = KeyEvent::none();
        for &b in bytes {
            acc = acc.or(self.feed_byte(b));
        }
        acc
    }

    fn feed_ground(&mut self, b: u8) -> KeyEvent {
        match b {
            // Ctrl-A: jump to start of line.
            0x01 => {
                if self.cursor != 0 {
                    self.cursor = 0;
                    return KeyEvent {
                        line_changed: true,
                        ..KeyEvent::none()
                    };
                }
                KeyEvent::none()
            }
            // Ctrl-E: jump to end of line.
            0x05 => {
                if self.cursor != self.len {
                    self.cursor = self.len;
                    return KeyEvent {
                        line_changed: true,
                        ..KeyEvent::none()
                    };
                }
                KeyEvent::none()
            }
            // Ctrl-C: clear line, report abort, never commits to history.
            0x03 => {
                let changed = self.len != 0;
                self.len = 0;
                self.cursor = 0;
                self.browse = None;
                KeyEvent {
                    line_changed: changed,
                    aborted: true,
                    ..KeyEvent::none()
                }
            }
            // Ctrl-L: clear-screen flag; line bytes and cursor preserved.
            0x0C => KeyEvent {
                clear_screen: true,
                ..KeyEvent::none()
            },
            // Backspace / DEL: delete byte before cursor; no-op at 0.
            0x08 | 0x7F => {
                if self.cursor == 0 {
                    return KeyEvent::none();
                }
                let at = self.cursor - 1;
                let mut i = at;
                while i + 1 < self.len {
                    self.line[i] = self.line[i + 1];
                    i += 1;
                }
                self.len -= 1;
                self.cursor = at;
                self.detach();
                KeyEvent {
                    line_changed: true,
                    ..KeyEvent::none()
                }
            }
            // Enter: submit; non-empty lines commit to history.
            b'\n' | b'\r' => {
                self.submit_len = self.len;
                let mut i = 0;
                while i < self.len {
                    self.submit[i] = self.line[i];
                    i += 1;
                }
                self.submit_pending = true;
                if self.len > 0 {
                    self.push_history();
                }
                self.len = 0;
                self.cursor = 0;
                self.browse = None;
                KeyEvent {
                    line_changed: true,
                    submitted: true,
                    ..KeyEvent::none()
                }
            }
            // Begin an escape sequence; emits nothing yet.
            0x1B => {
                self.esc = EscState::Esc;
                KeyEvent::none()
            }
            // Printable ASCII inserts at the cursor (appends at end).
            0x20..=0x7E => {
                if self.len >= LINE_MAX {
                    return KeyEvent::none();
                }
                let mut i = self.len;
                while i > self.cursor {
                    self.line[i] = self.line[i - 1];
                    i -= 1;
                }
                self.line[self.cursor] = b;
                self.len += 1;
                self.cursor += 1;
                self.detach();
                KeyEvent {
                    line_changed: true,
                    ..KeyEvent::none()
                }
            }
            // Every other byte (other C0 controls, 0x80..=0xFF): ignored,
            // never emitted into the buffer.
            _ => KeyEvent::none(),
        }
    }

    fn feed_esc(&mut self, b: u8) -> KeyEvent {
        match b {
            b'[' => {
                self.esc = EscState::Csi;
                KeyEvent::none()
            }
            b'O' => {
                self.esc = EscState::Ss3;
                KeyEvent::none()
            }
            // ESC ESC restarts the sequence; a control byte aborts the
            // pending ESC and is processed as a fresh keystroke (so Ctrl-C
            // still aborts a half-typed sequence).
            0x1B => KeyEvent::none(),
            0x00..=0x1F => {
                self.esc = EscState::Ground;
                self.feed_ground(b)
            }
            // Lone ESC + normal byte: drop the ESC, take the byte.
            _ => {
                self.esc = EscState::Ground;
                self.feed_ground(b)
            }
        }
    }

    fn feed_csi(&mut self, b: u8) -> KeyEvent {
        match b {
            // Parameter / intermediate bytes: stay, emit nothing.
            0x20..=0x3F => KeyEvent::none(),
            // Final bytes: dispatch, then back to ground.
            0x40..=0x7E => {
                self.esc = EscState::Ground;
                match b {
                    b'A' => self.history_up(),
                    b'B' => self.history_down(),
                    b'C' => self.move_right(),
                    b'D' => self.move_left(),
                    _ => KeyEvent::none(),
                }
            }
            0x1B => {
                self.esc = EscState::Esc;
                KeyEvent::none()
            }
            _ => {
                // Control byte aborts the CSI and is reprocessed; high or
                // DEL bytes abort the CSI and are swallowed without
                // polluting the buffer, so a stray 0x80..=0xFF byte cannot
                // trap the editor in CSI state (where the next printable
                // byte would dispatch as a spurious CSI final).
                if b < 0x20 || b == 0x7F || b >= 0x80 {
                    self.esc = EscState::Ground;
                    if b < 0x20 {
                        return self.feed_ground(b);
                    }
                }
                KeyEvent::none()
            }
        }
    }

    fn feed_ss3(&mut self, b: u8) -> KeyEvent {
        match b {
            b'A' => {
                self.esc = EscState::Ground;
                self.history_up()
            }
            b'B' => {
                self.esc = EscState::Ground;
                self.history_down()
            }
            b'C' => {
                self.esc = EscState::Ground;
                self.move_right()
            }
            b'D' => {
                self.esc = EscState::Ground;
                self.move_left()
            }
            0x1B => {
                self.esc = EscState::Esc;
                KeyEvent::none()
            }
            0x00..=0x1F => {
                self.esc = EscState::Ground;
                self.feed_ground(b)
            }
            _ => {
                // Unknown SS3 final: drop the sequence AND the byte (it is
                // framing, not typed input), so no partial bytes leak.
                self.esc = EscState::Ground;
                KeyEvent::none()
            }
        }
    }

    fn move_left(&mut self) -> KeyEvent {
        if self.cursor > 0 {
            self.cursor -= 1;
            KeyEvent {
                line_changed: true,
                ..KeyEvent::none()
            }
        } else {
            KeyEvent::none()
        }
    }

    fn move_right(&mut self) -> KeyEvent {
        if self.cursor < self.len {
            self.cursor += 1;
            KeyEvent {
                line_changed: true,
                ..KeyEvent::none()
            }
        } else {
            KeyEvent::none()
        }
    }

    /// First content edit after a recall detaches the line: later submit
    /// commits the edited line as a NEW entry, original preserved.
    fn detach(&mut self) {
        self.browse = None;
    }

    fn stash_draft(&mut self) {
        let mut i = 0;
        while i < self.len {
            self.draft[i] = self.line[i];
            i += 1;
        }
        self.draft_len = self.len;
    }

    fn recall(&mut self, idx: usize) {
        let n = self.entry_lens[idx];
        let mut i = 0;
        while i < n {
            self.line[i] = self.entries[idx][i];
            i += 1;
        }
        self.len = n;
        self.cursor = n;
        self.browse = Some(idx);
    }

    fn history_up(&mut self) -> KeyEvent {
        if self.count == 0 {
            return KeyEvent::none();
        }
        match self.browse {
            None => {
                self.stash_draft();
                let idx = self.count - 1;
                self.recall(idx);
                KeyEvent {
                    line_changed: true,
                    ..KeyEvent::none()
                }
            }
            Some(i) => {
                if i == 0 {
                    KeyEvent::none()
                } else {
                    self.recall(i - 1);
                    KeyEvent {
                        line_changed: true,
                        ..KeyEvent::none()
                    }
                }
            }
        }
    }

    fn history_down(&mut self) -> KeyEvent {
        match self.browse {
            None => KeyEvent::none(),
            Some(i) => {
                if i + 1 < self.count {
                    self.recall(i + 1);
                    KeyEvent {
                        line_changed: true,
                        ..KeyEvent::none()
                    }
                } else {
                    // Past newest: restore the stashed draft.
                    let mut j = 0;
                    while j < self.draft_len {
                        self.line[j] = self.draft[j];
                        j += 1;
                    }
                    self.len = self.draft_len;
                    self.cursor = self.draft_len;
                    self.browse = None;
                    KeyEvent {
                        line_changed: true,
                        ..KeyEvent::none()
                    }
                }
            }
        }
    }

    fn push_history(&mut self) {
        if self.count < HISTORY_CAP {
            let at = self.count;
            let mut i = 0;
            while i < self.len {
                self.entries[at][i] = self.line[i];
                i += 1;
            }
            self.entry_lens[at] = self.len;
            self.count += 1;
        } else {
            // Overflow drops the oldest: shift entries down, append newest.
            let mut e = 1;
            while e < HISTORY_CAP {
                let mut i = 0;
                while i < self.entry_lens[e] {
                    self.entries[e - 1][i] = self.entries[e][i];
                    i += 1;
                }
                self.entry_lens[e - 1] = self.entry_lens[e];
                e += 1;
            }
            let at = HISTORY_CAP - 1;
            let mut i = 0;
            while i < self.len {
                self.entries[at][i] = self.line[i];
                i += 1;
            }
            self.entry_lens[at] = self.len;
        }
    }
}

impl Default for LineEditor {
    fn default() -> Self {
        Self::new()
    }
}
