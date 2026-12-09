//! Shell command-line tokenizer + builtin-dispatch decision (Lane 1 Wave-5).
//!
//! Pure `core`-only logic with no guest dependencies so host tests can pin
//! it via `#[path]` import (same pattern as `kbd_map.rs`, `shell_verify.rs`
//! and `shell_lineedit.rs`). No execution, no I/O: this module only splits
//! a submitted line into argv tokens and classifies `argv[0]`.
//!
//! # Tokenizer rules (pinned by host tests)
//!
//! - Whitespace runs (space, tab, CR, LF) collapse and separate tokens;
//!   leading/trailing whitespace yields no token.
//! - Single quotes are literal: every byte up to the closing `'` is copied
//!   verbatim (backslash has no special meaning inside). No escapes.
//! - Double quotes: backslash escapes only `\"` and `\\` (yielding `"` and
//!   `\`); before any other byte the backslash is preserved literally, so
//!   `"\n"` decodes to the two bytes `\`, `n`.
//! - Outside quotes, backslash escapes the next byte literally (any byte:
//!   space, quote, backslash, ...). The escaped byte joins the current token
//!   and loses its special meaning.
//! - Adjacency: quoted and unquoted segments with no intervening whitespace
//!   form ONE token (`a"b"c` -> `abc`). An empty quoted segment still counts
//!   as token content, so `""` yields one empty token and `"" ""` two.
//! - Errors are distinct and never a silent partial token: an unterminated
//!   single/double quote, a backslash with no following byte, an over-long
//!   line, and too many tokens each return their own [`TokenizeError`].
//!   On error the caller must not execute anything from the line.
//! - Caps: a line of exactly [`LINE_MAX`] bytes passes, one more fails with
//!   [`TokenizeError::LineTooLong`]; exactly [`MAX_TOKENS`] tokens pass, one
//!   more fails with [`TokenizeError::TooManyTokens`].
//! - Escaped-byte precedence: a trailing backslash inside double quotes (a
//!   started escape with no following byte) reports
//!   [`TokenizeError::TrailingBackslash`], not an unterminated quote. Inside
//!   single quotes backslash is literal, so `'abc\` reports
//!   [`TokenizeError::UnterminatedSingleQuote`].
//!
//! # Dispatch rules
//!
//! [`dispatch`] classifies on `argv[0]` only, case-sensitive byte equality
//! against the fixed builtin set mirrored from `execute_command` in
//! `init/src/main.rs` (the `raw_eq`/`raw_starts_with` chain there):
//! `help`, `echo`, `mem`, `ps`, `cap` — and nothing else. `echo` covers both
//! guest branches (bare `echo` and `echo <msg>`). No tokens ->
//! [`Dispatch::Empty`]; any other `argv[0]` (including an empty-string
//! token) -> [`Dispatch::External`] (documented: unknown names fall through
//! to external execution once the guest wires that up). Note the semantic
//! shift vs today: the guest matches the WHOLE line (`help extra` is
//! currently "Unknown command"); this model decides on `argv[0]`, so a
//! builtin handler must itself ignore or reject surplus args.
//!
//! # Guest insertion point (NOT wired — `main.rs` logic untouched)
//!
//! In `shell_main` (`init/src/main.rs`), the `b'\n' | b'\r'` arm of the
//! `while let Some(key_val) = shell_shmem_pop(shell_p2c)` loop is where a
//! submitted line is complete: it currently calls
//! `execute_command(shell_shmem, cmd_buf_ptr, cmd_len)` when `cmd_len > 0`.
//! Future wiring replaces that raw pass with: `tokenize(&cmd[..cmd_len])`,
//! on `Err(e)` write the error + prompt and execute nothing; on `Ok(toks)`
//! `dispatch(&toks)` selects the builtin branch (args are `toks[1..]`).
#![allow(dead_code)]

/// Maximum line bytes accepted. Matches the guest shell `cmd_buf`
/// capacity of 128 in `shell_main`. Exactly this many bytes passes.
pub const LINE_MAX: usize = 128;

/// Maximum token count. Exactly this many tokens passes.
pub const MAX_TOKENS: usize = 16;

