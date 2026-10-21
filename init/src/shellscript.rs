//! Lane-01 `sh <name>` script-line parsing — the line splitter /
//! classifier / depth guard as pure functions over (ptr, len), shared
//! two ways (same discipline as shellkeys.rs):
//!
//!  - `init/src/main.rs` runs it inside the ring-3 shell payload, where
//!    every reachable byte must live in `.shell.text` (the payload
//!    section mapped into the shell VSpace — a call into `.text`
//!    faults, the same trap that bit `ptr::copy`/`ptr.add`/
//!    `metadata::from_raw_parts`). Everything below is pointer
//!    arithmetic spelled as integer math + single-byte derefs: no
//!    slices, no library calls at all.
//!  - `init/tests/exec-loader-host` includes it by `#[path]` and runs
//!    the real parse byte-for-byte under `cargo test`.
//!
//! Semantics pinned here (the shell-side `shell_sh_command` is a thin
//! transport+print driver over these):
//!
//!  - a script is a byte string split into lines at `\n` (the `\n` is
//!    consumed, never part of the line; an unterminated tail is still
//!    a line);
//!  - `line_clean` trims leading ` `/`\t`, then trailing ` `/`\t`/`\r`
//!    — the effective line the interactive prompt's pre-dispatch trim
//!    would produce, plus CRLF tolerance for files authored off-host;
//!  - a cleaned line of length 0 is Empty; first byte `#` is Comment
//!    (leading whitespace is allowed — `  # x` comments out); anything
//!    else is a Command dispatched verbatim through `execute_command`;
//!  - `sh` itself is a Command like any other — the depth guard is
//!    what refuses it inside a script (`sh_allowed`).

/// Deepest `sh` nesting admitted: interactive input is depth 0 and
/// dispatches script lines at depth 1, where a nested `sh` is refused
/// fail-closed. The shell is a single thread on one stack — a nested
/// script would need its own staging buffer and cursor state, so the
/// honest bound is 1 (a script may not run scripts), not "unbounded".
pub const SH_MAX_DEPTH: u64 = 1;

/// Script line bound — the same 128 bytes the interactive line buffer
/// holds. A longer line is SKIPPED fail-closed (a truncated `rm` /
/// `write` / `kill` run is worse than no run — interactive truncation
/// is user-visible mid-edit, a file's is not).
pub const SH_LINE_MAX: usize = 128;

/// Script byte bound — the svc-span stage that carries every `cat`-class
/// reply (8 KiB). VFS files are already bounded tighter server-side
/// (D3_VFS_STAGE_BYTES = 2048); initramfs members refuse past the span
/// (SPAWN_REPLY_TOO_BIG). The clamp stays as defensive depth — a reply
/// length is an untrusted u64 either way.
pub const SH_SCRIPT_MAX: usize = 8192;

/// Classification of one cleaned line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineKind {
    /// Nothing but whitespace (or a genuinely empty line).
    Empty,
    /// First byte of the cleaned line is `#`.
    Comment,
    /// Real input — dispatch through `execute_command`.
    Command,
}

/// Whether `sh` may run at call depth `depth` (interactive = 0, a
/// script-dispatched line = 1). The single admission rule.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub fn sh_allowed(depth: u64) -> bool {
    depth < SH_MAX_DEPTH
}

/// Offset of the first `\n` within `len` bytes at `ptr`, or `len`
/// when the line runs to end of buffer (unterminated tail).
///
/// # Safety
/// `ptr .. ptr+len` must be readable memory.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub unsafe fn line_end(ptr: *const u8, len: usize) -> usize {
    let mut i = 0usize;
    while i < len {
        if unsafe { *((ptr as usize + i) as *const u8) } == b'\n' {
            break;
        }
        i += 1;
    }
    i
}

/// The interactive pre-dispatch trim applied to a raw line span:
/// leading ` `/`\t` skipped, trailing ` `/`\t`/`\r` dropped. Returns
/// `(start_offset, cleaned_len)` — the span `ptr+start .. +len`.
///
/// # Safety
/// `ptr .. ptr+len` must be readable memory.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub unsafe fn line_clean(ptr: *const u8, len: usize) -> (usize, usize) {
    let mut s = 0usize;
    while s < len {
        let c = unsafe { *((ptr as usize + s) as *const u8) };
        if c == b' ' || c == b'\t' {
            s += 1;
        } else {
            break;
        }
    }
    let mut e = len;
    while e > s {
        let c = unsafe { *((ptr as usize + e - 1) as *const u8) };
        if c == b' ' || c == b'\t' || c == b'\r' {
            e -= 1;
        } else {
            break;
        }
    }
    (s, e - s)
}

/// Classify a CLEANED span (`line_clean` output): length 0 is Empty,
/// first byte `#` is Comment, anything else is Command.
///
/// # Safety
/// `ptr .. ptr+len` must be readable memory.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub unsafe fn line_kind(ptr: *const u8, len: usize) -> LineKind {
    if len == 0 {
        return LineKind::Empty;
    }
    if unsafe { *((ptr as usize) as *const u8) } == b'#' {
        return LineKind::Comment;
    }
    LineKind::Command
}

/// One step of the script loop: starting at `off` (just past the
/// previous line's `\n`), return the next line's cleaned span as
/// `(start, len, kind)` plus the `resume` offset for the following
/// call — or `None` once `off` reaches `len`. The whole split/trim/
/// classify pipeline in one function so the shell loop — and the host
/// test — sees exactly what the file means.
///
/// # Safety
/// `ptr .. ptr+len` must be readable memory.
#[inline(never)]
#[unsafe(link_section = ".shell.text")]
pub unsafe fn next_line(
    ptr: *const u8,
    len: usize,
    off: usize,
) -> Option<(usize, usize, LineKind, usize)> {
    if off >= len {
        return None;
    }
    let eol = off + unsafe { line_end((ptr as usize + off) as *const u8, len - off) };
    // Resume past the '\n' when one terminated the line; an
    // unterminated tail resumes at len (ends the iteration).
    let resume = if eol < len { eol + 1 } else { len };
    let (s, l) = unsafe { line_clean((ptr as usize + off) as *const u8, eol - off) };
    let kind = unsafe { line_kind((ptr as usize + off + s) as *const u8, l) };
    Some((off + s, l, kind, resume))
}