/// Why tokenization failed. Each variant is a distinct outcome; an error
/// never yields a partial token list to execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenizeError {
    /// Line longer than [`LINE_MAX`] bytes.
    LineTooLong,
    /// More than [`MAX_TOKENS`] tokens.
    TooManyTokens,
    /// Single quote opened and never closed.
    UnterminatedSingleQuote,
    /// Double quote opened and never closed.
    UnterminatedDoubleQuote,
    /// Backslash is the last byte of the line (nothing left to escape).
    TrailingBackslash,
}

/// One decoded token: a span into [`Tokenized::buf`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    start: u16,
    len: u16,
}

/// Decoded argv: token bytes packed back-to-back in `buf` (decoded output
/// is never longer than the input line, so [`LINE_MAX`] bytes suffice).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tokenized {
    buf: [u8; LINE_MAX],
    spans: [Span; MAX_TOKENS],
    count: usize,
}

impl Tokenized {
    /// Number of tokens (0 for an empty / whitespace-only line).
    pub const fn len(&self) -> usize {
        self.count
    }

    /// True when the line produced no tokens.
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Token `i` bytes, or `None` when `i >= len()`.
    pub fn token(&self, i: usize) -> Option<&[u8]> {
        if i >= self.count {
            return None;
        }
        let s = self.spans[i];
        Some(&self.buf[s.start as usize..s.start as usize + s.len as usize])
    }

    /// `argv[0]` bytes, or `None` when there are no tokens.
    pub fn argv0(&self) -> Option<&[u8]> {
        self.token(0)
    }
}

const EMPTY_SPAN: Span = Span { start: 0, len: 0 };

/// Split `line` into argv tokens per the rules in the module header.
pub fn tokenize(line: &[u8]) -> Result<Tokenized, TokenizeError> {
    if line.len() > LINE_MAX {
        return Err(TokenizeError::LineTooLong);
    }
    let mut out = Tokenized {
        buf: [0u8; LINE_MAX],
        spans: [EMPTY_SPAN; MAX_TOKENS],
        count: 0,
    };
    let mut out_len = 0usize; // decoded bytes written
    let mut i = 0usize;
    while i < line.len() {
        let b = line[i];
        if is_sep(b) {
            i += 1;
            continue;
        }
        // Start a new token (possibly empty, via an empty quoted segment).
        if out.count >= MAX_TOKENS {
            return Err(TokenizeError::TooManyTokens);
        }
        let start = out_len;
        let slot = out.count;
        out.count += 1;
        // Consume adjacent segments until unquoted whitespace or EOL.
        loop {
            if i >= line.len() {
                break;
            }
            let b = line[i];
            if is_sep(b) {
                break;
            } else if b == b'\'' {
                i += 1;
                let mut closed = false;
                while i < line.len() {
                    if line[i] == b'\'' {
                        closed = true;
                        i += 1;
                        break;
                    }
                    out.buf[out_len] = line[i];
                    out_len += 1;
                    i += 1;
                }
                if !closed {
                    return Err(TokenizeError::UnterminatedSingleQuote);
                }
            } else if b == b'"' {
                i += 1;
                let mut closed = false;
                while i < line.len() {
                    let c = line[i];
                    if c == b'"' {
                        closed = true;
                        i += 1;
                        break;
                    } else if c == b'\\' {
                        if i + 1 >= line.len() {
                            return Err(TokenizeError::TrailingBackslash);
                        }
                        let n = line[i + 1];
                        if n == b'"' || n == b'\\' {
                            out.buf[out_len] = n;
                        } else {
                            out.buf[out_len] = b'\\';
                            out_len += 1;
                            out.buf[out_len] = n;
                        }
                        out_len += 1;
                        i += 2;
                    } else {
                        out.buf[out_len] = c;
                        out_len += 1;
                        i += 1;
                    }
                }
                if !closed {
                    return Err(TokenizeError::UnterminatedDoubleQuote);
                }
            } else if b == b'\\' {
                if i + 1 >= line.len() {
                    return Err(TokenizeError::TrailingBackslash);
                }
                out.buf[out_len] = line[i + 1];
                out_len += 1;
                i += 2;
            } else {
                out.buf[out_len] = b;
                out_len += 1;
                i += 1;
            }
        }
        out.spans[slot] = Span {
            start: start as u16,
            len: (out_len - start) as u16,
        };
    }
    Ok(out)
}

const fn is_sep(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}
