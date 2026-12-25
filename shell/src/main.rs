//! `shell.elf` - the Track U.4 native shell service domain (R-U-4,
//! ARCH-DECISION-5). A claims-free `DRIVER_DOMAINS` service entry on
//! `userland_rt`: it registers `shell`, binds the `console` door's
//! single requester epoch (HELLO … CLOSE, the A-31-BLK discipline the
//! contract names), and drives the line discipline over CONSOLE
//! READ/WRITE - the in-init fb+PS/2 shell stays the display-profile
//! fixture; this ELF is the serial-reachable surface.
//!
//! The wire walks, all reply-bound `SYS_CALL` legs on looked-up doors:
//!   * `console` - CONSOLE v1 (0x60..0x68): the epoch HELLO retries on
//!     `busy` until the in-domain evidence client's poll leg CLOSES;
//!     WRITE chunks ≤48 bytes carry the prompt and every command
//!     reply; READ byte-or-none feeds the line editor. The rx worker
//!     already echoes each typed byte on the wire - the shell never
//!     re-echoes (a second echo would double-print), it only writes
//!     the `\x08 \x08` erase on backspace.
//!   * `vfs` - D3_VFS (0x40..0x43): `cat`/`ls`/`mounts` open a fresh
//!     epoch per command (HELLO → ops → `D3_VFS_CLOSE` fd →
//!     `D3_OP_CLOSE` epoch → revoke the deposited door slot). The
//!     epoch release is what makes the shell a sequential requester
//!     behind `assistant`'s boot-time staging leg.
//!   * `assistant` - ASSIST v1 (0x50..0x57): `ask` runs HELLO → PROMPT
//!     (inline ≤40B, PROMPT_CHUNK+PROMPT_COMMIT past it) → NEXT pull
//!     → CLOSE sid. This is the second-client leg G5 deferred.
//!   * `registry` - OP_LOOKUP probes only: v1 publishes no enumerate
//!     op, so `ps`/`domains` report a bounded probe of the known
//!     service names ("domains registered", not threads - init's
//!     bookkeeping door is R-U-6's, not this lane's).
//!
//! `quit`/`exit` are honest: the shell CLOSEs its console epoch and
//! parks - never a shutdown claim.

#![no_std]
#![no_main]

use core::panic::PanicInfo;
use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::ipc::ServiceName;
use libveridian::syscalls::{cnode_revoke, print as sys_print, yield_now};
use veridian_shared::assist_contract as ac;
use veridian_shared::assist_toolcall as tc;
use veridian_shared::console_contract as cc;
use veridian_shared::d3_contract::{
    d3_vfs_err_code, D3_BULK_MAX, D3_OP_ACK, D3_OP_CHUNK, D3_OP_CLOSE, D3_OP_DONE,
    D3_OP_ERR, D3_OP_NEXT, D3_VFS_ATTR, D3_VFS_ATTR_EXEC, D3_VFS_CLOSE,
    D3_VFS_CREATE, D3_VFS_DELETE,
    D3_VFS_DIRENT_WORDS, D3_VFS_ERR_IO, D3_VFS_ERR_MALFORMED, D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_UNKNOWN_OP,
    D3_VFS_HELLO,
    D3_VFS_LS, D3_VFS_OPEN, D3_VFS_READ, D3_VFS_READ_BULK, D3_VFS_SEEK, D3_VFS_SEEK_END,
    D3_VFS_SEEK_SET, D3_VFS_STAT, D3_VFS_TYPE_DIR, D3_VFS_TYPE_FILE,
    D3_VFS_WRITE, D3_VFS_WRITE_BYTES,
};
use veridian_shared::slot_layout::{
    DOMAIN_SERVICE_REGISTRY_SLOT, DOMAIN_SERVICE_SELF_ENDPOINT_SLOT,
};
use veridian_shared::spawn_contract as sc;
use userland_rt::{
    call_words, corroborate_ddenv_zero, d3_pull_word, entry_rdi, halt, lookup_service,
    next_word, park, pull_bounded, register_service,
    spawn_pull_word, spawn_wait_with, toolcall, PullDrain, PullWord, SpawnWait,
};

// ── quiet mode (interactive sessions) ─────────────────────────────
//
// The `[SHELL] ...` rows are harness markers on the COM1 debug channel;
// several are written in pieces with the newline arriving only after the
// command's own output, so on a human terminal they splice into the data
// (`[SHELL] head name=e n=1one`). `quiet on` drops them at the source:
// every `print` that starts a `[SHELL]` row is swallowed up to and
// including that row's newline. Default is OFF, so scripted boots, the
// smoke and every pin see byte-identical markers; the interactive attach
// tool turns it on after the first prompt.
static mut QUIET: line_edit::Quiet = line_edit::Quiet::new();

fn print(s: &str) -> u64 {
    let q = unsafe { &mut *(&raw mut QUIET) };
    if !q.is_on() {
        return sys_print(s);
    }
    let mut i = 0;
    while i < s.len() {
        let e = match s.as_bytes()[i..].iter().position(|&c| c == b'\n') {
            Some(p) => i + p + 1,
            None => s.len(),
        };
        let seg = &s[i..e];
        if !q.swallow(seg) {
            sys_print(seg);
        }
        i = e;
    }
    0
}

fn print_dec(mut v: u64) {
    let mut b = [0u8; 20];
    let mut i = 20usize;
    loop {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    print(core::str::from_utf8(&b[i..]).unwrap_or("?"));
}

fn print_hex(v: u64) {
    let mut b = [0u8; 16];
    for i in 0..16 {
        b[i] = b"0123456789abcdef"[((v >> ((15 - i) * 4)) & 0xf) as usize];
    }
    print(core::str::from_utf8(&b).unwrap_or("?"));
}

/// `quiet [on|off]` - hide/show the `[SHELL]` harness rows.
fn cmd_quiet(con: u64, arg: Option<&str>) {
    match arg.map(str::trim) {
        None | Some("") => con_line(
            con,
            if unsafe { (*(&raw const QUIET)).is_on() } { "quiet: on" } else { "quiet: off" },
        ),
        Some("on") => {
            print("[SHELL] quiet on\n");
            unsafe { (*(&raw mut QUIET)).set(true) };
            con_line(con, "quiet: on (debug rows hidden)");
        }
        Some("off") => {
            unsafe { (*(&raw mut QUIET)).set(false) };
            con_line(con, "quiet: off");
        }
        _ => refuse_line(con, "usage: quiet [on|off]"),
    }
}

/// `cd` - there are no directories; say so instead of `unknown command`.
fn cmd_cd(con: u64) {
    refuse_line(
        con,
        "cd: no directories here - the namespace is flat (pwd = /); use the prefixes tmp: (RAM) and disk: (persistent), e.g. ls tmp:",
    );
}

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    print("[SHELL] PANIC\n");
    halt()
}

userland_rt::domain_entry!();

/// Registry door (frozen service band).
const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;
/// Our published door - `register_service` carries the cap to `shell`.
const SVC_EP: u64 = DOMAIN_SERVICE_SELF_ENDPOINT_SLOT;

/// Line-editor bound - one input line.
const LINE_CAP: usize = 128;
/// Service-name bound on the vfs OPEN wire (`ServiceName` = 4 words).
const VFS_NAME_CAP: usize = 32;
/// vfs READ window - the server's RD_STAGE bound.
/// One sector per READ — the vfs→blk fetch inside a READ runs on the
/// caller's 400ms reply deadline and NEXT-pulls 8B per leg; multi-
/// sector windows lapse it under TCG (a lapsed reply still advances
/// the file cursor server-side, so the window is unrecoverable).
const VFS_READ_WINDOW: u64 = 512;
/// Bounded retry counts - the boot races these cover are short.
const LOOKUP_RETRIES: u32 = 256;
/// The console epoch HELLO retry bound: console's in-domain evidence
/// client holds the epoch through its READ poll leg - our HELLO spins
/// on `busy` until that leg CLOSES. Generous headroom: the client's
/// bound is 1<<22 polls when no byte is staged.
const HELLO_RETRIES: u32 = 1 << 22;
/// Yield spins between idle READ polls — every SYS_CALL arms a sched
/// deadline the kernel logs to COM1, so an unthrottled NONE-loop
/// floods the wire and starves TCG peers past reply deadlines. Bytes
/// that do arrive still drain back-to-back (no gap mid-burst).
const RX_POLL_SPINS: u32 = 4096;
/// Registry-probe candidate names for `ps`/`domains`/`mounts` - the
/// known service vocabulary; absent is honest.
const PROBE_NAMES: [&str; 8] = [
    "blk", "vfs", "console", "assistant", "shell", "tmpfs", "pm", "spawn",
];

/// The prompt - lands on the wire verbatim after every command.
const PROMPT: &[u8] = b"veridian> ";

// ── console client legs ────────────────────────────────────────────

/// WRITE `bytes` in ≤`CONSOLE_CHUNK_BYTES` chunks. Returns false on
/// the first ERR reply (typed refusals already print server-side).
#[inline(never)]
fn con_write(con: u64, bytes: &[u8]) -> bool {
    // U21: while a pipeline runs a non-last stage, con_write is the
    // staging door — the stage's whole output (refusal lines
    // included) lands in `PIPE_OUT`, never on the wire. An overflow
    // marks `PIPE_OFLOW` and keeps swallowing so the verb finishes
    // in place; the runner's `pipe: err too-large` prints after the
    // stage returns — typed, never a silent truncation.
    if unsafe { PIPE_CAP } {
        unsafe {
            let room = PIPE_MAX - PIPE_OUT_LEN;
            let n = bytes.len().min(room);
            (&mut *(&raw mut PIPE_OUT))[PIPE_OUT_LEN..PIPE_OUT_LEN + n]
                .copy_from_slice(&bytes[..n]);
            PIPE_OUT_LEN += n;
            if n < bytes.len() {
                PIPE_OFLOW = true;
            }
        }
        return true;
    }
    // U25: while a `$(cmd)` substitution's inner dispatch runs,
    // con_write is the capture door — the inner line's whole output
    // (refusal lines included) lands in `SUBST_OUT`, never on the
    // wire. An overflow marks `SUBST_OFLOW` and keeps swallowing so
    // the inner command finishes in place; the runner's
    // `subst: output cap` refusal prints after it returns — typed,
    // never a silent truncation. The arm sits AFTER the PIPE_CAP
    // door so an inner pipeline's non-last stages keep staging
    // through `PIPE_OUT` while only the last stage's bytes land
    // here.
    if unsafe { SUBST_CAP } {
        unsafe {
            let room = SUBST_MAX_OUT - SUBST_LEN;
            let n = bytes.len().min(room);
            (&mut *(&raw mut SUBST_OUT))[SUBST_LEN..SUBST_LEN + n]
                .copy_from_slice(&bytes[..n]);
            SUBST_LEN += n;
            if n < bytes.len() {
                SUBST_OFLOW = true;
            }
        }
        return true;
    }
    // G.22: while a `[[tool:script|…]]` call dispatches its rows,
    // con_write is the script's capture door — every output byte
    // (per-line typed refusals included) TEES into `SCRIPT_OUT`,
    // bounded, while the wire write still happens below: the
    // operator watches the script run live exactly like
    // `exec_line`'s output, and the caller's bounded copy splices
    // into the tool result. An overflow marks `SCRIPT_OFLOW` and
    // keeps teeing what fits so the verb finishes in place — the
    // `script: output cap` row lands at the result's tail after
    // the run — typed, never a silent truncation. The arm sits
    // AFTER the pipe/subst doors so a stage's or span's own
    // capture keeps its own buffer (a `a | b` inside a script
    // stages through `PIPE_OUT` like always; only the last stage's
    // bytes reach the wire and this copy).
    if unsafe { SCRIPT_CAP } {
        unsafe {
            let room = SCRIPT_OUT_MAX - SCRIPT_LEN;
            let n = bytes.len().min(room);
            (&mut *(&raw mut SCRIPT_OUT))[SCRIPT_LEN..SCRIPT_LEN + n]
                .copy_from_slice(&bytes[..n]);
            SCRIPT_LEN += n;
            if n < bytes.len() {
                SCRIPT_OFLOW = true;
            }
        }
        // No early return — the tee shape: the byte stream still
        // reaches the console verbatim.
    }
    for chunk in bytes.chunks(cc::CONSOLE_CHUNK_BYTES) {
        let mut w = [0u64; 8];
        w[0] = cc::CONSOLE_OP_WRITE;
        w[1] = chunk.len() as u64;
        let payload = unsafe {
            core::slice::from_raw_parts_mut(w[2..].as_mut_ptr().cast::<u8>(), 48)
        };
        payload[..chunk.len()].copy_from_slice(chunk);
        let reply = call_words(con, &w);
        let (class, _) = cc::console_reply_split(reply);
        if class != cc::CONSOLE_OP_ACK {
            return false;
        }
    }
    true
}

/// FLUSH the transmitter - the wire is byte-streaming without it.
#[inline(never)]
fn con_flush(con: u64) {
    let _ = call_words(con, &[cc::CONSOLE_OP_FLUSH, 0, 0, 0, 0, 0, 0, 0]);
}

/// One line of output + CRLF.
#[inline(never)]
fn con_line(con: u64, line: &str) {
    con_write(con, line.as_bytes());
    con_write(con, b"\r\n");
}

// ── U18: the per-command success record (`&&`/`||` chaining) ──────
//
// `dispatch_line` splits an edited line on `;`/`&&`/`||` (≤`CHAIN_MAX`
// segments) and gates each connector on the LAST EXECUTED command's
// result. The result is recorded by refusal, not by verb: every
// refusal emitter — the `u*_err`/`fs_err_*`/`pm_err_tag` typed
// helpers, the shared operand gates, and each `usage:`/`<verb>:
// <class>`/`not registered` line — marks `fail()` or prints through
// `refuse_line` (marks + prints). POSIX non-zero-exit verdicts
// (`grep: no-match`, `files differ`, `cmp: differ`/`EOF on`) mark
// too; exit-0 verdicts (`find: no-match`, `cmp: identical`,
// `file: empty`) stay unmarked.
static mut CMD_FAILED: bool = false;

/// e2e-platform: the terminator byte that ended the previous
/// `con_read_line` -- a terminal that sends `\r\n` (or the rarer
/// `\n\r`) for Enter must not dispatch a second empty line on the
/// pair's tail. Recorded on every line-ending byte; consulted only
/// while a fresh line is still empty.
static mut LAST_TERM: u8 = 0;

/// Record the current command failed — the chain runner clears this
/// before each segment and reads it after `dispatch` returns.
#[inline(never)]
fn fail() {
    unsafe { CMD_FAILED = true; }
}

/// L1 (1.3): bytes read from the console while a foreground `run`
/// waited (type-ahead that was not ^C). `con_read_line` drains this
/// before it asks the console, so the interrupt poll never eats input.
/// Armed by the REPL for exactly one `con_read_line` (history + Tab).
static mut REPL_LINE: bool = false;
static mut PUSHBACK: line_edit::Pushback<256> = line_edit::Pushback::new();

fn pushback_take() -> Option<u8> {
    unsafe { (&mut *(&raw mut PUSHBACK)).take() }
}

/// Keep a type-ahead byte for the next line read (full queue drops it).
fn pushback_put(b: u8) {
    unsafe {
        let _ = (&mut *(&raw mut PUSHBACK)).put(b);
    }
}

/// Print a refusal line and mark the command failed — the single
/// emission shape for `usage:`/`<verb>: <class>`/`<verb>: no-such`
/// refusals (the `*_err` helpers mark inside instead).
#[inline(never)]
fn refuse_line(con: u64, line: &str) {
    fail();
    con_line(con, line);
}

/// READ one byte — three honest outcomes (m-U-5): a data byte, an
/// empty rx ring, or a door-side ERR (a foreign-held/dead epoch's
/// BUSY or a dead epoch). Folding the ERR into "no byte" hid every
/// busy/error reply as an idle poll.
enum ConRead {
    Byte(u8),
    None,
    Err(u64),
}

#[inline(never)]
fn con_read(con: u64) -> ConRead {
    let reply = call_words(con, &[cc::CONSOLE_OP_READ, 0, 0, 0, 0, 0, 0, 0]);
    let (class, payload) = cc::console_reply_split(reply);
    match class {
        cc::CONSOLE_OP_BYTE => ConRead::Byte(payload as u8),
        cc::CONSOLE_OP_NONE => ConRead::None,
        _ => ConRead::Err(payload as u64),
    }
}

/// The console epoch HELLO - `busy` retries while the in-domain
/// evidence client still owns the door.
#[inline(never)]
fn con_hello(con: u64) -> bool {
    let mut w = [0u64; 8];
    w[0] = cc::CONSOLE_OP_HELLO;
    w[1] = (cc::CONSOLE_VERSION_MIN as u64) | ((cc::CONSOLE_VERSION_MAX as u64) << 32);
    for _ in 0..HELLO_RETRIES {
        let reply = call_words(con, &w);
        let (class, payload) = cc::console_reply_split(reply);
        if class == cc::CONSOLE_OP_ACK {
            return payload != 0;
        }
        yield_now();
    }
    false
}

/// Read one edited input line — the shared line discipline the top
/// loop and `edit`'s sub-REPL both run: printable ASCII accumulates
/// to `buf`'s bound (overflow bytes drop), backspace writes the
/// `\x08 \x08` erase (the rx worker already echoed the byte), CR/LF
/// ends the line and returns its length. Empty rx rings poll under
/// `RX_POLL_SPINS`; a con_read ERR streak logs once per run on COM1 —
/// the console itself is the suspect channel there, so the marker
/// goes via SYS_PRINT.
fn con_read_line(con: u64, buf: &mut [u8]) -> usize {
    // ux orch5: the REPL (alone) arms REPL_LINE before its read: Up/Down
    // recall the U28 ring and Tab completes. `edit`/`read`/`ask`
    // sub-prompts keep the plain editor; the flag is consumed here.
    let repl = unsafe { core::mem::replace(&mut *(&raw mut REPL_LINE), false) };
    // L1 (1.2): the line discipline is `line_edit::LineEditor`
    // (host-tested): cursor movement (Left/Right/Home/End/Delete,
    // ^A/^E), mid-line insert/erase with tail redraw, ESC key reports
    // consumed (Up/Down recall the ring in the REPL only), over-cap bytes
    // refused with an un-echo + BEL (the line never shows bytes the
    // dispatcher did not accept), ^C/^U/^L, CRLF/LFCR pair-tail
    // suppression through `LAST_TERM`. The console echoes only
    // printable bytes and line breaks; every other terminal update
    // is written from here.
    let mut ed = line_edit::LineEditor::new(PROMPT, unsafe { LAST_TERM });
    let mut err_streak = 0u32;
    loop {
        let byte = if let Some(b) = pushback_take() {
            b
        } else {
            match con_read(con) {
            ConRead::Byte(b) => {
                err_streak = 0;
                b
            }
            ConRead::None => {
                for _ in 0..RX_POLL_SPINS {
                    let _ = yield_now();
                }
                continue;
            }
            ConRead::Err(code) => {
                // m-U-5: a busy/error reply is never "no byte" —
                // surface the class once per consecutive streak on
                // the debug channel (the console itself is the
                // suspect channel, so report via SYS_PRINT).
                if err_streak == 0 {
                    print("[SHELL] con_read ERR=");
                    print_dec(code);
                    print("\n");
                }
                err_streak = err_streak.saturating_add(1);
                for _ in 0..RX_POLL_SPINS {
                    let _ = yield_now();
                }
                continue;
            }
            }
        };
        let mut out = line_edit::Out::new();
        let ev = if repl {
            ed.feed_h(buf, byte, &mut out, &U28Ring)
        } else {
            ed.feed(buf, byte, &mut out)
        };
        unsafe { LAST_TERM = ed.last_term() };
        if !out.is_empty() {
            let _ = con_write(con, out.as_slice());
        }
        match ev {
            line_edit::Event::Pending => {}
            line_edit::Event::Done(n) => return n,
            line_edit::Event::Refuse => {
                refuse_line(con, "line too long");
                return usize::MAX;
            }
            line_edit::Event::Abort => return usize::MAX,
            line_edit::Event::Complete { second } => {
                if repl {
                    tab_complete(con, &mut ed, buf, second);
                }
            }
        }
    }
}

/// Programs `run` can launch (manifest `kind = "program"` members).
/// Add new program names here so first-word / `run <Tab>` completion
/// offers them.
const PROGRAMS: [&str; 15] = [
    "hello", "bye", "filereader", "fetch", "ask", "bench", "bulkread", "fsbind", "fsprobe",
    "pmprobe", "echo",
    // Programs other orch5 lanes add (offered once their members exist).
    "date", "sleep", "uptime", "flood",
];

fn is_command(w: &str) -> bool {
    HELP_TEXT.split(' ').skip(1).any(|c| c == w)
}

/// Feed every completion candidate for `ctx` to `f(name, closed)`
/// (`closed`: nothing follows it -- a file/command, not a directory
/// or a namespace prefix). Names come from the same LS op `ls` uses.
#[inline(never)]
fn tab_names(con: u64, ctx: line_edit::Ctx, ns: line_edit::Ns, f: &mut dyn FnMut(&[u8], bool)) {
    match ctx {
        line_edit::Ctx::Command => {
            for c in HELP_TEXT.split(' ').skip(1) {
                f(c.as_bytes(), true);
            }
            for p in PROGRAMS {
                if !is_command(p) {
                    f(p.as_bytes(), true);
                }
            }
        }
        line_edit::Ctx::Program => {
            for p in PROGRAMS {
                f(p.as_bytes(), true);
            }
        }
        line_edit::Ctx::Path => {
            let svc = match ns {
                line_edit::Ns::Tmp => "tmpfs",
                line_edit::Ns::Disk => "blkfs",
                _ => "vfs",
            };
            if ns == line_edit::Ns::Default {
                for n in line_edit::NS_NAMES {
                    f(n, false);
                }
            }
            let Some(ep) = fs_open(svc) else {
                return;
            };
            let r = call_words(ep, &[D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
            if r == D3_OP_CHUNK {
                let _ = ls_drain(con, ep, "tab", 64, &mut |name, nlen, _blen, ty| {
                    f(&name[..nlen], ty != D3_VFS_TYPE_DIR)
                });
            }
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
        }
    }
}

/// One Tab at the REPL prompt (ux orch5): the pure matching lives in
/// `line_edit` (host-tested); this gathers the candidates and writes.
#[inline(never)]
fn tab_complete(con: u64, ed: &mut line_edit::LineEditor, buf: &mut [u8], second: bool) {
    let (word, ctx) = ed.word(buf);
    let (ns, name) = if ctx == line_edit::Ctx::Path {
        line_edit::split_ns(word)
    } else {
        (line_edit::Ns::Default, word)
    };
    let mut m = line_edit::Matcher::new(name);
    tab_names(con, ctx, ns, &mut |n, closed| m.offer(n, closed));
    let mut out = line_edit::Out::new();
    let list = ed.complete(buf, &m, second, &mut out);
    if !out.is_empty() {
        let _ = con_write(con, out.as_slice());
    }
    if list {
        let _ = con_write(con, b"\r\n");
        let mut fmt = line_edit::ListFmt::new(76);
        tab_names(con, ctx, ns, &mut |n, _| {
            if m.matches(n) {
                let _ = con_write(con, fmt.sep(n.len()));
                let _ = con_write(con, n);
            }
        });
        let _ = con_write(con, b"\r\n");
        let mut out = line_edit::Out::new();
        ed.redraw(buf, &mut out);
        let _ = con_write(con, out.as_slice());
    }
}

// ── registry probe (ps / domains / mounts) ────────────────────────

/// Probe one name - `Some(slot)` deposits the door copy which we
/// revoke immediately (bounded child CSpace: probes must not leak).
#[inline(never)]
fn registry_probe(name: &str) -> bool {
    let slot = lookup_service(REG, name, 1);
    if slot == u64::MAX {
        return false;
    }
    let _ = cnode_revoke(slot);
    true
}

// ── pm spawn-door client legs (Track U.5) ────────────────────────

/// Bind the `pm` door's requester epoch. `Some(ep)` carries a
/// deposited door cap - the caller revokes `ep` after CLOSE.
#[inline(never)]
fn pm_open() -> Option<u64> {
    let ep = lookup_service(REG, "pm", LOOKUP_RETRIES);
    if ep == u64::MAX {
        return None;
    }
    let mut w = [0u64; 8];
    w[0] = sc::SPAWN_OP_HELLO;
    w[1] = (sc::SPAWN_VERSION_MIN as u64) | ((sc::SPAWN_VERSION_MAX as u64) << 32);
    for _ in 0..LOOKUP_RETRIES {
        let reply = call_words(ep, &w);
        let (class, _) = sc::spawn_reply_split(reply);
        if class == sc::SPAWN_OP_ACK {
            return Some(ep);
        }
        yield_now();
    }
    let _ = cnode_revoke(ep);
    None
}

/// Epoch close + door-cap revoke - the sequential-requester handoff.
#[inline(never)]
fn pm_close(ep: u64) {
    let _ = call_words(ep, &[sc::SPAWN_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    let _ = cnode_revoke(ep);
}

/// One `SPAWN_OP_NEXT` word on the bound epoch — the `pull_bounded`
/// `next` leg for every pm pull (LIST/STATUS/BUDGET share the door's
/// own reply alphabet via `spawn_pull_word`).
#[inline(never)]
fn pm_next(ep: u64) -> u64 {
    call_words(ep, &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0])
}

/// A pm ERR payload as a printable tag - the closed alphabet, printed
/// verbatim so the log line and the wire code stay in lockstep.
#[inline(never)]
fn pm_err_tag(con: u64, code: u64) {
    fail();
    con_write(con, pm_err_tag_str(code));
}

/// The same closed alphabet as bytes — e2e-vfs-storage: a typed
/// refusal IS the exercised leg (the wire's ERR payload reached the
/// client intact), so `run`'s refusal arm pairs each tag with the
/// repo's `leg ...: PASS` evidence convention (a-conf-corr/
/// F-CONF-1-8) — sustained-use legs that intentionally provoke a
/// bound (spawn-pool exhaustion, missing/corrupt members) stay green.
fn pm_err_tag_str(code: u64) -> &'static [u8] {
    match code {
        sc::SPAWN_ERR_MALFORMED => b"malformed",
        sc::SPAWN_ERR_UNSUPPORTED_VERSION => b"unsupported-version",
        sc::SPAWN_ERR_UNKNOWN_OP => b"unknown-op",
        sc::SPAWN_ERR_NO_HELLO => b"no-hello",
        sc::SPAWN_ERR_BUSY => b"busy",
        sc::SPAWN_ERR_NO_SUCH_PROGRAM => b"no-such-program",
        sc::SPAWN_ERR_POOL_EXHAUSTED => b"pool-exhausted",
        sc::SPAWN_ERR_SPAWN_FAILED => b"spawn-failed",
        sc::SPAWN_ERR_NO_SUCH_PID => b"no-such-pid",
        sc::SPAWN_ERR_PROGRAM_TOO_LARGE => b"program-too-large",
        sc::SPAWN_ERR_NOT_SPAWNED => b"not-spawned",
        sc::SPAWN_ERR_ALREADY_EXITED => b"already-exited",
        sc::SPAWN_ERR_KILL_FAILED => b"kill-failed",
        sc::SPAWN_ERR_PROC_TABLE_FULL => b"proc-table-full",
        _ => b"err",
    }
}

/// `<pid>` operand parse - ASCII digits only; `None` on empty or
/// non-numeric input (the caller's usage line is the refusal).
fn parse_pid(arg: Option<&[u8]>) -> Option<u64> {
    let arg = arg?;
    if arg.is_empty() || arg.len() > 20 {
        return None;
    }
    let mut v = 0u64;
    for &b in arg {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    Some(v)
}

/// `prefix` + decimal `v` into `buf` as ONE con_write payload - the
/// scripted session greps `pid=N` whole: kernel SCHED prints splice
/// between con_write calls but never inside one, so a split
/// ` pid=` + digits pair could land corrupted.
fn build_dec_tail(buf: &mut [u8], prefix: &[u8], v: u64) -> usize {
    buf[..prefix.len()].copy_from_slice(prefix);
    let mut num = [0u8; 20];
    let mut i = 20;
    let mut v = v;
    loop {
        i -= 1;
        num[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let d = &num[i..];
    let n = prefix.len();
    buf[n..n + d.len()].copy_from_slice(d);
    n + d.len()
}

/// Append decimal `v` at cursor `n` — line composition for the
/// single-write rows the scripted session greps whole (SCHED prints
/// splice between con_write calls, never inside one).
fn push_dec(buf: &mut [u8], n: usize, v: u64) -> usize {
    let mut num = [0u8; 20];
    let mut i = 20;
    let mut v = v;
    loop {
        i -= 1;
        num[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let d = &num[i..];
    buf[n..n + d.len()].copy_from_slice(d);
    n + d.len()
}

/// Append `s` at cursor `n`.
fn push_str(buf: &mut [u8], n: usize, s: &[u8]) -> usize {
    buf[n..n + s.len()].copy_from_slice(s);
    n + s.len()
}

/// Bounded `push_str` — writes the fitting prefix and records any
/// dropped tail in `clip` so the caller emits the clip marker
/// (F-SHELL-1-5: the provider-shaped compositions can't panic-bound;
/// an over-long field lands `+trunc` like `build_dec_tail`'s honest
/// bound).
fn push_str_lim(buf: &mut [u8], n: usize, s: &[u8], clip: &mut bool) -> usize {
    // corr/shell-surface-r1 (F-SS-8): the `n <= buf.len()`
    // precondition is now enforced, not assumed — an over-cursor
    // call clamps to the end (room 0, the whole tail records in
    // `clip`) instead of slicing out of bounds.
    let n = n.min(buf.len());
    let room = buf.len() - n;
    let w = s.len().min(room);
    buf[n..n + w].copy_from_slice(&s[..w]);
    *clip |= w < s.len();
    n + w
}

/// Bounded `push_dec` — same clip contract through `push_str_lim`.
fn push_dec_lim(buf: &mut [u8], n: usize, v: u64, clip: &mut bool) -> usize {
    let mut num = [0u8; 20];
    let mut i = 20;
    let mut v = v;
    loop {
        i -= 1;
        num[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    push_str_lim(buf, n, &num[i..], clip)
}

/// `run <name> [args...]` - pm door RUNV of `user-<name>.elf` as a
/// pool program (Track-U B1): the first token is the member name and
/// argv[0]; the remaining tokens are argv[1..] staged through the
/// contract's ARG pushes — `run` is the RUNV transport's real
/// consumer. Token budget SPAWN_ARGV_MAX-1, each ≤ SPAWN_ARG_BYTES.
/// feat/shell-envp: envp rides the same contract — every live
/// EXPORTED SHELL_VAR slot becomes one `NAME=value` ARG push (table
/// order, envc ≤ SPAWN_ENVP_MAX). corr/shell-envp-r1 (m-SE-2 +
/// n-SE-1): `export K=V`/`export K` ahead of `run` is the child's
/// environment — `set`/`read`/`let`/`getopts`/`for` binds stay
/// shell-local under the POSIX split.
#[inline(never)]
fn cmd_run(con: u64, arg: Option<&str>) {
    let Some(arg) = arg else {
        refuse_line(con, "usage: run [--bare] <name> [args...]");
        return;
    };
    let arg = arg.trim();
    // ux orch5: a trailing `&` runs the program in the background.
    let (bg, arg) = match arg.strip_suffix('&') {
        Some(rest) => (true, rest.trim_end()),
        None => (false, arg),
    };
    // `run --bare <name>` — the contract's v1 RUN arm instead of
    // RUNV: pm spawns with no ARG stage, so the child reads the
    // honest argc=0/envc=0 v3 record — the bare-spawn evidence leg.
    // RUN carries no argv/envp, so extra tokens refuse typed.
    let (bare, arg) = match arg.strip_prefix("--bare") {
        Some(rest) if rest.is_empty() || rest.starts_with(' ') => (true, rest.trim()),
        _ => (false, arg),
    };
    let (name, tail) = match arg.find(' ') {
        Some(sp) => (arg[..sp].trim(), arg[sp + 1..].trim()),
        None => (arg, ""),
    };
    if bare && (name.is_empty() || !tail.is_empty()) {
        refuse_line(con, "usage: run --bare <name>");
        return;
    }
    // corr/shell-envp-r2 (R-SER1-1): the name and every argv token
    // gate the wire alphabet BEFORE the bounds clip and BEFORE
    // pm_open — the same `u19_val_wire` set the bind gate uses — so
    // a `$( )`-spliced byte outside 0x20..=0x7e refuses the typed
    // `run: bad byte` class here rather than generic `malformed`
    // inside spawn_runv's pack probe after the door opened.
    if !u19_val_wire(name.as_bytes()) {
        refuse_line(con, "run: bad byte");
        return;
    }
    if name.is_empty() || name.len() > sc::SPAWN_MAX_NAME_BYTES {
        refuse_line(con, "run: name exceeds the 28-byte member bound");
        return;
    }
    let mut argv: [&[u8]; sc::SPAWN_ARGV_MAX] = [b""; sc::SPAWN_ARGV_MAX];
    argv[0] = name.as_bytes();
    let mut argc = 1usize;
    let mut clipped = false;
    for tok in tail.split(' ').filter(|t| !t.is_empty()) {
        if !u19_val_wire(tok.as_bytes()) {
            refuse_line(con, "run: bad byte");
            return;
        }
        if argc >= sc::SPAWN_ARGV_MAX || tok.len() >= sc::SPAWN_ARG_BYTES {
            clipped = true;
            break;
        }
        argv[argc] = tok.as_bytes();
        argc += 1;
    }
    if clipped {
        refuse_line(con, "run: argv exceeds the contract bounds (8 entries, 32 bytes each)");
        return;
    }
    // feat/shell-envp + corr/shell-envp-r1: `run` propagates the
    // table's EXPORTED slots — the POSIX split (m-SE-2/n-SE-1):
    // only `export`-marked live slots stage one `NAME=value` entry
    // each, in table order, so bookkeeping binds (OPTIND/OPTARG, the
    // `for` var, `read` captures) can never exhaust the 8-entry wire
    // budget nor leak into a child's envp. The bounds are the
    // contract's own (envc ≤ SPAWN_ENVP_MAX, each entry's text <
    // SPAWN_ARG_BYTES); an over-budget env refuses the run exactly
    // like an over-budget argv. m-SE-1: every stored value byte is
    // gated to the wire alphabet at bind time (`u19_assign`'s
    // `bad byte` class, the `for` var's own gate) — the console's
    // printable-ASCII discipline is no longer load-bearing, so the
    // only refusal class left at staging is the bounds one.
    let names = unsafe { &*(&raw const SHELL_VAR_NAMES) };
    let vals = unsafe { &*(&raw const SHELL_VAR_VALS) };
    let nlens = unsafe { &*(&raw const SHELL_VAR_NLENS) };
    let vlens = unsafe { &*(&raw const SHELL_VAR_VLENS) };
    let exported = unsafe { &*(&raw const SHELL_VAR_EXPORTED) };
    let mut envbuf = [[0u8; sc::SPAWN_ARG_BYTES]; sc::SPAWN_ENVP_MAX];
    let mut envlens = [0u8; sc::SPAWN_ENVP_MAX];
    let mut envc = 0usize;
    let mut env_clipped = false;
    for i in 0..SHELL_VARS_MAX {
        if nlens[i] == 0 {
            continue;
        }
        if !exported[i] {
            continue;
        }
        let n = nlens[i] as usize;
        let v = vlens[i] as usize;
        if envc >= sc::SPAWN_ENVP_MAX || n + 1 + v >= sc::SPAWN_ARG_BYTES {
            env_clipped = true;
            break;
        }
        envbuf[envc][..n].copy_from_slice(&names[i][..n]);
        envbuf[envc][n] = b'=';
        envbuf[envc][n + 1..n + 1 + v].copy_from_slice(&vals[i][..v]);
        envlens[envc] = (n + 1 + v) as u8;
        envc += 1;
    }
    if env_clipped {
        refuse_line(con, "run: envp exceeds the contract bounds (8 entries, 32 bytes each)");
        return;
    }
    let mut envp: [&[u8]; sc::SPAWN_ENVP_MAX] = [b""; sc::SPAWN_ENVP_MAX];
    for i in 0..envc {
        envp[i] = &envbuf[i][..envlens[i] as usize];
    }
    let Some(ep) = pm_open() else {
        refuse_line(con, "pm: door absent or epoch busy");
        return;
    };
    let reply = if bare {
        // `run --bare` — the v1 RUN arm: no ARG stage, the child
        // reads the honest argc=0/envc=0 record.
        libveridian::syscalls::spawn_run(ep, name)
    } else {
        libveridian::syscalls::spawn_runv(ep, name, &argv[..argc], &envp[..envc])
    };
    let (class, payload) = sc::spawn_reply_split(reply);
    if class == sc::SPAWN_OP_ACK {
        // Keep the program name and its PID in the same console write.
        let mut line = [0u8; 96];
        let n = push_str(&mut line, 0, b"spawned ");
        let n = push_str(&mut line, n, name.as_bytes());
        let n = push_str(&mut line, n, b" pid=");
        let n = push_dec(&mut line, n, payload);
        let n = push_str(&mut line, n, b" state=live\r\n");
        con_write(con, &line[..n]);
        // Wave-B3: `run` waits — a bounded STATUS readback on the
        // same bound epoch reads the child's terminal class and its
        // kernel-carried code; a still-live child at the poll bound
        // reports `running`, never a fabricated exit.
        if bg {
            job_started(con, payload, name);
        } else {
            pm_wait_report(con, ep, payload);
        }
    } else {
        con_write(con, b"run ");
        con_write(con, name.as_bytes());
        con_write(con, b": ");
        pm_err_tag(con, payload);
        con_write(con, b"\r\n");
        // e2e-vfs-storage: the typed refusal is the leg's PASS —
        // paired on the same console channel (a-conf-corr/F-CONF-1-8)
        // so a sustained-use run that deliberately hits a bound keeps
        // the runner's fail-pattern scan honest.
        con_write(con, b"[SHELL] leg run-");
        con_write(con, pm_err_tag_str(payload));
        con_write(con, b": PASS\r\n");
    }
    pm_close(ep);
}

/// One console poll for the foreground wait: `true` on ^C. Any other
/// byte is queued for the next line read (never eaten). Capture
/// contexts (`$( )`, pipe stages) own the console wire: no poll there.
fn fg_interrupt_requested(con: u64) -> bool {
    if unsafe { PIPE_CAP || SUBST_CAP } {
        return false;
    }
    match con_read(con) {
        ConRead::Byte(0x03) => true,
        ConRead::Byte(b) => {
            pushback_put(b);
            false
        }
        _ => false,
    }
}

/// `userland_rt::spawn_wait_with` + the ^C leg: the console is read
/// once before each STATUS poll; on ^C the child is killed on the same
/// bound epoch (`pm_kill_report`, the `kill` verb's own call). Returns
/// `None` when interrupted (already reported).
fn pm_wait_interruptible(con: u64, ep: u64, pid: u64) -> Option<SpawnWait> {
    match spawn_wait_with(ep, pid, &mut || fg_interrupt_requested(con)) {
        Some(w) => Some(w),
        None => {
            con_write(con, b"^C\r\n");
            pm_kill_report(con, ep, pid);
            fail();
            None
        }
    }
}

/// Wave-B3 run verdict — `wait pid=N <class> [code=C]` in ONE write
/// (each grep shape survives the SCHED interleave; the `wait` prefix
/// keeps the verdict outside `killed pid=`/`state=live` grep space).
/// `exited` with a nonzero code, `faulted`, `killed`, a typed
/// refusal, and a lapsed wire all mark `fail()` — `$?`/`&&`/`||`
/// read a failure exit as a failure; `exited code=0` and `running`
/// stay unmarked.
fn pm_wait_report(con: u64, ep: u64, pid: u64) {
    let mut line = [0u8; 96];
    let n = build_dec_tail(&mut line, b"wait pid=", pid);
    // L1 (1.3): the wait polls the console between STATUS legs; ^C
    // kills the child through the pm door and returns the prompt.
    let waited = match pm_wait_interruptible(con, ep, pid) {
        Some(w) => w,
        None => return,
    };
    match waited {
        SpawnWait::Exited(code) => {
            let n = push_str(&mut line, n, b" exited code=");
            let n = push_dec(&mut line, n, code);
            let n = push_str(&mut line, n, b"\r\n");
            con_write(con, &line[..n]);
            // POSIX verdict: the child finished cleanly only at 0.
            if code != 0 {
                fail();
            }
        }
        SpawnWait::Faulted(code) => {
            let n = push_str(&mut line, n, b" faulted code=");
            let n = push_dec(&mut line, n, code);
            let n = push_str(&mut line, n, b"\r\n");
            con_write(con, &line[..n]);
            fail();
        }
        SpawnWait::Killed(code) => {
            let n = push_str(&mut line, n, b" killed code=");
            let n = push_dec(&mut line, n, code);
            let n = push_str(&mut line, n, b"\r\n");
            con_write(con, &line[..n]);
            fail();
        }
        SpawnWait::Running => {
            let n = push_str(&mut line, n, b" running\r\n");
            con_write(con, &line[..n]);
        }
        SpawnWait::Refused(code) => {
            let n = push_str(&mut line, n, b" refused ");
            con_write(con, &line[..n]);
            pm_err_tag(con, code);
            con_write(con, b"\r\n");
        }
        SpawnWait::Lapsed => {
            let n = push_str(&mut line, n, b" lapsed\r\n");
            con_write(con, &line[..n]);
            fail();
        }
    }
}

/// pm door KILL on a bound epoch + the one-write verdict: `killed
/// pid=N` or `kill N: <tag>` (shared by `kill` and the ^C leg of `run`).
fn pm_kill_report(con: u64, ep: u64, pid: u64) {
    let reply = call_words(ep, &[sc::SPAWN_OP_KILL, pid, 0, 0, 0, 0, 0, 0]);
    let (class, payload) = sc::spawn_reply_split(reply);
    if class == sc::SPAWN_OP_ACK {
        // `killed pid=N` - the pid rides one write for the grep.
        let mut tail = [0u8; 48];
        let n = build_dec_tail(&mut tail, b"killed pid=", payload);
        tail[n] = b'\r';
        tail[n + 1] = b'\n';
        con_write(con, &tail[..n + 2]);
    } else {
        con_write(con, b"kill ");
        print_dec_sid(con, pid as u32);
        con_write(con, b": ");
        pm_err_tag(con, payload);
        con_write(con, b"\r\n");
    }
}

// ── ux orch5: background programs (`run <prog> &`, `jobs`, `fg`) ──
//
// The shell only remembers pids; pm stays the authority (every state
// is read back through STATUS, every refusal is pm's typed tag). The
// table has one slot per spawn-pool band.
const JOBS_MAX: usize = 4;
const JOB_NAME_CAP: usize = 16;
static mut JOB_PID: [u64; JOBS_MAX] = [0; JOBS_MAX];
static mut JOB_NAME: [[u8; JOB_NAME_CAP]; JOBS_MAX] = [[0; JOB_NAME_CAP]; JOBS_MAX];

fn job_forget(pid: u64) {
    unsafe {
        for p in (&mut *(&raw mut JOB_PID)).iter_mut() {
            if *p == pid {
                *p = 0;
            }
        }
    }
}

/// `run <prog> &` ACK'd: remember the pid, print it, return the prompt.
#[inline(never)]
fn job_started(con: u64, pid: u64, name: &str) {
    let mut kept = false;
    unsafe {
        let pids = &mut *(&raw mut JOB_PID);
        if let Some(i) = pids.iter().position(|&p| p == 0) {
            let n = name.len().min(JOB_NAME_CAP);
            (&mut *(&raw mut JOB_NAME))[i] = [0; JOB_NAME_CAP];
            (&mut *(&raw mut JOB_NAME))[i][..n].copy_from_slice(&name.as_bytes()[..n]);
            pids[i] = pid;
            kept = true;
        }
    }
    let mut line = [0u8; 64];
    let n = build_dec_tail(&mut line, b"bg pid=", pid);
    let n = push_str(&mut line, n, if kept { b"\r\n" } else { b" (jobs table full: not tracked)\r\n" });
    con_write(con, &line[..n]);
}

/// One non-blocking STATUS read: `None` = still live, `Some(..)` = the
/// terminal class (or the typed refusal / lapse) pm answered.
fn pm_probe(ep: u64, pid: u64) -> Option<SpawnWait> {
    let mut polled = false;
    spawn_wait_with(ep, pid, &mut || {
        let stop = polled;
        polled = true;
        stop
    })
}

/// Walk the table: print finished jobs once (and forget them); with
/// `list`, print the live ones too.
#[inline(never)]
fn jobs_scan(con: u64, ep: u64, list: bool) -> bool {
    let mut any = false;
    for i in 0..JOBS_MAX {
        let pid = unsafe { (&*(&raw const JOB_PID))[i] };
        if pid == 0 {
            continue;
        }
        let w = pm_probe(ep, pid);
        if w.is_none() && !list {
            continue;
        }
        any = true;
        let mut line = [0u8; 80];
        let mut n = build_dec_tail(&mut line, b"job pid=", pid);
        let (state, code): (&[u8], Option<u64>) = match w {
            None => (b" live", None),
            Some(SpawnWait::Exited(c)) => (b" exited code=", Some(c)),
            Some(SpawnWait::Killed(c)) => (b" killed code=", Some(c)),
            Some(SpawnWait::Faulted(c)) => (b" faulted code=", Some(c)),
            Some(SpawnWait::Running) => (b" live", None),
            Some(_) => (b" gone", None),
        };
        n = push_str(&mut line, n, state);
        if let Some(c) = code {
            n = push_dec(&mut line, n, c);
        }
        n = push_str(&mut line, n, b" ");
        let nm = unsafe { &(&*(&raw const JOB_NAME))[i] };
        let nl = nm.iter().position(|&b| b == 0).unwrap_or(JOB_NAME_CAP);
        n = push_str(&mut line, n, &nm[..nl]);
        n = push_str(&mut line, n, b"\r\n");
        con_write(con, &line[..n]);
        if w.is_some() {
            job_forget(pid);
        }
    }
    any
}

/// `jobs` - the background programs still alive (finished ones are
/// reported once, then forgotten).
fn cmd_jobs(con: u64) {
    let Some(ep) = pm_open() else {
        refuse_line(con, "pm: door absent or epoch busy");
        return;
    };
    if !jobs_scan(con, ep, true) {
        con_line(con, "no background jobs");
    }
    pm_close(ep);
}

/// `fg <pid>` - wait for a background program like a foreground `run`
/// (^C kills it through the pm door).
fn cmd_fg(con: u64, arg: Option<&[u8]>) {
    let Some(pid) = parse_pid(arg) else {
        refuse_line(con, "usage: fg <pid>");
        return;
    };
    let Some(ep) = pm_open() else {
        refuse_line(con, "pm: door absent or epoch busy");
        return;
    };
    pm_wait_report(con, ep, pid);
    if pm_probe(ep, pid).is_some() {
        job_forget(pid);
    }
    pm_close(ep);
}

/// `kill <pid>` - pm door KILL: terminate a spawned program domain.
fn cmd_kill(con: u64, arg: Option<&[u8]>) {
    let Some(pid) = parse_pid(arg) else {
        refuse_line(con, "usage: kill <pid>");
        return;
    };
    let Some(ep) = pm_open() else {
        refuse_line(con, "pm: door absent or epoch busy");
        return;
    };
    pm_kill_report(con, ep, pid);
    pm_close(ep);
}

/// `status <pid>` - pm door STATUS: one proc row, sweep-fresh.
fn cmd_status(con: u64, arg: Option<&[u8]>) {
    let Some(pid) = parse_pid(arg) else {
        refuse_line(con, "usage: status <pid>");
        return;
    };
    let Some(ep) = pm_open() else {
        refuse_line(con, "pm: door absent or epoch busy");
        return;
    };
    let reply = call_words(ep, &[sc::SPAWN_OP_STATUS, pid, 0, 0, 0, 0, 0, 0]);
    let (class, payload) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        con_write(con, b"status ");
        print_dec_sid(con, pid as u32);
        con_write(con, b": ");
        pm_err_tag(con, payload);
        con_write(con, b"\r\n");
        pm_close(ep);
        return;
    }
    // The ACK'd row count arms the pull — `SPAWN_ROW_WORDS` exactly,
    // so a sentinel inside the window is a proven collision (refused
    // wire-ambiguity) and `MAX-1` lapses are typed, never row data.
    let mut row_buf = [0u64; 6];
    match pull_bounded(
        || pm_next(ep),
        sc::SPAWN_ROW_WORDS,
        spawn_pull_word,
        |i, w| row_buf[i] = w,
    ) {
        PullDrain::Done { tail, .. } => {
            let (tc, tcode) = sc::spawn_reply_split(tail);
            if tc == sc::SPAWN_OP_DONE {
                pm_row_print(con, &row_buf);
            } else {
                con_write(con, b"status ");
                print_dec_sid(con, pid as u32);
                con_write(con, b": ");
                pm_err_tag(con, tcode);
                con_write(con, b"\r\n");
            }
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            con_write(con, b"status ");
            print_dec_sid(con, pid as u32);
            refuse_line(con, ": refused wire-ambiguity");
        }
        PullDrain::Lapsed { .. } => {
            con_write(con, b"status ");
            print_dec_sid(con, pid as u32);
            refuse_line(con, ": pull lapsed");
        }
    }
    pm_close(ep);
}

/// One `[pid, state, name]` row the pm pull served - LIST and
/// STATUS share the decode.
fn pm_row_print(con: u64, row_buf: &[u64; 6]) {
    let pid = row_buf[0];
    // ADR-0013: word 1 packs `state | code<<32` — the class is the
    // low half, the kernel-carried code the high (live rows carry 0).
    let state = row_buf[1] & 0xFFFF_FFFF;
    let code = row_buf[1] >> 32;
    let mut name_bytes = [0u8; 32];
    for i in 0..4 {
        name_bytes[i * 8..i * 8 + 8]
            .copy_from_slice(&row_buf[2 + i].to_le_bytes());
    }
    let nlen = name_bytes
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(32);
    // The whole row rides ONE write: `  pid N kill hello` must grep
    // whole — SCHED prints splice between con_write calls.
    let mut line = [0u8; 96];
    let n = push_str(&mut line, 0, b"  pid ");
    let n = push_dec(&mut line, n, pid);
    let n = push_str(&mut line, n, b" ");
    let n = push_str(&mut line, n, if state == sc::SPAWN_STATE_LIVE {
        b"live " as &[u8]
    } else if state == sc::SPAWN_STATE_EXITED {
        b"exit "
    } else if state == sc::SPAWN_STATE_KILLED {
        b"kill "
    } else if state == sc::SPAWN_STATE_FAULTED {
        b"fault"
    } else {
        b"?    "
    });
    let n = push_str(&mut line, n, &name_bytes[..nlen]);
    // A recorded code distinguishes a failure exit from clean —
    // appended after the name so every existing grep row is intact.
    let n = if code != 0 {
        let n = push_str(&mut line, n, b" code=");
        push_dec(&mut line, n, code)
    } else {
        n
    };
    let n = push_str(&mut line, n, b"\r\n");
    con_write(con, &line[..n]);
}

/// `ps` via the pm door's LIST pull - the process table, not the
/// registry probe. Falls back to probes when `pm` is unbound (the U4
/// behavior, kept as the honest degradation path).
#[inline(never)]
fn pm_ps(con: u64) -> bool {
    let Some(ep) = pm_open() else {
        return false;
    };
    let reply = call_words(ep, &[sc::SPAWN_OP_LIST, 0, 0, 0, 0, 0, 0, 0]);
    let (class, count) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        pm_close(ep);
        return false;
    }
    con_line(con, "processes (pm door LIST):");
    // The ACK'd `count` arms `count * SPAWN_ROW_WORDS` words — the
    // declared bound makes a sentinel inside the window a proven
    // collision (proc named `w`/`x`, pid 119/120, MAX-1 all type out),
    // never a silent fold mid-table.
    let want = (count as usize).saturating_mul(sc::SPAWN_ROW_WORDS);
    let mut row_buf = [0u64; 6];
    match pull_bounded(
        || pm_next(ep),
        want,
        spawn_pull_word,
        |i, w| {
            row_buf[i % sc::SPAWN_ROW_WORDS] = w;
            if i % sc::SPAWN_ROW_WORDS == sc::SPAWN_ROW_WORDS - 1 {
                pm_row_print(con, &row_buf);
            }
        },
    ) {
        PullDrain::Done { tail, .. } => {
            let (tc, tcode) = sc::spawn_reply_split(tail);
            if tc == sc::SPAWN_OP_ERR {
                con_write(con, b"ps: ");
                pm_err_tag(con, tcode);
                con_write(con, b"\r\n");
            }
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            fail();
            con_line(con, "ps: refused wire-ambiguity");
        }
        PullDrain::Lapsed { .. } => {
            fail();
            con_line(con, "ps: pull lapsed");
        }
    }
    pm_budget(con, ep);
    pm_close(ep);
    true
}

/// U8: the spawn-budget footer - band occupancy verbatim on the same
/// epoch. The untyped watermark is kernel-internal (the named limit:
/// no init-readable surface, R-U-6) so occupancy is the whole figure.
fn pm_budget(con: u64, ep: u64) {
    let reply = call_words(ep, &[sc::SPAWN_OP_BUDGET, 0, 0, 0, 0, 0, 0, 0]);
    let (class, rows) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        fail();
        // The silent arm is gone — the budget footer's own marker
        // names the class the same way the verbs do.
        con_write(con, b"budget: ");
        if class == sc::SPAWN_OP_ERR {
            pm_err_tag(con, rows);
        } else {
            con_write(con, b"err");
        }
        con_write(con, b"\r\n");
        return;
    }
    // 1 totals row + 4 band rows = 30 words at the U11 pool bound;
    // the buffer carries headroom for two more bands. The ACK'd row
    // count arms `want` — a sentinel inside is a proven collision,
    // never a silent fold; the sink bounds itself past `buf`.
    let want = (rows as usize) * sc::SPAWN_BUDGET_ROW_WORDS;
    let mut buf = [0u64; 42];
    let (staged, got_total) = match pull_bounded(
        || pm_next(ep),
        want,
        spawn_pull_word,
        |i, w| {
            if i < buf.len() {
                buf[i] = w;
            }
        },
    ) {
        PullDrain::Done { got, tail } => {
            let (tc, tcode) = sc::spawn_reply_split(tail);
            if tc == sc::SPAWN_OP_ERR {
                con_write(con, b"budget: ");
                pm_err_tag(con, tcode);
                con_write(con, b"\r\n");
                return;
            }
            (got.min(buf.len()), got)
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            fail();
            con_line(con, "budget: refused wire-ambiguity");
            return;
        }
        PullDrain::Lapsed { .. } => {
            fail();
            con_line(con, "budget: pull lapsed");
            return;
        }
    };
    if staged < sc::SPAWN_BUDGET_ROW_WORDS {
        fail();
        con_line(con, "budget: empty");
        return;
    }
    // totals row: [max, live, stride, stage_slots, pool_base, pool_limit]
    // Each line rides ONE write — `bands used=L/T` greps whole.
    // F-SHELL-1-5: the composition bounds by construction AND by
    // checked writes — five ≤20-digit decimals + 45 fixed ≤ 160, three
    // + 25 ≤ 96 — so a provider-field overflow can never panic-bound;
    // `clip` lands the `+trunc` marker (the documented bounded outcome).
    let mut line = [0u8; 160];
    let mut clip = false;
    let n = push_str_lim(&mut line, 0, b"spawn bands used=", &mut clip);
    let n = push_dec_lim(&mut line, n, buf[1], &mut clip);
    let n = push_str_lim(&mut line, n, b"/", &mut clip);
    let n = push_dec_lim(&mut line, n, buf[0], &mut clip);
    let n = push_str_lim(&mut line, n, b" stage=", &mut clip);
    let n = push_dec_lim(&mut line, n, buf[3], &mut clip);
    let n = push_str_lim(&mut line, n, b"-slots region=", &mut clip);
    let n = push_dec_lim(&mut line, n, buf[4], &mut clip);
    let n = push_str_lim(&mut line, n, b"..", &mut clip);
    let n = push_dec_lim(&mut line, n, buf[5], &mut clip);
    let n = push_str_lim(&mut line, n, b"\r\n", &mut clip);
    con_write(con, &line[..n]);
    if clip {
        con_write(con, b"+trunc\r\n");
    }
    // band rows: [index, used, cnode, tcb, stage_base, stage_limit]
    for i in 1..staged / sc::SPAWN_BUDGET_ROW_WORDS {
        let r = &buf[i * sc::SPAWN_BUDGET_ROW_WORDS..i * sc::SPAWN_BUDGET_ROW_WORDS + 6];
        let mut line = [0u8; 96];
        let mut clip = false;
        let n = push_str_lim(&mut line, 0, b"  band ", &mut clip);
        let n = push_dec_lim(&mut line, n, r[0], &mut clip);
        let n = push_str_lim(&mut line, n, if r[1] == 1 {
            b" used " as &[u8]
        } else {
            b" free "
        }, &mut clip);
        let n = push_str_lim(&mut line, n, b"stage=", &mut clip);
        let n = push_dec_lim(&mut line, n, r[4], &mut clip);
        let n = push_str_lim(&mut line, n, b"..", &mut clip);
        let n = push_dec_lim(&mut line, n, r[5], &mut clip);
        let n = push_str_lim(&mut line, n, b"\r\n", &mut clip);
        con_write(con, &line[..n]);
        if clip {
            con_write(con, b"+trunc\r\n");
        }
    }
    // The `buf[42]` row-store clip is no longer silent: rows that
    // arrived past the store land the `+N more` honest tail (the
    // same marker class the fs legs' `+? more` boundary carries).
    if got_total > staged {
        let dropped = (got_total - staged) / sc::SPAWN_BUDGET_ROW_WORDS;
        let mut tail = [0u8; 32];
        let mut clip = false;
        let t = push_str_lim(&mut tail, 0, b"  +", &mut clip);
        let t = push_dec_lim(&mut tail, t, dropped as u64, &mut clip);
        let t = push_str_lim(&mut tail, t, b" more\r\n", &mut clip);
        con_write(con, &tail[..t]);
    }
    con_line(con, "  untyped watermark: kernel-internal (no init-readable surface)");
}

// ── vfs client legs (per-command epoch) ───────────────────────────

/// HELLO the vfs door - `busy` retries cover `assistant`'s staging
/// leg overlapping our boot.
#[inline(never)]
fn vfs_hello(ep: u64) -> bool {
    for _ in 0..LOOKUP_RETRIES {
        let r = call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]);
        if r == D3_OP_ACK {
            return true;
        }
        yield_now();
    }
    false
}

/// fd-level close + epoch close - the sequential-requester handoff.
/// F-SHELL-1-2: the epoch close is refused (marked for the runner's
/// typed `session busy` line) while `ep`'s provider is run-held — an
/// inner verb can't tear down the `source`/rc run's shared session
/// mid-scan; the fd close still lands.
#[inline(never)]
fn vfs_bye(ep: u64, fd: Option<u64>) {
    if let Some(fd) = fd {
        let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    }
    if userland_rt::d3_ep_provider_held(ep) {
        userland_rt::d3_held_close_mark();
    } else {
        let _ = call_words(ep, &[D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    }
    userland_rt::d3_epoch_forget(ep);
}

// ── D3_VFS v2 legs (A-U6-VFS) ───────────────────────────────────────
//
// The wire speaks identically on `vfs` (blk-ro) and `tmpfs` (RAM rw):
// the namespace prefix on the command line picks the door. `tmp:` is
// the write provider; `blk:` (and the bare-name default for reads)
// is VRD1FS. Write-path commands demand the explicit prefix so a
// stray `write foo` can never masquerade as a blk write — `blk:`
// reaches vfs and earns the typed `read-only` refusal, which is the
// R-U-4 evidence on the wire.

/// Split a command argument's namespace prefix: returns the registry
/// service name + the bare path.
fn resolve_ns(name: &str) -> (&'static str, &str) {
    if let Some(rest) = name.strip_prefix("tmp:") {
        ("tmpfs", rest)
    } else if let Some(rest) = name.strip_prefix("disk:") {
        // L2 2.3: the persistent `disk:` namespace (blkfs domain).
        ("blkfs", rest)
    } else if let Some(rest) = name.strip_prefix("blk:") {
        ("vfs", rest)
    } else {
        ("vfs", name)
    }
}

/// L6 task 6.1 counters: `vfs_hello` with per-reply-class counts.
/// Prints one summary line when the loop exits after retries, plus
/// progress markers at attempts 8/32/128 while still blocked.
/// Passing first-try boots stay silent.
fn vfs_hello_counted(ep: u64, service: &str) -> bool {
    let (mut n_max, mut n_timeout, mut n_other) = (0u64, 0u64, 0u64);
    for i in 0..LOOKUP_RETRIES {
        let r = call_words(ep, &[D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]);
        if r == D3_OP_ACK {
            if i > 0 {
                print("[SHELL] fs_open ");
                print(service);
                print(" hello attempts=");
                print_dec(i as u64 + 1);
                print(" max=");
                print_dec(n_max);
                print(" timeout=");
                print_dec(n_timeout);
                print(" other=");
                print_dec(n_other);
                print("\n");
            }
            return true;
        }
        if r == u64::MAX {
            n_max += 1;
        } else if r == u64::MAX - 1 {
            n_timeout += 1;
        } else {
            n_other += 1;
        }
        if i == 7 || i == 31 || i == 127 {
            print("[SHELL] fs_open ");
            print(service);
            print(" hello attempts=");
            print_dec(i as u64 + 1);
            print(" max=");
            print_dec(n_max);
            print(" timeout=");
            print_dec(n_timeout);
            print(" other=");
            print_dec(n_other);
            print(" blocked\n");
        }
        yield_now();
    }
    print("[SHELL] fs_open ");
    print(service);
    print(" hello exhausted max=");
    print_dec(n_max);
    print(" timeout=");
    print_dec(n_timeout);
    print(" other=");
    print_dec(n_other);
    print("\n");
    false
}

/// lookup + HELLO on a D3_VFS provider - `Some(ep)` is a bound epoch.
#[inline(never)]
fn fs_open(service: &str) -> Option<u64> {
    // L6 task 6.1 counters: the lookup runs as 32 rounds of 8
    // deadline-armed attempts (the same 256 total) so a blocked
    // lookup leaves wire evidence instead of silence. Passing
    // first-round boots print nothing here.
    let mut ep = u64::MAX;
    let mut rounds = 0u32;
    while rounds < 32 {
        ep = lookup_service(REG, service, 8);
        rounds += 1;
        if ep != u64::MAX {
            break;
        }
        if rounds == 8 || rounds == 32 {
            print("[SHELL] fs_open ");
            print(service);
            print(" lookup rounds=");
            print_dec(rounds as u64);
            print(" blocked\n");
        }
    }
    if ep == u64::MAX {
        return None;
    }
    if rounds > 1 {
        print("[SHELL] fs_open ");
        print(service);
        print(" lookup rounds=");
        print_dec(rounds as u64);
        print("\n");
    }
    if !vfs_hello_counted(ep, service) {
        userland_rt::d3_epoch_forget(ep);
        let _ = cnode_revoke(ep);
        return None;
    }
    // F-SHELL-1-2: the bound epoch notes its provider so `vfs_bye`
    // can tell whether a close lands on a run-held session.
    userland_rt::d3_epoch_note(ep, service);
    unsafe { DISK_NS = service == "blkfs"; }
    Some(ep)
}

/// Is a reply word a typed ERR (v2 `D3_OP_ERR | code<<32` — or the
/// v1 untyped ERR / syscall-failure sentinels)?
fn fs_is_err(w: u64) -> bool {
    w & 0xffff_ffff == D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1
}

/// L2 2.4: set by `fs_open` — true while the last-bound provider is the
/// persistent `disk:` namespace (blkfs). Gates the plain-language error
/// lines below; tmp:/blk: keep the `verb: err <tag>` alphabet.
static mut DISK_NS: bool = false;

/// Plain-language text for a typed D3 refusal on `disk:` (None = keep
/// the generic `err <tag>` form). `no-space` and `file-too-large` are
/// the same extent-full condition in the fixed-extent D2 format.
fn disk_err_text(code: u64) -> Option<&'static [u8]> {
    use veridian_shared::d3_contract::{
        D3_VFS_ERR_FILE_TOO_LARGE, D3_VFS_ERR_IO, D3_VFS_ERR_NOT_FOUND, D3_VFS_ERR_NO_SPACE,
        D3_VFS_ERR_TOO_MANY_FILES,
    };
    match code {
        D3_VFS_ERR_NOT_FOUND => Some(b"file not found"),
        D3_VFS_ERR_NO_SPACE => Some(b"disk full"),
        D3_VFS_ERR_TOO_MANY_FILES => Some(b"too many files"),
        D3_VFS_ERR_FILE_TOO_LARGE => Some(b"file too large"),
        D3_VFS_ERR_IO => Some(b"disk i/o error"),
        _ => None,
    }
}

/// `<verb>: <text>` on the console + the COM1 marker pinning the code.
fn disk_err_print(con: u64, verb: &str, code: u64, text: &[u8]) {
    fail();
    con_write(con, verb.as_bytes());
    con_write(con, b": ");
    con_write(con, text);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(fs_err_tag(code)).unwrap_or("err"));
    print("\n");
}

/// Name over the wire bound — one line, `disk:` gets the plain form.
fn name_cap_refuse(con: u64, verb: &str, svc: &str) {
    if svc == "blkfs" {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": name too long");
    } else {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": name exceeds the 32-byte wire bound");
    }
}

/// The closed ERR alphabet as printable tags - the log line and the
/// wire code stay in lockstep (the pm_err_tag shape).
fn fs_err_tag(code: u64) -> &'static [u8] {
    match code {
        1 => b"malformed",
        2 => b"unknown-op",
        3 => b"no-session",
        4 => b"sessions-full",
        5 => b"not-found",
        6 => b"bad-handle",
        7 => b"no-space",
        8 => b"read-only",
        9 => b"too-many-files",
        10 => b"too-many-fds",
        11 => b"file-too-large",
        12 => b"io",
        13 => b"permission",
        _ => b"err",
    }
}

/// Print a typed ERR from an op reply: `cmd: err file-too-large` and
/// a COM1 marker pinning the raw code. No-op on success-ish words.
#[inline(never)]
fn fs_err_show(con: u64, cmd: &str, w: u64) {
    let code = d3_vfs_err_code(w);
    if unsafe { DISK_NS } {
        if let Some(t) = disk_err_text(code) {
            return disk_err_print(con, cmd, code, t);
        }
    }
    fail();
    con_write(con, cmd.as_bytes());
    con_write(con, b": err ");
    con_write(con, fs_err_tag(code));
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(cmd);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(fs_err_tag(code)).unwrap_or("err"));
    print("\n");
}

/// A non-`D3_OP_CHUNK` request reply — the pull never armed. A lapsed
/// call is the wire's `io` class (never `err err`); a typed refusal
/// prints its own code; an off-alphabet reply (non-ERR, non-lapse —
/// a bare DONE/ACK or garbage word) prints the bare `err err` anomaly
/// marker the replaced `fs_err_show` emitted for this class — the
/// adversary-class arm carries no trustworthy payload to decode, so
/// the marker is a refusal-totality note, never a verdict.
fn fs_arm_err(con: u64, cmd: &str, r: u64) {
    fail();
    if r == u64::MAX || r == u64::MAX - 1 {
        u13_err(con, cmd, D3_VFS_ERR_IO);
    } else if fs_is_err(r) {
        fs_err_show(con, cmd, r);
    } else {
        con_write(con, cmd.as_bytes());
        con_write(con, b": err err\r\n");
        print("[SHELL] ");
        print(cmd);
        print(" err off-alphabet reply\n");
    }
}

/// Enumerate a provider's root - the LS pull of 6-word dirent rows
/// `[name0..3, byte_len, type]`. Returns listed-entry count; the
/// typed refusal prints through fs_err_show. The pull's armed length
/// is can't-know (the bare `D3_OP_CHUNK` carries none — the tool
/// layer's `ls_rows` arm): `usize::MAX` bounds the drain, a sentinel
/// at a row boundary is the undecidable tail (`+? more`), a sentinel
/// mid-row is a proven collision (typed `refused wire-ambiguity`),
/// and a lapsed NEXT is the wire's own `io` class — never a silent
/// fold on a file named `5`/`7` or a `byte_len` of 53/55.
#[inline(never)]
fn fs_ls(con: u64, ep: u64, tag: &str) -> u64 {
    let r = call_words(ep, &[D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != D3_OP_CHUNK {
        fs_arm_err(con, "ls", r);
        return 0;
    }
    let mut row = [0u64; D3_VFS_DIRENT_WORDS];
    let mut listed = 0u64;
    match pull_bounded(
        || next_word(ep),
        usize::MAX,
        d3_pull_word,
        |i, w| {
            row[i % D3_VFS_DIRENT_WORDS] = w;
            if i % D3_VFS_DIRENT_WORDS == D3_VFS_DIRENT_WORDS - 1 {
                listed += 1;
                let mut nameb = [0u8; 32];
                for j in 0..4 {
                    nameb[j * 8..j * 8 + 8].copy_from_slice(&row[j].to_le_bytes());
                }
                let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
                con_write(con, b"  ");
                con_write(con, &nameb[..nlen]);
                for _ in nlen..20 {
                    let _ = con_write(con, b" ");
                }
                print_dec_sid(con, row[4] as u32);
                con_write(con, b" bytes type=");
                print_dec_sid(con, row[5] as u32);
                con_write(con, b"\r\n");
            }
        },
    ) {
        PullDrain::Ambiguous { got, word }
            if got % D3_VFS_DIRENT_WORDS == 0 =>
        {
            // The can't-know terminator at a row boundary — the tail
            // is undeliverable-or-done; name it, never a silent fold.
            // F-L1-LSMORE-1: one probe NEXT separates the two cases
            // (idle NEXT is always DONE), so a clean listing stops
            // claiming a tail it does not have.
            if word == D3_OP_DONE && next_word(ep) == D3_OP_DONE {
                // complete — nothing past the terminator
            } else {
                con_line(con, "  +? more");
            }
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            // Mid-row sentinel — the window's proven collision.
            refuse_line(con, "ls: refused wire-ambiguity");
            print("[SHELL] ls refused wire-ambiguity\n");
        }
        PullDrain::Lapsed { .. } => {
            u13_err(con, "ls", D3_VFS_ERR_IO);
        }
        PullDrain::Done { .. } => {}
    }
    let _ = tag;
    listed
}

/// OPEN `name` on the bound door - `Ok(fd)` or the typed ERR word.
#[inline(never)]
fn fs_open_name(ep: u64, name: &str) -> Result<u64, u64> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_OPEN;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fs_is_err(fd) {
        Err(fd)
    } else {
        Ok(fd)
    }
}

/// CREATE `name` (empty-or-truncate then open) - `Ok(fd)` or ERR word.
#[inline(never)]
fn fs_create(ep: u64, name: &str) -> Result<u64, u64> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_CREATE;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fs_is_err(fd) {
        Err(fd)
    } else {
        Ok(fd)
    }
}

/// WRITE `data` in ≤`D3_VFS_WRITE_BYTES` ops at the fd's cursor.
/// `Err(word)` carries the first typed refusal.
#[inline(never)]
fn fs_write_all(ep: u64, fd: u64, data: &[u8]) -> Result<u64, u64> {
    let mut off = 0usize;
    while off < data.len() {
        let n = core::cmp::min(data.len() - off, D3_VFS_WRITE_BYTES as usize);
        let mut w = [0u64; 8];
        w[0] = D3_VFS_WRITE;
        w[1] = fd;
        w[2] = n as u64;
        let payload = unsafe {
            core::slice::from_raw_parts_mut(w[3..].as_mut_ptr().cast::<u8>(), 40)
        };
        payload[..n].copy_from_slice(&data[off..off + n]);
        let r = call_words(ep, &w);
        if fs_is_err(r) {
            return Err(r);
        }
        off += n;
    }
    Ok(data.len() as u64)
}

/// SEEK the fd cursor - `Ok(new_off)` (`ACK | new_off << 32`) or ERR.
#[inline(never)]
fn fs_seek(ep: u64, fd: u64, whence: u64, off: i64) -> Result<u64, u64> {
    let r = call_words(
        ep,
        &[D3_VFS_SEEK, fd, whence, off as u64, 0, 0, 0, 0],
    );
    if fs_is_err(r) {
        Err(r)
    } else {
        Ok(r >> 32)
    }
}

/// DELETE `name` - `Ok(())` on ACK or the typed ERR word.
#[inline(never)]
fn fs_delete(ep: u64, name: &str) -> Result<(), u64> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_DELETE;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let r = call_words(ep, &w);
    if fs_is_err(r) {
        Err(r)
    } else {
        Ok(())
    }
}

/// Read `fd` to EOF onto the wire — A-U12-BULK first: one
/// `D3_VFS_READ_BULK` request arms a pull of ≤ `D3_BULK_MAX` bytes vs
/// the 512-B `VFS_READ_WINDOW` chunked shape (one rendezvous per
/// window either way — the bulk window is 8× wider). A provider on an
/// earlier wire alphabet answers the typed `unknown-op` refusal —
/// the chunked loop takes over verbatim and the cursor is shared, so
/// nothing is reread. Every pull drains through `pull_bounded` (the
/// `exec_cat` arm): `SEEK_END` learns the file's byte count and
/// `SEEK_SET` rewinds, so each window's `want` is the armed length —
/// a sentinel inside the window (a `0x35`/`0x37`-class content word
/// the bare fold used to swallow, bare OR typed) is a proven
/// collision, typed `refused wire-ambiguity`; a sentinel-shaped
/// terminator carries its own ERR class to `fs_err_show`. A provider
/// that refuses SEEK drops to the can't-know arm (`usize::MAX`), where
/// every sentinel is undecidable and the honest tail marker is
/// `+? more` — never a silent truncation, and the request-level ERR
/// arm prints its class verbatim (`fs_err_show`/COM1 marker) rather
/// than stopping silently. Returns total
/// bytes delivered — word-granular: the wire pads the tail word to 8B
/// (D3_VFS carries no exact byte count back to the client). The
/// request round-trips are printed — `bulk_reads` vs the count of
/// 512-B windows the same bytes would have walked (`chunked_equiv`).
#[inline(never)]
fn vfs_cat_body(con: u64, ep: u64, fd: u64) -> u64 {
    let mut total = 0u64;
    let mut bulk_reads = 0u64;
    let mut chunked_reads = 0u64;
    let mut bulk = true;
    // The armed arm — `exec_cat`'s shape: SEEK_END reads the file
    // length, SEEK_SET restores the cursor. `None` is the can't-know
    // leg (a pre-U12 provider refusing SEEK keeps the fold-arm
    // verdict honest rather than silent).
    let flen = match fs_seek(ep, fd, D3_VFS_SEEK_END, 0) {
        Ok(flen) => match fs_seek(ep, fd, D3_VFS_SEEK_SET, 0) {
            Ok(_) => Some(flen),
            Err(w) => {
                fs_err_show(con, "cat", w);
                return 0;
            }
        },
        Err(_) => None,
    };
    let mut pos = 0u64;
    loop {
        let limit = if bulk { D3_BULK_MAX as u64 } else { VFS_READ_WINDOW };
        let req = match flen {
            Some(flen) => core::cmp::min(limit, flen - pos),
            None => limit,
        };
        if req == 0 {
            break; // the armed length is fully delivered — real EOF
        }
        let r = if bulk {
            call_words(ep, &[D3_VFS_READ_BULK, fd, req, 0, 0, 0, 0, 0])
        } else {
            call_words(ep, &[D3_VFS_READ, fd, req, 0, 0, 0, 0, 0])
        };
        if r != D3_OP_CHUNK {
            if bulk && d3_vfs_err_code(r) == D3_VFS_ERR_UNKNOWN_OP {
                // Typed refusal — the provider speaks the pre-U12
                // alphabet; the chunked path it does serve resumes at
                // the same fd cursor.
                bulk = false;
                continue;
            }
            fs_arm_err(con, "cat", r);
            break;
        }
        let want = match flen {
            Some(_) => req.div_ceil(8) as usize,
            None => usize::MAX,
        };
        // F-L1-CAT-PAD-1: the pull is word-granular, so the tail word
        // carries pad bytes past the request. Print only the bytes the
        // request armed (`req` = the rest of the file when SEEK knew
        // the length) — the pad never reaches the console.
        let mut emitted = 0u64;
        let drain = pull_bounded(
            || next_word(ep),
            want,
            d3_pull_word,
            |i, w| {
                let off = (i as u64) * 8;
                let take = if off >= req {
                    0
                } else {
                    core::cmp::min(8, req - off) as usize
                };
                if take == 0 {
                    return;
                }
                let b = w.to_le_bytes();
                let _ = con_write(con, &b[..take]);
                emitted += take as u64;
            },
        );
        let got = match drain {
            PullDrain::Done { got, .. }
            | PullDrain::Ambiguous { got, .. }
            | PullDrain::Overrun { got, .. }
            | PullDrain::Lapsed { got } => got,
        };
        total += emitted;
        if got != 0 {
            if bulk {
                bulk_reads += 1;
            } else {
                chunked_reads += 1;
            }
        }
        match drain {
            PullDrain::Done { tail, .. } => {
                pos += req;
                if tail == D3_OP_DONE {
                    continue;
                }
                // ERR-class terminator — the window's typed refusal.
                fs_err_show(con, "cat", tail);
                break;
            }
            PullDrain::Ambiguous { got, .. } if want == usize::MAX => {
                // Can't-know arm — undecidable sentinel: the honest
                // tail marker, never a silent hole on the un-pulled
                // tail (the fold's old shape).
                if got != 0 {
                    let _ = con_write(con, b"+? more\r\n");
                }
                break;
            }
            PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
                // Armed window: a sentinel inside is a proven
                // collision — the sanctioned refusal class.
                refuse_line(con, "cat: refused wire-ambiguity");
                print("[SHELL] cat refused wire-ambiguity\n");
                break;
            }
            PullDrain::Lapsed { .. } => {
                // A NEXT reply that never landed — the io class, never
                // a silent hole (the cursor already advanced
                // provider-side).
                u13_err(con, "cat", D3_VFS_ERR_IO);
                break;
            }
        }
    }
    print("[SHELL] cat bulk_reads=");
    print_dec(bulk_reads);
    print(" chunked_equiv=");
    print_dec(total.saturating_add(511) / 512);
    if chunked_reads != 0 {
        print(" chunked_reads=");
        print_dec(chunked_reads);
    }
    print("\n");
    total
}

/// `ls` - A-U6-VFS enumeration: bare `ls` lists both namespaces
/// (`vfs/` + `tmpfs/`); `ls tmp:`/`ls blk:` lists one provider;
/// `ls <name>` keeps the open+drain probe on the routed namespace.
fn cmd_ls(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        let mut any = false;
        for (svc, tag) in [("vfs", "vfs"), ("tmpfs", "tmpfs")] {
            if let Some(ep) = fs_open(svc) {
                con_write(con, tag.as_bytes());
                con_write(con, b":\r\n");
                let n = fs_ls(con, ep, tag);
                print("[SHELL] ls ns=");
                print(tag);
                print(" entries=");
                print_dec(n);
                print("\n");
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                any = true;
            } else {
                con_write(con, tag.as_bytes());
                refuse_line(con, ": not registered");
            }
        }
        if !any {
            refuse_line(con, "ls: no provider registered");
        }
        return;
    };
    // U27: a glob-expanded `ls` line arrives space-joined — POSIX
    // `ls a b` lists each operand, each judged by its own refusal
    // grammar (a refused operand names its class; the others still
    // list). A one-operand arg is the pre-U27 shape verbatim.
    let mut rest = name;
    loop {
        let e = rest.bytes().position(|b| b == b' ').unwrap_or(rest.len());
        let one = &rest[..e];
        if !one.is_empty() {
            if one == "tmp:" || one == "blk:" || one == "disk:" {
                let svc = if one == "tmp:" {
                    "tmpfs"
                } else if one == "disk:" {
                    "blkfs"
                } else {
                    "vfs"
                };
                let tag = if svc == "tmpfs" {
                    "tmpfs"
                } else if svc == "blkfs" {
                    "disk"
                } else {
                    "vfs"
                };
                let Some(ep) = fs_open(svc) else {
                    con_write(con, tag.as_bytes());
                    refuse_line(con, ": not registered");
                    return;
                };
                con_write(con, tag.as_bytes());
                con_write(con, b":\r\n");
                let n = fs_ls(con, ep, tag);
                print("[SHELL] ls ns=");
                print(tag);
                print(" entries=");
                print_dec(n);
                print("\n");
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
            } else {
                let (svc, path) = resolve_ns(one);
                if path.len() > VFS_NAME_CAP || path.is_empty() {
                    refuse_line(con, "ls: name exceeds the 32-byte wire bound");
                } else {
                    let Some(ep) = fs_open(svc) else {
                        con_write(con, b"ls: ");
                        con_write(con, svc.as_bytes());
                        refuse_line(con, " not registered");
                        return;
                    };
                    match fs_open_name(ep, path) {
                        Ok(fd) => {
                            let n = vfs_cat_body(con, ep, fd);
                            vfs_bye(ep, Some(fd));
                            let _ = cnode_revoke(ep);
                            let _ = con_write(con, b"\r\n");
                            con_write(con, one.as_bytes());
                            con_write(con, b" - ~");
                            let mut num = [0u8; 20];
                            let mut i = 20;
                            let mut v = n;
                            loop {
                                i -= 1;
                                num[i] = b'0' + (v % 10) as u8;
                                v /= 10;
                                if v == 0 {
                                    break;
                                }
                            }
                            con_write(con, &num[i..]);
                            con_line(con, " bytes (8B-word wire pad)");
                            print("[SHELL] ls name=");
                            print(one);
                            print(" approx-bytes=");
                            print_dec(n);
                            print("\n");
                        }
                        Err(w) => {
                            fs_err_show(con, "ls", w);
                            vfs_bye(ep, None);
                            let _ = cnode_revoke(ep);
                        }
                    }
                }
            }
        }
        match rest[e..].bytes().position(|b| b != b' ') {
            Some(p) => rest = &rest[e + p..],
            None => return,
        }
    }
}

/// `cat <path>` - stream the file verbatim (plus the 8B tail pad).
/// Namespace-routed: bare/`blk:` → vfs, `tmp:` → tmpfs.
fn cmd_cat(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        refuse_line(con, "usage: cat <name>");
        return;
    };
    let (svc, path) = resolve_ns(name);
    if path.len() > VFS_NAME_CAP || path.is_empty() {
        name_cap_refuse(con, "cat", svc);
        return;
    }
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"cat: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] ");
    print(svc);
    print(" epoch bound\n");
    let fd = match fs_open_name(ep, path) {
        Ok(fd) => fd,
        Err(w) => {
            fs_err_show(con, "cat", w);
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            return;
        }
    };
    let n = vfs_cat_body(con, ep, fd);
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
    let _ = con_write(con, b"\r\n");
    print("[SHELL] cat name=");
    print(name);
    print(" approx-bytes=");
    print_dec(n);
    print("\n");
    print("[SHELL] vfs epoch released\n");
}

/// `write <ns:name> <text>` — CREATE then WRITE ≤40B ops on the routed
/// provider. `tmp:` is the write path; `blk:` earns the typed
/// read-only refusal (R-U-4 on the wire).
fn cmd_write(con: u64, arg: Option<&str>) {
    let Some(arg) = arg else {
        refuse_line(con, "usage: write <tmp:|blk:name> <text>");
        return;
    };
    let Some(sp) = arg.find(' ') else {
        refuse_line(con, "usage: write <tmp:|blk:name> <text>");
        return;
    };
    let (name, text) = (&arg[..sp], &arg[sp + 1..]);
    let (svc, path) = resolve_ns(name);
    if svc == "vfs" && !name.starts_with("blk:") {
        refuse_line(con, "write: bare names are read-path - use tmp:<file>");
        return;
    }
    if path.len() > VFS_NAME_CAP || path.is_empty() {
        name_cap_refuse(con, "write", svc);
        return;
    }
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"write: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    // a-urt-corr/F-URT-1-2: one '/'-name grammar across every
    // mutating+reading verb — write joins the gated verbs'
    // `u14_parent_check` instead of carrying `/` verbatim to the
    // wire.
    print("[SHELL] write name=");
    print(name);
    if u14_parent_check(con, "write", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    let fd = match fs_create(ep, path) {
        Ok(fd) => fd,
        Err(w) => {
            print(" refused\n");
            fs_err_show(con, "write", w);
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            return;
        }
    };
    match fs_write_all(ep, fd, text.as_bytes()) {
        Ok(n) => {
            con_write(con, b"wrote ");
            print_dec_sid(con, n as u32);
            con_write(con, b" bytes to ");
            con_line(con, name);
            print(" bytes=");
            print_dec(n);
            print("\n");
        }
        Err(w) => {
            print(" refused\n");
            // F-SHELL-1-6: `write` mints/truncates its destination —
            // a mid-write ERR deletes the partial, the same arm
            // `fs_copy` carries.
            let _ = fs_delete(ep, path);
            fs_err_show(con, "write", w);
        }
    }
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
}

/// `append <ns:name> <text>` — OPEN (must exist), SEEK end, WRITE.
fn cmd_append(con: u64, arg: Option<&str>) {
    let Some(arg) = arg else {
        refuse_line(con, "usage: append <tmp:|blk:name> <text>");
        return;
    };
    let Some(sp) = arg.find(' ') else {
        refuse_line(con, "usage: append <tmp:|blk:name> <text>");
        return;
    };
    let (name, text) = (&arg[..sp], &arg[sp + 1..]);
    let (svc, path) = resolve_ns(name);
    if svc == "vfs" && !name.starts_with("blk:") {
        refuse_line(con, "append: bare names are read-path - use tmp:<file>");
        return;
    }
    if path.len() > VFS_NAME_CAP || path.is_empty() {
        name_cap_refuse(con, "append", svc);
        return;
    }
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"append: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    // a-urt-corr/F-URT-1-2: the same '/'-name gate the other verbs
    // carry — `tmp:a/b` can't be created, so it can't be appended
    // either.
    print("[SHELL] append name=");
    print(name);
    if u14_parent_check(con, "append", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    let fd = match fs_open_name(ep, path) {
        Ok(fd) => fd,
        Err(w) => {
            print(" refused\n");
            fs_err_show(con, "append", w);
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            return;
        }
    };
    match fs_seek(ep, fd, D3_VFS_SEEK_END, 0) {
        Ok(_) => match fs_write_all(ep, fd, text.as_bytes()) {
            Ok(n) => {
                con_write(con, b"appended ");
                print_dec_sid(con, n as u32);
                con_write(con, b" bytes to ");
                con_line(con, name);
                print(" bytes=");
                print_dec(n);
                print("\n");
            }
            // F-SHELL-1-6's documented exception: a mid-write ERR
            // leaves the genuinely-appended tail in place — nothing
            // was minted or truncated here (SEEK_END landed), so
            // delete-partial would erase real prior content.
            Err(w) => {
                print(" refused\n");
                fs_err_show(con, "append", w);
            }
        },
        Err(w) => {
            print(" refused\n");
            fs_err_show(con, "append", w);
        }
    }
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
}

/// `rm <ns:name>` — DELETE on the routed provider.
fn cmd_rm(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        refuse_line(con, "usage: rm <tmp:|blk:name>");
        return;
    };
    let (svc, path) = resolve_ns(name);
    if svc == "vfs" && !name.starts_with("blk:") {
        refuse_line(con, "rm: bare names are read-path - use tmp:<file>");
        return;
    }
    if path.len() > VFS_NAME_CAP || path.is_empty() {
        name_cap_refuse(con, "rm", svc);
        return;
    }
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"rm: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    // a-urt-corr/F-URT-1-2: the same '/'-name gate — a name no verb
    // can create can't be deleted either.
    print("[SHELL] rm name=");
    print(name);
    if u14_parent_check(con, "rm", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    match fs_delete(ep, path) {
        Ok(()) => {
            con_write(con, b"deleted ");
            con_line(con, name);
            print("\n");
        }
        Err(w) => {
            print(" refused\n");
            fs_err_show(con, "rm", w);
        }
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
}

// ─── U13: cp / mv / grep — client-side file utilities ─────────────
// (A-U13-UTILS): every verb runs on the D3 ops the shell already
// carries — bulk-read U12 (`userland_rt::vfs_read_bulk`), CREATE/WRITE
// from U6, DELETE — zero wire changes. Each verb opens its own fresh
// door epochs per command (the `cat` shape) and closes them on every
// exit arm; a cross-provider copy holds one epoch per provider (the
// filereader shape — both providers' sessions coexist).

/// `cp`/`mv` copy bound — the write provider's own per-file bound,
/// verified in-repo: tmpfs's `TMPFS_FILE_CAP` = 64 KiB arena / 8 slots
/// = 8192 (tmpfs/src/main.rs); the blk provider never accepts a write
/// (ro), so tmpfs's bound is the copy bound. `STAT` reports the
/// source's real length first and a source past the bound refuses
/// BEFORE dst is created — never a silent truncated copy.
const COPY_MAX_BYTES: u64 = 8192;
/// `grep` pattern bound in bytes — the refusal is typed before any
/// door is opened.
const GREP_PAT_MAX: usize = 64;
/// `grep` printed-row bound — matches past the bound count into one
/// `+N more` marker line (the m-G3-3 idiom: the marker names the
/// remainder, never a silent tail).
const GREP_ROW_MAX: u32 = 16;
/// Staged echo for one matched line — a longer line still matches
/// (the scan never stops at the stage) but prints ` +trunc`.
const GREP_LINE_MAX: usize = 160;

/// The cp/mv copy verdict — `Err(code)` carries the decoded err code
/// (malformed=1 .. io=12), the same alphabet `fs_err_tag` prints.
enum CopyVerdict {
    Copied(u64),
    NoSuchFile,
    Exists,
    Err(u64),
}

/// Two-operand split at the first space — the `write`-verb arg shape
/// (`verb <a> <b>`), the second operand trimmed (it is a single
/// token, never free text).
fn split_two(arg: Option<&str>) -> Option<(&str, &str)> {
    let arg = arg?;
    let sp = arg.find(' ')?;
    Some((&arg[..sp], arg[sp + 1..].trim()))
}

/// Print a typed refusal from a decoded code — `fs_err_show`'s shape
/// for callers that hold the code rather than the raw word.
#[inline(never)]
fn u13_err(con: u64, verb: &str, code: u64) {
    if unsafe { DISK_NS } {
        if let Some(t) = disk_err_text(code) {
            return disk_err_print(con, verb, code, t);
        }
    }
    fail();
    let tag = fs_err_tag(code);
    con_write(con, verb.as_bytes());
    con_write(con, b": err ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// fd-level CLOSE on a bound epoch — `vfs_bye`'s fd arm standalone,
/// for verbs that hold two fds on one session.
#[inline(never)]
fn fs_close_fd(ep: u64, fd: u64) {
    let _ = call_words(ep, &[D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
}

/// STAT `name` keeping the first reply word's typed verdict —
/// `fs_stat`'s twin for callers that distinguish `not-found` (the
/// only ERR that means "safe to create") from every other refusal.
/// `Ok` carries `(len, type)` — the U14 verbs gate on
/// `D3_VFS_TYPE_DIR` for their `is-dir` refusal.
#[inline(never)]
fn fs_stat_typed(ep: u64, name: &str) -> Result<(u64, u64), u64> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_STAT;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let r = call_words(ep, &w);
    if fs_is_err(r) {
        return Err(r);
    }
    if r != D3_OP_CHUNK {
        return Err(D3_OP_ERR);
    }
    let len = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
    let ty = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
    // Drain to DONE so the pull disarms before the next op —
    // corr/shell-surface-r1 (F-SS-7): one NEXT per staged word, not
    // a fixed count: an over-delivering provider's extra words
    // drain too (the staged window is finite, so the loop is
    // bounded by construction); DONE/ERR/lapse ends it like
    // `pull_bounded`'s word classes.
    loop {
        match d3_pull_word(next_word(ep)) {
            PullWord::Data => {}
            PullWord::Sentinel | PullWord::Lapsed => break,
        }
    }
    if fs_is_err(len) {
        Err(len)
    } else if fs_is_err(ty) {
        // a-urt-corr/A-URT-1-3: the type word takes the same
        // err-shape check the length word gets — a sentinel/lapse
        // word can't ride through as a valid type.
        Err(ty)
    } else {
        Ok((len, ty))
    }
}

/// tmpfs-exec (Track-U Wave B ruling 5): the ATTR leg —
/// `[ATTR, name0..3, set_mask, attrs]`; `set_mask == 0` is a pure
/// query. `Ok` carries the file's post-op attr word; `Err(w)` keeps
/// the reply word verbatim (typed refusals decode via
/// `d3_vfs_err_code`: `malformed`/`permission`/`not-found`/
/// `unknown-op` on a provider with no attr surface).
#[inline(never)]
fn fs_attr(ep: u64, name: &str, set_mask: u64, attrs: u64) -> Result<u64, u64> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_ATTR;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    w[5] = set_mask;
    w[6] = attrs;
    let r = call_words(ep, &w);
    if fs_is_err(r) { Err(r) } else { Ok(r >> 32) }
}

/// The cp/mv copy core — bulk-read `spath` on `sep`, CREATE+WRITE
/// `dpath` on `dep` (`dep` may equal `sep` — a same-provider copy
/// holds both fds on one session). Every fd the core opens is CLOSEd
/// on every exit arm; the doors themselves are the caller's.
#[inline(never)]
fn fs_copy(sep: u64, spath: &str, dep: u64, dpath: &str) -> CopyVerdict {
    let sfd = match fs_open_name(sep, spath) {
        Ok(fd) => fd,
        Err(w) => {
            return if d3_vfs_err_code(w)
                == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
            {
                CopyVerdict::NoSuchFile
            } else {
                CopyVerdict::Err(d3_vfs_err_code(w))
            };
        }
    };
    // The source's real length before dst is touched — a file that
    // can't land whole refuses as the provider's own bound class.
    let flen = match fs_stat_typed(sep, spath) {
        Ok((n, _)) => n,
        Err(w) => {
            fs_close_fd(sep, sfd);
            return CopyVerdict::Err(d3_vfs_err_code(w));
        }
    };
    if flen > COPY_MAX_BYTES {
        fs_close_fd(sep, sfd);
        return CopyVerdict::Err(
            veridian_shared::d3_contract::D3_VFS_ERR_FILE_TOO_LARGE,
        );
    }
    // No clobber, ever: tmpfs's CREATE truncates an existing name in
    // place, so the gate is this exists-check — `not-found` is the
    // only verdict that proceeds.
    match fs_stat_typed(dep, dpath) {
        Ok(_) => {
            fs_close_fd(sep, sfd);
            return CopyVerdict::Exists;
        }
        Err(w) => {
            if d3_vfs_err_code(w)
                != veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
            {
                fs_close_fd(sep, sfd);
                return CopyVerdict::Err(d3_vfs_err_code(w));
            }
        }
    }
    let dfd = match fs_create(dep, dpath) {
        Ok(fd) => fd,
        Err(w) => {
            fs_close_fd(sep, sfd);
            return CopyVerdict::Err(d3_vfs_err_code(w));
        }
    };
    // The copy: bulk windows ≤`D3_BULK_MAX` at the src fd's cursor.
    // The wire pads the pull's tail word to 8B, so each window writes
    // exactly `want` of the STAT'd length — never the pad.
    let mut buf = [0u8; D3_BULK_MAX];
    let mut copied = 0u64;
    let mut verdict = None;
    while copied < flen {
        let want = core::cmp::min(D3_BULK_MAX as u64, flen - copied);
        let n = match userland_rt::vfs_read_bulk(sep, sfd, want, &mut buf) {
            Ok(n) => n,
            Err(code) => {
                // A refused mid-copy read leaves the partial dst —
                // same honesty class: delete it before the verdict.
                let _ = fs_delete(dep, dpath);
                verdict = Some(CopyVerdict::Err(code));
                break;
            }
        };
        if n < want {
            // The file didn't deliver its STAT'd length — never a
            // silent truncated copy: the partial dst is deleted and
            // the verdict is the wire's io class.
            let _ = fs_delete(dep, dpath);
            verdict = Some(CopyVerdict::Err(
                veridian_shared::d3_contract::D3_VFS_ERR_IO,
            ));
            break;
        }
        match fs_write_all(dep, dfd, &buf[..want as usize]) {
            Ok(_) => copied += want,
            Err(w) => {
                // Same partial-dst honesty: a refused write mid-copy
                // leaves the file's head — delete it too.
                let _ = fs_delete(dep, dpath);
                verdict = Some(CopyVerdict::Err(d3_vfs_err_code(w)));
                break;
            }
        }
    }
    fs_close_fd(sep, sfd);
    fs_close_fd(dep, dfd);
    match verdict {
        Some(v) => v,
        None => CopyVerdict::Copied(copied),
    }
}

/// `cp <src> <tmp:|blk:dst>` — copy a file: bulk-read src, create+write
/// dst. `cp: no-such-file` / `cp: exists` (no clobber, ever) / every
/// other refusal is the wire's typed class.
#[inline(never)]
fn cmd_cp(con: u64, arg: Option<&str>) {
    let Some((sname, dname)) = split_two(arg) else {
        refuse_line(con, "usage: cp <src> <tmp:|blk:dst>");
        return;
    };
    let (ssvc, spath) = resolve_ns(sname);
    let (dsvc, dpath) = resolve_ns(dname);
    if dsvc == "vfs" && !dname.starts_with("blk:") {
        refuse_line(con, "cp: bare names are read-path - use tmp:<file>");
        return;
    }
    if spath.len() > VFS_NAME_CAP
        || spath.is_empty()
        || dpath.len() > VFS_NAME_CAP
        || dpath.is_empty()
    {
        refuse_line(con, "cp: name exceeds the 32-byte wire bound");
        return;
    }
    let Some(sep) = fs_open(ssvc) else {
        con_write(con, b"cp: ");
        con_write(con, ssvc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    let dep = if dsvc == ssvc {
        sep
    } else {
        match fs_open(dsvc) {
            Some(e) => e,
            None => {
                con_write(con, b"cp: ");
                con_write(con, dsvc.as_bytes());
                refuse_line(con, " not registered");
                vfs_bye(sep, None);
                let _ = cnode_revoke(sep);
                return;
            }
        }
    };
    print("[SHELL] cp src=");
    print(sname);
    print(" dst=");
    print(dname);
    // a-urt-corr/F-URT-1-2: one '/'-name grammar — both wire args
    // take the same `u14_parent_check` the gated verbs carry.
    if u14_parent_check(con, "cp", spath)
        || u14_parent_check(con, "cp", dpath)
    {
        vfs_bye(sep, None);
        let _ = cnode_revoke(sep);
        if dep != sep {
            vfs_bye(dep, None);
            let _ = cnode_revoke(dep);
        }
        print("[SHELL] vfs epoch released\n");
        return;
    }
    match fs_copy(sep, spath, dep, dpath) {
        CopyVerdict::Copied(n) => {
            print(" bytes=");
            print_dec(n);
            print("\n");
            con_write(con, b"cp: copied ");
            con_write(con, sname.as_bytes());
            con_write(con, b" -> ");
            con_write(con, dname.as_bytes());
            con_write(con, b" bytes=");
            print_dec_sid(con, n as u32);
            con_write(con, b"\r\n");
        }
        CopyVerdict::NoSuchFile => {
            print(" verdict=no-such-file\n");
            refuse_line(con, "cp: no-such-file");
        }
        CopyVerdict::Exists => {
            print(" verdict=exists\n");
            refuse_line(con, "cp: exists");
        }
        CopyVerdict::Err(code) => {
            print(" refused\n");
            u13_err(con, "cp", code);
        }
    }
    vfs_bye(sep, None);
    let _ = cnode_revoke(sep);
    if dep != sep {
        vfs_bye(dep, None);
        let _ = cnode_revoke(dep);
    }
    print("[SHELL] vfs epoch released\n");
}

/// `mv <src> <tmp:|blk:dst>` — copy then DELETE src; reports the
/// honest end state: `mv: moved` or `mv: copied-but-not-moved
/// <reason>` when the delete refuses (never a silent partial).
#[inline(never)]
fn cmd_mv(con: u64, arg: Option<&str>) {
    let Some((sname, dname)) = split_two(arg) else {
        refuse_line(con, "usage: mv <src> <tmp:|blk:dst>");
        return;
    };
    let (ssvc, spath) = resolve_ns(sname);
    let (dsvc, dpath) = resolve_ns(dname);
    if dsvc == "vfs" && !dname.starts_with("blk:") {
        refuse_line(con, "mv: bare names are read-path - use tmp:<file>");
        return;
    }
    if spath.len() > VFS_NAME_CAP
        || spath.is_empty()
        || dpath.len() > VFS_NAME_CAP
        || dpath.is_empty()
    {
        refuse_line(con, "mv: name exceeds the 32-byte wire bound");
        return;
    }
    let Some(sep) = fs_open(ssvc) else {
        con_write(con, b"mv: ");
        con_write(con, ssvc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    let dep = if dsvc == ssvc {
        sep
    } else {
        match fs_open(dsvc) {
            Some(e) => e,
            None => {
                con_write(con, b"mv: ");
                con_write(con, dsvc.as_bytes());
                refuse_line(con, " not registered");
                vfs_bye(sep, None);
                let _ = cnode_revoke(sep);
                return;
            }
        }
    };
    print("[SHELL] mv src=");
    print(sname);
    print(" dst=");
    print(dname);
    // a-urt-corr/F-URT-1-2: one '/'-name grammar — both wire args
    // take the same `u14_parent_check` the gated verbs carry.
    if u14_parent_check(con, "mv", spath)
        || u14_parent_check(con, "mv", dpath)
    {
        vfs_bye(sep, None);
        let _ = cnode_revoke(sep);
        if dep != sep {
            vfs_bye(dep, None);
            let _ = cnode_revoke(dep);
        }
        print("[SHELL] vfs epoch released\n");
        return;
    }
    match fs_copy(sep, spath, dep, dpath) {
        CopyVerdict::Copied(n) => {
            // The honest end state: the copy landed — the src DELETE's
            // own verdict decides `moved` vs `copied-but-not-moved`.
            match fs_delete(sep, spath) {
                Ok(()) => {
                    print(" bytes=");
                    print_dec(n);
                    print(" moved\n");
                    con_write(con, b"mv: moved ");
                    con_write(con, sname.as_bytes());
                    con_write(con, b" -> ");
                    con_write(con, dname.as_bytes());
                    con_write(con, b" bytes=");
                    print_dec_sid(con, n as u32);
                    con_write(con, b"\r\n");
                }
                Err(w) => {
                    let code = d3_vfs_err_code(w);
                    print(" copied-but-not-moved code=");
                    print_dec(code);
                    print(" tag=");
                    print(
                        core::str::from_utf8(fs_err_tag(code))
                            .unwrap_or("err"),
                    );
                    print("\n");
                    fail();
                    con_write(con, b"mv: copied-but-not-moved ");
                    con_write(con, fs_err_tag(code));
                    con_write(con, b"\r\n");
                }
            }
        }
        CopyVerdict::NoSuchFile => {
            print(" verdict=no-such-file\n");
            refuse_line(con, "mv: no-such-file");
        }
        CopyVerdict::Exists => {
            print(" verdict=exists\n");
            refuse_line(con, "mv: exists");
        }
        CopyVerdict::Err(code) => {
            print(" refused\n");
            u13_err(con, "mv", code);
        }
    }
    vfs_bye(sep, None);
    let _ = cnode_revoke(sep);
    if dep != sep {
        vfs_bye(dep, None);
        let _ = cnode_revoke(dep);
    }
    print("[SHELL] vfs epoch released\n");
}

/// Write `bytes` to the console through the Utf8Sink decode class:
/// valid runs print verbatim; each undecodable unit emits one
/// `<nutf8>` marker (an incomplete tail is one unit — the user/ask
/// sink's shape; `cat`'s own path writes raw bytes undecoded).
fn con_write_utf8(con: u64, mut bytes: &[u8]) {
    while !bytes.is_empty() {
        match core::str::from_utf8(bytes) {
            Ok(s) => {
                con_write(con, s.as_bytes());
                return;
            }
            Err(e) => {
                let good = e.valid_up_to();
                if good > 0 {
                    con_write(con, &bytes[..good]);
                }
                con_write(con, b"<nutf8>");
                match e.error_len() {
                    Some(bad) => bytes = &bytes[good + bad..],
                    None => return,
                }
            }
        }
    }
}

/// One matching grep row to the console — the staged echo plus the
/// ` +trunc` marker when the line outgrew `GREP_LINE_MAX`.
fn grep_row(con: u64, line: &[u8], truncated: bool) {
    con_write_utf8(con, line);
    if truncated {
        con_write(con, b" +trunc");
    }
    con_write(con, b"\r\n");
}

/// `grep <pat> <name>` — client-side substring match over the bulk-
/// read stream. Each matching line prints (bounded `GREP_ROW_MAX`,
/// the rest counted into one `+N more` line); `grep: no-match` is the
/// non-substring exit; binary file units print `<nutf8>`.
#[inline(never)]
fn cmd_grep(con: u64, arg: Option<&str>) {
    // U21: a single-token `grep <pat>` under an armed pipe reads
    // the staged rows; an explicit `<name>` operand always wins
    // over the pipe (file-arg-beats-stdin — the rows go unread).
    let (pat, name): (&str, Option<&str>) = match split_two(arg) {
        Some((p, n)) => (p, Some(n)),
        None => {
            let p = arg.unwrap_or("").trim();
            if p.is_empty() || p.contains(' ') {
                refuse_line(con, "usage: grep <pat> <name>");
                return;
            }
            (p, None)
        }
    };
    if pat.is_empty() || pat.len() > GREP_PAT_MAX {
        refuse_line(con, "grep: pattern exceeds the 64-byte bound");
        return;
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.len() > VFS_NAME_CAP || path.is_empty() {
            refuse_line(con, "grep: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = fs_open(svc) else {
            con_write(con, b"grep: ");
            con_write(con, svc.as_bytes());
            refuse_line(con, " not registered");
            return;
        };
        ep = ep_;
        print("[SHELL] grep name=");
        print(name);
        print(" pat=");
        print(pat);
        fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u13_err(con, "grep", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        // STAT first — `want=min(D3_BULK_MAX, flen-scanned)` is
        // fs_copy's arm: `vfs_read_bulk`'s folded short-`Ok`
        // (`Ambiguous`/`Lapsed` → `Ok(got*8)`) then trips a real
        // `n < want` anomaly (the io refusal) instead of a wrong
        // `no-match`/undercount, and the ≤7-B stage pad is never
        // scanned as content.
        let (flen_, _) = match fs_stat_typed(ep, path) {
            Ok(fst) => fst,
            Err(w) => {
                print(" refused\n");
                u13_err(con, "grep", d3_vfs_err_code(w));
                vfs_bye(ep, Some(fd));
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        flen = flen_;
    } else {
        let Some(pb) = pipe else {
            refuse_line(con, "usage: grep <pat> <name>");
            return;
        };
        flen = pb.len() as u64;
        print("[SHELL] grep name=- pat=");
        print(pat);
    }
    // The scan: bulk windows at the input's cursor; per-line state
    // crosses window edges — `tail` holds the live line's last ≤64
    // bytes so a ≤64-B pattern can't miss a match that straddles a
    // `D3_BULK_MAX` boundary.
    let pat = pat.as_bytes();
    let mut buf = [0u8; D3_BULK_MAX];
    let mut lbuf = [0u8; GREP_LINE_MAX];
    let mut llen = 0usize;
    let mut ltrunc = false;
    let mut tail = [0u8; GREP_PAT_MAX];
    let mut tlen = 0usize;
    let mut line_hit = false;
    let mut matched = 0u32;
    let mut shown = 0u32;
    let mut read_err = 0u64;
    let mut scanned = 0u64;
    while scanned < flen {
        let want = core::cmp::min(D3_BULK_MAX as u64, flen - scanned);
        let n = match pipe {
            // Pipe leg: the staged rows feed the same armed-window
            // scan — no fs door opens, no epoch binds (R-U-4).
            Some(pb) => {
                buf[..want as usize].copy_from_slice(
                    &pb[scanned as usize..(scanned + want) as usize],
                );
                want
            }
            None => match userland_rt::vfs_read_bulk(ep, fd, want, &mut buf) {
                Ok(n) => n,
                Err(code) => {
                    read_err = code;
                    break;
                }
            },
        };
        // Covers the got==0 fold too (want >= 1 inside the loop): a
        // first-word sentinel-alias or transport lapse is the wire's
        // io class, and the legit concurrent-truncate early-EOF is a
        // race verdict — never a clean `no-match`. Same ordering as
        // fs_copy's `n < want` arm.
        if n < want {
            read_err = D3_VFS_ERR_IO;
            break;
        }
        scanned += want;
        for &b in &buf[..want as usize] {
            if b == b'\n' {
                if line_hit {
                    matched += 1;
                    if shown < GREP_ROW_MAX {
                        grep_row(con, &lbuf[..llen], ltrunc);
                        shown += 1;
                    }
                }
                llen = 0;
                ltrunc = false;
                tlen = 0;
                line_hit = false;
                continue;
            }
            if llen < GREP_LINE_MAX {
                lbuf[llen] = b;
                llen += 1;
            } else {
                ltrunc = true;
            }
            if tlen < GREP_PAT_MAX {
                tail[tlen] = b;
                tlen += 1;
            } else {
                tail.copy_within(1.., 0);
                tail[GREP_PAT_MAX - 1] = b;
            }
            if !line_hit
                && tlen >= pat.len()
                && &tail[tlen - pat.len()..tlen] == pat
            {
                line_hit = true;
            }
        }
    }
    // A last line without a trailing newline still counts.
    if read_err == 0 && line_hit {
        matched += 1;
        if shown < GREP_ROW_MAX {
            grep_row(con, &lbuf[..llen], ltrunc);
            shown += 1;
        }
    }
    if read_err != 0 {
        print(" refused\n");
        u13_err(con, "grep", read_err);
    } else {
        print(" matched=");
        print_dec(matched as u64);
        print(" shown=");
        print_dec(shown as u64);
        print("\n");
        if matched == 0 {
            refuse_line(con, "grep: no-match");
        } else if matched > shown {
            con_write(con, b"+");
            print_dec_sid(con, matched - shown);
            con_line(con, " more");
        }
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

// ─── U14 file utilities wave 2 (A-U14-FILEOPS) ────────────────────
// Continues U13's client-executed pattern on the same D3 op
// alphabet — the U14 wave itself minted no wire op and
// `check-abi-freeze.sh` stayed byte-identical through it.
// Re-aim (tmpfs-exec): `D3_VFS_ATTR` `0x4B` now tops the band
// (Wave B ruling 5) — this block's U14 record stays the U14 truth.
// `mkdir` is DOWNGRADED to the flat namespace's
// only creatable thing: the wire carries `D3_VFS_TYPE_DIR` in
// STAT's reply vocabulary but mints no directory-create op, and the
// flat providers never report one — so `mkdir` creates a
// zero-length entry under mkdir's own refusal lattice (a '/'-path
// names a parent the wire can't express → `err not-found`), and
// `rmdir` removes an EMPTY entry only. `touch` is create-if-absent:
// tmpfs's CREATE truncates an existing entry in place and the wire
// has no mtime op, so an entry that already exists answers the
// honest `ok` no-op — the mtime-equivalent isn't wire-expressible.
// `head`/`wc` are bounded readers over `vfs_read_bulk` windows
// with the `+? more` can't-know marker past their bounds — never a
// silent tail. The window is `VFS_READ_WINDOW` = 512 B, NOT the
// 4-KiB band: a wider READ_BULK arm makes the ro mount's provider
// walk >1 blk sector pull inside the 400-ms reply deadline — the
// wall U13's `grep a model.gguf` hits on this TCG build (the
// `+1808 more` legs came back `detail_missing` there too). The
// 512-B arm is ONE blk pull — every bounded-read leg here stays
// servable, the can't-know marker still proves the bound.

/// `head -n N` line-count bound — a larger `-n` refuses before a
/// door opens (`head: n exceeds the 64-line bound`).
const HEAD_LINE_MAX: u64 = 64;
/// `head` default line count when `-n` is absent.
const HEAD_LINES: u64 = 10;
/// `head`'s byte-scan bound — 32 `VFS_READ_WINDOW` arms; a file
/// that keeps going past it earns `+? more`, never a silently
/// dropped tail.
const HEAD_MAX_BYTES: u64 = 16384;
/// `wc`'s byte-scan bound — counts are exact while the file fits;
/// `+? more` names the unread tail past it.
const WC_MAX_BYTES: u64 = 16384;

/// The U14 write-path name gate — the R-U-4 boundary verbatim:
/// bare names ride the vfs read path only (tmpfs-only writes), and
/// the wire name block is 32 bytes. `Some((svc, path))` is routed
/// and bound-checked; the refusal line is already printed on `None`.
fn u14_write_gate<'a>(
    con: u64,
    verb: &str,
    name: &'a str,
) -> Option<(&'static str, &'a str)> {
    let (svc, path) = resolve_ns(name);
    if svc == "vfs" && !name.starts_with("blk:") {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": bare names are read-path - use tmp:<name>");
        return None;
    }
    if path.is_empty() || path.len() > VFS_NAME_CAP {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": name exceeds the 32-byte wire bound");
        return None;
    }
    Some((svc, path))
}

/// The flat-namespace parent gate — a '/' in the wire name asks for
/// a directory the wire can't express; the refusal is the parent's
/// honest absence (`err not-found`), synthesized client-side the
/// same way `fs_copy` synthesizes `file-too-large`.
fn u14_parent_check(con: u64, verb: &str, path: &str) -> bool {
    if !path.contains('/') {
        return false;
    }
    print(" refused\n");
    u13_err(con, verb, veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND);
    true
}

/// `mkdir <tmp:|blk:name>` — the downgraded flat-entry create: a
/// name that STATs back is `exists` (tmpfs's CREATE truncates in
/// place, so the check is load-bearing), a '/'-path is `err
/// not-found`, a fresh name CREATEs + immediately CLOSEs.
#[inline(never)]
fn cmd_mkdir(con: u64, arg: Option<&str>) {
    let Some(name) = arg else {
        refuse_line(con, "usage: mkdir <tmp:|blk:name>");
        return;
    };
    let name = name.trim();
    if name.is_empty() || name.contains(' ') {
        refuse_line(con, "usage: mkdir <tmp:|blk:name>");
        return;
    }
    let Some((svc, path)) = u14_write_gate(con, "mkdir", name) else {
        return;
    };
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"mkdir: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] mkdir name=");
    print(path);
    if u14_parent_check(con, "mkdir", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    match fs_stat_typed(ep, path) {
        Ok(_) => {
            print(" verdict=exists\n");
            refuse_line(con, "mkdir: exists");
        }
        Err(w) => {
            if d3_vfs_err_code(w)
                == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
            {
                match fs_create(ep, path) {
                    Ok(fd) => {
                        fs_close_fd(ep, fd);
                        print(" verdict=made\n");
                        con_line(con, "mkdir: made");
                    }
                    Err(c) => {
                        print(" refused\n");
                        u13_err(con, "mkdir", d3_vfs_err_code(c));
                    }
                }
            } else {
                print(" refused\n");
                u13_err(con, "mkdir", d3_vfs_err_code(w));
            }
        }
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

/// `touch <tmp:|blk:name>` — create-if-absent: the wire has no
/// mtime op and tmpfs's CREATE truncates an existing entry in
/// place, so an entry that already exists answers `ok` (the honest
/// no-op — the mtime-equivalent isn't wire-expressible); a missing
/// one CREATEs + immediately CLOSEs.
#[inline(never)]
fn cmd_touch(con: u64, arg: Option<&str>) {
    let Some(name) = arg else {
        refuse_line(con, "usage: touch <tmp:|blk:name>");
        return;
    };
    let name = name.trim();
    if name.is_empty() || name.contains(' ') {
        refuse_line(con, "usage: touch <tmp:|blk:name>");
        return;
    }
    let Some((svc, path)) = u14_write_gate(con, "touch", name) else {
        return;
    };
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"touch: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] touch name=");
    print(path);
    if u14_parent_check(con, "touch", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    match fs_stat_typed(ep, path) {
        Ok((_, ty)) => {
            if ty == veridian_shared::d3_contract::D3_VFS_TYPE_DIR {
                print(" is-dir\n");
                refuse_line(con, "touch: is-dir");
            } else {
                print(" verdict=ok\n");
                con_line(con, "touch: ok");
            }
        }
        Err(w) => {
            if d3_vfs_err_code(w)
                == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
            {
                match fs_create(ep, path) {
                    Ok(fd) => {
                        fs_close_fd(ep, fd);
                        print(" verdict=made\n");
                        con_line(con, "touch: made");
                    }
                    Err(c) => {
                        print(" refused\n");
                        u13_err(con, "touch", d3_vfs_err_code(c));
                    }
                }
            } else {
                print(" refused\n");
                u13_err(con, "touch", d3_vfs_err_code(w));
            }
        }
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

/// `chmod +x|-x tmp:<name>` — the tmpfs-exec grant verb (Track-U
/// Wave B ruling 5): writes the file's `D3_VFS_ATTR_EXEC` bit
/// through the ATTR door. tmpfs-only — the attr surface is the
/// write-capable provider's own; `blk:` names refuse client-side
/// rather than pay a round trip for the read-only band's
/// `unknown-op`. Write authority never implies exec: a truncate-
/// recreate re-mints the file's attrs at 0, so the grant is
/// re-asserted per content — `chmod +x` is the deposition's own
/// statement that the file is a program.
#[inline(never)]
fn cmd_chmod(con: u64, arg: Option<&str>) {
    let Some(args) = arg else {
        refuse_line(con, "usage: chmod +x|-x tmp:<name>");
        return;
    };
    let mut it = args.split_whitespace();
    let (Some(mode), Some(name)) = (it.next(), it.next()) else {
        refuse_line(con, "usage: chmod +x|-x tmp:<name>");
        return;
    };
    let set = match mode {
        "+x" => true,
        "-x" => false,
        _ => {
            refuse_line(con, "usage: chmod +x|-x tmp:<name>");
            return;
        }
    };
    if it.next().is_some() {
        refuse_line(con, "usage: chmod +x|-x tmp:<name>");
        return;
    }
    let Some((svc, path)) = u14_write_gate(con, "chmod", name) else {
        return;
    };
    if svc != "tmpfs" {
        // `blk:` — the read-only band carries no attr word; refuse
        // plainly rather than let the provider's `unknown-op` carry
        // it (the door is the wire's honest answer on other client
        // paths).
        con_write(con, b"chmod: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " has no attr surface");
        return;
    }
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"chmod: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] chmod name=");
    print(path);
    match fs_attr(ep, path, D3_VFS_ATTR_EXEC, if set { D3_VFS_ATTR_EXEC } else { 0 }) {
        Ok(attrs) => {
            if attrs & D3_VFS_ATTR_EXEC != 0 {
                print(" verdict=+x\n");
                con_line(con, "chmod: +x");
            } else {
                print(" verdict=-x\n");
                con_line(con, "chmod: -x");
            }
        }
        Err(w) => {
            print(" refused\n");
            u13_err(con, "chmod", d3_vfs_err_code(w));
        }
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

/// `rmdir <tmp:|blk:name>` — remove an EMPTY entry: a missing entry
/// is the wire's own `err not-found`, a len>0 entry is `not-empty`,
/// a len==0 entry DELETEs to `removed` (the downgraded "empty
/// dir" — the flat providers store no other empty thing).
#[inline(never)]
fn cmd_rmdir(con: u64, arg: Option<&str>) {
    let Some(name) = arg else {
        refuse_line(con, "usage: rmdir <tmp:|blk:name>");
        return;
    };
    let name = name.trim();
    if name.is_empty() || name.contains(' ') {
        refuse_line(con, "usage: rmdir <tmp:|blk:name>");
        return;
    }
    let Some((svc, path)) = u14_write_gate(con, "rmdir", name) else {
        return;
    };
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"rmdir: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] rmdir name=");
    print(path);
    if u14_parent_check(con, "rmdir", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    match fs_stat_typed(ep, path) {
        Ok((len, _)) => {
            if len == 0 {
                match fs_delete(ep, path) {
                    Ok(()) => {
                        print(" verdict=removed\n");
                        con_line(con, "rmdir: removed");
                    }
                    Err(w) => {
                        print(" refused\n");
                        u13_err(con, "rmdir", d3_vfs_err_code(w));
                    }
                }
            } else {
                print(" verdict=not-empty\n");
                refuse_line(con, "rmdir: not-empty");
            }
        }
        Err(w) => {
            print(" refused\n");
            u13_err(con, "rmdir", d3_vfs_err_code(w));
        }
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

/// `head [-n N] <name>` — first `N` lines of the routed file
/// (default `HEAD_LINES`=10, `-n` bound `HEAD_LINE_MAX`=64), read
/// over `vfs_read_bulk` windows capped at `HEAD_MAX_BYTES`. Rows
/// reuse grep's `GREP_LINE_MAX` stage + ` +trunc`; a file that
/// continues past what head printed earns `+? more` — the
/// can't-know marker, never a silent tail.
#[inline(never)]
fn cmd_head(con: u64, arg: Option<&str>) {
    // U21: an absent `<name>` reads `PIPE_IN` when armed — `head`
    // and `head -n N` both take the staged rows; an explicit name
    // always wins over the pipe (file-arg-beats-stdin).
    let arg = arg.unwrap_or("").trim();
    let mut want = HEAD_LINES;
    let mut name = arg;
    if let Some(rest) = arg.strip_prefix("-n") {
        // `-n N` / `-nN` / `-n=N` — the operand bound-checks before
        // any door opens.
        let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
        let end = rest.find(' ').unwrap_or(rest.len());
        let (num, tail) = rest.split_at(end);
        let Ok(n) = num.parse::<u64>() else {
            refuse_line(con, "usage: head [-n N] <name>");
            return;
        };
        if n == 0 || n > HEAD_LINE_MAX {
            refuse_line(con, "head: n exceeds the 64-line bound");
            return;
        }
        want = n;
        name = tail.trim_start();
    } else if arg.starts_with('-') {
        refuse_line(con, "usage: head [-n N] <name>");
        return;
    }
    let pipe = if name.is_empty() { pipe_in() } else { None };
    if name.is_empty() && pipe.is_none() {
        refuse_line(con, "usage: head [-n N] <name>");
        return;
    }
    if !name.is_empty() && name.contains(' ') {
        refuse_line(con, "usage: head [-n N] <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if !name.is_empty() {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "head: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = fs_open(svc) else {
            con_write(con, b"head: ");
            con_write(con, svc.as_bytes());
            refuse_line(con, " not registered");
            return;
        };
        ep = ep_;
        print("[SHELL] head name=");
        print(path);
        print(" n=");
        print_dec(want);
        let (flen_, ty) = match fs_stat_typed(ep, path) {
            Ok(pair) => pair,
            Err(w) => {
                print(" refused\n");
                u13_err(con, "head", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        if ty == veridian_shared::d3_contract::D3_VFS_TYPE_DIR {
            print(" is-dir\n");
            refuse_line(con, "head: is-dir");
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            return;
        }
        fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u13_err(con, "head", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] head name=- n=");
        print_dec(want);
        print("\n");
    }
    let mut buf = [0u8; VFS_READ_WINDOW as usize];
    let mut lbuf = [0u8; GREP_LINE_MAX];
    let mut llen = 0usize;
    let mut ltrunc = false;
    let mut shown = 0u64;
    let mut consumed = 0u64;
    let mut refused = false;
    while consumed < flen && consumed < HEAD_MAX_BYTES && shown < want {
        let n_want = core::cmp::min(VFS_READ_WINDOW, flen - consumed)
            .min(HEAD_MAX_BYTES - consumed);
        // U21 pipe leg: the staged rows fill the same bounded
        // window — no fs door opens (R-U-4 read-side only).
        let got: Result<u64, u64> = match pipe {
            Some(pb) => {
                buf[..n_want as usize].copy_from_slice(
                    &pb[consumed as usize..(consumed + n_want) as usize],
                );
                Ok(n_want)
            }
            None => userland_rt::vfs_read_bulk(ep, fd, n_want, &mut buf),
        };
        match got {
            Ok(n) => {
                // a-urt-corr/F-URT-1-1: a folded short Ok — the
                // sentinel-shaped content word or lapsed NEXT
                // (`n < n_want`, the got==0 fold included) — is the
                // wire's io class, never a silent hole mid-file.
                // Same arm fs_copy/grep carry.
                if n < n_want {
                    print(" refused\n");
                    u13_err(con, "head", D3_VFS_ERR_IO);
                    refused = true;
                    break;
                }
                let real =
                    core::cmp::min(n, flen - consumed) as usize;
                for &b in &buf[..real] {
                    if b == b'\n' {
                        if shown < want {
                            grep_row(con, &lbuf[..llen], ltrunc);
                            shown += 1;
                        }
                        llen = 0;
                        ltrunc = false;
                    } else if llen < GREP_LINE_MAX {
                        lbuf[llen] = b;
                        llen += 1;
                    } else {
                        ltrunc = true;
                    }
                }
                consumed += real as u64;
            }
            Err(code) => {
                print(" refused\n");
                u13_err(con, "head", code);
                refused = true;
                break;
            }
        }
    }
    if !refused {
        // The file's unterminated tail row still counts once every
        // byte is read; a bound-cut partial prints too and `+? more`
        // names the tail it couldn't reach.
        if llen > 0 && shown < want {
            grep_row(con, &lbuf[..llen], ltrunc);
            shown += 1;
        }
        let more = (consumed < flen) as u64;
        if more == 1 {
            con_line(con, "+? more");
        }
        print(" lines=");
        print_dec(shown);
        print(" more=");
        print_dec(more);
        print("\n");
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

/// `wc <name>` — line/word/byte counts over `WC_MAX_BYTES`-bounded
/// `vfs_read_bulk` windows: exact while the file fits the bound,
/// `+? more` names the unread tail past it (never a silent short
/// count). Line count is the newline count; a word is a
/// non-whitespace run tracked across window edges.
#[inline(never)]
fn cmd_wc(con: u64, arg: Option<&str>) {
    // U21: an absent `<name>` reads `PIPE_IN` when armed —
    // `wc`/flagged `wc` both take the staged rows; an explicit
    // name always wins over the pipe (file-arg-beats-stdin).
    let arg = arg.unwrap_or("").trim();
    // U16: the POSIX `-l|-w|-c` selection flags — absent means all
    // three (the U14 default, kept verbatim). Flag characters are
    // bounded to the wire alphabet; anything else is the usage arm.
    let mut want_l = false;
    let mut want_w = false;
    let mut want_c = false;
    let mut name = arg;
    if let Some(rest) = arg.strip_prefix('-') {
        let end = rest.find(' ').unwrap_or(rest.len());
        let (flags, tail) = rest.split_at(end);
        if flags.is_empty()
            || !flags.bytes().all(|b| matches!(b, b'l' | b'w' | b'c'))
        {
            refuse_line(con, "usage: wc [-lwc] <name>");
            return;
        }
        for b in flags.bytes() {
            want_l |= b == b'l';
            want_w |= b == b'w';
            want_c |= b == b'c';
        }
        name = tail.trim_start();
    }
    let pipe = if name.is_empty() { pipe_in() } else { None };
    if name.is_empty() && pipe.is_none() {
        refuse_line(con, "usage: wc [-lwc] <name>");
        return;
    }
    if !name.is_empty() && (name.contains(' ') || name.starts_with('-')) {
        refuse_line(con, "usage: wc [-lwc] <name>");
        return;
    }
    if !(want_l || want_w || want_c) {
        want_l = true;
        want_w = true;
        want_c = true;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if !name.is_empty() {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "wc: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = fs_open(svc) else {
            con_write(con, b"wc: ");
            con_write(con, svc.as_bytes());
            refuse_line(con, " not registered");
            return;
        };
        ep = ep_;
        print("[SHELL] wc name=");
        print(path);
        let (flen_, ty) = match fs_stat_typed(ep, path) {
            Ok(pair) => pair,
            Err(w) => {
                print(" refused\n");
                u13_err(con, "wc", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        if ty == veridian_shared::d3_contract::D3_VFS_TYPE_DIR {
            print(" is-dir\n");
            refuse_line(con, "wc: is-dir");
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            return;
        }
        fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u13_err(con, "wc", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] wc name=-\n");
    }
    let mut buf = [0u8; VFS_READ_WINDOW as usize];
    let mut lines = 0u64;
    let mut words = 0u64;
    let mut in_word = false;
    let mut consumed = 0u64;
    let mut refused = false;
    while consumed < flen && consumed < WC_MAX_BYTES {
        let n_want = core::cmp::min(VFS_READ_WINDOW, flen - consumed)
            .min(WC_MAX_BYTES - consumed);
        // U21 pipe leg: the staged rows fill the same bounded
        // window — no fs door opens (R-U-4 read-side only).
        let got: Result<u64, u64> = match pipe {
            Some(pb) => {
                buf[..n_want as usize].copy_from_slice(
                    &pb[consumed as usize..(consumed + n_want) as usize],
                );
                Ok(n_want)
            }
            None => userland_rt::vfs_read_bulk(ep, fd, n_want, &mut buf),
        };
        match got {
            Ok(n) => {
                // a-urt-corr/F-URT-1-1: a folded short Ok — the
                // sentinel-shaped content word or lapsed NEXT
                // (`n < n_want`, the got==0 fold included) — is the
                // wire's io class, never a silent hole mid-file.
                // Same arm fs_copy/grep carry.
                if n < n_want {
                    print(" refused\n");
                    u13_err(con, "wc", D3_VFS_ERR_IO);
                    refused = true;
                    break;
                }
                let real =
                    core::cmp::min(n, flen - consumed) as usize;
                for &b in &buf[..real] {
                    if b == b'\n' {
                        lines += 1;
                    }
                    if matches!(
                        b,
                        b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c
                    ) {
                        in_word = false;
                    } else if !in_word {
                        in_word = true;
                        words += 1;
                    }
                }
                consumed += real as u64;
            }
            Err(code) => {
                print(" refused\n");
                u13_err(con, "wc", code);
                refused = true;
                break;
            }
        }
    }
    if !refused {
        let more = (consumed < flen) as u64;
        con_write(con, b"wc:");
        if want_l {
            con_write(con, b" ");
            print_dec_sid(con, lines as u32);
        }
        if want_w {
            con_write(con, b" ");
            print_dec_sid(con, words as u32);
        }
        if want_c {
            con_write(con, b" ");
            print_dec_sid(con, consumed as u32);
        }
        con_write(con, b" ");
        // The pipe leg's source is the staged buffer — `-` is the
        // POSIX stdin display name.
        con_write(con, if name.is_empty() { b"-".as_slice() } else { name.as_bytes() });
        if more == 1 {
            con_write(con, b" +? more");
        }
        con_write(con, b"\r\n");
        print(" l=");
        print_dec(lines);
        print(" w=");
        print_dec(words);
        print(" b=");
        print_dec(consumed);
        print(" more=");
        print_dec(more);
        print("\n");
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

/// `stat <name>` — STAT on the routed namespace via the typed arm —
/// `not-found` is a real tag, never the `err err` squash.
fn cmd_stat(con: u64, name: Option<&str>) {
    let Some(name) = name else {
        refuse_line(con, "usage: stat <name>");
        return;
    };
    let (svc, path) = resolve_ns(name);
    if path.len() > VFS_NAME_CAP || path.is_empty() {
        refuse_line(con, "stat: name exceeds the 32-byte wire bound");
        return;
    }
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"stat: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    match fs_stat_typed(ep, path) {
        Ok((len, _)) => {
            con_write(con, name.as_bytes());
            con_write(con, b" - ");
            print_dec_sid(con, len as u32);
            con_line(con, " bytes type=file");
            print("[SHELL] stat name=");
            print(name);
            print(" bytes=");
            print_dec(len);
            print("\n");
        }
        Err(w) => fs_err_show(con, "stat", w),
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
}

/// `tail [-n N] <name>` — the last `N` lines of the routed file
/// (default `TAIL_LINES`=10, `-n` bound `HEADTAIL_MAX`=64). The
/// STAT'd `flen` arms the coverage window — only the file's last
/// `TAIL_MAX_BYTES` bytes stream forward through a fixed ring of `N`
/// staged lines, so a huge file never slurps (the A-G1-1 class stays
/// closed); `-? earlier` names the coverage cut honestly. A provider
/// that refuses STAT drops to the can't-know leg — the old arm
/// verbatim: one end-window pull at `usize::MAX`, every sentinel
/// undecidable, `+? more` the honest tail marker.
#[inline(never)]
fn cmd_tail(con: u64, arg: Option<&str>) {
    // U21: an absent `<name>` reads `PIPE_IN` when armed; an
    // explicit name always wins (file-arg-beats-stdin).
    let arg = arg.unwrap_or("").trim();
    // `-n N` / `-nN` / `-n=N` — the `head` parse shape verbatim; the
    // operand bound-checks before any door opens.
    let mut want = TAIL_LINES;
    let mut name = arg;
    if let Some(rest) = arg.strip_prefix("-n") {
        let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
        let end = rest.find(' ').unwrap_or(rest.len());
        let (num, tail) = rest.split_at(end);
        let Ok(n) = num.parse::<u64>() else {
            refuse_line(con, "usage: tail [-n N] <name>");
            return;
        };
        if n == 0 || n > HEADTAIL_MAX {
            refuse_line(con, "tail: n exceeds the 64-line bound");
            return;
        }
        want = n;
        name = tail.trim_start();
    } else if arg.starts_with('-') {
        refuse_line(con, "usage: tail [-n N] <name>");
        return;
    }
    let pipe = if name.is_empty() { pipe_in() } else { None };
    if name.is_empty() && pipe.is_none() {
        refuse_line(con, "usage: tail [-n N] <name>");
        return;
    }
    if !name.is_empty() && name.contains(' ') {
        refuse_line(con, "usage: tail [-n N] <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    // STAT arms `flen`; a STAT refusal is the can't-know leg (the
    // pre-U12 alphabet — the old tail arm's `None` verbatim). The
    // U21 pipe leg always knows its length — `Some(len)` arms the
    // coverage math and `start` degenerates to 0
    // (PIPE_MAX < TAIL_MAX_BYTES), so `earlier` never asserts and
    // the SEEK probe below is never reached.
    let flen: Option<u64>;
    if !name.is_empty() {
        let (svc, path) = resolve_ns(name);
        if path.len() > VFS_NAME_CAP || path.is_empty() {
            refuse_line(con, "tail: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = fs_open(svc) else {
            con_write(con, b"tail: ");
            con_write(con, svc.as_bytes());
            refuse_line(con, " not registered");
            return;
        };
        ep = ep_;
        print("[SHELL] tail name=");
        print(path);
        fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u16_err(con, "tail", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        flen = match fs_stat_typed(ep, path) {
            Ok((len, ty)) => {
                if ty == D3_VFS_TYPE_DIR {
                    print(" is-dir\n");
                    refuse_line(con, "tail: is-dir");
                    vfs_bye(ep, Some(fd));
                    let _ = cnode_revoke(ep);
                    print("[SHELL] vfs epoch released\n");
                    return;
                }
                Some(len)
            }
            Err(_) => None,
        };
    } else {
        flen = Some(pipe.unwrap().len() as u64);
        print("[SHELL] tail name=- n=");
        print_dec(want);
        print("\n");
    }
    let start = match flen {
        Some(flen) => flen.saturating_sub(TAIL_MAX_BYTES),
        None => 0,
    };
    let earlier = start != 0;
    // A coverage cut can land mid-line: the byte just before `start`
    // proves whether the first covered row is whole — a fragment
    // drops (the `-? earlier` marker already said it honestly).
    let mut skip_first = false;
    if earlier {
        skip_first = match fs_seek(ep, fd, D3_VFS_SEEK_SET, start as i64 - 1)
        {
            Ok(_) => {
                let mut probe = [0u8; 8];
                match userland_rt::vfs_read_bulk(ep, fd, 1, &mut probe) {
                    Ok(_) => probe[0] != b'\n',
                    Err(_) => true,
                }
            }
            Err(_) => true,
        };
    }
    let ring = unsafe { &mut *(&raw mut TAIL_RING) };
    let rlens = unsafe { &mut *(&raw mut TAIL_RING_LENS) };
    let rtrunc = unsafe { &mut *(&raw mut TAIL_RING_TRUNC) };
    let lbuf = unsafe { &mut *(&raw mut TAIL_LBUF) };
    let slots = want as usize;
    let mut head = 0usize;
    let mut filled = 0usize;
    let mut llen = 0usize;
    let mut ltrunc = false;
    let mut skip_pending = skip_first;
    let mut refused = false;
    let mut off = start;
    if let Some(pb) = pipe {
        // U21 pipe leg: the staged rows feed the same ring — `start`
        // is always 0 (PIPE_MAX < TAIL_MAX_BYTES) so every byte is
        // covered; `skip_pending` stays false (`earlier` can't
        // assert). No fs door opens, no epoch binds (R-U-4).
        for &b in pb {
            if b == b'\n' {
                if skip_pending {
                    skip_pending = false;
                } else {
                    tail_ring_push(
                        ring, rlens, rtrunc, slots, &mut head,
                        &mut filled, &lbuf[..llen], ltrunc,
                    );
                }
                llen = 0;
                ltrunc = false;
            } else if llen < TAIL_LINE_LEN {
                lbuf[llen] = b;
                llen += 1;
            } else {
                ltrunc = true;
            }
        }
    } else {
        loop {
        let (w, pull_want) = match flen {
            Some(flen) => {
                let w = core::cmp::min(
                    VFS_READ_WINDOW,
                    flen.saturating_sub(off),
                );
                if w == 0 {
                    break;
                }
                (w, w.div_ceil(8) as usize)
            }
            // Can't-know leg: one end window, every sentinel
            // undecidable — `usize::MAX` arms the pull's bound.
            None => (VFS_READ_WINDOW, usize::MAX),
        };
        // Position the cursor: the armed leg seeks the coverage start
        // once then windows walk it forward; the can't-know leg
        // repositions end-minus-one-window (the old arm verbatim).
        let seek = if pull_want == usize::MAX {
            fs_seek(ep, fd, D3_VFS_SEEK_END, -(VFS_READ_WINDOW as i64))
        } else if off == start {
            fs_seek(ep, fd, D3_VFS_SEEK_SET, off as i64)
        } else {
            Ok(off)
        };
        if let Err(sw) = seek {
            fs_err_show(con, "tail", sw);
            refused = true;
            break;
        }
        let r = call_words(ep, &[D3_VFS_READ, fd, w, 0, 0, 0, 0, 0]);
        if r != D3_OP_CHUNK {
            fs_arm_err(con, "tail", r);
            refused = true;
            break;
        }
        match pull_bounded(
            || next_word(ep),
            pull_want,
            d3_pull_word,
            |i, word| {
                let bs = word.to_le_bytes();
                for j in 0..8usize {
                    // The request's byte bound trims the armed
                    // window's pad words; the can't-know leg's `w`
                    // is a full window so nothing pads.
                    if (i * 8 + j) as u64 >= w {
                        break;
                    }
                    let b = bs[j];
                    if b == b'\n' {
                        if skip_pending {
                            skip_pending = false;
                        } else {
                            tail_ring_push(
                                ring, rlens, rtrunc, slots, &mut head,
                                &mut filled, &lbuf[..llen], ltrunc,
                            );
                        }
                        llen = 0;
                        ltrunc = false;
                    } else if llen < TAIL_LINE_LEN {
                        lbuf[llen] = b;
                        llen += 1;
                    } else {
                        ltrunc = true;
                    }
                }
            },
        ) {
            PullDrain::Done { tail: term, .. } => {
                if term != D3_OP_DONE {
                    fs_err_show(con, "tail", term);
                    refused = true;
                }
            }
            PullDrain::Ambiguous { got, .. } if pull_want == usize::MAX => {
                // Can't-know arm — undecidable sentinel: the honest
                // `+? more` tail.
                if got != 0 {
                    let _ = con_write(con, b"+? more\r\n");
                }
            }
            PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
                refuse_line(con, "tail: refused wire-ambiguity");
                print("[SHELL] tail refused wire-ambiguity\n");
                refused = true;
            }
            PullDrain::Lapsed { .. } => {
                u16_err(con, "tail", D3_VFS_ERR_IO);
                refused = true;
            }
        }
        if pull_want == usize::MAX {
            break; // can't-know is the one window
        }
        off += w;
        }
    }
    if !refused {
        // The file's unterminated tail row counts (the `wc`/`head`
        // convention); the coverage-start fragment never does.
        if (llen > 0 || ltrunc) && !skip_pending {
            tail_ring_push(
                ring, rlens, rtrunc, slots, &mut head,
                &mut filled, &lbuf[..llen], ltrunc,
            );
        }
        if earlier {
            con_line(con, "-? earlier");
        }
        let mut idx = (head + slots - filled) % slots;
        for _ in 0..filled {
            grep_row(con, &ring[idx][..rlens[idx] as usize], rtrunc[idx]);
            idx = (idx + 1) % slots;
        }
        print(" lines=");
        print_dec(filled as u64);
        print(" earlier=");
        print_dec(earlier as u64);
        print("\n");
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

// ─── U15: sort / uniq / du / find / df — wave-3 file utilities ────
// (A-U15-FILEOPS): the third client-side utility wave — every verb
// runs on the D3 ops the shell already carries (OPEN/STAT/READ_BULK/
// LS on a per-command epoch), zero wire changes: `D3_VFS_READ_BULK`
// =0x4A stays the band's top op. Both providers are flat namespaces —
// LS enumerates the provider root (no path operand) and every dirent
// the wire emits today is TYPE_FILE — so `du`/`find` walk the root
// listing; the depth bounds gate path-component depth on the operand
// plus the DIR arm, and the honest `+dir`/`dir-unsupported` verdicts
// name what a subdir-capable provider would deliver instead of a
// silent 0-byte fold.

/// `sort`/`uniq` line-grammar bound — lines per file; larger is the
/// typed `too-large` refusal, never a silent truncation.
const SORT_LINE_MAX: usize = 512;
/// `sort`/`uniq` line-grammar bound — bytes per line.
const SORT_LINE_LEN: usize = 128;
/// The sorted-line stage — `SORT_LINE_MAX × SORT_LINE_LEN` in .bss:
/// the spec bounds size it, so every in-bounds file's lines fit and
/// sort in place. +16 PT_LOAD pages on the shell's ~34-page staged
/// demand — ~50 < the 60-slot window.
static mut SORT_LINES: [[u8; SORT_LINE_LEN]; SORT_LINE_MAX] =
    [[0; SORT_LINE_LEN]; SORT_LINE_MAX];
/// Per-slot line lengths — a line may legitimately hold NUL bytes,
/// so the staged length (not a NUL scan) decides each line's extent.
static mut SORT_LENS: [u16; SORT_LINE_MAX] = [0; SORT_LINE_MAX];
/// `du` subtree bound — recursion depth. The flat wire emits no DIR
/// row today, so the bound gates the operand's path-component depth
/// (a `a/b/c/…` name) — a step past it is `refused depth-overflow`,
/// never a silent fold, the same honesty a DIR-descend arm owes.
const DU_DEPTH_MAX: u64 = 8;
/// `du` subtree bound — dirent rows walked before
/// `refused entries-overflow`.
const DU_ENTRIES_MAX: u64 = 256;
/// `find` subtree bound — same depth discipline as `du`.
const FIND_DEPTH_MAX: u64 = 8;
/// `find` printed-hit bound — the remainder names itself `+? more`.
const FIND_HITS_MAX: u64 = 64;
/// `find` operand bound — a longer substring can't match any
/// ≤32-byte wire name.
const FIND_PAT_MAX: usize = 32;
/// tmpfs's declared slot geometry for `df` — the wire exposes no
/// capacity op, so `df` reports the provider's own in-repo constants
/// (tmpfs/src/main.rs: `TMPFS_MAX_FILES`=8, `TMPFS_ARENA_BYTES`=
/// 64KiB — the `mounts` line's "64KiB, 8x8KiB" source) and marks the
/// blk provider's capacity not-applicable (ro image).
const DF_TMPFS_SLOTS: u64 = 8;
/// The tmpfs arena in bytes — `TMPFS_ARENA_BYTES` verbatim.
const DF_TMPFS_ARENA: u64 = 64 * 1024;

/// The U15-class typed-refusal helper — `u13_err`'s exact shape
/// (sidecar-greppable `verb: err <tag>` plus the COM1 bookkeeping
/// line) under the wave's own name.
#[inline(never)]
fn u15_err(con: u64, verb: &str, code: u64) {
    fail();
    let tag = fs_err_tag(code);
    con_write(con, verb.as_bytes());
    con_write(con, b": err ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// The line-scan verdict — `sort`/`uniq` share it. `lines` counts
/// newline-terminated plus trailing unterminated lines in the file.
enum LineScan {
    Done { lines: usize },
    /// Hit `SORT_LINE_MAX`/`SORT_LINE_LEN` — refusal, not truncation.
    TooLarge { lines: usize },
    Err { code: u64 },
}

/// Read `flen` bytes in `D3_BULK_MAX` windows armed by the remaining
/// span (the grep/copy `want` idiom — never an unbounded drain) and
/// deliver each line to `on_line`. The bounds check BEFORE the
/// delivery — the 513th line or the 129th byte is `TooLarge`, never
/// silently dropped. Stays under the spec's `n < want → io` shape.
#[inline(never)]
fn scan_lines(ep: u64, fd: u64, flen: u64, on_line: &mut dyn FnMut(&[u8])) -> LineScan {
    let mut scanned: u64 = 0;
    let mut lines: usize = 0;
    let mut llen: usize = 0;
    let mut lbuf = [0u8; SORT_LINE_LEN];
    let mut buf = [0u8; D3_BULK_MAX];
    while scanned < flen {
        let want = core::cmp::min(D3_BULK_MAX as u64, flen - scanned);
        let n = match userland_rt::vfs_read_bulk(ep, fd, want, &mut buf) {
            Ok(n) => n,
            Err(code) => return LineScan::Err { code },
        };
        if n < want {
            return LineScan::Err { code: D3_VFS_ERR_IO };
        }
        scanned += want;
        for &b in &buf[..want as usize] {
            if b == b'\n' {
                lines += 1;
                if lines > SORT_LINE_MAX {
                    return LineScan::TooLarge { lines };
                }
                on_line(&lbuf[..llen]);
                llen = 0;
            } else {
                if llen >= SORT_LINE_LEN {
                    return LineScan::TooLarge { lines };
                }
                lbuf[llen] = b;
                llen += 1;
            }
        }
    }
    // A last line without a trailing newline still counts.
    if llen > 0 {
        lines += 1;
        if lines > SORT_LINE_MAX {
            return LineScan::TooLarge { lines };
        }
        on_line(&lbuf[..llen]);
    }
    LineScan::Done { lines }
}

/// Lexicographic byte order for two staged lines (prefix compare,
/// then shorter < longer — the `sort` ordering).
fn line_lt(a: &[u8], b: &[u8]) -> bool {
    let n = core::cmp::min(a.len(), b.len());
    for i in 0..n {
        if a[i] != b[i] {
            return a[i] < b[i];
        }
    }
    a.len() < b.len()
}

/// `sort <name>` — stage every line (bounded), insertion-sort in
/// place in `SORT_LINES` (no sort crate — 512 lines is a fine
/// insertion-sort size), print. Over the line bounds is the typed
/// `too-large` refusal; the epoch shape is cat/grep's.
#[inline(never)]
fn cmd_sort(con: u64, arg: Option<&str>) {
    // U21: an absent `<name>` reads `PIPE_IN` when armed; an
    // explicit name always wins (file-arg-beats-stdin).
    let name = arg.map(|a| a.trim());
    if let Some(n) = name {
        if n.is_empty() {
            refuse_line(con, "usage: sort <name>");
            return;
        }
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: sort <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.len() > VFS_NAME_CAP || path.is_empty() {
            refuse_line(con, "sort: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = fs_open(svc) else {
            con_write(con, b"sort: ");
            con_write(con, svc.as_bytes());
            refuse_line(con, " not registered");
            print("[SHELL] sort refused svc-missing\n");
            return;
        };
        ep = ep_;
        print("[SHELL] ");
        print(svc);
        print(" epoch bound\n");
        print("[SHELL] sort name=");
        print(name);
        fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u15_err(con, "sort", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        flen = match fs_stat_typed(ep, path) {
            Ok((flen, _)) => flen,
            Err(w) => {
                print(" refused\n");
                u15_err(con, "sort", d3_vfs_err_code(w));
                vfs_bye(ep, Some(fd));
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] sort name=-\n");
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let mut count: usize = 0;
    // The staged-line consumer is shared: the wire's `scan_lines`
    // and the pipe's pure-RAM `u21_pipe_lines` both walk lines into
    // the same `SORT_LINES` stage under `SORT_LINE_MAX`/`SORT_LINE_LEN`.
    let mut on_line = |line: &[u8]| {
        lens[count] = line.len() as u16;
        stage[count][..line.len()].copy_from_slice(line);
        count += 1;
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, SORT_LINE_MAX, &mut on_line),
        None => scan_lines(ep, fd, flen, &mut on_line),
    };
    match verdict {
        LineScan::Done { lines } => {
            // Sort the index row, not the 128-B slots — a u16 swap is
            // far cheaper than a row move on every inversion.
            let mut order = [0u16; SORT_LINE_MAX];
            for (i, o) in order.iter_mut().enumerate() {
                *o = i as u16;
            }
            for i in 1..count {
                let mut j = i;
                while j > 0
                    && line_lt(
                        &stage[order[j] as usize][..lens[order[j] as usize] as usize],
                        &stage[order[j - 1] as usize][..lens[order[j - 1] as usize] as usize],
                    )
                {
                    order.swap(j, j - 1);
                    j -= 1;
                }
            }
            for &o in &order[..count] {
                con_write_utf8(con, &stage[o as usize][..lens[o as usize] as usize]);
                con_write(con, b"\r\n");
            }
            print(" lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "sort: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u15_err(con, "sort", code);
        }
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

/// `uniq <name>` — collapse ADJACENT duplicate lines (POSIX `uniq`,
/// not `sort|uniq` — non-adjacent repeats stay, the help row
/// documents the adjacency). Same staged-line bounds as `sort`;
/// prints each surviving line as it scans — nothing is buffered.
#[inline(never)]
fn cmd_uniq(con: u64, arg: Option<&str>) {
    // U21: an absent `<name>` reads `PIPE_IN` when armed; an
    // explicit name always wins (file-arg-beats-stdin).
    let name = arg.map(|a| a.trim());
    if let Some(n) = name {
        if n.is_empty() {
            refuse_line(con, "usage: uniq <name>");
            return;
        }
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: uniq <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.len() > VFS_NAME_CAP || path.is_empty() {
            refuse_line(con, "uniq: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = fs_open(svc) else {
            con_write(con, b"uniq: ");
            con_write(con, svc.as_bytes());
            refuse_line(con, " not registered");
            print("[SHELL] uniq refused svc-missing\n");
            return;
        };
        ep = ep_;
        print("[SHELL] ");
        print(svc);
        print(" epoch bound\n");
        print("[SHELL] uniq name=");
        print(name);
        fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u15_err(con, "uniq", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
        flen = match fs_stat_typed(ep, path) {
            Ok((flen, _)) => flen,
            Err(w) => {
                print(" refused\n");
                u15_err(con, "uniq", d3_vfs_err_code(w));
                vfs_bye(ep, Some(fd));
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        };
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] uniq name=-\n");
    }
    let mut prev = [0u8; SORT_LINE_LEN];
    let mut plen: usize = 0;
    let mut have_prev = false;
    let mut emitted: u64 = 0;
    // The staged-line consumer is shared — the pipe's pure-RAM
    // `u21_pipe_lines` walks the same lines the wire's `scan_lines`
    // does (adjacent-dedup still emits as it scans).
    let mut on_line = |line: &[u8]| {
        if have_prev && line == &prev[..plen] {
            return;
        }
        con_write_utf8(con, line);
        con_write(con, b"\r\n");
        emitted += 1;
        prev[..line.len()].copy_from_slice(line);
        plen = line.len();
        have_prev = true;
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, SORT_LINE_MAX, &mut on_line),
        None => scan_lines(ep, fd, flen, &mut on_line),
    };
    match verdict {
        LineScan::Done { lines } => {
            print(" lines=");
            print_dec(lines as u64);
            print(" out=");
            print_dec(emitted);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "uniq: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u15_err(con, "uniq", code);
        }
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

/// The shared LS-drain verdict for `du`/`find`/`df` — the can't-know
/// arm means a row-boundary terminator is `Ambiguous` (the honest
/// `  +? more` tail), so `Partial` is the normal end on this wire;
/// `Clean` covers a future armed-length LS.
enum LsDrain {
    Clean,
    Partial,
    Refused,
}

/// LS via `pull_bounded`'s can't-know arm (`usize::MAX`) — `fs_ls`'s
/// exact verdict mapping: completed 6-word dirent rows
/// `[name0..3, byte_len, type]` go to `on_row`, a boundary sentinel
/// prints `  +? more` (undeliverable-or-done, never a silent fold),
/// a mid-row sentinel or overrun is the typed
/// `refused wire-ambiguity`, a lapsed NEXT is `err io`, a non-CHUNK
/// arm reply rides `fs_arm_err` at the caller. `rows_max` bounds the
/// walk — overflow is `refused entries-overflow`, not truncation.
#[inline(never)]
fn ls_drain(
    con: u64,
    ep: u64,
    verb: &str,
    rows_max: u64,
    on_row: &mut dyn FnMut(&[u8; 32], usize, u64, u64),
) -> LsDrain {
    let mut row = [0u64; D3_VFS_DIRENT_WORDS];
    let mut rows = 0u64;
    let mut overflow = false;
    let drain = pull_bounded(
        || next_word(ep),
        usize::MAX,
        d3_pull_word,
        |i, w| {
            row[i % D3_VFS_DIRENT_WORDS] = w;
            if i % D3_VFS_DIRENT_WORDS == D3_VFS_DIRENT_WORDS - 1 {
                rows += 1;
                if rows > rows_max {
                    overflow = true;
                    return;
                }
                let mut nameb = [0u8; 32];
                for j in 0..4 {
                    nameb[j * 8..j * 8 + 8].copy_from_slice(&row[j].to_le_bytes());
                }
                let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
                on_row(&nameb, nlen, row[4], row[5]);
            }
        },
    );
    if overflow {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": refused entries-overflow");
        print("[SHELL] ");
        print(verb);
        print(" refused entries-overflow rows=");
        print_dec(rows);
        print("\n");
        return LsDrain::Refused;
    }
    match drain {
        PullDrain::Done { .. } => LsDrain::Clean,
        PullDrain::Ambiguous { got, word } if got % D3_VFS_DIRENT_WORDS == 0 => {
            // F-L1-LSMORE-1: a boundary sentinel is normally the
            // provider's own `D3_OP_DONE`, but a row's first word can
            // equal it (a file named `5`). The contract makes an idle
            // NEXT always answer DONE, so one probe NEXT decides:
            // DONE again = the listing really ended (no false tail on
            // every clean listing); a data word = a real row we could
            // not decode, where the marker stays honest.
            if word == D3_OP_DONE && next_word(ep) == D3_OP_DONE {
                LsDrain::Clean
            } else {
                con_line(con, "  +? more");
                LsDrain::Partial
            }
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            con_write(con, verb.as_bytes());
            refuse_line(con, ": refused wire-ambiguity");
            print("[SHELL] ");
            print(verb);
            print(" refused wire-ambiguity\n");
            LsDrain::Refused
        }
        PullDrain::Lapsed { .. } => {
            u15_err(con, verb, D3_VFS_ERR_IO);
            LsDrain::Refused
        }
    }
}

/// STAT keeping BOTH reply words — `fs_stat_typed`'s twin for
/// callers that route on type (`du`/`find`'s DIR operand arm):
/// `(len, type)` or the raw ERR word, pull drained to DONE.
#[inline(never)]
fn fs_stat_pair(ep: u64, name: &str) -> Result<(u64, u64), u64> {
    let mut w = [0u64; 8];
    w[0] = D3_VFS_STAT;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let r = call_words(ep, &w);
    if fs_is_err(r) {
        return Err(r);
    }
    if r != D3_OP_CHUNK {
        return Err(D3_OP_ERR);
    }
    let len = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
    let ty = call_words(ep, &[D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]);
    // Drain to DONE so the pull disarms before the next op —
    // corr/shell-surface-r1 (F-SS-7): one NEXT per staged word, not
    // a fixed count: an over-delivering provider's extra words
    // drain too (the staged window is finite, so the loop is
    // bounded by construction); DONE/ERR/lapse ends it like
    // `pull_bounded`'s word classes.
    loop {
        match d3_pull_word(next_word(ep)) {
            PullWord::Data => {}
            PullWord::Sentinel | PullWord::Lapsed => break,
        }
    }
    if fs_is_err(len) {
        Err(len)
    } else if fs_is_err(ty) {
        // a-urt-corr/A-URT-1-3: the type word takes the same
        // err-shape check the length word gets — a sentinel/lapse
        // word can't ride through as a valid type.
        Err(ty)
    } else {
        Ok((len, ty))
    }
}

/// Path-component depth of an operand — the `du`/`find` recursion
/// bound's wire-legible form: `a/b/c` is depth 3, so a flat provider
/// still earns the honest `refused depth-overflow` on deep operands.
fn path_depth(path: &str) -> u64 {
    if path.is_empty() {
        return 0;
    }
    1 + path.bytes().filter(|&b| b == b'/').count() as u64
}

/// Substring match for `find`'s name operand — a windowed compare
/// over the ≤32-byte wire name (the pattern is `FIND_PAT_MAX`-gated
/// before the walk).
fn name_contains(name: &[u8], pat: &[u8]) -> bool {
    if pat.is_empty() {
        return true;
    }
    if pat.len() > name.len() {
        return false;
    }
    name.windows(pat.len()).any(|w| w == pat)
}

/// `du`'s one-provider walk — rows tally bytes under
/// `DU_ENTRIES_MAX`; DIR rows print `  +dir <name>` and stay out of
/// the byte total (a flat wire can't descend — the marker names the
/// subtree rather than folding 0). `-a` prints each file's own line.
#[inline(never)]
fn du_ns(con: u64, svc: &str, tag: &str, all: bool) -> bool {
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"du: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return false;
    };
    let r = call_words(ep, &[D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != D3_OP_CHUNK {
        fs_arm_err(con, "du", r);
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return false;
    }
    let mut files = 0u64;
    let mut dirs = 0u64;
    let mut total = 0u64;
    let d = ls_drain(con, ep, "du", DU_ENTRIES_MAX, &mut |name, nlen, blen, ty| {
        if ty == D3_VFS_TYPE_DIR {
            dirs += 1;
            con_write(con, b"  +dir ");
            con_write(con, &name[..nlen]);
            con_write(con, b"\r\n");
            return;
        }
        files += 1;
        total += blen;
        if all {
            con_write(con, b"  ");
            con_write(con, &name[..nlen]);
            con_write(con, b" ");
            print_dec_sid(con, blen as u32);
            con_write(con, b"\r\n");
        }
    });
    if let LsDrain::Refused = d {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return false;
    }
    con_write(con, b"du ");
    con_write(con, tag.as_bytes());
    con_write(con, b" ");
    print_dec_sid(con, total as u32);
    con_write(con, b"\r\n");
    print("[SHELL] du tag=");
    print(tag);
    print(" bytes=");
    print_dec(total);
    print(" files=");
    print_dec(files);
    print(" dirs=");
    print_dec(dirs);
    print("\n");
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    true
}

/// `du [-a] [path]` — a file names its STAT'd byte length, a DIR
/// operand is `du: dir-unsupported` (the wire can't descend), a
/// `tmp:`/`blk:` provider names its root listing under the entries
/// bound, a bare `du` reports both providers, and a path deeper
/// than `DU_DEPTH_MAX` is `refused depth-overflow`.
#[inline(never)]
fn cmd_du(con: u64, arg: Option<&str>) {
    let mut a = arg.unwrap_or("").trim();
    let mut all = false;
    if let Some(rest) = a.strip_prefix("-a") {
        if rest.is_empty() || rest.starts_with(' ') {
            all = true;
            a = rest.trim();
        }
    }
    if a.is_empty() {
        print("[SHELL] du bare all=");
        print_dec(all as u64);
        print("\n");
        let _ = du_ns(con, "vfs", "vfs", all);
        let _ = du_ns(con, "tmpfs", "tmpfs", all);
        return;
    }
    if path_depth(a) > DU_DEPTH_MAX {
        refuse_line(con, "du: refused depth-overflow");
        print("[SHELL] du refused depth-overflow path=");
        print(a);
        print("\n");
        return;
    }
    match a {
        "tmp:" => {
            let _ = du_ns(con, "tmpfs", "tmp:", all);
        }
        "blk:" => {
            let _ = du_ns(con, "vfs", "blk:", all);
        }
        _ => {
            let (svc, path) = resolve_ns(a);
            if path.len() > VFS_NAME_CAP {
                refuse_line(con, "du: name exceeds the 32-byte wire bound");
                return;
            }
            let Some(ep) = fs_open(svc) else {
                con_write(con, b"du: ");
                con_write(con, svc.as_bytes());
                refuse_line(con, " not registered");
                print("[SHELL] du refused svc-missing\n");
                return;
            };
            print("[SHELL] ");
            print(svc);
            print(" epoch bound\n");
            print("[SHELL] du path=");
            print(a);
            match fs_stat_pair(ep, path) {
                Ok((len, ty)) => {
                    if ty == D3_VFS_TYPE_DIR {
                        refuse_line(con, "du: dir-unsupported");
                        print(" verdict=dir-unsupported\n");
                    } else {
                        con_write(con, b"du ");
                        con_write(con, a.as_bytes());
                        con_write(con, b" ");
                        print_dec_sid(con, len as u32);
                        con_write(con, b"\r\n");
                        print(" bytes=");
                        print_dec(len);
                        print("\n");
                    }
                }
                Err(w) => {
                    print(" refused\n");
                    u15_err(con, "du", d3_vfs_err_code(w));
                }
            }
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
        }
    }
}

/// `find`'s one-provider walk — name-substring match over the root
/// listing; DIR rows print `  +dir <name>` (a subdir walk would need
/// the depth the wire doesn't expose). Hits bound at
/// `FIND_HITS_MAX`; the overflow names itself `+? more`.
#[inline(never)]
fn find_ns(con: u64, svc: &str, tag: &str, pat: &[u8], matched: &mut u64, shown: &mut u64) -> bool {
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"find: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return false;
    };
    let r = call_words(ep, &[D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != D3_OP_CHUNK {
        fs_arm_err(con, "find", r);
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return false;
    }
    let d = ls_drain(con, ep, "find", DU_ENTRIES_MAX, &mut |name, nlen, _blen, ty| {
        if ty == D3_VFS_TYPE_DIR {
            con_write(con, b"  +dir ");
            con_write(con, &name[..nlen]);
            con_write(con, b"\r\n");
            return;
        }
        if name_contains(&name[..nlen], pat) {
            *matched += 1;
            if *shown < FIND_HITS_MAX {
                con_write(con, tag.as_bytes());
                con_write(con, &name[..nlen]);
                con_write(con, b"\r\n");
                *shown += 1;
            }
        }
    });
    if let LsDrain::Refused = d {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return false;
    }
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    true
}

/// `find <path> <substr>` — a provider walks its root listing and a
/// file operand STATs then match-checks its own name; both print
/// `ns:`-prefixed hits. `find: no-match` names the zero-hit exit
/// (the can't-know `  +? more` tail may precede it — the walked
/// rows are what matched).
#[inline(never)]
fn cmd_find(con: u64, arg: Option<&str>) {
    let Some((path, pat)) = split_two(arg) else {
        refuse_line(con, "usage: find <path> <substr>");
        return;
    };
    if pat.is_empty() || pat.len() > FIND_PAT_MAX {
        refuse_line(con, "find: pattern exceeds the 32-byte name bound");
        return;
    }
    if path_depth(path) > FIND_DEPTH_MAX {
        refuse_line(con, "find: refused depth-overflow");
        print("[SHELL] find refused depth-overflow path=");
        print(path);
        print("\n");
        return;
    }
    print("[SHELL] find path=");
    print(path);
    print(" pat=");
    print(pat);
    print("\n");
    let mut matched = 0u64;
    let mut shown = 0u64;
    match path {
        "tmp:" => {
            let _ = find_ns(con, "tmpfs", "tmp:", pat.as_bytes(), &mut matched, &mut shown);
        }
        "blk:" => {
            let _ = find_ns(con, "vfs", "blk:", pat.as_bytes(), &mut matched, &mut shown);
        }
        _ => {
            let (svc, name) = resolve_ns(path);
            if name.len() > VFS_NAME_CAP || name.is_empty() {
                refuse_line(con, "find: name exceeds the 32-byte wire bound");
                return;
            }
            let Some(ep) = fs_open(svc) else {
                con_write(con, b"find: ");
                con_write(con, svc.as_bytes());
                refuse_line(con, " not registered");
                print("[SHELL] find refused svc-missing\n");
                return;
            };
            match fs_stat_pair(ep, name) {
                Ok((_len, ty)) => {
                    if ty == D3_VFS_TYPE_DIR {
                        refuse_line(con, "find: dir-unsupported");
                        print("[SHELL] find verdict=dir-unsupported\n");
                    } else if name_contains(name.as_bytes(), pat.as_bytes()) {
                        matched += 1;
                        shown += 1;
                        con_write(con, if svc == "tmpfs" { b"tmp:" } else { b"blk:" });
                        con_write(con, name.as_bytes());
                        con_write(con, b"\r\n");
                    }
                }
                Err(w) => {
                    u15_err(con, "find", d3_vfs_err_code(w));
                    vfs_bye(ep, None);
                    let _ = cnode_revoke(ep);
                    print("[SHELL] vfs epoch released\n");
                    return;
                }
            }
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
        }
    }
    if matched == 0 {
        con_line(con, "find: no-match");
    }
    if matched > shown {
        con_line(con, "+? more");
    }
    print("[SHELL] find hits=");
    print_dec(shown);
    print(" matched=");
    print_dec(matched);
    print("\n");
}

/// `df`'s one-provider report — used slots/bytes are verbatim from
/// the LS walk; capacity is tmpfs's declared geometry
/// (`DF_TMPFS_*`) or the honest `capacity=ro-na` for the read-only
/// image — the wire has no capacity op, so the bound is recorded,
/// never fabricated.
#[inline(never)]
fn df_provider(con: u64, svc: &str, label: &str, slots: u64, arena: u64) {
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"df: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    let r = call_words(ep, &[D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != D3_OP_CHUNK {
        fs_arm_err(con, "df", r);
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return;
    }
    let mut files = 0u64;
    let mut bytes = 0u64;
    let d = ls_drain(con, ep, "df", DU_ENTRIES_MAX, &mut |_name, _nlen, blen, ty| {
        if ty == D3_VFS_TYPE_FILE {
            files += 1;
            bytes += blen;
        }
    });
    if let LsDrain::Refused = d {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return;
    }
    con_write(con, b"df ");
    con_write(con, label.as_bytes());
    if slots > 0 {
        con_write(con, b" slots=");
        print_dec_sid(con, files as u32);
        con_write(con, b"/");
        print_dec_sid(con, slots as u32);
        con_write(con, b" bytes=");
        print_dec_sid(con, bytes as u32);
        con_write(con, b"/");
        print_dec_sid(con, arena as u32);
    } else {
        con_write(con, b" files=");
        print_dec_sid(con, files as u32);
        con_write(con, b" bytes=");
        print_dec_sid(con, bytes as u32);
        con_write(con, b" capacity=ro-na");
    }
    con_write(con, b"\r\n");
    print("[SHELL] df ns=");
    print(svc);
    print(" files=");
    print_dec(files);
    print(" bytes=");
    print_dec(bytes);
    print("\n");
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
}

/// `df [tmp:|blk:]` — tmpfs capacity vs used (declared 8 slots /
/// 64KiB arena) plus the blk provider's used total with the capacity
/// bound honestly named `ro-na`. Bare `df` reports both providers.
#[inline(never)]
fn cmd_df(con: u64, arg: Option<&str>) {
    let a = arg.unwrap_or("").trim();
    print("[SHELL] df arg=");
    print(a);
    print("\n");
    match a {
        "" => {
            df_provider(con, "tmpfs", "tmpfs", DF_TMPFS_SLOTS, DF_TMPFS_ARENA);
            df_provider(con, "vfs", "vfs", 0, 0);
        }
        "tmp:" => {
            df_provider(con, "tmpfs", "tmpfs", DF_TMPFS_SLOTS, DF_TMPFS_ARENA);
        }
        "blk:" => {
            df_provider(con, "vfs", "vfs", 0, 0);
        }
        _ => {
            refuse_line(con, "usage: df [tmp:|blk:]");
        }
    }
}

// ─── U16: tail [-n N] ring / wc [-lwc] / echo >|>> — file-utility
// wave 4 (A-U16-FILEOPS) ─────────────────────────────────────────
// The fourth client-side wave: `tail` upgrades from the one-window
// byte dump to a last-`N` ring over the file's tail end (coverage
// `TAIL_MAX_BYTES`, `-? earlier` names the cut — never a whole-file
// slurp; the STAT-refusing provider keeps the can't-know arm
// verbatim), `wc` learns the `-l|-w|-c` selection flags, and `echo`
// grows the POSIX `>`/`>>` redirect through `u14_write_gate` — `>>`
// open-or-creates and SEEKs END (the `append` shape), `>` CREATEs
// (tmpfs truncates in place — the wire's `>` semantics). Zero wire
// changes: `D3_VFS_READ_BULK` =0x4A stays the band's top op, R-U-4
// tmpfs-only writes hold, and every pull is an armed window.

/// `head`/`tail`'s shared `-n` bound — the verb refuses past it
/// before a door opens (`<verb>: n exceeds the 64-line bound`).
const HEADTAIL_MAX: u64 = 64;
/// `tail`'s default line count when `-n` is absent.
const TAIL_LINES: u64 = 10;
/// `tail`'s coverage bound — 32 `VFS_READ_WINDOW` arms of the file's
/// tail end; a longer file earns `-? earlier`, never a silently
/// miscounted tail (the same bound class `head`/`wc` carry).
const TAIL_MAX_BYTES: u64 = 16384;
/// `echo`'s payload bound — refused before a door opens.
const ECHO_PAYLOAD_MAX: usize = 512;
/// `tail`'s ring slots — one staged line per possible `-n` row.
const TAIL_SLOTS: usize = 64;
/// A staged `tail` line's byte bound — longer earns ` +trunc` (the
/// grep-row convention).
const TAIL_LINE_LEN: usize = 128;

/// `tail`'s last-`N` ring — `TAIL_SLOTS` staged lines of ≤
/// `TAIL_LINE_LEN` bytes: fixed regardless of file length, so the
/// window bound holds at any `-n`.
static mut TAIL_RING: [[u8; TAIL_LINE_LEN]; TAIL_SLOTS] =
    [[0; TAIL_LINE_LEN]; TAIL_SLOTS];
/// Per-slot staged length + the ` +trunc` flag row.
static mut TAIL_RING_LENS: [u16; TAIL_SLOTS] = [0; TAIL_SLOTS];
static mut TAIL_RING_TRUNC: [bool; TAIL_SLOTS] = [false; TAIL_SLOTS];
/// The line currently accumulating (staged into the ring on `\n`).
static mut TAIL_LBUF: [u8; TAIL_LINE_LEN] = [0; TAIL_LINE_LEN];

/// U16's typed refusals — the sibling convention verbatim:
/// `verb: err <tag>` on the console + the COM1 code/tag marker.
#[inline(never)]
fn u16_err(con: u64, verb: &str, code: u64) {
    fail();
    let tag = fs_err_tag(code);
    con_write(con, verb.as_bytes());
    con_write(con, b": err ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// Stage one completed line into `tail`'s last-`N` ring — `slots`
/// is the requested `-n` (≤ `TAIL_SLOTS`); `head` wraps there and
/// `filled` saturates, so the oldest slot is always
/// `(head + slots - filled) % slots`.
#[inline(never)]
fn tail_ring_push(
    ring: &mut [[u8; TAIL_LINE_LEN]; TAIL_SLOTS],
    rlens: &mut [u16; TAIL_SLOTS],
    rtrunc: &mut [bool; TAIL_SLOTS],
    slots: usize,
    head: &mut usize,
    filled: &mut usize,
    line: &[u8],
    trunc: bool,
) {
    let n = core::cmp::min(line.len(), TAIL_LINE_LEN);
    ring[*head][..n].copy_from_slice(&line[..n]);
    rlens[*head] = n as u16;
    rtrunc[*head] = trunc;
    *head = (*head + 1) % slots;
    if *filled < slots {
        *filled += 1;
    }
}

/// `echo <text>` / `echo <text> > tmp:<name>` / `>> tmp:<name>` —
/// the POSIX shape over the wire's write path: bare `echo` prints
/// verbatim, `>` CREATEs (truncate-in-place), `>>` open-or-creates
/// then SEEKs END (`append`'s mechanics). `ECHO_PAYLOAD_MAX`
/// refuses past 512 B before a door opens and `u14_write_gate`
/// applies the R-U-4 boundary verbatim — only `tmp:` mutates.
#[inline(never)]
fn cmd_echo(con: u64, arg: Option<&str>) {
    let Some(arg) = arg else {
        let _ = con_write(con, b"\r\n");
        return;
    };
    // The first `>` splits text from target — `>>` is append.
    let Some(gt) = arg.find('>') else {
        let _ = con_write(con, arg.as_bytes());
        let _ = con_write(con, b"\r\n");
        return;
    };
    let (text, append, target) = if arg[gt..].starts_with(">>") {
        (&arg[..gt], true, &arg[gt + 2..])
    } else {
        (&arg[..gt], false, &arg[gt + 1..])
    };
    let text = text.trim_end();
    let target = target.trim();
    if target.is_empty() || target.contains(' ') || target.contains('>') {
        refuse_line(con, "usage: echo <text> [> tmp:name | >> tmp:name]");
        return;
    }
    if text.len() > ECHO_PAYLOAD_MAX {
        refuse_line(con, "echo: text exceeds the 512-byte payload bound");
        return;
    }
    let Some((svc, path)) = u14_write_gate(con, "echo", target) else {
        return;
    };
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"echo: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] echo name=");
    print(path);
    print(" op=");
    print(if append { "append" } else { "write" });
    if u14_parent_check(con, "echo", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    // `>>` open-or-creates then repositions END — a missing name
    // CREATEs (the POSIX shape); `>` CREATEs outright (tmpfs's
    // truncate-in-place IS the `>` semantics the wire expresses).
    // F-SHELL-1-6: `minted` names the cases where THIS write created
    // (or truncated) the destination — a mid-write ERR deletes the
    // partial like `fs_copy`'s arm; a genuine append keeps its tail.
    let mut minted = !append;
    let fd = if append {
        match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                if d3_vfs_err_code(w)
                    == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
                {
                    match fs_create(ep, path) {
                        Ok(fd) => {
                            minted = true;
                            fd
                        }
                        Err(w2) => {
                            print(" refused\n");
                            u16_err(con, "echo", d3_vfs_err_code(w2));
                            vfs_bye(ep, None);
                            let _ = cnode_revoke(ep);
                            print("[SHELL] vfs epoch released\n");
                            return;
                        }
                    }
                } else {
                    print(" refused\n");
                    u16_err(con, "echo", d3_vfs_err_code(w));
                    vfs_bye(ep, None);
                    let _ = cnode_revoke(ep);
                    print("[SHELL] vfs epoch released\n");
                    return;
                }
            }
        }
    } else {
        match fs_create(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u16_err(con, "echo", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        }
    };
    if append {
        if let Err(w) = fs_seek(ep, fd, D3_VFS_SEEK_END, 0) {
            print(" refused\n");
            u16_err(con, "echo", d3_vfs_err_code(w));
            vfs_bye(ep, Some(fd));
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            return;
        }
    }
    // echo's record on the wire: the text plus its newline.
    let mut payload = [0u8; ECHO_PAYLOAD_MAX + 1];
    payload[..text.len()].copy_from_slice(text.as_bytes());
    payload[text.len()] = b'\n';
    match fs_write_all(ep, fd, &payload[..text.len() + 1]) {
        Ok(wrote) => {
            con_write(con, if append { b"appended " } else { b"wrote " });
            print_dec_sid(con, wrote as u32);
            con_write(con, b" bytes to ");
            con_write(con, target.as_bytes());
            con_write(con, b"\r\n");
            print(" wrote=");
            print_dec(wrote);
            print("\n");
        }
        Err(w) => {
            print(" refused\n");
            if minted {
                let _ = fs_delete(ep, path);
            }
            u16_err(con, "echo", d3_vfs_err_code(w));
        }
    }
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

// ── U17 file-utility verbs wave 5 (A-U17-FILEOPS) ─────────────────
//
// `diff`/`cmp`/`cut`/`tr`/`file` — client-executed verbs over the D3
// ops the shell already carries (STAT/OPEN/READ_BULK/SEEK per-command
// epochs). Zero wire changes: `D3_VFS_READ_BULK`=0x4A stays the band's
// top op. R-U-4 holds trivially — every U17 verb is read-path. All
// pulls are armed windows (`vfs_read_bulk`'s `want`=remaining idiom /
// the line-scan's row bound) — the A-G1-1 class stays closed. The two
// staging verbs (`diff` halves, `cmp` flats) reuse the idle-between-
// commands `SORT_LINES`/`SORT_LENS` .bss block — zero added pages on
// the shell's 60-slot stage span. `stat` rides the preexisting typed
// arm verbatim (its `name - N bytes type=file` row is the exists leg).
//
// The named bounds: `diff` stages ≤`DIFF_MAX_LINES` rows of ≤
// `DIFF_LINE_LEN` per side (a file past `DIFF_MAX_BYTES` can never
// satisfy them — early `too-large`), resync scanning ≤`DIFF_SYNC_MAX`
// rows ahead per side; `cmp` stages ≤`CMP_MAX_BYTES` per file;
// `cut`'s `-f` list is ≤`CUT_FIELDS_MAX` 1-based indices over ≤
// `CUT_LINE_MAX` rows; `tr` transforms one ≤`TR_MAX_BYTES` window in
///out per leg with a ≤`TR_SET_MAX` literal `-d` set; `file` samples
// ≤`FILE_SAMPLE_MAX` leading bytes for its ASCII/data heuristic.

/// `diff`'s per-side staged-line bound — each operand stages into
/// its own half of the shared `SORT_LINES` block.
const DIFF_MAX_LINES: usize = 256;
/// A staged diff/cut line's byte bound — the `SORT_LINE_LEN` row.
const DIFF_LINE_LEN: usize = 128;
/// `diff` resync window — the greedy matcher scans ≤this many rows
/// ahead per side for the next equal pair; a stalemate drains each
/// remainder as the closing hunk (still bounded by the stage).
const DIFF_SYNC_MAX: usize = 16;
/// `diff`'s byte preflight — `DIFF_MAX_LINES` lines of ≤
/// `DIFF_LINE_LEN`+newline can total at most this; a longer operand
/// is `diff: too-large` before a single pull arms.
const DIFF_MAX_BYTES: u64 = 33024;
/// `cmp`'s per-file byte bound — each operand stages into a flat
/// `CMP_MAX_BYTES` half of the `SORT_LINES` block (2×8KiB of 64KiB).
const CMP_MAX_BYTES: u64 = 8192;
/// `cut`'s `-f` list bound — comma-separated 1-based indices; the
/// range shape is refused verbatim, never silently clamped.
const CUT_FIELDS_MAX: usize = 8;
/// `cut`'s staged/printed row bound — same row grammar as `diff`.
const CUT_LINE_MAX: usize = 256;
/// `cut`'s byte preflight — same math as `DIFF_MAX_BYTES`.
const CUT_MAX_BYTES: u64 = 33024;
/// `tr`'s window — one armed pull in, ≤the same transformed out per
/// leg; a longer file prints its prefix plus the `+? more` marker.
const TR_MAX_BYTES: u64 = 512;
/// `tr -d`'s literal-set bound — bytes only, no ranges/classes
/// (the refusal names the bound verbatim).
const TR_SET_MAX: usize = 8;
/// `file`'s classification sample — the first armed window's bytes.
const FILE_SAMPLE_MAX: u64 = 64;

/// U17's typed refusals — the sibling convention verbatim:
/// `verb: err <tag>` on the console + the COM1 code/tag marker.
#[inline(never)]
fn u17_err(con: u64, verb: &str, code: u64) {
    fail();
    let tag = fs_err_tag(code);
    con_write(con, verb.as_bytes());
    con_write(con, b": err ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

// ── U18: command chaining + scripting verbs ──────────────────────

/// `;`/`&&`/`||` chains cap at 8 commands — the scripted session's
/// bound; a longer line refuses wholesale via `u18_err`.
const CHAIN_MAX: usize = 8;
/// `sed`'s staged-line bound — sibling-class row cap on the same
/// `SORT_LINES` staging the other verbs rent.
const SED_MAX_LINES: usize = 256;
/// `sed`'s staged-byte bound — the `256 × 129` rows-plus-newlines
/// envelope, same math as `DIFF_MAX_BYTES`.
const SED_MAX_BYTES: u64 = SED_MAX_LINES as u64 * (DIFF_LINE_LEN as u64 + 1);

/// U18's typed refusals — the sibling convention verbatim:
/// `verb: err <tag>` on the console + the COM1 code/tag marker.
#[inline(never)]
fn u18_err(con: u64, verb: &str, code: u64) {
    fail();
    let tag = fs_err_tag(code);
    con_write(con, verb.as_bytes());
    con_write(con, b": err ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err code=");
    print_dec(code);
    print(" tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// `basename <path>` — the final component: trailing `/`s strip,
/// then the text past the last `/` (POSIX — `//` and `a/b/` map to
/// `/`/`b`). Pure string work, no wire: the operand's whole
/// `LINE_CAP` span is the bound (the `tmp:`/`blk:` namespaces are
/// just bytes here).
#[inline(never)]
fn cmd_basename(con: u64, arg: Option<&str>) {
    let Some(p) = arg else {
        refuse_line(con, "usage: basename <path>");
        return;
    };
    let p = p.trim();
    if p.is_empty() || p.contains(' ') {
        refuse_line(con, "usage: basename <path>");
        return;
    }
    let b = p.as_bytes();
    let mut e = b.len();
    while e > 0 && b[e - 1] == b'/' {
        e -= 1;
    }
    if e == 0 {
        con_line(con, "/");
        return;
    }
    let mut s = e;
    while s > 0 && b[s - 1] != b'/' {
        s -= 1;
    }
    con_write(con, &b[s..e]);
    con_write(con, b"\r\n");
}

/// `dirname <path>` — the leading component: strip the final
/// component then trailing `/`s (POSIX — `a` maps to `.`, `//a` to
/// `/`). Same pure-string bound as `basename`.
#[inline(never)]
fn cmd_dirname(con: u64, arg: Option<&str>) {
    let Some(p) = arg else {
        refuse_line(con, "usage: dirname <path>");
        return;
    };
    let p = p.trim();
    if p.is_empty() || p.contains(' ') {
        refuse_line(con, "usage: dirname <path>");
        return;
    }
    let b = p.as_bytes();
    let mut e = b.len();
    while e > 0 && b[e - 1] == b'/' {
        e -= 1;
    }
    if e == 0 {
        con_line(con, "/");
        return;
    }
    let mut s = e;
    while s > 0 && b[s - 1] != b'/' {
        s -= 1;
    }
    let mut d = s;
    while d > 0 && b[d - 1] == b'/' {
        d -= 1;
    }
    if s == 0 || d == 0 {
        con_line(con, if s == 0 { "." } else { "/" });
        return;
    }
    con_write(con, &b[..d]);
    con_write(con, b"\r\n");
}

// ── U38: `sed` — the bounded stream editor ───────────────────────
//
// `sed` is the stream-editing sibling of `edit`/`diff`: a staged
// script over staged rows whose output lands on stdout (into the
// armed pipe when mid-pipeline) — NEVER back into the file. The
// U18 write-back variant's job moved wholesale to `edit`, so `-i`
// now types `sed: in-place not supported; use edit`. The supported
// grammar, every unsupported form a typed refusal:
//
//   sed [-n] [-e <cmds>].. [<cmds>] [tmp:<file>]
//   <cmds> = <cmd>[;<cmd>]..   <cmd> = [<addr>[,<addr>]](p|d|s/old/new/[gp])
//   <addr> = <1-based N> | $ | /<literal>/
//
// A command's extent is delimiter-defined — `s/old/new/`, `/lit/`,
// digits, `$` — so the FIRST TOP-LEVEL blank ends the script and
// the ≤1 leftover token is the file operand (a quoted `'s/a b/c/'`
// keeps its internal blanks verbatim through the de-quote pass;
// the operand MUST read `tmp:` — bare/`blk:` names type `sed: only
// tmp: file operands`). Patterns are literal byte substrings — the
// `grep` engine's semantics verbatim; no regex exists to reuse, so
// none is synthesized. `p`/`d`/`s` run per line in command order;
// a two-address range latches ON at the `lo` match and OFF at the
// first LATER `hi` match (POSIX: `hi` is never tested on the entry
// line; a numeric `hi` ≤ the opener makes it a one-line range).
// Auto-print emits each surviving row unless `-n` or a `d` hit;
// `p` prints again in place, `s///p` prints only on a hit.
// Bounds: ≤`SED_MAX_LINES` staged rows of ≤`SED_MAX_LINE` bytes,
// ≤`SED_MAX_CMDS` commands, ≤`SED_PAT_MAX`-byte patterns and s///
// fields, ≤`SED_MAX_OUT` emitted bytes (= `PIPE_MAX` — a mid-pipe
// `sed` can never overflow the capture it feeds, and `PIPE_OFLOW`
// stays the last-ditch arm). Over-bound is `sed: too-large` or
// `sed: too many commands` — never a silent clamp.

/// U38: a `sed` row's byte bound in and out — the `DIFF_LINE_LEN`
/// extent the staging family already rents per row; a substitution
/// that would grow past it is `sed: too-large`, never a clamp.
const SED_MAX_LINE: usize = DIFF_LINE_LEN;
/// U38: `sed`'s emitted-byte bound — one `PIPE_MAX` stage's worth,
/// so the verb's whole output always fits the pipe capture.
const SED_MAX_OUT: usize = PIPE_MAX;
/// U38: the command bound — `-e` flags and `;` lists join into one
/// script array; the ninth command is `sed: too many commands`.
const SED_MAX_CMDS: usize = 8;
/// U38: the address-pattern and `s///`-field bound — `GREP_PAT_MAX`'s
/// substring budget verbatim (same literal byte-compare engine).
const SED_PAT_MAX: usize = GREP_PAT_MAX;

/// One `sed` address — a 1-based line number, `$` (the last staged
/// row), or a literal-substring match.
#[derive(Clone, Copy)]
enum SedAddr {
    Line(u32),
    Last,
    Sub { pat: [u8; SED_PAT_MAX], len: u8 },
}

/// One parsed `sed` command — `[lo[,hi]]op`, the `s///` fields, and
/// the range latch (`on` opens at the `lo` match, closes at the
/// first later `hi` match).
#[derive(Clone, Copy)]
struct SedCmd {
    lo: Option<SedAddr>,
    hi: Option<SedAddr>,
    op: u8,
    old: [u8; SED_PAT_MAX],
    olen: u8,
    new: [u8; SED_PAT_MAX],
    nlen: u8,
    g: bool,
    print: bool,
    on: bool,
}

/// The empty `sed` command — every field at its zero value.
const SED_CMD_BLANK: SedCmd = SedCmd {
    lo: None,
    hi: None,
    op: 0,
    old: [0; SED_PAT_MAX],
    olen: 0,
    new: [0; SED_PAT_MAX],
    nlen: 0,
    g: false,
    print: false,
    on: false,
};

/// Parse one optional `sed` address at `t[*i]`. `Some(None)` — no
/// address here, cursor unmoved; `Some(Some(..))` — parsed; `None`
/// — malformed (line `0`, an empty or unclosed `/lit/`, a pattern
/// past `SED_PAT_MAX`) and the caller types `bad script`.
fn u38_sed_addr(t: &[u8], i: &mut usize) -> Option<Option<SedAddr>> {
    if *i >= t.len() {
        return Some(None);
    }
    match t[*i] {
        b'$' => {
            *i += 1;
            Some(Some(SedAddr::Last))
        }
        b'/' => {
            let d = *i + 1;
            let mut j = d;
            while j < t.len() && t[j] != b'/' {
                j += 1;
            }
            if j >= t.len() || j == d || j - d > SED_PAT_MAX {
                return None;
            }
            let mut pat = [0u8; SED_PAT_MAX];
            pat[..j - d].copy_from_slice(&t[d..j]);
            *i = j + 1;
            Some(Some(SedAddr::Sub {
                pat,
                len: (j - d) as u8,
            }))
        }
        c if c.is_ascii_digit() => {
            let mut n: u32 = 0;
            while *i < t.len() && t[*i].is_ascii_digit() {
                n = n
                    .saturating_mul(10)
                    .saturating_add((t[*i] - b'0') as u32);
                *i += 1;
            }
            if n == 0 {
                return None;
            }
            Some(Some(SedAddr::Line(n)))
        }
        _ => Some(None),
    }
}

/// Parse a `;`-joined `sed` command list off `t`'s head — the list
/// runs to `t`'s end or its first TOP-LEVEL blank (blanks inside a
/// `s/old/new/` field or `/lit/` address ride the command's own
/// extent, so a de-quoted `'s/a b/c/'` survives verbatim). Returns
/// `(consumed, cmd_count)`; `Err` carries the refusal tag verbatim
/// (`bad script`, `too many commands`).
fn u38_sed_cmds(
    t: &[u8],
    cmds: &mut [SedCmd; SED_MAX_CMDS],
    mut n: usize,
) -> Result<(usize, usize), &'static str> {
    let mut i = 0usize;
    loop {
        if i >= t.len() || t[i] == b' ' {
            break;
        }
        if n >= SED_MAX_CMDS {
            return Err("too many commands");
        }
        let lo = u38_sed_addr(t, &mut i).ok_or("bad script")?;
        let mut hi = None;
        if lo.is_some() && i < t.len() && t[i] == b',' {
            i += 1;
            hi = u38_sed_addr(t, &mut i).ok_or("bad script")?;
            if hi.is_none() {
                return Err("bad script");
            }
        }
        if i >= t.len() {
            return Err("bad script");
        }
        let mut c = SED_CMD_BLANK;
        c.lo = lo;
        c.hi = hi;
        match t[i] {
            b'p' | b'd' => {
                c.op = t[i];
                i += 1;
            }
            b's' => {
                i += 1;
                if i >= t.len() || t[i] == b' ' {
                    return Err("bad script");
                }
                let d = t[i];
                i += 1;
                let mut j = i;
                while j < t.len() && t[j] != d {
                    j += 1;
                }
                // `old` must be a non-empty in-bound field — `s//b/`
                // is POSIX's last-regex reuse, refused outright.
                if j >= t.len() || j == i || j - i > SED_PAT_MAX {
                    return Err("bad script");
                }
                let olen = j - i;
                let mut k = j + 1;
                while k < t.len() && t[k] != d {
                    k += 1;
                }
                if k >= t.len() || k - j - 1 > SED_PAT_MAX {
                    return Err("bad script");
                }
                c.old[..olen].copy_from_slice(&t[i..j]);
                c.olen = olen as u8;
                c.new[..k - j - 1].copy_from_slice(&t[j + 1..k]);
                c.nlen = (k - j - 1) as u8;
                i = k + 1;
                while i < t.len() {
                    match t[i] {
                        b'g' => c.g = true,
                        b'p' => c.print = true,
                        _ => break,
                    }
                    i += 1;
                }
                if i < t.len() && t[i] != b';' && t[i] != b' ' {
                    return Err("bad script");
                }
                c.op = b's';
            }
            _ => return Err("bad script"),
        }
        cmds[n] = c;
        n += 1;
        if i < t.len() && t[i] == b';' {
            i += 1;
            if i < t.len() && t[i] == b';' {
                return Err("bad script");
            }
            continue;
        }
        if i < t.len() && t[i] != b' ' {
            return Err("bad script");
        }
        break;
    }
    Ok((i, n))
}

/// Whether `c` fires on line `ln` of `last` staged rows — the
/// `/lit/` arm is `line`'s byte-substring hit, and the two-address
/// latch rides `c.on` (opened by `lo`, closed by `hi`; `hi` is
/// never tested on the line `lo` opened, and a `hi` number at or
/// before the opener bounds the range to that one line).
fn u38_sed_applies(c: &mut SedCmd, ln: u32, last: u32, line: &[u8]) -> bool {
    let m1 = match c.lo {
        None => true,
        Some(SedAddr::Line(x)) => ln == x,
        Some(SedAddr::Last) => ln == last,
        Some(SedAddr::Sub { pat, len }) => {
            let p = &pat[..len as usize];
            line.windows(p.len()).any(|w| w == p)
        }
    };
    match c.hi {
        None => m1,
        Some(hi) => {
            if c.on {
                let m2 = match hi {
                    SedAddr::Line(x) => ln >= x,
                    SedAddr::Last => ln == last,
                    SedAddr::Sub { pat, len } => {
                        let p = &pat[..len as usize];
                        line.windows(p.len()).any(|w| w == p)
                    }
                };
                if m2 {
                    c.on = false;
                }
                true
            } else if m1 {
                match hi {
                    SedAddr::Line(x) if x <= ln => {}
                    _ => c.on = true,
                }
                true
            } else {
                false
            }
        }
    }
}

/// The `s/old/new/` arm — literal bytes, the first hit unless `g`.
/// `Some(hit)` is whether a substitution landed (the `p` flag's
/// gate); `None` is the `sed: too-large` refusal — a row that
/// can't hold its substitution is never emitted clamped.
fn u38_sed_subst(
    con: u64,
    c: &SedCmd,
    cur: &mut [u8; SED_MAX_LINE],
    clen: &mut usize,
) -> Option<bool> {
    let old = &c.old[..c.olen as usize];
    let new = &c.new[..c.nlen as usize];
    let l = &cur[..*clen];
    let mut w = [0u8; SED_MAX_LINE];
    let mut wl = 0usize;
    let mut r = 0usize;
    let mut hit = false;
    let mut done = false;
    while r <= l.len() {
        if !done && old.len() <= l.len() - r && l[r..r + old.len()] == *old {
            if wl + new.len() > SED_MAX_LINE {
                con_write(con, b"sed");
                refuse_line(con, ": too-large");
                return None;
            }
            w[wl..wl + new.len()].copy_from_slice(new);
            wl += new.len();
            r += old.len();
            hit = true;
            done = !c.g;
        } else if r < l.len() {
            if wl + 1 > SED_MAX_LINE {
                con_write(con, b"sed");
                refuse_line(con, ": too-large");
                return None;
            }
            w[wl] = l[r];
            wl += 1;
            r += 1;
        } else {
            r += 1;
        }
    }
    cur[..wl].copy_from_slice(&w[..wl]);
    *clen = wl;
    Some(hit)
}

/// Emit one `sed` output row under the cumulative `SED_MAX_OUT`
/// bound — the capture-safe `sed: too-large` refusal fires before
/// a row that can't fit, never a silent clamp.
fn u38_sed_out(con: u64, line: &[u8], used: &mut usize) -> bool {
    if *used + line.len() + 1 > SED_MAX_OUT {
        con_write(con, b"sed");
        refuse_line(con, ": too-large");
        return false;
    }
    *used += line.len() + 1;
    con_write_utf8(con, line);
    con_write(con, b"\r\n");
    true
}

/// `sed [-n] [-e <cmds>].. [<cmds>] [tmp:<file>]` — the bounded
/// stream editor (the U38 grammar documented above). Input is the
/// `tmp:` operand's staged rows or the armed pipe's — an explicit
/// operand always wins over the pipe seat (file-arg-beats-stdin,
/// the `grep` rule), and the read path rides `resolve_ns` →
/// `u14_parent_check` → `u17_stage_lines` (≤`SED_MAX_BYTES`,
/// ≤`SED_MAX_LINES`). Output is stdout rows through the
/// `SED_MAX_OUT` budget — never a write-back, so `blk:`/bare names
/// need no mutation gate to refuse: they type `only tmp:` before a
/// door opens.
#[inline(never)]
fn cmd_sed(con: u64, arg: Option<&str>) {
    let mut rest: &[u8] = arg.unwrap_or("").trim().as_bytes();
    let mut cmds = [SED_CMD_BLANK; SED_MAX_CMDS];
    let mut ncmd = 0usize;
    let mut nflag = false;
    let mut scripted = false;
    // Flag + `-e` legs: a `-e` body's extent is parser-delimited, so
    // its internal blanks (`-e 's/a b/c/'`) survive and any leftover
    // re-enters the flag scan (`-e s/a/b/ -n`, `-e p -e d`).
    loop {
        if rest == b"--" {
            rest = b"";
            break;
        }
        if let Some(r) = rest.strip_prefix(b"-- ") {
            rest = r;
            break;
        }
        if rest == b"-n" || rest.starts_with(b"-n ") {
            nflag = true;
            rest = if rest.len() > 2 {
                rest[2..].trim_ascii_start()
            } else {
                &b""[..]
            };
            continue;
        }
        if rest == b"-e" {
            con_write(con, b"sed");
            refuse_line(con, ": bad script");
            return;
        }
        if let Some(r) = rest.strip_prefix(b"-e ") {
            match u38_sed_cmds(r, &mut cmds, ncmd) {
                Ok((used, n)) => {
                    ncmd = n;
                    scripted = true;
                    rest = r[used..].trim_ascii_start();
                }
                Err(tag) => {
                    con_write(con, b"sed: ");
                    refuse_line(con, tag);
                    return;
                }
            }
            continue;
        }
        if rest.starts_with(b"-i") {
            refuse_line(con, "sed: in-place not supported; use edit");
            return;
        }
        if rest.first() == Some(&b'-') {
            refuse_line(con, "sed: unsupported flag");
            return;
        }
        break;
    }
    if !scripted {
        match u38_sed_cmds(rest, &mut cmds, ncmd) {
            Ok((used, n)) => {
                ncmd = n;
                rest = rest[used..].trim_ascii_start();
            }
            Err(tag) => {
                con_write(con, b"sed: ");
                refuse_line(con, tag);
                return;
            }
        }
    }
    if ncmd == 0 {
        refuse_line(con, "usage: sed [-n] [-e c].. <c> [tmp:f]");
        return;
    }
    // The ≤1-token file operand — a second token is `too many
    // operands`, and only `tmp:` names read (the flat tmpfs rows are
    // the edit surface; `blk:`/bare/vfs rows type their refusal).
    let tail = match core::str::from_utf8(rest) {
        Ok(s) => s,
        Err(_) => "",
    };
    let name = if tail.is_empty() {
        None
    } else {
        if tail.contains(' ') {
            refuse_line(con, "sed: too many operands");
            return;
        }
        if !tail.starts_with("tmp:") {
            refuse_line(con, "sed: only tmp: file operands");
            return;
        }
        Some(tail)
    };
    // Stage the input rows — the `tmp:` file leg rides the shared
    // epoch/stat/scan arm; the pipe leg splits `PIPE_IN` on the same
    // `\n` row grammar (a trailing partial row is a row).
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (orig, _) = stage.split_at_mut(SED_MAX_LINES);
    let (olens, _) = lens.split_at_mut(SED_MAX_LINES);
    let n = match name {
        Some(nm) => {
            let (svc, path) = resolve_ns(nm);
            if path.len() > VFS_NAME_CAP || path.is_empty() {
                refuse_line(
                    con,
                    "sed: name exceeds the 32-byte wire bound",
                );
                return;
            }
            if u14_parent_check(con, "sed", path) {
                return;
            }
            print("[SHELL] sed name=");
            print(nm);
            match u17_stage_lines(
                con, "sed", svc, path, SED_MAX_BYTES, orig, olens,
            ) {
                Some(n) => n,
                None => return,
            }
        }
        None => {
            let Some(pb) = pipe_in() else {
                refuse_line(
                    con,
                    "usage: sed [-n] [-e c].. <c> [tmp:f]",
                );
                return;
            };
            print("[SHELL] sed name=-");
            let mut n = 0usize;
            let mut s = 0usize;
            let mut over = false;
            for i in 0..pb.len() {
                if pb[i] == b'\n' {
                    let l = &pb[s..i];
                    if l.len() > SED_MAX_LINE || n >= SED_MAX_LINES {
                        over = true;
                        break;
                    }
                    orig[n][..l.len()].copy_from_slice(l);
                    olens[n] = l.len() as u16;
                    n += 1;
                    s = i + 1;
                }
            }
            if !over && s < pb.len() {
                let l = &pb[s..];
                if l.len() > SED_MAX_LINE || n >= SED_MAX_LINES {
                    over = true;
                } else {
                    orig[n][..l.len()].copy_from_slice(l);
                    olens[n] = l.len() as u16;
                    n += 1;
                }
            }
            if over {
                con_write(con, b"sed");
                refuse_line(con, ": too-large");
                return;
            }
            n
        }
    };
    print(" cmds=");
    print_dec(ncmd as u64);
    print(" in=");
    print_dec(n as u64);
    print("\n");
    // Eval — per staged row, commands run in order on a working
    // copy; `d` drops the row (its later commands never see it), and
    // auto-print emits the survivor unless `-n`. Rows count is 1-
    // based for the numeric addresses (`$` reads `n`).
    let mut used = 0usize;
    for i in 0..n {
        let ln = i as u32 + 1;
        let mut cur = [0u8; SED_MAX_LINE];
        let mut clen = olens[i] as usize;
        cur[..clen].copy_from_slice(&orig[i][..clen]);
        let mut dropped = false;
        for ci in 0..ncmd {
            let c = &mut cmds[ci];
            if !u38_sed_applies(c, ln, n as u32, &cur[..clen]) {
                continue;
            }
            match c.op {
                b'p' => {
                    if !u38_sed_out(con, &cur[..clen], &mut used) {
                        return;
                    }
                }
                b'd' => {
                    dropped = true;
                    break;
                }
                _ => {
                    let Some(hit) =
                        u38_sed_subst(con, c, &mut cur, &mut clen)
                    else {
                        return;
                    };
                    if hit
                        && c.print
                        && !u38_sed_out(con, &cur[..clen], &mut used)
                    {
                        return;
                    }
                }
            }
        }
        if !dropped && !nflag && !u38_sed_out(con, &cur[..clen], &mut used)
        {
            return;
        }
    }
    print("[SHELL] sed out=");
    print_dec(used as u64);
    print("\n");
}

// ── U18: the chain runner — `;`/`&&`/`||` + `#` comments ─────────
//
// `dispatch_line` splits an edited line into ≤`CHAIN_MAX` segments
// on the three connectors and runs each through `dispatch`, gating
// `&&`/`||` on the LAST EXECUTED command's recorded result (the
// `fail()`/`refuse_line()` marks; a skipped segment leaves the flag
// alone). A `#` where a word could start — line head or right after
// a blank — comments out the rest of the line (`[SHELL] comment` on
// COM1). Quotes (`'`/`"`) group their contents verbatim — the marks
// are stripped, escapes stay a named bound — so `'s/a;b/'` reaches
// `sed` whole. A line needing more than `CHAIN_MAX` segments
// refuses wholesale via `u18_err`; gated-out segments print
// `[SHELL] chain skip <text>`. `dispatch`'s `false` (`exit`-family)
// propagates up unchanged.
// ── U21: pipes `|` — composition, the last scripting primitive ────
// (A-U21-PIPES): `a | b | c` composes the row-filter verbs —
// `cat tmp:x | grep foo | wc` — the shape a scriptable shell
// actually writes. The `dispatch_line` scanner marks each unquoted
// bare `|` with a `0x01` sentinel inside the segment (console input
// is printable-ASCII only — 0x01 can never arrive from the wire; a
// quoted `|` lands as a literal `|` byte, and `$`-expansion emits
// literal `|` bytes too — expanded text never re-enters connector
// detection). The runner splits each expanded segment on the
// sentinel: `|` binds tighter than `;`/`&&`/`||` and looser than
// nothing — `a | b && c` is `(a | b) && c`, and a `|` inside a
// `;`-segment splits only that segment. Execution is STAGED (no
// streaming machinery exists): a non-last stage's con_write output
// captures into `PIPE_OUT` (≤`PIPE_MAX` — overflow is `pipe: err
// too-large`, never a silent truncation) and hands to the next
// stage as `PIPE_IN`; only the LAST stage's output reaches con.
// The pipeline's status is the LAST EXECUTED stage's — a mid-stage
// failure stops the run (the last stage never dispatches) and the
// failing stage's staged rows replay to con so the refusal
// evidence is never swallowed. The verb census is a parse-time
// check BEFORE stage 0 dispatches (stage 0 produces, middles
// produce+consume, the last consumes): an out-of-family verb is
// `pipe: err unsupported`, an empty stage or >`PIPE_SEGS_MAX`
// stages is `pipe: err malformed` — all typed, zero side effects.

/// Staged-output bound — one producing stage's captured con_write
/// bytes. Sized to `D3_BULK_MAX` so a full bulk window stages.
const PIPE_MAX: usize = 4096;
/// Stage bound — `a|b|…` splits into at most 8 commands.
const PIPE_SEGS_MAX: usize = 8;
/// The consume census — the row-filter verbs that accept `PIPE_IN`
/// when their `<name>` operand is absent (an explicit operand
/// always wins over the armed pipe — file-arg-beats-stdin). The
/// U29 dump/scan verbs sit here too: `cat tmp:x | hexdump` reads
/// the staged rows exactly like `| head` does (POSIX stdin shape).
/// U35's `tee`/`xargs` are consumers that also produce — tee's
/// pass-through and xargs' inner-verb output stage onward exactly
/// like `grep` mid-pipe. U38's `sed` joins — the stream editor
/// reads the staged rows when its `tmp:` operand is absent and its
/// stdout rows stage onward like `grep`'s. U39's `nl`/`tac`/`rev`/
/// `fold` join — the row-shapers read the staged rows when their
/// `[name]` operand is absent, exactly like `sort` mid-pipe.
/// U40's `fmt` joins — the paragraph reflow reads the staged rows
/// when its `[name]` operand is absent (the `fold` shape verbatim)
/// and its output stages onward like `grep` mid-pipe.
const U21_CONSUME: [&[u8]; 21] = [
    b"grep", b"sort", b"uniq", b"head", b"tail", b"wc", b"tr", b"cut",
    b"od", b"hexdump", b"xxd", b"strings", b"read", b"tee", b"xargs",
    b"sed", b"nl", b"tac", b"rev", b"fold", b"fmt",
];
/// The produce-only census — verbs whose con output is text rows
/// (consumers produce too — `grep` mid-pipe is both). `true`/
/// `false`/`:` stage the `$?`-composition legs (`false | wc` must
/// reach the runner, not the refusal); every mutating verb is
/// deliberately absent — pipes stay read-side (R-U-4's grammar
/// asymmetry), `write`-consumes-pipe-content is out of scope, and
/// `edit`/`ed` is a REPL that would eat staged rows as editor
/// commands. An assign-only stage (no verb token) refuses too —
/// a pipeline has no subshell for the assignment to die inside.
/// U35's `printf` sits here — it emits text rows and never reads
/// a capture, so `a | printf` stays `pipe: err unsupported`.
/// U36's `trap` joins — the list form emits `trap -- <action>
/// <SIG>` rows like `env`/`history`; a `| trap` consume leg and a
/// `| getopts` stage both stay `pipe: err unsupported` census-side.
/// U39's `comm`/`join` sit here — the two-operand compares emit
/// rows and never read a capture (their inputs are always files).
/// U40's `paste`/`split`/`seq`/`yes`/`mktemp`/`uname` join —
/// `paste`/`split` read file operands, `seq`/`yes`/`uname` emit
/// bounded rows from args alone, `mktemp` prints the minted name;
/// none read `PIPE_IN`, so only the stage-0 seat fits them and
/// `x | paste`-shaped legs stay `pipe: err unsupported`
/// census-side. `time` stays unseated verbatim like `eval`.
const U21_PRODUCE_ONLY: [&[u8]; 35] = [
    b"cat", b"ls", b"echo", b"true", b"false", b":", b"basename",
    b"dirname", b"env", b"mounts", b"ps", b"domains", b"help", b"?",
    b"file", b"stat", b"df", b"du", b"find", b"diff", b"cmp", b"hello",
    b"history", b"expr", b"read", b"printf", b"trap", b"comm",
    b"join", b"paste", b"split", b"seq", b"yes", b"mktemp", b"uname",
];

/// Producer-capture flag — set while a non-last stage dispatches.
static mut PIPE_CAP: bool = false;
/// The staged output — the producing stage's captured con_write.
static mut PIPE_OUT: [u8; PIPE_MAX] = [0; PIPE_MAX];
/// Live bytes in `PIPE_OUT` (≤`PIPE_MAX`; overflow only flags).
static mut PIPE_OUT_LEN: usize = 0;
/// Producer-overflow flag — the runner's `too-large` verdict.
static mut PIPE_OFLOW: bool = false;
/// Consumer-input arm — set while a non-first stage dispatches.
static mut PIPE_IN_ACTIVE: bool = false;
/// The consumed input — the previous stage's rows, copied at
/// handoff so producer and consumer never share a buffer (a stage
/// can't overwrite rows it hasn't read yet).
static mut PIPE_IN: [u8; PIPE_MAX] = [0; PIPE_MAX];
/// Live bytes in `PIPE_IN`.
static mut PIPE_IN_LEN: usize = 0;

/// The staged consumer input — `Some` only inside a pipeline's
/// non-first stages.
fn pipe_in() -> Option<&'static [u8]> {
    if unsafe { PIPE_IN_ACTIVE } {
        Some(unsafe { &(&*(&raw const PIPE_IN))[..PIPE_IN_LEN] })
    } else {
        None
    }
}

// ── U25: command substitution — `$(cmd)` output capture ──────────
//
// `$(cmd)` inside a command line runs `cmd` through `dispatch_line`
// itself — the same authority, the same verbs, full `;`/`&&`/`||`
// chaining and `|` pipelines inside — while con_write's `SUBST_CAP`
// door stages its output into `SUBST_OUT` (≤`SUBST_MAX_OUT`). The
// captured text then splices into the expanded segment in place of
// `$(...)`, whitespace runs normalized to single spaces and the
// edges trimmed — the POSIX shape — through the one `u19_expand`
// pass, so substituted bytes never re-enter connector or `$`
// detection. `K=$(cat tmp:f); echo $K` therefore works across the
// `;` boundary through the ordinary vars machinery.
//
// Bounds, each a typed refusal never a silent clamp:
//   * output over `SUBST_MAX_OUT` → `subst: output cap` (the
//     carrying segment refuses before its own dispatch),
//   * a `$(` inside a `$(...)` span → `subst: too deep` (ONE level;
//     the connector scan's depth walk refuses it at parse),
//   * a `$(` expanding while an outer PIPELINE is armed →
//     `subst: nested` (corr/shell-surface-r1 F-SS-3 — the inner
//     dispatch's con_write would write the outer stage's PIPE_OUT
//     while the splice got empty: refused, never silently spliced),
//   * `$(` with no closing `)` → `subst: unclosed` — the grammar
//     refusals run INSIDE the connector scan (the quoted arm
//     included since F-SS-5: `$(` is `$`-syntax quotes never
//     suppress), before any segment of the line dispatches: a
//     half-parsed line never runs.
//
// Live-state rule (corr/shell-surface-r1 F-SS-11 — the documented
// divergence, named not hidden): `$(...)`'s inner dispatch is the
// SAME shell, not a subshell — `set`/`export`/`unset`/`NAME=VAL`,
// `cd`-style positionals, `trap` installs, `history -c`, and the
// `read`/`getopts` var writes inside a substitution all persist
// past the splice. `CMD_FAILED` is the one state restored (above);
// everything else is live. Interactive verbs can't hide inside
// either — `edit`/`ask`/`tool`'s prompt paths refuse `no-stdin`
// under `SUBST_CAP` (F-SS-4).
//
// Eval contexts: `$(` is honored at expansion, before any verb's
// dispatch — so no context can carry a raw `$(` past it. The one
// context that re-runs a line, ShellConfirmGate's `exec_line`,
// receives only post-splice text: `tool run write tmp:x $(cat f)`
// displays `proposed="write tmp:x <capture> "` — the operator gates
// the FINAL command, the substitution's inner dispatch already ran
// (and reported `cmd=`) as part of the outer line's evaluation —
// the POSIX expansion-time rule carried verbatim.
//
// `$?` rule: the substitution's own `CMD_FAILED` is captured and
// the previous flag restored unconditionally — the substitution's
// result is unobservable through `$?`; the flag the next segment
// reads is the OUTER command's verdict. Backticks are deliberately
// absent — they share no machinery with the `$(` grammar (a second
// quote-like delimiter, not a free win), so the drop is named.

/// Captured-output bound — one `$(cmd)`'s staged con_write bytes.
/// A distinct bound from `PIPE_MAX` (the pipeline's stage buffer
/// stays its own pool; corr/shell-surface-r1 F-SS-3 makes the
/// pairing structural — a `$(` under an armed pipe refuses
/// `subst: nested` instead of racing the two buffers).
const SUBST_MAX_OUT: usize = 4096;

/// Capture arm — set while a `$(...)`'s inner dispatch_line runs.
static mut SUBST_CAP: bool = false;
/// The captured output — the inner line's con_write bytes.
static mut SUBST_OUT: [u8; SUBST_MAX_OUT] = [0; SUBST_MAX_OUT];
/// Live bytes in `SUBST_OUT` (≤`SUBST_MAX_OUT`; overflow only flags).
static mut SUBST_LEN: usize = 0;
/// Capture-overflow flag — the runner's `output cap` verdict.
static mut SUBST_OFLOW: bool = false;

// ── G.22: `[[tool:script|…]]` output capture ───────────────────
//
// The script result buffer is `TOOL_RESULT_MAX`-sized at every
// call site, and the run's own census + `script: output cap`
// marker rows must still fit its tail — the staged capture binds
// at 768 so the composed result lands inside the splice bound by
// construction (the verb reply cap's shape — a script's whole
// output IS its reply, like `SUBST_OUT` binds one `$(` result).

/// Captured-output bound — one `[[tool:script|…]]` call's staged
/// con_write bytes, sized so output + census rows fit the result
/// buffer by construction.
const SCRIPT_OUT_MAX: usize = 768;

/// Capture arm — set while a `[[tool:script|…]]`'s rows dispatch.
static mut SCRIPT_CAP: bool = false;
/// a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the dispatch-side
/// ReadOnly enforcement — armed for the whole `exec_script` extent
/// when the union census consented ReadOnly. Every re-entry
/// (`eval`/`source`/`xargs`-composed lines/`$(` inner text/`case`
/// arm lists/trap deliveries/sourced rows) funnels through
/// `dispatch`, where the flag fails closed on a Mutating head, an
/// unlisted head, a `history -c`/redirect tail, a trap install, or
/// an effectful `NAME=VAL` install — the census's verdict stops
/// being load-bearing for completeness.
static mut SCRIPT_RO: bool = false;
/// `SCRIPT_RO`'s restore — a Drop guard so the flag returns to the
/// caller's value on EVERY exit path (early return, typed refusal,
/// nested call): the arm never outlives its `exec_script` extent.
struct ScriptRoGuard(bool);
impl ScriptRoGuard {
    /// Save the incoming posture and arm the flag.
    fn arm() -> Self {
        let g = ScriptRoGuard(unsafe { SCRIPT_RO });
        unsafe { SCRIPT_RO = true; }
        g
    }
}
impl Drop for ScriptRoGuard {
    fn drop(&mut self) {
        unsafe { SCRIPT_RO = self.0; }
    }
}
/// The teed output — every row's con_write bytes verbatim.
static mut SCRIPT_OUT: [u8; SCRIPT_OUT_MAX] = [0; SCRIPT_OUT_MAX];
/// Live bytes in `SCRIPT_OUT` (≤`SCRIPT_OUT_MAX`; overflow only flags).
static mut SCRIPT_LEN: usize = 0;
/// Capture-overflow flag — the result's `script: output cap` row.
static mut SCRIPT_OFLOW: bool = false;

/// The close-scan for `$(` at `open` — the shared grammar walker the
/// connector scan (parse-time refusal) and `u19_expand` (splice
/// point) both run: `$(` inside the span is TooDeep, end-of-line
/// before the match is Unclosed, else Closed carries the `)` index.
/// Quote bytes suppress a `)`/`$(` so `$(echo ")")` keeps POSIX's
/// shape; `#` and connectors stay opaque (the inner line's own scan
// judges them).
enum U25Close {
    /// The matching `)`'s index in the scanned line.
    Closed(usize),
    /// A `$(` appeared inside the span — ONE level is the bound.
    TooDeep,
    /// No `)` before end-of-line.
    Unclosed,
}
fn u25_subst_close(line: &[u8], open: usize) -> U25Close {
    let mut depth = 1usize;
    let mut quote = 0u8;
    let mut j = open + 2;
    while j < line.len() {
        let c = line[j];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
            j += 1;
            continue;
        }
        if c == b'\'' || c == b'"' {
            quote = c;
            j += 1;
            continue;
        }
        if c == b'$' && line.get(j + 1) == Some(&b'(') {
            return U25Close::TooDeep;
        }
        if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return U25Close::Closed(j);
            }
        }
        j += 1;
    }
    U25Close::Unclosed
}

/// The substitution family's typed refusals — the sibling
/// `subst: <tag>` shape (a shell-side grammar class, no wire code).
#[inline(never)]
fn u25_err(con: u64, tag: &'static [u8]) {
    fail();
    con_write(con, b"subst: ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] subst tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

// ── U27: glob expansion — `*`/`?`/`[...]` on `tmp:` names ─────────
//
// The last expansion primitive: `tmp:`-prefixed wildcard tokens
// expand against the tmpfs LIST door — the same LS pull `ls`/`find`
// already open, client-executed (zero wire changes, no new mints,
// R-U-4 intact). Grammar is POSIX-minimal: `*` any run (incl.
// empty), `?` exactly one byte, `[abc]`/`[a-z]`/`[!a]` bracket
// class. A token globs iff it starts with `tmp:` AND carries an
// UNQUOTED meta — `blk:`/`reg:`/bare tokens never glob here (bare
// resolves vfs, not tmpfs; a meta in one rides through literal and
// the verb's own refusal grammar judges it).
//
// Quote suppression is sentinel-marked: the console accepts only
// 0x20..=0x7e printable ASCII, so `dispatch_line`'s quote arm stores
// a quoted `*`/`?`/`[` as the private bytes 0x02/0x03/0x04 — the
// same trick U21's `|`→0x01 split already runs. Post-scan text then
// tells `tmp:*` (expands) from `'tmp:*'` (stays literal — the
// scanner dropped the quote bytes entirely); the glob pass de-marks
// every emitted byte, so quoted metas arrive at the verb as the
// literal characters the user typed. There is no `\` escape — the
// shell never invented one (`$$` stays the only escape); quoting IS
// the escape.
//
// Order: AFTER `u19_expand` — expansion-produced metas DO glob
// (`X=tmp:a*`; `echo $X` globs; `$(ls tmp:)`-produced `*` bytes glob
// at the outer pass — the POSIX field-splitting-then-globbing rule)
// — and BEFORE the pipe split and verb dispatch, so every refusal
// lands before a single verb runs. The pass is token-scoped on
// space/0x01 boundaries (a pattern can't carry a pipe sentinel —
// `0x01` isn't a meta), so `ls tmp:* | wc` globs in stage position.
// The for-word path composes through its own arm in `u23_exec`.
//
// Match targets: the names the tmpfs LIST door returns (one LS per
// segment pass, armed lazily — a glob-free line never opens the
// door). Matches emit `tmp:`-prefixed, ASCII-sorted, space-joined —
// the prefix rides so `rm $f` still resolves tmpfs. No match is a
// typed refusal `glob: no match` — POSIX-divergent (bash passes the
// literal through); silent-literal would make `rm tmp:stale*` a
// silent no-op, the worse failure mode. An unclosed `[` is `glob:
// unterminated class` judged BEFORE the door opens; a joined
// expansion over `LINE_CAP` is `glob: expansion too long`; the
// door's own failures ride `glob:`-tagged ls_drain/fs_arm_err
// refusals; the `+? more` tail is this wire's normal can't-know
// end — printed as honest evidence, never a refusal: the drain
// rows cap equals the tmpfs table bound, so a short listing is
// unconstructible and a row past it is `entries-overflow`.

/// A quoted `*`'s scan-stored byte — the printable console
/// (0x20..=0x7e) can never produce it; `u19_expand` keeps it
/// verbatim (it isn't `$`-syntax) and the glob pass reads it as a
/// literal `*`, de-marking on emit.
const GLOB_QSTAR: u8 = 0x02;
/// A quoted `?`'s scan-stored byte.
const GLOB_QQUEST: u8 = 0x03;
/// A quoted `[`'s scan-stored byte.
const GLOB_QLBRACK: u8 = 0x04;
/// The pattern's own bound — a glob token can never out-live its
/// ≤LINE_CAP segment, so the pattern bound IS the line bound (named
/// for the census; enforced by construction).
const GLOB_PATTERN_MAX: usize = LINE_CAP;
/// The match list's construction bound — tmpfs's file table
/// (`TMPFS_MAX_FILES` = 8, tmpfs/src/main.rs): a pattern can't name
/// more than the table, so the match count can't exceed this by
/// construction — the door's row drain is capped at the same bound
/// (an over-delivering door refuses, never silently truncates).
const GLOB_MATCHES_MAX: usize = 8;

/// The glob pass's typed refusals.
enum U27GlobErr {
    /// No listed name matched — the typed refusal (silent
    /// pass-literal would no-op `rm tmp:stale*`).
    NoMatch,
    /// The joined expansion would pass `LINE_CAP`.
    TooLong,
    /// `[` with no closing `]` — judged before the door opens.
    UnterminatedClass,
    /// `fs_open tmpfs` found no provider.
    SvcMissing,
    /// The LS arm or drain printed its own typed refusal.
    Drain,
    /// A listed name carries a byte the console line discipline can
    /// never mint (a control byte — the 0x01-0x04 sentinels among
    /// them — or DEL): emitted verbatim it would ride the scanner's
    /// raw-byte arm to a minted pipe split or glob suppression.
    /// F-SHELL-1-3: the provider-supplied operand refuses at the
    /// boundary instead of minting structure.
    BadName,
}

/// Scan→segment: a meta inside quotes stores its sentinel.
fn u27_qmark(b: u8) -> u8 {
    match b {
        b'*' => GLOB_QSTAR,
        b'?' => GLOB_QQUEST,
        b'[' => GLOB_QLBRACK,
        _ => b,
    }
}

/// Sentinel→literal: the glob pass's emit (and the chain-skip
/// display) maps a marked byte back to the character typed.
fn u27_lit(b: u8) -> u8 {
    match b {
        GLOB_QSTAR => b'*',
        GLOB_QQUEST => b'?',
        GLOB_QLBRACK => b'[',
        _ => b,
    }
}

/// The token globs iff it carries an UNQUOTED meta — marked bytes
/// are literals, never metas.
fn u27_has_meta(pat: &[u8]) -> bool {
    pat.iter().any(|&b| b == b'*' || b == b'?' || b == b'[')
}

/// The index one past a `[...]` class's closing `]` — `!` negates,
/// a `]` in first member position is a literal (`[]]`/`[!]]`
/// close; `[]`/`[!]` never do). `None` = unterminated.
fn u27_class_end(pat: &[u8], open: usize) -> Option<usize> {
    let mut i = open + 1;
    if i < pat.len() && pat[i] == b'!' {
        i += 1;
    }
    if i < pat.len() && pat[i] == b']' {
        i += 1;
    }
    while i < pat.len() && pat[i] != b']' {
        i += 1;
    }
    if i < pat.len() {
        Some(i + 1)
    } else {
        None
    }
}

/// Does the `[`-class at `pat[open..end]` match byte `b`? Members
/// are literal bytes (marked metas de-mark into members); `x-y` is
/// a range when `y` isn't the closing `]`; `!` negates.
fn u27_class_match(pat: &[u8], open: usize, end: usize, b: u8) -> bool {
    let mut i = open + 1;
    let neg = i < end && pat[i] == b'!';
    if neg {
        i += 1;
    }
    let mut hit = false;
    while i < end - 1 {
        if i + 2 < end - 1 && pat[i + 1] == b'-' {
            if u27_lit(pat[i]) <= b && b <= u27_lit(pat[i + 2]) {
                hit = true;
            }
            i += 3;
        } else {
            if u27_lit(pat[i]) == b {
                hit = true;
            }
            i += 1;
        }
    }
    hit != neg
}

/// Every `[` in the pattern closes — the malformed-class check that
/// refuses `glob: unterminated class` before the door opens.
fn u27_pattern_ok(pat: &[u8]) -> bool {
    let mut i = 0usize;
    while i < pat.len() {
        if pat[i] == b'[' {
            match u27_class_end(pat, i) {
                Some(e) => i = e,
                None => return false,
            }
        } else {
            i += 1;
        }
    }
    true
}

/// Match `pat` (the post-`tmp:` pattern) against one listed name —
/// `*` any run, `?` one byte, `[...]`/`[!...]` class; marked metas
/// compare as their literal bytes. Iterative with single-star
/// backtracking — bounded `pat`×`name` work, no recursion.
fn u27_match(pat: &[u8], name: &[u8]) -> bool {
    let mut p = 0usize;
    let mut n = 0usize;
    let mut star_p = usize::MAX;
    let mut star_n = 0usize;
    while n < name.len() {
        let mut ate = false;
        if p < pat.len() {
            match pat[p] {
                b'*' => {}
                b'?' => {
                    p += 1;
                    n += 1;
                    ate = true;
                }
                b'[' => match u27_class_end(pat, p) {
                    Some(e) => {
                        if u27_class_match(pat, p, e, name[n]) {
                            p = e;
                            n += 1;
                            ate = true;
                        }
                    }
                    // Defensive literal-`[` — post-validation every
                    // `[` is closed, so this arm can't run.
                    None => {
                        if name[n] == b'[' {
                            p += 1;
                            n += 1;
                            ate = true;
                        }
                    }
                },
                c => {
                    if u27_lit(c) == name[n] {
                        p += 1;
                        n += 1;
                        ate = true;
                    }
                }
            }
        }
        if ate {
            continue;
        }
        if p < pat.len() && pat[p] == b'*' {
            star_p = p;
            star_n = n;
            p += 1;
            continue;
        }
        if star_p != usize::MAX {
            star_n += 1;
            n = star_n;
            p = star_p + 1;
            continue;
        }
        return false;
    }
    while p < pat.len() && pat[p] == b'*' {
        p += 1;
    }
    p == pat.len()
}

/// One LS pull on `tmpfs`, collecting names into the match table —
/// the `find_ns` door shape verbatim (open → LS → drain → bye +
/// revoke, on every exit arm). The drain rows cap at
/// `GLOB_MATCHES_MAX` — the tmpfs table's own bound, so a row over
/// it means a malformed door (`entries-overflow` refused upstream).
#[inline(never)]
fn u27_collect(
    con: u64,
    names: &mut [[u8; 32]; GLOB_MATCHES_MAX],
    nlens: &mut [usize; GLOB_MATCHES_MAX],
    nnames: &mut usize,
) -> Result<(), U27GlobErr> {
    let Some(ep) = fs_open("tmpfs") else {
        return Err(U27GlobErr::SvcMissing);
    };
    let r = call_words(ep, &[D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != D3_OP_CHUNK {
        fs_arm_err(con, "glob", r);
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        return Err(U27GlobErr::Drain);
    }
    let d = ls_drain(
        con,
        ep,
        "glob",
        GLOB_MATCHES_MAX as u64,
        &mut |name: &[u8; 32], nlen, _blen, _ty| {
            if *nnames < GLOB_MATCHES_MAX {
                names[*nnames] = *name;
                nlens[*nnames] = nlen;
                *nnames += 1;
            }
        },
    );
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    match d {
        // `Partial` is the can't-know end — the normal tail on this
        // wire (`  +? more` already printed as honest evidence), not
        // a short listing: the rows cap equals the table bound, so
        // every deliverable row arrived and a row past it refused
        // upstream as `entries-overflow`.
        LsDrain::Clean | LsDrain::Partial => Ok(()),
        LsDrain::Refused => Err(U27GlobErr::Drain),
    }
}

/// The glob family's typed refusals — the sibling `glob: <tag>`
/// shape (a shell-side grammar class, no wire code).
#[inline(never)]
fn u27_err(con: u64, tag: &'static [u8]) {
    fail();
    con_write(con, b"glob: ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] glob tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// Map one `U27GlobErr` to its emission — shared by both expansion
/// sites (the segment runner and the for-head arm) so the refusal
/// wording can't drift.
fn u27_glob_refuse(con: u64, e: U27GlobErr) {
    match e {
        U27GlobErr::NoMatch => {
            u27_err(con, b"no match");
            print("[SHELL] glob no-match\n");
        }
        U27GlobErr::TooLong => {
            u27_err(con, b"expansion too long");
            print("[SHELL] glob too-long\n");
        }
        U27GlobErr::UnterminatedClass => {
            u27_err(con, b"unterminated class");
            print("[SHELL] glob unterminated\n");
        }
        U27GlobErr::SvcMissing => {
            u27_err(con, b"tmpfs not registered");
            print("[SHELL] glob svc-missing\n");
        }
        U27GlobErr::Drain => {
            // ls_drain/fs_arm_err/u27_err already printed and failed.
            fail();
            print("[SHELL] glob drain-refused\n");
        }
        U27GlobErr::BadName => {
            u27_err(con, b"bad name");
            print("[SHELL] glob bad-name\n");
        }
    }
}

/// The glob pass: expand `tmp:`-prefixed wildcard tokens against the
/// tmpfs LIST, de-mark quoted metas on every emitted byte, leave
/// everything else verbatim. Tokens bound on space and the `0x01`
/// pipe sentinel; a refused pattern drops the whole segment before
/// dispatch (the partially emitted output is scratch, never runs).
#[inline(never)]
fn u27_glob(con: u64, seg: &[u8], out: &mut [u8; LINE_CAP]) -> Result<usize, U27GlobErr> {
    let mut w = 0usize;
    let mut i = 0usize;
    // One LIST per segment pass, armed only when the first real
    // pattern demands it — a glob-free line never opens the door.
    let mut names = [[0u8; 32]; GLOB_MATCHES_MAX];
    let mut nlens = [0usize; GLOB_MATCHES_MAX];
    let mut nnames = 0usize;
    let mut listed = false;
    while i < seg.len() {
        let s = i;
        while i < seg.len() && seg[i] != b' ' && seg[i] != 0x01 {
            i += 1;
        }
        let tok = &seg[s..i];
        if tok.len() > 4 && tok.starts_with(b"tmp:") && u27_has_meta(&tok[4..]) {
            let pat = &tok[4..];
            debug_assert!(pat.len() <= GLOB_PATTERN_MAX);
            if !u27_pattern_ok(pat) {
                return Err(U27GlobErr::UnterminatedClass);
            }
            if !listed {
                listed = true;
                u27_collect(con, &mut names, &mut nlens, &mut nnames)?;
            }
            // Match the table; ASCII-sort the hits by name bytes.
            let mut hits = [usize::MAX; GLOB_MATCHES_MAX];
            let mut nhits = 0usize;
            for k in 0..nnames {
                if u27_match(pat, &names[k][..nlens[k]]) {
                    hits[nhits] = k;
                    nhits += 1;
                }
            }
            if nhits == 0 {
                return Err(U27GlobErr::NoMatch);
            }
            for a in 1..nhits {
                let mut b = a;
                while b > 0
                    && names[hits[b]][..nlens[hits[b]]] < names[hits[b - 1]][..nlens[hits[b - 1]]]
                {
                    hits.swap(b, b - 1);
                    b -= 1;
                }
            }
            for k in 0..nhits {
                if k > 0 {
                    if w >= LINE_CAP {
                        return Err(U27GlobErr::TooLong);
                    }
                    out[w] = b' ';
                    w += 1;
                }
                let nlen = nlens[hits[k]];
                // F-SHELL-1-3: a provider name is an operand — a
                // byte outside the console's printable alphabet in
                // it refuses at the boundary instead of minting a
                // pipe split / glob suppression on the scanner.
                if names[hits[k]][..nlen]
                    .iter()
                    .any(|&b| !(0x20..=0x7e).contains(&b))
                {
                    return Err(U27GlobErr::BadName);
                }
                if w + 4 + nlen > LINE_CAP {
                    return Err(U27GlobErr::TooLong);
                }
                out[w..w + 4].copy_from_slice(b"tmp:");
                w += 4;
                out[w..w + nlen].copy_from_slice(&names[hits[k]][..nlen]);
                w += nlen;
            }
        } else {
            // Literal passthrough — `blk:`/`reg:`/bare tokens with
            // metas ride through unexpanded (the verb's own refusal
            // grammar judges them); quoted metas de-mark back to the
            // literal characters typed.
            for &b in tok {
                if w >= LINE_CAP {
                    return Err(U27GlobErr::TooLong);
                }
                out[w] = u27_lit(b);
                w += 1;
            }
        }
        // The separator (space or pipe sentinel) rides verbatim.
        if i < seg.len() {
            if w >= LINE_CAP {
                return Err(U27GlobErr::TooLong);
            }
            out[w] = seg[i];
            w += 1;
            i += 1;
        }
    }
    Ok(w)
}

/// The consume-census membership probe (row-filter verbs).
fn u21_consumes(verb: &[u8]) -> bool {
    U21_CONSUME.contains(&verb)
}
/// The produce-census membership probe (text-row output verbs).
fn u21_produces(verb: &[u8]) -> bool {
    u21_consumes(verb) || U21_PRODUCE_ONLY.contains(&verb)
}

/// A stage's verb token — the first non-`NAME=VAL` word, the same
/// leading-assign grammar `dispatch` eats before its match.
fn u21_stage_verb(stage: &[u8]) -> &[u8] {
    let mut rest = stage;
    loop {
        let head_end =
            rest.iter().position(|&b| b == b' ').unwrap_or(rest.len());
        if u19_assign_shape(&rest[..head_end]).is_none() {
            return &rest[..head_end];
        }
        match rest[head_end..].iter().position(|&b| b != b' ') {
            Some(p) => rest = &rest[head_end + p..],
            None => return b"",
        }
    }
}

/// The pipe family's typed refusals — the sibling `verb: err <tag>`
/// shape verbatim, but the tag is a literal class (no wire code
/// exists for pipe classes — they're shell-side grammar).
#[inline(never)]
fn u21_err(con: u64, verb: &str, tag: &'static [u8]) {
    fail();
    con_write(con, verb.as_bytes());
    con_write(con, b": err ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(verb);
    print(" err tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// `u17_scan_lines`' pure-RAM twin — the same armed line grammar
/// over a staged pipe buffer (bounds check BEFORE each delivery —
/// the `max_lines`+1 line or `DIFF_LINE_LEN`+1 byte is `TooLarge`,
/// never a silent drop). `Err` is unreachable in RAM, so only
/// `Done`/`TooLarge` ever return.
#[inline(never)]
fn u21_pipe_lines(
    pb: &[u8],
    max_lines: usize,
    on_line: &mut dyn FnMut(&[u8]),
) -> LineScan {
    let mut lines: usize = 0;
    let mut llen: usize = 0;
    let mut lbuf = [0u8; DIFF_LINE_LEN];
    for &b in pb {
        if b == b'\n' {
            lines += 1;
            if lines > max_lines {
                return LineScan::TooLarge { lines };
            }
            on_line(&lbuf[..llen]);
            llen = 0;
        } else {
            if llen >= DIFF_LINE_LEN {
                return LineScan::TooLarge { lines };
            }
            lbuf[llen] = b;
            llen += 1;
        }
    }
    // A last line without a trailing newline still counts.
    if llen > 0 {
        lines += 1;
        if lines > max_lines {
            return LineScan::TooLarge { lines };
        }
        on_line(&lbuf[..llen]);
    }
    LineScan::Done { lines }
}

fn dispatch_line(con: u64, line: &[u8]) -> bool {
    let mut segs = [[0u8; LINE_CAP]; CHAIN_MAX];
    let mut lens = [0usize; CHAIN_MAX];
    // The connector leading INTO each segment: 0 = start/`;`,
    // 1 = `&&`, 2 = `||`.
    let mut ops = [0u8; CHAIN_MAX];
    let mut n = 0usize;
    let mut quote = 0u8;
    let mut comment = false;
    // corr/shell-surface-r1 (F-SS-12): an over-LINE_CAP byte used to
    // drop silently — every caller feeds ≤LINE_CAP today, so this
    // arms only on a contract violation, and the line refuses
    // `line: too long` instead of dispatching a truncated shape.
    let mut line_over = false;
    let mut i = 0usize;
    while i < line.len() {
        let b = line[i];
        if quote != 0 {
            if b == quote {
                quote = 0;
                i += 1;
                continue;
            }
            // corr/shell-surface-r1 (F-SS-5): a `$(` inside quotes is
            // live substitution syntax under the uniform-$ rule —
            // judge its grammar HERE like the unquoted arm so
            // `subst: unclosed`/`subst: too deep` refuse the whole
            // line before any segment dispatches (a half-parsed
            // line never runs); the cleared span stores verbatim.
            if b == b'$' && line.get(i + 1) == Some(&b'(') {
                match u25_subst_close(line, i) {
                    U25Close::TooDeep => {
                        u25_err(con, b"too deep");
                        print("[SHELL] subst too-deep\n");
                        return true;
                    }
                    U25Close::Unclosed => {
                        u25_err(con, b"unclosed");
                        print("[SHELL] subst unclosed\n");
                        return true;
                    }
                    U25Close::Closed(close) => {
                        for &c in &line[i..=close] {
                            if lens[n] < LINE_CAP {
                                segs[n][lens[n]] = u27_qmark(c);
                                lens[n] += 1;
                            } else {
                                line_over = true;
                            }
                        }
                        i = close + 1;
                        continue;
                    }
                }
            }
            if lens[n] < LINE_CAP {
                // U27: a quoted glob meta stores its private
                // sentinel (0x02/0x03/0x04 — unreachable from the
                // printable console) so the glob pass can tell
                // `'tmp:*'` from `tmp:*` after the quote bytes are
                // gone; every byte de-marks at glob emit.
                segs[n][lens[n]] = u27_qmark(b);
                lens[n] += 1;
            } else {
                line_over = true;
            }
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = b;
            i += 1;
            continue;
        }
        if b == b'#' && (lens[n] == 0 || segs[n][lens[n] - 1] == b' ') {
            comment = true;
            break;
        }
        // U25: `$(` opens a substitution span — the whole `$(...)`
        // copies verbatim into the segment (its `;`/`|`/`&&`
        // interiors are the INNER line's connectors, never this
        // scan's). The grammar is judged HERE — before the segment
        // loop runs — so `subst: unclosed`/`subst: too deep` refuse
        // the whole line with zero dispatches: a half-parsed line
        // never runs. corr/shell-surface-r1 (F-SS-5): the quoted
        // arm above runs the SAME judgment — `$(` is `$`-syntax,
        // which quotes never suppress.
        if b == b'$' && line.get(i + 1) == Some(&b'(') {
            match u25_subst_close(line, i) {
                U25Close::TooDeep => {
                    u25_err(con, b"too deep");
                    print("[SHELL] subst too-deep\n");
                    return true;
                }
                U25Close::Unclosed => {
                    u25_err(con, b"unclosed");
                    print("[SHELL] subst unclosed\n");
                    return true;
                }
                U25Close::Closed(close) => {
                    for &c in &line[i..=close] {
                        if lens[n] < LINE_CAP {
                            segs[n][lens[n]] = c;
                            lens[n] += 1;
                        } else {
                            line_over = true;
                        }
                    }
                    i = close + 1;
                    continue;
                }
            }
        }
        let wide = if b == b'&' && line.get(i + 1) == Some(&b'&') {
            Some(1u8)
        } else if b == b'|' && line.get(i + 1) == Some(&b'|') {
            Some(2u8)
        } else {
            None
        };
        if b == b';' || wide.is_some() {
            let op = wide.unwrap_or(0);
            i += if op == 0 { 1 } else { 2 };
            n += 1;
            if n >= CHAIN_MAX {
                u18_err(con, "chain", D3_VFS_ERR_MALFORMED);
                return true;
            }
            ops[n] = op;
            continue;
        }
        // U21: an unquoted bare `|` marks a pipe split INSIDE the
        // segment — the `0x01` sentinel can never arrive from the
        // printable-ASCII console; the runner splits the expanded
        // segment on it after `$` expansion (a `$`-spliced `|` is a
        // literal byte, never a connector — the U19 rule carried).
        if b == b'|' {
            if lens[n] < LINE_CAP {
                segs[n][lens[n]] = 0x01;
                lens[n] += 1;
            } else {
                line_over = true;
            }
            i += 1;
            continue;
        }
        if lens[n] < LINE_CAP {
            segs[n][lens[n]] = b;
            lens[n] += 1;
        } else {
            line_over = true;
        }
        i += 1;
    }
    if comment {
        print("[SHELL] comment\n");
    }
    // corr/shell-surface-r1 (F-SS-12): a dropped byte means the
    // caller broke the ≤LINE_CAP input contract — refuse the WHOLE
    // line typed rather than dispatch a truncated command (the
    // census below can't see a shape that isn't what was written).
    if line_over {
        con_write(con, b"line");
        refuse_line(con, ": too long");
        print("[SHELL] line too-long\n");
        return true;
    }
    // U23: the control-flow parse census — `if`/`for`/`while` construct
    // spans are validated wholesale BEFORE anything dispatches (a
    // half-parsed construct never runs its lists); delimiter keywords
    // outside a construct are `<kw>: stray` refusals. `consumed` marks
    // the segments a construct owns; `ctrl_at[head]` indexes `ctrl`.
    let mut consumed = [false; CHAIN_MAX];
    let mut ctrl = [U23Span {
        kind: 0,
        head: 0,
        kw: 0,
        alt: usize::MAX,
        end: 0,
        arms: [U30Arm {
            pat_seg: 0,
            pat_off: 0,
            pat_len: 0,
            strip: 0,
            to: 0,
        }; CASE_MAX_ARMS],
        narms: 0,
    }; CHAIN_MAX];
    let mut ctrl_at = [usize::MAX; CHAIN_MAX];
    if u23_census(con, &segs, &lens, &ops, n, &mut ctrl, &mut ctrl_at, &mut consumed)
        == usize::MAX
    {
        return true;
    }
    let mut last_ok = true;
    for i in 0..=n {
        if consumed[i] && ctrl_at[i] == usize::MAX {
            // A construct's non-head segments — the head carries
            // `ctrl_at` and still runs through the gate/exec below.
            continue;
        }
        let seg = &segs[i][..lens[i]];
        let mut s = 0usize;
        let mut e = seg.len();
        while s < e && seg[s] == b' ' {
            s += 1;
        }
        while e > s && seg[e - 1] == b' ' {
            e -= 1;
        }
        let seg = &seg[s..e];
        if seg.is_empty() {
            continue;
        }
        let run = match ops[i] {
            1 => last_ok,
            2 => !last_ok,
            _ => true,
        };
        if !run {
            print("[SHELL] chain skip ");
            // U21: the raw segment's pipe sentinels print back as
            // `|` so the marker reads like the typed line; U27's
            // quoted-meta sentinels de-mark the same way.
            let mut disp = [0u8; LINE_CAP];
            let mut dl = 0usize;
            for &b in seg {
                if dl < LINE_CAP {
                    disp[dl] = if b == 0x01 { b'|' } else { u27_lit(b) };
                    dl += 1;
                }
            }
            print(core::str::from_utf8(&disp[..dl]).unwrap_or("?"));
            print("\n");
            continue;
        }
        // U23: a construct head executes its whole span — the census
        // already proved the grammar; `CMD_FAILED` after is the last
        // EXECUTED command's flag (the documented `$?` rule).
        if ctrl_at[i] != usize::MAX {
            if !u23_exec(con, &segs, &lens, &ops, &ctrl[ctrl_at[i]]) {
                return false;
            }
            last_ok = !unsafe { CMD_FAILED };
            continue;
        }
        let (keep, ok) = u23_run_segment(con, seg);
        if !keep {
            return false;
        }
        last_ok = ok;
    }
    true
}

// ── U23: shell control flow — `test`/`[`, `if`, `for`, `while` ────
//
// The last structural primitive: the shell's line runner gains a
// parse census that maps each `if`/`for`/`while` construct's segment
// span BEFORE any dispatch — a half-parsed construct is a typed
// refusal and never runs a list. `then`/`else`/`fi`/`do`/`done` are
// delimiters, never verbs: each must arrive on its own `;`-segment
// (trailing text on `then`/`do`/`else` is that list's first command;
// `fi`/`done` stand bare). One input line is the grammar's whole
// extent — `LINE_CAP` is the honest cap and ONE level of nesting is
// the parse bound (`<kw>: too deep` inside a construct).
//
// Execution is client-side over existing machinery — zero wire
// changes, no opcode minted (R-U-4 stands: read-only verbs plus the
// tmpfs legs verbs in a list already carry). Conditions are whole
// segment ranges: `if a && b`/`while a | b` run the range through
// the same per-segment runner single commands take, so expansion,
// pipes, and `&&`/`||` gating apply verbatim inside a condition or
// list. `CMD_FAILED` after a construct is the LAST EXECUTED
// command's flag (a construct that ran nothing — an empty `for`
// list, a false `if` without `else` — leaves the incoming status
// untouched, matching the skipped-segment rule). `break`/`continue`
// are dispatch verbs gated on `LOOP_ACTIVE`; outside a loop they
// refuse `not in a loop`. `WHILE_MAX_ITER`/`FOR_MAX_WORDS`/
// `TEST_WORDS_MAX` are the honest bounds — each a typed refusal,
// never a silent clamp.

/// `for`'s word-list bound — a scripted list longer than 32 refuses
/// `for: too many words`.
const FOR_MAX_WORDS: usize = 32;
/// `while`'s iteration bound — an unbounded `while` is the one line
/// that could never return, so the 65th iteration refuses
/// `while: iteration cap` (a completed verdict, not a hang).
const WHILE_MAX_ITER: usize = 64;
/// `test`'s expression bound — word count past it refuses
/// `test: too many words`.
const TEST_WORDS_MAX: usize = 32;

/// Construct kinds recorded by the census.
const U23_IF: u8 = 1;
const U23_FOR: u8 = 2;
const U23_WHILE: u8 = 3;
const U30_CASE: u8 = 4;

/// `case`'s arm bound — the ninth arm refuses `case: too many
/// arms` (CHAIN_MAX segments bound the grammar's real extent
/// anyway; `;;` spends one segment each).
const CASE_MAX_ARMS: usize = 8;
/// One arm's `|`-alternation bound — the ninth pattern member
/// refuses `case: too many patterns`.
const CASE_MAX_PATS: usize = 8;

/// One `case` arm — a `pat[|pat]…)` head plus its list's segment
/// window. Byte offsets are relative to the segment's
/// SPACE-TRIMMED text — `u23_run_list`'s `strip` coordinate.
#[derive(Clone, Copy)]
struct U30Arm {
    /// Segment carrying `pat…)`.
    pat_seg: u8,
    /// Pattern-text start in the trimmed segment (after `(`).
    pat_off: u8,
    /// Pattern-text length — the pre-`)` bytes, `|` sentinels inside.
    pat_len: u8,
    /// The arm list's `strip` offset — the byte after `)`.
    strip: u8,
    /// List end — the `;;`/`esac` segment (exclusive).
    to: u8,
}

/// One parsed construct: `head` is the `if`/`for`/`while`/`case`
/// segment, `kw` the `then`/`do`/`in` segment, `alt` the `else`
/// (`if` only), `end` the `fi`/`done`/`esac`. The `if`/`while`
/// condition spans `head..kw`; every list spans its delimiter
/// segment through `end` (the delimiter's trailing text is the
/// list's first command). `case` fills `arms[..narms]` — each arm
/// carrying its own list window instead.
#[derive(Clone, Copy)]
struct U23Span {
    kind: u8,
    head: usize,
    kw: usize,
    alt: usize,
    end: usize,
    arms: [U30Arm; CASE_MAX_ARMS],
    narms: usize,
}

/// Loop depth flags — `break`/`continue` verbs set the bails; the
/// `for`/`while` executors poll them after each list segment. A
/// single flag set suffices: nested constructs are `too deep`
/// refusals, so only one loop is ever live.
static mut LOOP_ACTIVE: bool = false;
static mut LOOP_BREAK: bool = false;
static mut LOOP_CONT: bool = false;

/// ASCII-space trim — the chain runner's segment-trim shape.
fn u23_trim(seg: &[u8]) -> &[u8] {
    let mut s = 0usize;
    let mut e = seg.len();
    while s < e && seg[s] == b' ' {
        s += 1;
    }
    while e > s && seg[e - 1] == b' ' {
        e -= 1;
    }
    &seg[s..e]
}

/// The first space-delimited word of a (trimmed) segment.
fn u23_head(seg: &[u8]) -> &[u8] {
    let e = seg.iter().position(|&b| b == b' ').unwrap_or(seg.len());
    &seg[..e]
}

/// The text after a `kw`-byte keyword head + its spaces — `then`'s
/// trailing text is its list's first command.
fn u23_rest(seg: &[u8], kw: usize) -> &[u8] {
    let t = u23_trim(seg);
    let r = &t[kw.min(t.len())..];
    let a = r.iter().position(|&b| b != b' ').unwrap_or(r.len());
    &r[a..]
}

/// Delimiter keywords — never a top-level verb.
/// corr/shell-surface-r1 (F-SS-9): `elif` joins the set — a stray
/// `elif` used to miss both refusal classes and land in
/// `unknown command` while every sibling refused `<kw>: stray`.
fn u23_delim(h: &[u8]) -> bool {
    h == b"then" || h == b"else" || h == b"elif" || h == b"fi" || h == b"do" || h == b"done" || h == b"in" || h == b"esac"
}

/// `<verb>: <tail>` as a typed refusal — the census's emission shape.
fn u23_refuse(con: u64, verb: &[u8], tail: &str) {
    con_write(con, verb);
    refuse_line(con, tail);
}

/// The parse census: classify every segment, map each construct's
/// span, and refuse malformed grammar BEFORE any dispatch — the
/// return is the construct count or `usize::MAX` for "already
/// refused on the console".
#[inline(never)]
fn u23_census(
    con: u64,
    segs: &[[u8; LINE_CAP]; CHAIN_MAX],
    lens: &[usize; CHAIN_MAX],
    ops: &[u8; CHAIN_MAX],
    n: usize,
    ctrl: &mut [U23Span; CHAIN_MAX],
    ctrl_at: &mut [usize; CHAIN_MAX],
    consumed: &mut [bool; CHAIN_MAX],
) -> usize {
    let mut nctrl = 0usize;
    let mut i = 0usize;
    while i <= n {
        let head = u23_head(u23_trim(&segs[i][..lens[i]]));
        if head == b"if" || head == b"for" || head == b"while" || head == b"case" {
            // `case`'s grammar is its own walker — same span map,
            // same typed-refusal posture.
            let end = if head == b"case" {
                u30_parse_case(con, segs, lens, ops, n, i, &mut ctrl[nctrl])
            } else {
                u23_parse_ctrl(con, segs, lens, ops, n, i, &mut ctrl[nctrl])
            };
            match end
            {
                Some(end) => {
                    ctrl_at[i] = nctrl;
                    let mut k = i;
                    while k <= end {
                        consumed[k] = true;
                        k += 1;
                    }
                    nctrl += 1;
                    i = end + 1;
                    continue;
                }
                None => return usize::MAX,
            }
        }
        if u23_delim(head) {
            u23_refuse(con, head, ": stray");
            return usize::MAX;
        }
        i += 1;
    }
    nctrl
}

/// Map one construct starting at segment `i` — every refusal prints
/// the typed line and yields `None`; `Some(end)` is the `fi`/`done`
/// segment index with `c` filled. The head keyword is `if`/`for`/
/// `while`; `then`/`do`/`else`/`fi`/`done` must be `;`-joined.
#[inline(never)]
fn u23_parse_ctrl(
    con: u64,
    segs: &[[u8; LINE_CAP]; CHAIN_MAX],
    lens: &[usize; CHAIN_MAX],
    ops: &[u8; CHAIN_MAX],
    n: usize,
    i: usize,
    c: &mut U23Span,
) -> Option<usize> {
    let head_seg = u23_trim(&segs[i][..lens[i]]);
    let head = u23_head(head_seg);
    let (kind, kwd, endd) = if head == b"if" {
        (U23_IF, &b"then"[..], &b"fi"[..])
    } else if head == b"for" {
        (U23_FOR, &b"do"[..], &b"done"[..])
    } else {
        (U23_WHILE, &b"do"[..], &b"done"[..])
    };
    c.kind = kind;
    c.head = i;
    c.alt = usize::MAX;
    if kind == U23_FOR {
        // `for NAME in W...` is metadata, not a condition: name
        // shape, `in`, and the raw word list validate at parse; the
        // words themselves splice (post-expansion) at exec.
        let mut nm = b"".as_slice();
        let mut ws = [(0u8, 0u8); FOR_MAX_WORDS];
        let mut nw = 0usize;
        if !u23_for_parse(con, u23_rest(head_seg, 3), &mut nm, &mut ws, &mut nw) {
            return None;
        }
    }
    // Find the `then`/`do` delimiter: another opener is `too deep`,
    // a stray delimiter is the missing-`then`/`do` class.
    let mut kw = usize::MAX;
    let mut j = i + 1;
    while j <= n {
        let h = u23_head(u23_trim(&segs[j][..lens[j]]));
        if h == kwd {
            if ops[j] != 0 {
                u23_refuse(con, kwd, ": err malformed");
                return None;
            }
            kw = j;
            break;
        }
        if h == b"if" || h == b"for" || h == b"while" || h == b"case" {
            u23_refuse(con, h, ": too deep");
            return None;
        }
        if u23_delim(h) || h == b"elif" {
            u23_refuse(con, head, if kind == U23_IF { ": missing then" } else { ": missing do" });
            return None;
        }
        j += 1;
    }
    if kw == usize::MAX {
        u23_refuse(con, head, if kind == U23_IF { ": missing then" } else { ": missing do" });
        return None;
    }
    if kind == U23_FOR {
        // `do` must follow the word list immediately — a segment in
        // between means the construct never opened its body marker.
        if kw != i + 1 {
            u23_refuse(con, head, ": missing do");
            return None;
        }
    } else {
        // `if`/`while` need ≥1 non-empty command in `head..kw` — the
        // head's own rest counts (`if test -f x; then`).
        let mut any = !u23_rest(head_seg, head.len()).is_empty();
        let mut k = i + 1;
        while k < kw {
            any = any || !u23_trim(&segs[k][..lens[k]]).is_empty();
            k += 1;
        }
        if !any {
            u23_refuse(con, head, ": missing cond");
            return None;
        }
    }
    c.kw = kw;
    // Find the end delimiter (and `else` for `if`); an opener here is
    // `too deep`, a delimiter or a second `else` is malformed.
    let mut end = usize::MAX;
    let mut k = kw + 1;
    while k <= n {
        let h = u23_head(u23_trim(&segs[k][..lens[k]]));
        if h == endd {
            if ops[k] != 0 || !u23_rest(&segs[k][..lens[k]], endd.len()).is_empty() {
                u23_refuse(con, endd, ": err malformed");
                return None;
            }
            end = k;
            break;
        }
        if kind == U23_IF && h == b"else" && c.alt == usize::MAX {
            if ops[k] != 0 {
                u23_refuse(con, b"else", ": err malformed");
                return None;
            }
            c.alt = k;
            k += 1;
            continue;
        }
        if h == b"if" || h == b"for" || h == b"while" || h == b"case" {
            u23_refuse(con, h, ": too deep");
            return None;
        }
        if u23_delim(h) || h == b"elif" {
            u23_refuse(con, head, ": err malformed");
            return None;
        }
        k += 1;
    }
    if end == usize::MAX {
        u23_refuse(con, head, if kind == U23_IF { ": missing fi" } else { ": missing done" });
        return None;
    }
    // Every list must hold ≥1 command — an empty arm is a parse
    // refusal, not a silent no-op.
    let then_to = if c.alt != usize::MAX { c.alt } else { end };
    if !u23_list_nonempty(segs, lens, kw, then_to, kwd.len()) {
        u23_refuse(con, head, ": empty list");
        return None;
    }
    if c.alt != usize::MAX && !u23_list_nonempty(segs, lens, c.alt, end, 4) {
        u23_refuse(con, head, ": empty list");
        return None;
    }
    c.end = end;
    Some(end)
}

/// A list `from..to` holds a runnable command iff `from`'s
/// keyword-stripped rest or a later segment is non-empty.
fn u23_list_nonempty(
    segs: &[[u8; LINE_CAP]; CHAIN_MAX],
    lens: &[usize; CHAIN_MAX],
    from: usize,
    to: usize,
    strip: usize,
) -> bool {
    if !u23_rest(&segs[from][..lens[from]], strip).is_empty() {
        return true;
    }
    let mut k = from + 1;
    while k < to {
        if !u23_trim(&segs[k][..lens[k]]).is_empty() {
            return true;
        }
        k += 1;
    }
    false
}

/// `for NAME in W...` — parse name + word offsets out of `rest`, the
/// text past the `for` keyword (raw at census, expanded at exec; the
/// caller re-derives it via `u23_rest(text, 3)` so the word offsets
/// index into the same slice it keeps). Every failure is the typed
/// refusal with `false`; success fills `name`/`words`/`nw`.
#[inline(never)]
fn u23_for_parse<'t>(
    con: u64,
    rest: &'t [u8],
    name: &mut &'t [u8],
    words: &mut [(u8, u8); FOR_MAX_WORDS],
    nw: &mut usize,
) -> bool {
    let nl = rest.iter().position(|&b| b == b' ').unwrap_or(rest.len());
    let nm = &rest[..nl];
    if nm.is_empty() {
        u23_refuse(con, b"for", ": missing in");
        return false;
    }
    if !u19_name_shape(nm) {
        u23_refuse(con, b"for", ": malformed name");
        return false;
    }
    if nm.len() > SHELL_VAR_NAME_MAX {
        u23_refuse(con, b"for", ": name exceeds the 24-byte bound");
        return false;
    }
    let mut p = nl;
    while p < rest.len() && rest[p] == b' ' {
        p += 1;
    }
    let ie = rest[p..]
        .iter()
        .position(|&b| b == b' ')
        .map(|e| p + e)
        .unwrap_or(rest.len());
    if &rest[p..ie] != b"in" {
        u23_refuse(con, b"for", ": missing in");
        return false;
    }
    *nw = 0;
    let mut p = ie;
    while p < rest.len() {
        while p < rest.len() && rest[p] == b' ' {
            p += 1;
        }
        if p >= rest.len() {
            break;
        }
        let s = p;
        while p < rest.len() && rest[p] != b' ' {
            p += 1;
        }
        if *nw >= FOR_MAX_WORDS {
            u23_refuse(con, b"for", ": too many words");
            return false;
        }
        if p - s > SHELL_VAR_VAL_MAX {
            u23_refuse(con, b"for", ": word exceeds the 64-byte bound");
            return false;
        }
        words[*nw] = (s as u8, (p - s) as u8);
        *nw += 1;
    }
    *name = nm;
    true
}

// ── U30: `case`/`in`/`esac` — POSIX pattern dispatch ─────────────
//
// The last structural POSIX scripting primitive: multi-branch glob
// dispatch. `case WORD in PATTERN[|PATTERN]…) LIST ;;
// [PATTERN…) LIST ;;] esac` — WORD expands ONCE (U19 verbatim,
// never globbed — a `*` in it is data, not pattern), arms match
// top-to-bottom through the SHARED `u27_match` engine (case
// patterns ARE glob patterns — no second matcher), first match
// wins, and the arm's list runs through `u23_run_list` verbatim
// (chains/`&&`/`||`/pipes all apply). `*)` is just the glob that
// matches everything — the conventional default needs no
// special-casing. Empty arms are legal no-ops; a no-match run
// leaves `$?` untouched like every ran-nothing construct.
//
// Segment-model grammar: `;;` lands as a trims-EMPTY segment (two
// `;` back to back), an arm-head is the first non-empty segment
// after `in`/`;;` carrying `pat…)`, and `esac` closes — bare, the
// `fi`/`done` posture. `in` rides the `case` head or stands on
// its own segment (POSIX's linebreak shape); the optional `(`
// opener is accepted. `;;&`/`;&` fall-through is NOT in scope —
// the operators land a `&`-headed segment and refuse
// `case: err parse` at the census. `esac` joins the delimiter
// family: `esac: stray` without a `case`, `case: missing esac`
// at EOF, `case: too deep` inside any construct and any
// construct inside `case` — the U23 one-level bound, never a
// third posture. Two quoted-byte divergences named honestly:
// `)` terminates a pattern even inside quotes (`[)]` is the
// literal-`)` spelling) and pattern pieces carry no spaces (a
// quoted space reads like an unquoted one — `a|b` spells
// alternation, never a space-joined member). A construct's span
// is consumed whole by the census, so a case in `$(…)` IS
// produce-capable: the inner text re-runs `dispatch_line` and
// its output splices exactly like `$(if …)`.

/// `case`'s reserved-word set — WORD may not carry one (POSIX's
/// reserved-word rule: `case in in`/`case fi x` would eat a
/// keyword the grammar needs).
fn u30_reserved(w: &[u8]) -> bool {
    w == b"then" || w == b"else" || w == b"elif" || w == b"fi"
        || w == b"do" || w == b"done" || w == b"in" || w == b"esac"
        || w == b"if" || w == b"for" || w == b"while" || w == b"case"
}

/// `$`-expansion shared by the case word and each arm's pattern
/// text — the `u23_run_segment` refusal tails verbatim (a refused
/// expansion runs nothing and fails the line).
fn u30_expand(con: u64, seg: &[u8], out: &mut [u8; LINE_CAP]) -> Option<usize> {
    match u19_expand(con, seg, out) {
        Ok(l) => Some(l),
        Err(U19ExpandErr::TooLong) => {
            con_write(con, b"expand");
            refuse_line(con, ": line too long after expansion");
            print("[SHELL] expand too-long\n");
            None
        }
        Err(U19ExpandErr::Unterminated) => {
            con_write(con, b"expand");
            refuse_line(con, ": unterminated ${name");
            print("[SHELL] expand unterminated\n");
            None
        }
        Err(U19ExpandErr::SubstUnclosed) => {
            u25_err(con, b"unclosed");
            print("[SHELL] subst unclosed\n");
            None
        }
        Err(U19ExpandErr::SubstTooDeep) => {
            u25_err(con, b"too deep");
            print("[SHELL] subst too-deep\n");
            None
        }
        Err(U19ExpandErr::SubstNested) => {
            u25_err(con, b"nested");
            print("[SHELL] subst nested\n");
            None
        }
        Err(U19ExpandErr::SubstCap) => {
            u25_err(con, b"output cap");
            print("[SHELL] subst output-cap\n");
            None
        }
        Err(U19ExpandErr::Arith(tag)) => {
            u33_err(con, tag);
            None
        }
    }
}

/// One arm-head's `pat…)` grammar on segment `seg` starting at
/// byte `from` — returns `(pat_off, pat_len, strip)` in the
/// segment's TRIMMED coordinates, `None` after a typed refusal.
/// `(` is optional (POSIX's `(pat)` form); `)` never counts
/// inside a `[`-class or a `$(…)` span (each has its own close).
/// Members split on the `0x01` `|`-sentinel — every member trims
/// non-empty, carries no interior space, and closes every `[`
/// (`u27_pattern_ok`, the glob lane's own validation).
fn u30_arm_head(con: u64, seg: &[u8], from: usize) -> Option<(u8, u8, u8)> {
    let lead = seg
        .iter()
        .position(|&b| b != b' ')
        .unwrap_or(seg.len());
    let mut p = from;
    while p < seg.len() && seg[p] == b' ' {
        p += 1;
    }
    if seg.get(p) == Some(&b'(') {
        p += 1;
        while p < seg.len() && seg[p] == b' ' {
            p += 1;
        }
    }
    let pat_start = p;
    let mut close = usize::MAX;
    while p < seg.len() {
        let b = seg[p];
        if b == b'[' {
            match u27_class_end(seg, p) {
                Some(e) => {
                    p = e;
                    continue;
                }
                None => break,
            }
        }
        if b == b'$' && seg.get(p + 1) == Some(&b'(') {
            match u25_subst_close(seg, p) {
                U25Close::Closed(e) => {
                    p = e + 1;
                    continue;
                }
                _ => break,
            }
        }
        if b == b')' {
            close = p;
            break;
        }
        p += 1;
    }
    if close == usize::MAX {
        u23_refuse(con, b"case", ": err malformed");
        return None;
    }
    let pat = &seg[pat_start..close];
    let mut np = 0usize;
    let mut q = 0usize;
    while q <= pat.len() {
        let e = pat[q..]
            .iter()
            .position(|&b| b == 0x01)
            .map(|x| q + x)
            .unwrap_or(pat.len());
        let piece = u23_trim(&pat[q..e]);
        if piece.is_empty() || piece.iter().any(|&b| b == b' ') || !u27_pattern_ok(piece) {
            u23_refuse(con, b"case", ": err malformed");
            return None;
        }
        np += 1;
        if np > CASE_MAX_PATS {
            u23_refuse(con, b"case", ": too many patterns");
            return None;
        }
        if e == pat.len() {
            break;
        }
        q = e + 1;
    }
    Some((
        (pat_start - lead) as u8,
        (close - pat_start) as u8,
        (close + 1 - lead) as u8,
    ))
}

/// `case`'s own span walker — POSIX's `case WORD in PATTERN
/// [|PATTERN]…) LIST ;; [PATTERN…) LIST ;;] esac` over the
/// segment stream. Fills `c.arms[..c.narms]`/`c.kw`/`c.end`,
/// yields `Some(esac)`; `None` = a typed refusal printed already.
#[inline(never)]
fn u30_parse_case(
    con: u64,
    segs: &[[u8; LINE_CAP]; CHAIN_MAX],
    lens: &[usize; CHAIN_MAX],
    ops: &[u8; CHAIN_MAX],
    n: usize,
    i: usize,
    c: &mut U23Span,
) -> Option<usize> {
    c.kind = U30_CASE;
    c.head = i;
    c.alt = usize::MAX;
    c.narms = 0;
    // `case WORD in` — WORD then `in` are the head's own grammar.
    let hseg = &segs[i][..lens[i]];
    let lead = hseg
        .iter()
        .position(|&b| b != b' ')
        .unwrap_or(hseg.len());
    let mut p = lead + 4; // past `case` — the census proved the head
    while p < hseg.len() && hseg[p] == b' ' {
        p += 1;
    }
    let mut s = p;
    while s < hseg.len() && hseg[s] != b' ' {
        s += 1;
    }
    if s == p || u30_reserved(&hseg[p..s]) {
        u23_refuse(con, b"case", ": err malformed");
        return None;
    }
    // The `in` token: the head's own rest, or the NEXT segment's
    // head (POSIX's `case WORD ; in a)` linebreak shape).
    while s < hseg.len() && hseg[s] == b' ' {
        s += 1;
    }
    let i0 = s;
    while s < hseg.len() && hseg[s] != b' ' {
        s += 1;
    }
    let carrier;
    let pos;
    if &hseg[i0..s] == b"in" {
        carrier = i;
        c.kw = i;
        pos = s;
    } else if i0 == s && i + 1 <= n {
        let nseg = &segs[i + 1][..lens[i + 1]];
        let nl = nseg
            .iter()
            .position(|&b| b != b' ')
            .unwrap_or(nseg.len());
        let mut q = nl;
        while q < nseg.len() && nseg[q] != b' ' {
            q += 1;
        }
        if &nseg[nl..q] != b"in" {
            u23_refuse(con, b"case", ": missing in");
            return None;
        }
        if ops[i + 1] != 0 {
            u23_refuse(con, b"in", ": err malformed");
            return None;
        }
        carrier = i + 1;
        c.kw = i + 1;
        pos = q;
    } else {
        u23_refuse(con, b"case", ": missing in");
        return None;
    }
    // The arm-scan — alternate seek-head / list-scan until `esac`.
    let mut seg = carrier;
    loop {
        // SEEK arm-head: the `in`-carrier's own exhausted tail is
        // legal whitespace; a trims-empty segment after it is
        // `;;`/`;` WITHOUT an arm — the malformed grammar class.
        let (aseg, aoff) = loop {
            if seg > n {
                u23_refuse(con, b"case", ": missing esac");
                return None;
            }
            let raw = &segs[seg][..lens[seg]];
            let from = if seg == carrier { pos } else { 0 };
            if u23_trim(&raw[from.min(raw.len())..]).is_empty() {
                if seg == carrier {
                    seg += 1;
                    continue;
                }
                u23_refuse(con, b"case", ": err malformed");
                return None;
            }
            break (seg, from);
        };
        let raw = &segs[aseg][..lens[aseg]];
        let t = u23_trim(&raw[aoff..]);
        let h = u23_head(t);
        if h == b"esac" {
            // `esac` stands bare — `fi`/`done`'s own posture.
            if ops[aseg] != 0 || !u23_rest(&raw[aoff..], 4).is_empty() {
                u23_refuse(con, b"esac", ": err malformed");
                return None;
            }
            c.end = aseg;
            return Some(aseg);
        }
        if h == b"if" || h == b"for" || h == b"while" || h == b"case" {
            u23_refuse(con, h, ": too deep");
            return None;
        }
        if u23_delim(h) || h == b"elif" {
            u23_refuse(con, b"case", ": err malformed");
            return None;
        }
        if t[0] == b'&' {
            // `;&`/`;;&` — the fall-through operators land a
            // `&`-headed segment at arm-start; NOT in scope.
            u23_refuse(con, b"case", ": err parse");
            return None;
        }
        if aseg != i && ops[aseg] != 0 {
            // `&&`/`||` INTO an arm-head — `;;` never gates.
            u23_refuse(con, b"case", ": err malformed");
            return None;
        }
        let (pat_off, pat_len, strip) = match u30_arm_head(con, raw, aoff) {
            Some(v) => v,
            None => return None,
        };
        if c.narms >= CASE_MAX_ARMS {
            u23_refuse(con, b"case", ": too many arms");
            return None;
        }
        c.arms[c.narms] = U30Arm {
            pat_seg: aseg as u8,
            pat_off,
            pat_len,
            strip,
            to: 0,
        };
        c.narms += 1;
        // LIST-scan — the arm's list runs to `;;` or `esac`.
        let mut j = aseg + 1;
        let arm_to = loop {
            if j > n {
                u23_refuse(con, b"case", ": missing esac");
                return None;
            }
            let jr = &segs[j][..lens[j]];
            let jt = u23_trim(jr);
            if jt.is_empty() {
                // `;;` — a connector op riding it is a swallowed
                // `&&`/`||`.
                if ops[j] != 0 {
                    u23_refuse(con, b"case", ": err malformed");
                    return None;
                }
                break j;
            }
            let jh = u23_head(jt);
            if jh == b"esac" {
                if ops[j] != 0 || !u23_rest(jr, 4).is_empty() {
                    u23_refuse(con, b"esac", ": err malformed");
                    return None;
                }
                c.end = j;
                c.arms[c.narms - 1].to = j as u8;
                return Some(j);
            }
            if jh == b"if" || jh == b"for" || jh == b"while" || jh == b"case" {
                u23_refuse(con, jh, ": too deep");
                return None;
            }
            if u23_delim(jh) || jh == b"elif" {
                u23_refuse(con, b"case", ": err malformed");
                return None;
            }
            if jt[0] == b'&' {
                u23_refuse(con, b"case", ": err parse");
                return None;
            }
            j += 1;
        };
        c.arms[c.narms - 1].to = arm_to as u8;
        seg = arm_to + 1;
    }
}

/// One chain-segment's full execution — U19 expansion, the pipe
/// split on the `0x01` sentinel, the produce/consume census, and the
/// stage loop — verbatim the per-segment body `dispatch_line` ran
/// before U23 (now shared with `u23_run_list`'s conditions and
/// bodies). Returns `(keep, ok)`: `keep=false` on the `quit` family,
/// `ok` is the chain verdict (`CMD_FAILED` untouched for a
/// `$…`-only-empty segment — the flag still holds the last EXECUTED
/// command's status, so `$?` reads honestly).
fn u23_run_segment(con: u64, seg: &[u8]) -> (bool, bool) {
    // U19: `$` expansion — AFTER the scan's comment-strip (a `#`
    // tail never reaches this buffer) and BEFORE `dispatch`'s
    // token split; the flag `$?` reads is still the previous
    // segment's (the clear sits below). Expanded bytes never
    // re-enter connector/comment detection. A refused segment
    // fails like any refused command and never dispatches.
    let mut expanded = [0u8; LINE_CAP];
    let seg = match u19_expand(con, seg, &mut expanded) {
        Ok(elen) => &expanded[..elen],
        Err(U19ExpandErr::TooLong) => {
            con_write(con, b"expand");
            refuse_line(con, ": line too long after expansion");
            print("[SHELL] expand too-long\n");
            return (true, false);
        }
        Err(U19ExpandErr::Unterminated) => {
            con_write(con, b"expand");
            refuse_line(con, ": unterminated ${name");
            print("[SHELL] expand unterminated\n");
            return (true, false);
        }
        // U25: substitution runtime refusals — typed like the
        // shared walker's verdicts at the main expansion site.
        Err(U19ExpandErr::SubstUnclosed) => {
            u25_err(con, b"unclosed");
            print("[SHELL] subst unclosed\n");
            return (true, false);
        }
        Err(U19ExpandErr::SubstTooDeep) => {
            u25_err(con, b"too deep");
            print("[SHELL] subst too-deep\n");
            return (true, false);
        }
        Err(U19ExpandErr::SubstNested) => {
            u25_err(con, b"nested");
            print("[SHELL] subst nested\n");
            return (true, false);
        }
        Err(U19ExpandErr::SubstCap) => {
            u25_err(con, b"output cap");
            print("[SHELL] subst output-cap\n");
            return (true, false);
        }
        // U33: the arithmetic arm's own refusal — the `arith:`
        // tail came verbatim out of the shared evaluator.
        Err(U19ExpandErr::Arith(tag)) => {
            u33_err(con, tag);
            return (true, false);
        }
    };
    // A `$…`-only segment can expand to nothing — an empty
    // command succeeds (the `true` verdict) and runs no verb.
    if seg.is_empty() {
        return (true, true);
    }
    // U27: glob expansion — `tmp:`-prefixed wildcard tokens expand
    // against the tmpfs LIST door: AFTER `$`-expansion (spliced
    // metas DO glob), BEFORE the pipe split (0x01 bounds a token
    // too — a pattern can never carry one) and verb dispatch, so a
    // refused pattern runs nothing. Quoted metas de-mark on emit —
    // `'tmp:*'` stays literal.
    let mut globbed = [0u8; LINE_CAP];
    let seg = match u27_glob(con, seg, &mut globbed) {
        Ok(glen) => &globbed[..glen],
        Err(e) => {
            u27_glob_refuse(con, e);
            return (true, false);
        }
    };
    // U21: split the expanded segment on the pipe sentinels —
    // the split happens AFTER expansion so `$`-spliced `|` bytes
    // stay text (expanded output never re-enters connector
    // detection). `|` binds tighter than `;`/`&&`/`||` — `a | b
    // && c` is `(a | b) && c` — and each `;`-segment splits
    // independently; `0x01` is the sentinel (unreachable from
    // the printable-ASCII console, kept verbatim by `u19_expand`
    // since it isn't `$`-syntax).
    let mut stages = [(0usize, 0usize); PIPE_SEGS_MAX];
    let mut nstages = 0usize;
    let mut sfrom = 0usize;
    let mut pipe_over = false;
    for (k, &b) in seg.iter().enumerate() {
        if b != 0x01 {
            continue;
        }
        if nstages >= PIPE_SEGS_MAX - 1 {
            pipe_over = true;
            break;
        }
        stages[nstages] = (sfrom, k);
        nstages += 1;
        sfrom = k + 1;
    }
    if !pipe_over {
        stages[nstages] = (sfrom, seg.len());
        nstages += 1;
    }
    if pipe_over {
        u21_err(con, "pipe", b"malformed");
        print("[SHELL] pipe stages-over\n");
        return (true, false);
    }
    if nstages == 1 {
        unsafe { CMD_FAILED = false; }
        if !dispatch(con, seg) {
            return (false, false);
        }
        return (true, !unsafe { CMD_FAILED });
    }
    // ── the pipeline ──────────────────────────────────────────
    // Stage bounds tighten to the space-trimmed text; an empty
    // stage (`a |`, `| b`, `a | | b`) is the malformed class.
    let mut verbs = [b"".as_slice(); PIPE_SEGS_MAX];
    let mut malformed = false;
    for j in 0..nstages {
        let (s0, e0) = stages[j];
        let st = &seg[s0..e0];
        let mut x = 0usize;
        let mut y = st.len();
        while x < y && st[x] == b' ' {
            x += 1;
        }
        while y > x && st[y - 1] == b' ' {
            y -= 1;
        }
        stages[j] = (s0 + x, s0 + y);
        if x == y {
            malformed = true;
            break;
        }
        verbs[j] = u21_stage_verb(&st[x..y]);
        // An assign-only stage has no verb — no subshell exists
        // for the assignment to die inside, so it's the
        // malformed grammar class, not an unsupported verb.
        if verbs[j].is_empty() {
            malformed = true;
            break;
        }
    }
    if malformed {
        u21_err(con, "pipe", b"malformed");
        print("[SHELL] pipe empty-stage\n");
        return (true, false);
    }
    // The census is a PARSE-time check — before stage 0 ever
    // dispatches, so a refused pipeline runs nothing at all:
    // stage 0 must produce, middles produce+consume, the last
    // consumes. Anything else is `pipe: err unsupported`.
    let mut bad_verb: Option<&[u8]> = None;
    if !u21_produces(verbs[0]) {
        bad_verb = Some(verbs[0]);
    } else if !u21_consumes(verbs[nstages - 1]) {
        bad_verb = Some(verbs[nstages - 1]);
    } else if let Some(v) = verbs[1..nstages - 1]
        .iter()
        .find(|v| !(u21_produces(v) && u21_consumes(v)))
    {
        bad_verb = Some(v);
    }
    if let Some(v) = bad_verb {
        u21_err(con, "pipe", b"unsupported");
        print("[SHELL] pipe refused verb=");
        print(core::str::from_utf8(v).unwrap_or("?"));
        print("\n");
        return (true, false);
    }
    // corr/shell-surface-r1 (F-SS-2): the PIPE_* statics hold ONE
    // pipeline — reaching this executor through a nested
    // `dispatch_line` while an outer stage is still armed (xargs
    // composing `eval`/`time`/`source`, or an ERR trap inside
    // `source`-in-`xargs`) would let the reset below clobber the
    // outer capture and leak the inner last stage to the wire.
    // Refuse `pipe: nested` typed — no reset runs against live
    // state, and a nested non-pipeline segment still composes into
    // the outer stage's capture like always.
    if unsafe { PIPE_CAP || PIPE_IN_ACTIVE } {
        fail();
        con_write(con, b"pipe: nested\r\n");
        print("[SHELL] pipe nested\n");
        return (true, false);
    }
    // Execute left-to-right: a non-last stage's con_write output
    // captures into `PIPE_OUT` (never the wire) and copies to
    // `PIPE_IN` at handoff (producer and consumer never share a
    // buffer). Only the LAST stage's output reaches con. The
    // pipeline's status is the last EXECUTED stage's — a
    // mid-stage failure stops the run and replays the failing
    // stage's staged rows (its refusal evidence isn't lost).
    unsafe {
        PIPE_CAP = false;
        PIPE_IN_ACTIVE = false;
        PIPE_OUT_LEN = 0;
        PIPE_IN_LEN = 0;
        PIPE_OFLOW = false;
    }
    print("[SHELL] pipe stages=");
    print_dec(nstages as u64);
    print("\n");
    let mut pipe_ok = true;
    for j in 0..nstages {
        let last = j + 1 == nstages;
        unsafe {
            PIPE_IN_ACTIVE = j > 0;
            PIPE_OUT_LEN = 0;
            PIPE_OFLOW = false;
            PIPE_CAP = !last;
            CMD_FAILED = false;
        }
        let (s0, e0) = stages[j];
        if !dispatch(con, &seg[s0..e0]) {
            unsafe {
                PIPE_CAP = false;
                PIPE_IN_ACTIVE = false;
            }
            return (false, false);
        }
        let stage_ok = !unsafe { CMD_FAILED };
        let out_len = unsafe { PIPE_OUT_LEN };
        let oflow = unsafe { PIPE_OFLOW };
        unsafe { PIPE_CAP = false; }
        if last {
            // Pipeline status = the last segment's status.
            pipe_ok = stage_ok;
            break;
        }
        if oflow {
            // The truncated staging replays, then the typed
            // refusal — the producer's real rows are shown and
            // the bound is named, never a silent cut.
            let _ = con_write(
                con,
                unsafe { &(&*(&raw const PIPE_OUT))[..out_len] },
            );
            u21_err(con, "pipe", b"too-large");
            print("[SHELL] pipe overflow stage=");
            print_dec(j as u64);
            print("\n");
            pipe_ok = false;
            break;
        }
        if !stage_ok {
            let _ = con_write(
                con,
                unsafe { &(&*(&raw const PIPE_OUT))[..out_len] },
            );
            print("[SHELL] pipe stop stage=");
            print_dec(j as u64);
            print("\n");
            pipe_ok = false;
            break;
        }
        unsafe {
            (&mut *(&raw mut PIPE_IN))[..out_len].copy_from_slice(
                &(&*(&raw const PIPE_OUT))[..out_len],
            );
            PIPE_IN_LEN = out_len;
        }
    }
    unsafe { PIPE_IN_ACTIVE = false; }
    (true, pipe_ok)
}

/// Run segment range `from..to` as a command list — `strip` drops
/// the leading keyword bytes (`if`/`then`/`do`/`else`/`while`) on
/// `from`; interior `&&`/`||`/`;` connectors gate exactly as they do
/// at line level. `LOOP_BREAK`/`LOOP_CONT` bail mid-list (the loop
/// executor notices). `CMD_FAILED` lands on the last executed
/// command's verdict; `false` propagates the `quit` family.
#[inline(never)]
fn u23_run_list(
    con: u64,
    segs: &[[u8; LINE_CAP]; CHAIN_MAX],
    lens: &[usize; CHAIN_MAX],
    ops: &[u8; CHAIN_MAX],
    from: usize,
    to: usize,
    strip: usize,
) -> bool {
    let mut last_ok = true;
    let mut k = from;
    while k < to {
        let mut seg = u23_trim(&segs[k][..lens[k]]);
        if k == from {
            seg = u23_trim(&seg[strip.min(seg.len())..]);
        }
        if !seg.is_empty() {
            let run = if k == from {
                true
            } else {
                match ops[k] {
                    1 => last_ok,
                    2 => !last_ok,
                    _ => true,
                }
            };
            if !run {
                print("[SHELL] chain skip ");
                let mut disp = [0u8; LINE_CAP];
                let mut dl = 0usize;
                for &b in seg {
                    if dl < LINE_CAP {
                        disp[dl] = if b == 0x01 { b'|' } else { u27_lit(b) };
                        dl += 1;
                    }
                }
                print(core::str::from_utf8(&disp[..dl]).unwrap_or("?"));
                print("\n");
                k += 1;
                continue;
            }
            let (keep, ok) = u23_run_segment(con, seg);
            if !keep {
                return false;
            }
            last_ok = ok;
            if unsafe { LOOP_BREAK || LOOP_CONT } {
                return true;
            }
        }
        k += 1;
    }
    true
}

/// Execute a census-approved construct — `if` runs its condition
/// once, `for` iterates the word list, `while` re-evaluates its
/// condition per iteration up to `WHILE_MAX_ITER`.
#[inline(never)]
fn u23_exec(
    con: u64,
    segs: &[[u8; LINE_CAP]; CHAIN_MAX],
    lens: &[usize; CHAIN_MAX],
    ops: &[u8; CHAIN_MAX],
    c: &U23Span,
) -> bool {
    if c.kind == U23_IF {
        // Condition = `head..kw` (strip `if`); the flag it leaves
        // picks the then- or else-list — or neither.
        if !u23_run_list(con, segs, lens, ops, c.head, c.kw, 2) {
            return false;
        }
        if !unsafe { CMD_FAILED } {
            print("[SHELL] if take=then\n");
            u23_run_list(
                con,
                segs,
                lens,
                ops,
                c.kw,
                if c.alt != usize::MAX { c.alt } else { c.end },
                4,
            )
        } else if c.alt != usize::MAX {
            print("[SHELL] if take=else\n");
            u23_run_list(con, segs, lens, ops, c.alt, c.end, 4)
        } else {
            print("[SHELL] if take=none\n");
            true
        }
    } else if c.kind == U23_FOR {
        // The word list expands ONCE (the head is metadata — `$?`
        // inside it reads the prior command, not a prior iteration).
        // `NAME` splices through `u19_store`, the same slot write
        // `u19_assign` takes, so `$NAME` in the body resolves per
        // iteration on the U19 path verbatim.
        let head_txt = u23_trim(&segs[c.head][..lens[c.head]]);
        let mut expanded = [0u8; LINE_CAP];
        let etxt = match u19_expand(con, head_txt, &mut expanded) {
            Ok(l) => &expanded[..l],
            Err(U19ExpandErr::TooLong) => {
                con_write(con, b"expand");
                refuse_line(con, ": line too long after expansion");
                print("[SHELL] expand too-long\n");
                return true;
            }
            Err(U19ExpandErr::Unterminated) => {
                con_write(con, b"expand");
                refuse_line(con, ": unterminated ${name");
                print("[SHELL] expand unterminated\n");
                return true;
            }
            Err(U19ExpandErr::SubstUnclosed) => {
                u25_err(con, b"unclosed");
                print("[SHELL] subst unclosed\n");
                return true;
            }
            Err(U19ExpandErr::SubstTooDeep) => {
                u25_err(con, b"too deep");
                print("[SHELL] subst too-deep\n");
                return true;
            }
            Err(U19ExpandErr::SubstNested) => {
                u25_err(con, b"nested");
                print("[SHELL] subst nested\n");
                return true;
            }
            Err(U19ExpandErr::SubstCap) => {
                u25_err(con, b"output cap");
                print("[SHELL] subst output-cap\n");
                return true;
            }
            Err(U19ExpandErr::Arith(tag)) => {
                u33_err(con, tag);
                return true;
            }
        };
        // U27: the for-words path expands through its own arm, so
        // glob composes here too — post-expansion, pre word-parse.
        // `for f in tmp:a*` iterates the matched names (a refused
        // pattern is the head's refusal: the loop runs nothing).
        let mut globbed = [0u8; LINE_CAP];
        let etxt = match u27_glob(con, etxt, &mut globbed) {
            Ok(glen) => &globbed[..glen],
            Err(e) => {
                u27_glob_refuse(con, e);
                return true;
            }
        };
        let rest = u23_rest(etxt, 3);
        let mut nm = b"".as_slice();
        let mut ws = [(0u8, 0u8); FOR_MAX_WORDS];
        let mut nw = 0usize;
        if !u23_for_parse(con, rest, &mut nm, &mut ws, &mut nw) {
            return true;
        }
        // a-shell-ro-gate-corr (R-SHELL-RO-GATE-REV-1-1): the
        // `u19_store` below bypasses `dispatch`'s assign gate,
        // so under `SCRIPT_RO` the loop variable's prior state is
        // snapshotted and restored/`u19_unset` on EVERY exit —
        // normal end, `break`, `run_list` bail, table-full
        // refuse. Off the flag, `for` keeps POSIX persistence.
        let ro_save = if unsafe { SCRIPT_RO } {
            Some(u19_var_snapshot(nm))
        } else {
            None
        };
        print("[SHELL] ctrl=for words=");
        print_dec(nw as u64);
        print("\n");
        unsafe { LOOP_ACTIVE = true; }
        let mut wi = 0usize;
        while wi < nw {
            let (o, l) = ws[wi];
            // corr/shell-envp-r1 (m-SE-1): the loop var bypasses
            // `u19_assign`, so its word gates the wire alphabet here
            // — a `$( )`- or glob-spliced byte outside 0x20..=0x7e
            // refuses `for: bad byte` (the script runner's class)
            // instead of lodging in the table.
            if !u19_val_wire(&rest[o as usize..(o + l) as usize]) {
                u23_refuse(con, b"for", ": bad byte");
                unsafe { LOOP_ACTIVE = false; }
                if let Some(save) = ro_save {
                    u19_var_restore(nm, save);
                }
                return true;
            }
            if !u19_store(nm, &rest[o as usize..(o + l) as usize]) {
                u23_refuse(con, b"for", ": variable table full (16 vars)");
                unsafe { LOOP_ACTIVE = false; }
                if let Some(save) = ro_save {
                    u19_var_restore(nm, save);
                }
                return true;
            }
            print("[SHELL] for var=");
            print(core::str::from_utf8(nm).unwrap_or("?"));
            print("\n");
            if !u23_run_list(con, segs, lens, ops, c.kw, c.end, 2) {
                unsafe { LOOP_ACTIVE = false; }
                if let Some(save) = ro_save {
                    u19_var_restore(nm, save);
                }
                return false;
            }
            if unsafe { LOOP_BREAK } {
                unsafe { LOOP_BREAK = false; }
                break;
            }
            if unsafe { LOOP_CONT } {
                unsafe { LOOP_CONT = false; }
            }
            wi += 1;
        }
        unsafe { LOOP_ACTIVE = false; }
        if let Some(save) = ro_save {
            u19_var_restore(nm, save);
        }
        true
    } else if c.kind == U30_CASE {
        // WORD expands ONCE and never globs — POSIX's case-word
        // rule: a `*` the expansion splices is data, not a
        // pattern. Arms match top-to-bottom through the shared
        // `u27_match` engine — first match wins, and the arm's
        // list runs `u23_run_list` (a no-match run is a legal
        // empty case — `$?` keeps the prior verdict like every
        // ran-nothing construct).
        let head_seg = &segs[c.head][..lens[c.head]];
        let lead = head_seg
            .iter()
            .position(|&b| b != b' ')
            .unwrap_or(head_seg.len());
        let mut p = lead + 4; // past `case`
        while p < head_seg.len() && head_seg[p] == b' ' {
            p += 1;
        }
        let mut s = p;
        while s < head_seg.len() && head_seg[s] != b' ' {
            s += 1;
        }
        let mut wexp = [0u8; LINE_CAP];
        let mut wbuf = [0u8; LINE_CAP];
        let wlen = match u30_expand(con, &head_seg[p..s], &mut wexp) {
            Some(l) => l,
            None => return true,
        };
        // De-mark the expanded bytes — quoted metas in the word
        // are literals at match time, exactly `u27_glob`'s emit.
        for k in 0..wlen {
            wbuf[k] = u27_lit(wexp[k]);
        }
        let word = &wbuf[..wlen];
        print("[SHELL] ctrl=case arms=");
        print_dec(c.narms as u64);
        print("\n");
        let mut ai = 0usize;
        while ai < c.narms {
            let arm = &c.arms[ai];
            let aseg = u23_trim(&segs[arm.pat_seg as usize][..lens[arm.pat_seg as usize]]);
            let raw = &aseg[arm.pat_off as usize..arm.pat_off as usize + arm.pat_len as usize];
            let mut pb = [0u8; LINE_CAP];
            let plen = match u30_expand(con, raw, &mut pb) {
                Some(l) => l,
                None => return true,
            };
            // `|` alternation — the sentinel split; members keep
            // their `*`/`?`/`[` sentinels for `u27_match`.
            let mut matched = false;
            let mut q = 0usize;
            while q <= plen {
                let e = pb[q..]
                    .iter()
                    .position(|&b| b == 0x01)
                    .map(|x| q + x)
                    .unwrap_or(plen);
                if u27_match(u23_trim(&pb[q..e]), word) {
                    matched = true;
                    break;
                }
                if e == plen {
                    break;
                }
                q = e + 1;
            }
            if matched {
                print("[SHELL] case arm=");
                print_dec(ai as u64);
                print("\n");
                return u23_run_list(
                    con,
                    segs,
                    lens,
                    ops,
                    arm.pat_seg as usize,
                    arm.to as usize,
                    arm.strip as usize,
                );
            }
            ai += 1;
        }
        print("[SHELL] case nomatch\n");
        true
    } else {
        unsafe { LOOP_ACTIVE = true; }
        let mut iter = 0usize;
        loop {
            iter += 1;
            if iter > WHILE_MAX_ITER {
                u23_refuse(con, b"while", ": iteration cap");
                break;
            }
            print("[SHELL] while iter=");
            print_dec(iter as u64);
            print("\n");
            // The condition re-runs whole — its expansion reads
            // `$?`/`$NAME` fresh each iteration (the loop reads
            // honest state, never a cached verdict).
            if !u23_run_list(con, segs, lens, ops, c.head, c.kw, 5) {
                unsafe { LOOP_ACTIVE = false; }
                return false;
            }
            if unsafe { LOOP_BREAK } {
                unsafe { LOOP_BREAK = false; }
                break;
            }
            if unsafe { LOOP_CONT } {
                unsafe { LOOP_CONT = false; }
                continue;
            }
            if unsafe { CMD_FAILED } {
                break;
            }
            if !u23_run_list(con, segs, lens, ops, c.kw, c.end, 2) {
                unsafe { LOOP_ACTIVE = false; }
                return false;
            }
            if unsafe { LOOP_BREAK } {
                unsafe { LOOP_BREAK = false; }
                break;
            }
            if unsafe { LOOP_CONT } {
                unsafe { LOOP_CONT = false; }
            }
        }
        unsafe { LOOP_ACTIVE = false; }
        true
    }
}

/// `break` — bail the innermost (only) loop; outside one it's the
/// `not in a loop` refusal.
#[inline(never)]
fn cmd_break(con: u64) {
    if unsafe { LOOP_ACTIVE } {
        unsafe { LOOP_BREAK = true; }
        print("[SHELL] break\n");
    } else {
        u23_refuse(con, b"break", ": not in a loop");
    }
}

/// `continue` — skip to the next iteration; outside a loop it
/// refuses like `break`.
#[inline(never)]
fn cmd_continue(con: u64) {
    if unsafe { LOOP_ACTIVE } {
        unsafe { LOOP_CONT = true; }
        print("[SHELL] continue\n");
    } else {
        u23_refuse(con, b"continue", ": not in a loop");
    }
}

// ── `test`/`[` — the status-only predicate verb ────────────────────
//
// Grammar (POSIX's core subset): `test E`/`[ E ]` where `E` is
// `!E` | `E -a E` | `E -o E` | `-f|-d|-e PATH` | `-z|-n S` |
// `S =|!= S` | `N -eq|-ne|-lt|-le|-gt|-ge N` | `S`. The verdict
// writes `CMD_FAILED` and prints NOTHING on the console — only the
// COM1 `[SHELL] test ok|fail` marker. `-a` binds tighter than `-o`;
// `!` negates one level (`! !` is `test: unsupported`); a unary op
// without an operand falls back to the bare-string test like POSIX.
// `-f`/`-d`/`-e` ride `fs_stat_typed` — `not-found` is `false` (not
// an error), any other wire ERR is the `test: err <tag>` refusal.

/// `-f`/`-d`/`-e`'s STAT leg on a bound epoch — `None` already
/// printed a typed refusal (`<svc> not registered`, `test: err`,
/// the name bound); `Some(false)` is `not-found`, an honest verdict.
fn u23_test_path(con: u64, op: &[u8], operand: &[u8]) -> Option<bool> {
    let Ok(name) = core::str::from_utf8(operand) else {
        u23_refuse(con, b"test", ": err malformed");
        return None;
    };
    let (svc, path) = resolve_ns(name);
    if path.is_empty() {
        return Some(false);
    }
    if path.len() > VFS_NAME_CAP {
        u23_refuse(con, b"test", ": name exceeds the 32-byte wire bound");
        return None;
    }
    let Some(ep) = u17_epoch(con, "test", svc, path) else {
        return None;
    };
    let v = match fs_stat_typed(ep, path) {
        Ok((_, ty)) => {
            if op == b"-f" {
                Some(ty == D3_VFS_TYPE_FILE)
            } else if op == b"-d" {
                Some(ty == D3_VFS_TYPE_DIR)
            } else {
                Some(true)
            }
        }
        Err(w) => {
            if d3_vfs_err_code(w) == 5 {
                Some(false)
            } else {
                fs_err_show(con, "test", w);
                None
            }
        }
    };
    vfs_bye(ep, None);
    let _ = cnode_revoke(ep);
    v
}

/// One test atom: `!`-negation or a primary (unary file/string op,
/// binary comparison, or the bare-string test). `None` = a typed
/// refusal already printed.
fn u23_test_atom(con: u64, w: &[&[u8]], pos: &mut usize) -> Option<bool> {
    if *pos >= w.len() {
        u23_refuse(con, b"test", ": err malformed");
        return None;
    }
    if w[*pos] == b"!" {
        *pos += 1;
        if *pos >= w.len() {
            u23_refuse(con, b"test", ": err malformed");
            return None;
        }
        if w[*pos] == b"!" {
            u23_refuse(con, b"test", ": unsupported");
            return None;
        }
        return u23_test_atom(con, w, pos).map(|v| !v);
    }
    let t = w[*pos];
    // Unary primaries — only when an operand actually follows (a
    // trailing `-z` is POSIX's bare-string case, always true).
    if *pos + 1 < w.len() {
        let arg = w[*pos + 1];
        if t == b"-f" || t == b"-d" || t == b"-e" {
            *pos += 2;
            return u23_test_path(con, t, arg);
        }
        let unary = if t == b"-z" {
            Some(arg.is_empty())
        } else if t == b"-n" {
            Some(!arg.is_empty())
        } else {
            None
        };
        if unary.is_some() {
            *pos += 2;
            return unary;
        }
    }
    // Binary primaries — `a op b`; the integer ops parse i64.
    if *pos + 2 < w.len() {
        let (l, op, r) = (w[*pos], w[*pos + 1], w[*pos + 2]);
        let binary = if op == b"=" {
            Some(l == r)
        } else if op == b"!=" {
            Some(l != r)
        } else {
            None
        };
        if binary.is_some() {
            *pos += 3;
            return binary;
        }
        if op == b"-eq" || op == b"-ne" || op == b"-lt" || op == b"-le"
            || op == b"-gt" || op == b"-ge"
        {
            let li = core::str::from_utf8(l)
                .ok()
                .and_then(|s| s.parse::<i64>().ok());
            let ri = core::str::from_utf8(r)
                .ok()
                .and_then(|s| s.parse::<i64>().ok());
            let (Some(li), Some(ri)) = (li, ri) else {
                u23_refuse(con, b"test", ": bad integer");
                return None;
            };
            *pos += 3;
            return Some(if op == b"-eq" {
                li == ri
            } else if op == b"-ne" {
                li != ri
            } else if op == b"-lt" {
                li < ri
            } else if op == b"-le" {
                li <= ri
            } else if op == b"-gt" {
                li > ri
            } else {
                li >= ri
            });
        }
    }
    // A binary operator word can't be a bare-string primary — a
    // leading `= x`/`-eq 1` is the malformed-expression class.
    if t == b"=" || t == b"!=" || t == b"-eq" || t == b"-ne" || t == b"-lt"
        || t == b"-le" || t == b"-gt" || t == b"-ge" || t == b"-a" || t == b"-o"
    {
        u23_refuse(con, b"test", ": err malformed");
        return None;
    }
    // The bare-string primary — one word, true iff non-empty.
    *pos += 1;
    Some(!t.is_empty())
}

/// `-a`-level: atoms joined by `-a` (tighter than `-o`).
fn u23_test_and(con: u64, w: &[&[u8]], pos: &mut usize) -> Option<bool> {
    let mut v = u23_test_atom(con, w, pos)?;
    while *pos < w.len() && w[*pos] == b"-a" {
        *pos += 1;
        // Both operands always evaluate — a short-circuit would
        // leave `pos` short of the consumed word and the tail
        // check would read a well-formed `-a` chain as malformed.
        let r = u23_test_atom(con, w, pos)?;
        v = v && r;
    }
    Some(v)
}

/// The expression level: `-a`-groups joined by `-o`.
fn u23_test_or(con: u64, w: &[&[u8]], pos: &mut usize) -> Option<bool> {
    let mut v = u23_test_and(con, w, pos)?;
    while *pos < w.len() && w[*pos] == b"-o" {
        *pos += 1;
        let r = u23_test_and(con, w, pos)?;
        v = v || r;
    }
    Some(v)
}

/// `test EXPR` / `[ EXPR ]` — `bracket` requires the trailing `]`.
/// The console only ever sees a typed refusal; verdicts go to
/// `CMD_FAILED` (and COM1's `test ok|fail` marker).
#[inline(never)]
fn cmd_test(con: u64, arg: Option<&[u8]>, bracket: bool) {
    let arg = arg.unwrap_or(b"");
    let mut w = [b"".as_slice(); TEST_WORDS_MAX];
    let mut nw = 0usize;
    let mut i = 0usize;
    while i < arg.len() {
        while i < arg.len() && arg[i] == b' ' {
            i += 1;
        }
        if i >= arg.len() {
            break;
        }
        let s = i;
        while i < arg.len() && arg[i] != b' ' {
            i += 1;
        }
        if nw >= TEST_WORDS_MAX {
            u23_refuse(con, b"test", ": too many words");
            return;
        }
        w[nw] = &arg[s..i];
        nw += 1;
    }
    if bracket {
        if nw == 0 || w[nw - 1] != b"]" {
            u23_refuse(con, b"[", ": missing ]");
            return;
        }
        nw -= 1;
    }
    let mut pos = 0usize;
    match u23_test_or(con, &w[..nw], &mut pos) {
        Some(v) => {
            if pos != nw {
                u23_refuse(con, b"test", ": err malformed");
                return;
            }
            if !v {
                fail();
            }
            print("[SHELL] test ");
            print(if v { "ok" } else { "fail" });
            print("\n");
        }
        None => {}
    }
}

// ── U19: shell variables — the scripting primitive after U18's
// chains ──────────────────────────────────────────────────────────
//
// A bounded in-shell variable table (in-memory only — never the fs,
// R-U-4 intact) plus `$` expansion inside `dispatch_line`'s
// preprocessor: each segment expands AFTER the scan's comment-strip
// (`#` tails are already dropped) and BEFORE `dispatch`'s verb/arg
// token split — the mandated order. Expansion output never re-
// enters the connector/comment pass (`a;b` out of `$S` is text,
// never a chain), gated-out segments never expand (the `chain
// skip` marker prints the raw `$` text), and `$?` still reads the
// previous command's recorded flag — expansion runs before the
// runner's `CMD_FAILED` clear.
// `export NAME=VAL` / `set NAME=VAL` / bare `NAME=VAL` all assign
// (no separate export table — and `X=ok cmd` keeps the assignment
// persistent: the named carry, no temp-scope). `env`, bare `set`,
// and bare `export` list `NAME=VAL` rows; `unset NAME` removes
// (silent on a miss). `$NAME`/`${NAME}` expand; unknown names
// splice empty — the sh convention, picked over a `refused
// unknown-var` refusal and applied uniformly. `$?` is the last
// command's recorded status (`0`/`1`); `$$` emits a literal `$` —
// the escape for stored text, since write/append/echo/ask/tool
// bodies DO expand (a literal `$NAME` in payload text rides
// `$$`); a `$` not followed by `$`/`?`/`{`/`#`/`@`/`*`/digit/
// name-start stays literal (`cost $-5` keeps `$-5`). U32 re-aims
// the digit case: `$<digit>` is a positional read — inside a
// `source`d frame it binds an arg, outside it expands empty
// (`cost $5` mints `cost ` now — escape with `$$5` to keep the
// literal). Every bound refuses typed — never a silent truncate.

/// The variable table's slot bound — 16 live names.
const SHELL_VARS_MAX: usize = 16;
// a-class2-corr (F-CLASS-2-4): the `u19`/`set` refusal texts bake this
// bound verbatim at both `u19_store` failure sites ("variable table
// full") — pinned equal here so a bound change can never leave a stale
// count on the wire.
const _: () = assert!(SHELL_VARS_MAX == 16);
/// Variable-name bound — `[A-Za-z_][A-Za-z0-9_]*` ≤24 bytes.
const SHELL_VAR_NAME_MAX: usize = 24;
/// Variable-value bound — ≤64 bytes.
const SHELL_VAR_VAL_MAX: usize = 64;

/// The table: parallel name/value arenas + len books — the only
/// U19 statics (no staging reuse; nothing bigger rents them).
static mut SHELL_VAR_NAMES: [[u8; SHELL_VAR_NAME_MAX]; SHELL_VARS_MAX] =
    [[0; SHELL_VAR_NAME_MAX]; SHELL_VARS_MAX];
static mut SHELL_VAR_VALS: [[u8; SHELL_VAR_VAL_MAX]; SHELL_VARS_MAX] =
    [[0; SHELL_VAR_VAL_MAX]; SHELL_VARS_MAX];
static mut SHELL_VAR_NLENS: [u8; SHELL_VARS_MAX] = [0; SHELL_VARS_MAX];
static mut SHELL_VAR_VLENS: [u8; SHELL_VARS_MAX] = [0; SHELL_VARS_MAX];
/// Per-slot export mark — the POSIX split (corr/shell-envp-r1,
/// m-SE-2 + n-SE-1): `run`'s envp stages marked slots only, so
/// bookkeeping binds (`read`/`let`/`getopts`, the `for` var) can
/// never exhaust the 8-entry wire budget nor leak into a child's
/// envp. A plain re-assign keeps the mark — POSIX's export
/// attribute survives `NAME=v`.
static mut SHELL_VAR_EXPORTED: [bool; SHELL_VARS_MAX] = [false; SHELL_VARS_MAX];

/// `[A-Za-z_][A-Za-z0-9_]*` — chars only; the 24-byte bound is a
/// separate refusal class so `set LONG…=v` names the bound, not
/// `malformed name`.
// a-shell-r3-corr: the name shape is the shared crate's own
// `tc::run_name_shape` — one predicate for dispatch AND the census,
// never two copies that can drift (R-SHELL-R3-REV-1-1).
fn u19_name_shape(name: &[u8]) -> bool {
    tc::run_name_shape(name)
}

/// First slot already holding `name`, else `None`.
fn u19_slot(name: &[u8]) -> Option<usize> {
    let names = unsafe { &*(&raw const SHELL_VAR_NAMES) };
    let nlens = unsafe { &*(&raw const SHELL_VAR_NLENS) };
    (0..SHELL_VARS_MAX).find(|&i| {
        nlens[i] > 0 && &names[i][..nlens[i] as usize] == name
    })
}

/// `name`'s value bytes — empty on a miss (the expansion's
/// empty-splice leg reads through here).
fn u19_lookup(name: &[u8]) -> &'static [u8] {
    match u19_slot(name) {
        Some(i) => {
            let vals = unsafe { &*(&raw const SHELL_VAR_VALS) };
            let vlens = unsafe { &*(&raw const SHELL_VAR_VLENS) };
            &vals[i][..vlens[i] as usize]
        }
        None => b"",
    }
}

/// Store `name=val` — the single write path behind `set`, `export`,
/// and the bare `NAME=VAL` assign arm. Every refusal is typed via
/// `refuse_line` (`<verb>: <class>` — the caller picks the tag);
/// `true` on success. Overwrites reuse the slot, so a full table
/// still takes existing-name writes.
#[inline(never)]
fn u19_assign(con: u64, verb: &str, name: &[u8], val: &[u8]) -> bool {
    if !u19_name_shape(name) {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": malformed name");
        return false;
    }
    if name.len() > SHELL_VAR_NAME_MAX {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": name exceeds the 24-byte bound");
        return false;
    }
    if val.len() > SHELL_VAR_VAL_MAX {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": value exceeds the 64-byte bound");
        return false;
    }
    // corr/shell-envp-r1 (m-SE-1): a value byte outside the wire
    // alphabet refuses AT BIND — `<verb>: bad byte`, the script
    // runner's own class — so `read`'s pipe rows and `$(cmd)`
    // splices can never lodge a byte `run`'s envp can't carry
    // (before this gate that refusal surfaced inside spawn_runv's
    // pack probe as generic `malformed` AFTER pm_open).
    if !u19_val_wire(val) {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": bad byte");
        return false;
    }
    if !u19_store(name, val) {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": variable table full (16 vars)");
        return false;
    }
    print("[SHELL] var set ");
    print(core::str::from_utf8(name).unwrap_or("?"));
    print("\n");
    true
}

/// The raw slot write behind `u19_assign` — U23's `for` variable
/// takes the same path so `$NAME` resolves on one expansion leg.
/// Callers validate name/val lengths first; `false` is the table-
/// full verdict (overwrites reuse the slot and always fit).
fn u19_store(name: &[u8], val: &[u8]) -> bool {
    let (i, fresh) = match u19_slot(name) {
        Some(i) => (i, false),
        None => {
            let nlens = unsafe { &*(&raw const SHELL_VAR_NLENS) };
            match (0..SHELL_VARS_MAX).find(|&i| nlens[i] == 0) {
                Some(i) => (i, true),
                None => return false,
            }
        }
    };
    let names = unsafe { &mut *(&raw mut SHELL_VAR_NAMES) };
    let vals = unsafe { &mut *(&raw mut SHELL_VAR_VALS) };
    let nlens = unsafe { &mut *(&raw mut SHELL_VAR_NLENS) };
    let vlens = unsafe { &mut *(&raw mut SHELL_VAR_VLENS) };
    names[i][..name.len()].copy_from_slice(name);
    nlens[i] = name.len() as u8;
    vals[i][..val.len()].copy_from_slice(val);
    vlens[i] = val.len() as u8;
    if fresh {
        // A minted slot starts shell-local (m-SE-2) — only `export`
        // arms the mark; `for`/`restore` writes never mint one.
        let exp = unsafe { &mut *(&raw mut SHELL_VAR_EXPORTED) };
        exp[i] = false;
    }
    true
}

/// The envp wire alphabet — the contract's printable-ASCII field
/// (0x20..=0x7E) verbatim, gated at bind time (m-SE-1).
fn u19_val_wire(val: &[u8]) -> bool {
    val.iter().all(|&b| (0x20..=0x7e).contains(&b))
}

/// Arm `name`'s export mark — `run` stages marked slots only
/// (m-SE-2). No-op on a miss: `cmd_export` binds before marking.
fn u19_mark_exported(name: &[u8]) {
    if let Some(i) = u19_slot(name) {
        let exp = unsafe { &mut *(&raw mut SHELL_VAR_EXPORTED) };
        exp[i] = true;
    }
}

/// Remove `name` — a miss is a silent success (the unset
/// convention); survivors shift so `env` keeps insertion order.
#[inline(never)]
fn u19_unset(name: &[u8]) {
    let Some(i) = u19_slot(name) else {
        return;
    };
    let names = unsafe { &mut *(&raw mut SHELL_VAR_NAMES) };
    let vals = unsafe { &mut *(&raw mut SHELL_VAR_VALS) };
    let nlens = unsafe { &mut *(&raw mut SHELL_VAR_NLENS) };
    let vlens = unsafe { &mut *(&raw mut SHELL_VAR_VLENS) };
    let exp = unsafe { &mut *(&raw mut SHELL_VAR_EXPORTED) };
    for j in i..SHELL_VARS_MAX - 1 {
        names[j] = names[j + 1];
        vals[j] = vals[j + 1];
        nlens[j] = nlens[j + 1];
        vlens[j] = vlens[j + 1];
        exp[j] = exp[j + 1];
    }
    nlens[SHELL_VARS_MAX - 1] = 0;
    vlens[SHELL_VARS_MAX - 1] = 0;
    exp[SHELL_VARS_MAX - 1] = false;
    print("[SHELL] var unset ");
    print(core::str::from_utf8(name).unwrap_or("?"));
    print("\n");
}

/// a-shell-ro-gate-corr (R-SHELL-RO-GATE-REV-1-1): under
/// `SCRIPT_RO` the `for` executor snapshots the loop variable's
/// prior slot — `Some((bytes, len, exported))` when the name was
/// bound, `None` when it was absent — and `u19_var_restore` puts
/// that state back on every exit path so a ReadOnly script leaves
/// `SHELL_VAR` exactly as it found it. Interactive `for` keeps
/// POSIX's persistent binding (the snapshot only arms under the
/// flag). corr/shell-envp-r1: the export mark rides the snapshot —
/// a body `unset`+remint otherwise loses it.
#[inline(never)]
fn u19_var_snapshot(name: &[u8]) -> Option<([u8; SHELL_VAR_VAL_MAX], usize, bool)> {
    let i = u19_slot(name)?;
    let vals = unsafe { &*(&raw const SHELL_VAR_VALS) };
    let vlens = unsafe { &*(&raw const SHELL_VAR_VLENS) };
    let exp = unsafe { &*(&raw const SHELL_VAR_EXPORTED) };
    let vlen = vlens[i] as usize;
    let mut buf = [0u8; SHELL_VAR_VAL_MAX];
    buf[..vlen].copy_from_slice(&vals[i][..vlen]);
    Some((buf, vlen, exp[i]))
}

/// Restore a `u19_var_snapshot` — rewrite the saved bytes (and
/// re-arm the export mark) when the slot existed (the post-loop
/// `u19_store` reuses `name`'s live slot, so it cannot run out of
/// table), `u19_unset` when the loop minted the name.
#[inline(never)]
fn u19_var_restore(name: &[u8], save: Option<([u8; SHELL_VAR_VAL_MAX], usize, bool)>) {
    match save {
        Some((buf, len, exp)) => {
            // corr/shell-surface-r1 (F-SS-6): the store CAN miss now
            // — a body that `unset` `name` and filled the table
            // makes the restore mint a slot, and a full table
            // refuses. Void exit-path restore can't surface a
            // refusal; journal the drop instead of swallowing it.
            if !u19_store(name, &buf[..len]) {
                print("[SHELL] var restore dropped\n");
            } else if exp {
                u19_mark_exported(name);
            }
        }
        None => u19_unset(name),
    }
}

/// `NAME=VAL` rows in insertion order — the `env` / bare `set` /
/// bare `export` list. corr/shell-envp-r2 (n-SE-R1-2): an exported
/// row carries a `* ` mark column so the bare list shows which vars
/// `run` will ship; unmarked rows print unchanged.
#[inline(never)]
fn u19_list(con: u64) {
    let names = unsafe { &*(&raw const SHELL_VAR_NAMES) };
    let vals = unsafe { &*(&raw const SHELL_VAR_VALS) };
    let nlens = unsafe { &*(&raw const SHELL_VAR_NLENS) };
    let vlens = unsafe { &*(&raw const SHELL_VAR_VLENS) };
    let exported = unsafe { &*(&raw const SHELL_VAR_EXPORTED) };
    for i in 0..SHELL_VARS_MAX {
        if nlens[i] == 0 {
            continue;
        }
        if exported[i] {
            con_write(con, b"* ");
        }
        con_write(con, &names[i][..nlens[i] as usize]);
        con_write(con, b"=");
        con_write(con, &vals[i][..vlens[i] as usize]);
        con_write(con, b"\r\n");
    }
}

/// `env` — list the variable table (arguments earn `usage:`).
#[inline(never)]
fn cmd_env(con: u64, arg: Option<&str>) {
    if arg.map(|a| !a.trim().is_empty()).unwrap_or(false) {
        refuse_line(con, "usage: env");
        return;
    }
    u19_list(con);
}

/// `set` — bare lists; `NAME=VAL` assigns (operand is the whole
/// rest of the line, so quoted multi-word values land whole).
#[inline(never)]
fn cmd_set(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    if arg.is_empty() {
        u19_list(con);
        return;
    }
    let Some((n, v)) = arg.split_once('=') else {
        refuse_line(con, "usage: set <name=val>");
        return;
    };
    u19_assign(con, "set", n.as_bytes(), v.as_bytes());
}

/// `export` — the POSIX mark leg (corr/shell-envp-r1, m-SE-2):
/// `export NAME=V` assigns AND arms the var for `run` envp
/// propagation; `export NAME` arms an existing binding, or mints
/// `NAME=` marked (create-on-export, the dash shape); bare `export`
/// lists the table. `set`/`read`/`let`/`getopts`/`for` binds stay
/// shell-local — a re-assign keeps a slot's mark.
#[inline(never)]
fn cmd_export(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    if arg.is_empty() {
        u19_list(con);
        return;
    }
    match arg.split_once('=') {
        Some((n, v)) => {
            if u19_assign(con, "export", n.as_bytes(), v.as_bytes()) {
                u19_mark_exported(n.as_bytes());
            }
        }
        None => {
            if arg.contains(' ') {
                refuse_line(con, "usage: export <name=val>");
            } else if u19_slot(arg.as_bytes()).is_some() {
                u19_mark_exported(arg.as_bytes());
            } else if u19_assign(con, "export", arg.as_bytes(), b"") {
                u19_mark_exported(arg.as_bytes());
            }
        }
    }
}

/// `unset <name>` — remove one var (miss is a silent success).
#[inline(never)]
fn cmd_unset(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    if arg.is_empty() || arg.contains(' ') {
        refuse_line(con, "usage: unset <name>");
        return;
    }
    if !u19_name_shape(arg.as_bytes()) {
        con_write(con, b"unset");
        refuse_line(con, ": malformed name");
        return;
    }
    u19_unset(arg.as_bytes());
}

// ── U33: arithmetic expansion — `$((expr))`, `expr`, `let` ──────
//
// The numeric counter the scripting story was missing —
// `i=$((i+1))` inside `while`/`for`, exit-code arithmetic, `if
// [ $((a*2)) -gt 10 ]`. ONE evaluator — a pure recursive descent
// over a pre-lexed token span — serves the `$(( ))` arm inside
// `u19_expand` (riding the same `$(` span grammar and the SHELL_VAR
// resolve machinery — never a second engine, the G17 lesson), the
// `expr` builtin's classic surface (`expr 1 + 2` → `3`), and
// `let`'s `name=expr` words (stores via the U19 assign path
// verbatim).
//
// Grammar (POSIX subset, i64, C precedence — `&&`/`||`/comparisons
// yield 1/0):
//   or  := and ('||' and)*              and := eq  ('&&' eq )*
//   eq  := rel (('=='|'!=') rel)*       rel := add (('<'|'<='|'>='|'>') add)*
//   add := mul (('+'|'-') mul)*         mul := un  (('*'|'/'|'%') un )*
//   un  := '-' un | '+' un | prim       prim := NUM | NAME | '$'NAME | '(' or ')'
//
// Bare names (and the `$name` spelling) resolve against SHELL_VAR
// at EVAL time — unset/EMPTY is 0 (POSIX arith), garbage is the
// `arith: not-numeric` refusal (never a silent 0). `&&`/`||`
// short-circuit lazily: the skipped side still PARSES (grammar
// refusals fire) but never evaluates — no name resolve, no
// div-zero — exactly POSIX's lazy shape.
//
// Every refusal is TYPED — `arith: <tag>`, the sibling
// `subst: <tag>` shape: `div-zero` (`/0`, `%0`), `not-numeric`,
// `op` (`**` `<<` `>>` `&` `|` `~` `++` `--` `=` `?:` `!` and every
// other unlisted op-byte — never silent support), `overflow`
// (checked i64 ops — i64::MIN edges refuse, NEVER wrap), `parse`
// (malformed grammar, trailing tokens, empty `$(( ))`), `too-long`
// (the `ARITH_EXPR_MAX` token cap), `too-deep` (the
// `ARITH_DEPTH_MAX` paren bound). Classic `expr`'s `|`/`&`/`:`/
// `match`/`substr`/`length` string ops sit outside the sanctioned
// set — the same `arith: op` refusal. `$( (…)` with a space stays
// command substitution; `$((` inside `$( )` meets the shared
// walker's ONE-level subst bound (`subst: too deep`) — the
// existing rules verbatim, no special casing. Quoted glob
// sentinels de-mark at the lexer — `'$((2*3))'`/`"$((2*3))"`
// expand on this shell's existing quote rules (quotes never
// suppress `$` expansion here); `?`/`[` stay `op` either way.

/// Token bound for one arith expr — past it the lex refuses
/// `arith: too-long` (the cap keeps the parse provably finite).
const ARITH_EXPR_MAX: usize = 64;
/// Paren-nesting bound — deeper refuses `arith: too-deep`; bounds
/// the descent's own recursion alongside `ARITH_EXPR_MAX`.
const ARITH_DEPTH_MAX: usize = 8;

/// One lexed atom — `Num` carries its checked i64 literal; `Name`
/// carries a (start, len) byte span into the expr (resolution is
/// eval-time, never lex-time — a dead `&&`/`||` side must not
/// resolve).
#[derive(Clone, Copy, PartialEq)]
enum ATok {
    Num(i64),
    Name(u8, u8),
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Lt,
    Le,
    Eq,
    Ne,
    Ge,
    Gt,
    And,
    Or,
    LP,
    RP,
}

/// The lexer — a whitespace-skipping walk over the expr text into
/// the fixed token span. Two-byte operators read greedily; every
/// unlisted op-byte (incl. `**`/`<<`/`>>`, bare `&`/`|`/`=`/`!`,
/// `++`/`--`, `~`/`?`/`:`/`;`/`,`/quote braces) is the `arith: op`
/// refusal; literals accumulate under checked ops →
/// `arith: overflow`; the U27 quoted-meta sentinels de-mark so a
/// quoted `*` still multiplies.
fn u33_lex(s: &[u8], toks: &mut [ATok; ARITH_EXPR_MAX]) -> Result<usize, &'static [u8]> {
    let mut n = 0usize;
    let mut i = 0usize;
    macro_rules! push {
        ($t:expr) => {{
            if n >= ARITH_EXPR_MAX {
                return Err(b"too-long");
            }
            toks[n] = $t;
            n += 1;
        }};
    }
    while i < s.len() {
        let c = match s[i] {
            GLOB_QSTAR => b'*',
            GLOB_QQUEST => b'?',
            GLOB_QLBRACK => b'[',
            c => c,
        };
        if c == b' ' || c == b'\t' {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let mut v: i64 = 0;
            while i < s.len() && s[i].is_ascii_digit() {
                v = v
                    .checked_mul(10)
                    .and_then(|m| m.checked_add((s[i] - b'0') as i64))
                    .ok_or(b"overflow" as &[u8])?;
                i += 1;
            }
            push!(ATok::Num(v));
            continue;
        }
        let name0 = c.is_ascii_alphabetic() || c == b'_';
        let dollar = c == b'$'
            && s.get(i + 1)
                .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'_');
        if name0 || dollar {
            let st = if dollar { i + 1 } else { i };
            i = st + 1;
            while i < s.len() && (s[i].is_ascii_alphanumeric() || s[i] == b'_') {
                i += 1;
            }
            push!(ATok::Name(st as u8, (i - st) as u8));
            continue;
        }
        let c2 = s.get(i + 1).copied();
        match c {
            b'+' => {
                if c2 == Some(b'+') {
                    return Err(b"op");
                }
                push!(ATok::Add);
                i += 1;
            }
            b'-' => {
                if c2 == Some(b'-') {
                    return Err(b"op");
                }
                push!(ATok::Sub);
                i += 1;
            }
            b'*' => {
                if c2 == Some(b'*') {
                    return Err(b"op");
                }
                push!(ATok::Mul);
                i += 1;
            }
            b'/' => {
                push!(ATok::Div);
                i += 1;
            }
            b'%' => {
                push!(ATok::Mod);
                i += 1;
            }
            b'<' => {
                if c2 == Some(b'<') {
                    return Err(b"op");
                }
                if c2 == Some(b'=') {
                    push!(ATok::Le);
                    i += 2;
                } else {
                    push!(ATok::Lt);
                    i += 1;
                }
            }
            b'>' => {
                if c2 == Some(b'>') {
                    return Err(b"op");
                }
                if c2 == Some(b'=') {
                    push!(ATok::Ge);
                    i += 2;
                } else {
                    push!(ATok::Gt);
                    i += 1;
                }
            }
            b'=' => {
                if c2 == Some(b'=') {
                    push!(ATok::Eq);
                    i += 2;
                } else {
                    return Err(b"op");
                }
            }
            b'!' => {
                if c2 == Some(b'=') {
                    push!(ATok::Ne);
                    i += 2;
                } else {
                    return Err(b"op");
                }
            }
            b'&' => {
                if c2 == Some(b'&') {
                    push!(ATok::And);
                    i += 2;
                } else {
                    return Err(b"op");
                }
            }
            b'|' => {
                if c2 == Some(b'|') {
                    push!(ATok::Or);
                    i += 2;
                } else {
                    return Err(b"op");
                }
            }
            b'(' => {
                push!(ATok::LP);
                i += 1;
            }
            b')' => {
                push!(ATok::RP);
                i += 1;
            }
            _ => return Err(b"op"),
        }
    }
    Ok(n)
}

/// The descent state — a pos-cursor over the lexed span; `live`
/// gates the eval-time side-effects (name resolution, div-zero) so
/// a short-circuited `&&`/`||` side parses without evaluating.
struct U33P<'a> {
    e: &'a [u8],
    toks: &'a [ATok],
    pos: usize,
    depth: usize,
    live: bool,
}

fn u33_or(p: &mut U33P) -> Result<i64, &'static [u8]> {
    let mut acc = u33_and(p)?;
    while p.toks.get(p.pos) == Some(&ATok::Or) {
        p.pos += 1;
        let save = p.live;
        if acc != 0 {
            p.live = false;
        }
        let r = u33_and(p)?;
        p.live = save;
        if save {
            acc = if acc != 0 || r != 0 { 1 } else { 0 };
        }
    }
    Ok(acc)
}

fn u33_and(p: &mut U33P) -> Result<i64, &'static [u8]> {
    let mut acc = u33_eq(p)?;
    while p.toks.get(p.pos) == Some(&ATok::And) {
        p.pos += 1;
        let save = p.live;
        if acc == 0 {
            p.live = false;
        }
        let r = u33_eq(p)?;
        p.live = save;
        if save {
            acc = if acc != 0 && r != 0 { 1 } else { 0 };
        }
    }
    Ok(acc)
}

fn u33_eq(p: &mut U33P) -> Result<i64, &'static [u8]> {
    let mut acc = u33_rel(p)?;
    loop {
        let eq = match p.toks.get(p.pos) {
            Some(&ATok::Eq) => true,
            Some(&ATok::Ne) => false,
            _ => break,
        };
        p.pos += 1;
        let r = u33_rel(p)?;
        if p.live {
            acc = if eq == (acc == r) { 1 } else { 0 };
        }
    }
    Ok(acc)
}

fn u33_rel(p: &mut U33P) -> Result<i64, &'static [u8]> {
    let mut acc = u33_add(p)?;
    loop {
        let t = p.toks.get(p.pos).copied();
        if t != Some(ATok::Lt) && t != Some(ATok::Le) && t != Some(ATok::Gt) && t != Some(ATok::Ge)
        {
            break;
        }
        p.pos += 1;
        let r = u33_add(p)?;
        if p.live {
            acc = if match t.unwrap_or(ATok::RP) {
                ATok::Lt => acc < r,
                ATok::Le => acc <= r,
                ATok::Gt => acc > r,
                _ => acc >= r,
            } {
                1
            } else {
                0
            };
        }
    }
    Ok(acc)
}

fn u33_add(p: &mut U33P) -> Result<i64, &'static [u8]> {
    let mut acc = u33_mul(p)?;
    loop {
        let add = match p.toks.get(p.pos) {
            Some(&ATok::Add) => true,
            Some(&ATok::Sub) => false,
            _ => break,
        };
        p.pos += 1;
        let r = u33_mul(p)?;
        if p.live {
            acc = if add {
                acc.checked_add(r)
            } else {
                acc.checked_sub(r)
            }
            .ok_or(b"overflow" as &[u8])?;
        }
    }
    Ok(acc)
}

fn u33_mul(p: &mut U33P) -> Result<i64, &'static [u8]> {
    let mut acc = u33_unary(p)?;
    loop {
        let t = p.toks.get(p.pos).copied();
        if t != Some(ATok::Mul) && t != Some(ATok::Div) && t != Some(ATok::Mod) {
            break;
        }
        p.pos += 1;
        let r = u33_unary(p)?;
        if p.live {
            if t == Some(ATok::Mul) {
                acc = acc.checked_mul(r).ok_or(b"overflow" as &[u8])?;
            } else {
                if r == 0 {
                    return Err(b"div-zero");
                }
                acc = if t == Some(ATok::Div) {
                    acc.checked_div(r)
                } else {
                    acc.checked_rem(r)
                }
                .ok_or(b"overflow" as &[u8])?;
            }
        }
    }
    Ok(acc)
}

fn u33_unary(p: &mut U33P) -> Result<i64, &'static [u8]> {
    match p.toks.get(p.pos).copied() {
        Some(ATok::Sub) => {
            p.pos += 1;
            let v = u33_unary(p)?;
            if p.live {
                v.checked_neg().ok_or(b"overflow" as &[u8])
            } else {
                Ok(0)
            }
        }
        Some(ATok::Add) => {
            p.pos += 1;
            u33_unary(p)
        }
        _ => u33_prim(p),
    }
}

fn u33_prim(p: &mut U33P) -> Result<i64, &'static [u8]> {
    match p.toks.get(p.pos).copied() {
        Some(ATok::Num(v)) => {
            p.pos += 1;
            Ok(v)
        }
        Some(ATok::Name(st, ln)) => {
            p.pos += 1;
            if !p.live {
                return Ok(0);
            }
            let raw = u19_lookup(&p.e[st as usize..st as usize + ln as usize]);
            // unset/EMPTY → 0 (POSIX arith); garbage → not-numeric.
            let mut a = 0usize;
            let mut b = raw.len();
            while a < b && raw[a] == b' ' {
                a += 1;
            }
            while b > a && raw[b - 1] == b' ' {
                b -= 1;
            }
            if a == b {
                return Ok(0);
            }
            core::str::from_utf8(&raw[a..b])
                .ok()
                .and_then(|s| s.parse::<i64>().ok())
                .ok_or(b"not-numeric" as &[u8])
        }
        Some(ATok::LP) => {
            p.pos += 1;
            p.depth += 1;
            if p.depth > ARITH_DEPTH_MAX {
                return Err(b"too-deep");
            }
            let v = u33_or(p)?;
            if p.toks.get(p.pos) != Some(&ATok::RP) {
                return Err(b"parse");
            }
            p.pos += 1;
            p.depth -= 1;
            Ok(v)
        }
        _ => Err(b"parse"),
    }
}

/// The evaluator — ONE engine behind `$(( ))`, `expr`, and `let`:
/// lex → descend → the trailing-cursor check (leftover tokens are
/// `arith: parse`, never silently dropped).
fn u33_eval(s: &[u8]) -> Result<i64, &'static [u8]> {
    let mut toks = [ATok::RP; ARITH_EXPR_MAX];
    let n = u33_lex(s, &mut toks)?;
    if n == 0 {
        return Err(b"parse");
    }
    let mut p = U33P {
        e: s,
        toks: &toks[..n],
        pos: 0,
        depth: 0,
        live: true,
    };
    let v = u33_or(&mut p)?;
    if p.pos != n {
        return Err(b"parse");
    }
    Ok(v)
}

/// i64 → decimal ASCII in a caller buffer — sign + magnitude, the
/// `get_mut` posture (`print_dec`'s unsigned-only sibling).
fn u33_fmt_i64(v: i64, out: &mut [u8; 24]) -> usize {
    let mut mag = v.unsigned_abs();
    let mut i = 24usize;
    loop {
        i -= 1;
        if let Some(slot) = out.get_mut(i) {
            *slot = b'0' + (mag % 10) as u8;
        }
        mag /= 10;
        if mag == 0 {
            break;
        }
    }
    if v < 0 {
        i -= 1;
        if let Some(slot) = out.get_mut(i) {
            *slot = b'-';
        }
    }
    let n = 24 - i;
    out.copy_within(i..24, 0);
    n
}

/// The arith family's typed refusal — `arith: <tag>` on the console
/// + the serial tag (the sibling `u25_err` shape verbatim).
#[inline(never)]
fn u33_err(con: u64, tag: &'static [u8]) {
    fail();
    con_write(con, b"arith: ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] arith tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// `expr E` — the classic builtin on the SAME evaluator: the whole
/// arg is one arith text (`expr 1 + 2`, `expr '4 * 5'` — the scan's
/// quote-strip makes both spellings the same bytes). Prints the
/// i64; the exit class is POSIX's — nonzero value → success, 0 →
/// `fail()` (`$?`=1); every refusal is the evaluator's
/// `arith: <tag>` (the POSIX error→2 class carried typed).
#[inline(never)]
fn cmd_expr(con: u64, arg: Option<&str>) {
    let Some(s) = arg else {
        u23_refuse(con, b"expr", ": err malformed");
        return;
    };
    match u33_eval(s.as_bytes()) {
        Ok(v) => {
            let mut nb = [0u8; 24];
            let nlen = u33_fmt_i64(v, &mut nb);
            con_write(con, &nb[..nlen]);
            con_write(con, b"\r\n");
            if v == 0 {
                fail();
            }
        }
        Err(tag) => u33_err(con, tag),
    }
}

/// `let "n=e" [n=e ..]` — each space-separated word runs the SAME
/// evaluator: `name=expr` stores the i64 through the U19 assign
/// path verbatim (name-shape/bound refusals ride `<verb>=let`), a
/// bare word evaluates without a store. The exit class is POSIX's —
/// the LAST word's value nonzero → success, 0 → `fail()`. `=`
/// stays `arith: op` INSIDE an expr — the word split is the verb's
/// own operand grammar, never a second evaluator's assignment op.
#[inline(never)]
fn cmd_let(con: u64, arg: Option<&str>) {
    let Some(s) = arg else {
        u23_refuse(con, b"let", ": err malformed");
        return;
    };
    let mut last = 1i64;
    let mut any = false;
    for w in s.split(' ') {
        if w.is_empty() {
            continue;
        }
        any = true;
        let (name, expr) = match w.find('=') {
            Some(eq) => (Some(&w[..eq]), &w[eq + 1..]),
            None => (None, w),
        };
        match u33_eval(expr.as_bytes()) {
            Ok(v) => {
                if let Some(name) = name {
                    let mut nb = [0u8; 24];
                    let nlen = u33_fmt_i64(v, &mut nb);
                    if !u19_assign(con, "let", name.as_bytes(), &nb[..nlen]) {
                        return;
                    }
                }
                last = v;
            }
            Err(tag) => {
                u33_err(con, tag);
                return;
            }
        }
    }
    if !any {
        u23_refuse(con, b"let", ": err malformed");
        return;
    }
    if last == 0 {
        fail();
    }
}

// ── U34: `read` — interactive stdin for scripts (POSIX subset) ────
//
// The last interactive primitive the programmable shell was
// missing: one input line into named shell vars so a script can
// prompt (`read -p "y/n: " a; case $a in y) ...;; esac`), collect
// (`read first last`), or iterate console lines at a `while` head.
// ONE input discipline — the same `con_read_line` machinery the
// REPL and `ed` ride, never a second reader — and ONE write path —
// every bind lands through `u19_assign` (name-shape, the 24/64-byte
// bounds, and the 16-slot census refuse verbatim under
// `<verb>=read`). `-r` is a sanctioned no-op: our read is ALWAYS
// raw — a backslash keeps its byte, there is no second escape
// engine to document.
//
// Grammar: `read [-r] [-p PROMPT] NAME [NAME ..]` — `-p` takes the
// NEXT token as the prompt verbatim (≤`READ_PROMPT_MAX`; the quote
// pass's space collapse applies — a multi-word prompt prints its
// first word), other `-x` flag-position tokens → `read: flag`, a
// bare `read` or >`READ_VARS_MAX` names → `read: args`. The IFS
// split (space/tab runs): earlier names take one field each, the
// LAST name takes the remainder verbatim (POSIX), short field
// counts bind empty.
//
// Input source — the honest split:
//   * bare / `;`-chain / construct bodies / `source`d rows → the
//     CONSOLE via `con_read_line` (the scripted-prompt shape);
//   * a pipeline's LAST stage (`cat tmp:f | read v`) → the staged
//     rows through `PIPE_IN`, ONE row per call — `PIPE_IN_ACTIVE`
//     is armed only inside stage dispatch, so the staged form is
//     the row-1 read verbatim; an empty staging (`true | read`)
//     → `read: eof`;
//   * mid-pipe, stage 0, `$( )`, `[[tool:script]]` →
//     `read: no-stdin` — output is captured there, no stdin;
//   * `cmd | while read` can never parse — `while` heads a
//     `;`-segment, never a `|` stage (`while: stray`, the u23
//     grammar); `while read l` iterates CONSOLE lines (each pass
//     blocks for input — the console has no EOF byte — and rides
//     u23's `WHILE_MAX_ITER` bound with read's real status).
//   A staged row without a closing newline still binds the
//   remainder and returns nonzero — the POSIX partial-read verdict
//   (`[SHELL] read eof-tail` journals it); an over-`READ_LINE_MAX`
//   row → `read: too-long`, never a silent truncate.
//
// Bounds are the shell's own: `READ_LINE_MAX`=`LINE_CAP`,
// `READ_VARS_MAX`=`SHELL_VARS_MAX`, `READ_PROMPT_MAX`=`LINE_CAP`.
// Zero wire ops on this door — R-U-4 intact. Re-aim (tmpfs-exec):
// the `0x4B` claim aged out — `D3_VFS_ATTR` `0x4B` is minted on the
// vfs band by tmpfs-exec (Wave B ruling 5), unrelated to `read`.

/// One input line's byte bound — the console's own `LINE_CAP`
/// discipline; over → `read: too-long`, never a silent truncate.
const READ_LINE_MAX: usize = LINE_CAP;
/// Name census bound — the u19 table's own slot count.
const READ_VARS_MAX: usize = SHELL_VARS_MAX;
/// Prompt bound — one arg token can never pass `LINE_CAP` anyway;
/// the const names the bound so the check stays explicit.
const READ_PROMPT_MAX: usize = LINE_CAP;
/// The read family's typed refusal — `read: <tag>` on the console
/// + the serial tag (the `u33_err` shape verbatim).
#[inline(never)]
fn u34_err(con: u64, tag: &'static [u8]) {
    fail();
    con_write(con, b"read: ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] read tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// IFS membership — space and tab are the only separators (the
/// POSIX default; no IFS var override).
fn u34_ifs(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// `read [-r] [-p PROMPT] NAME [NAME ..]` — bind ONE input line
/// into shell vars. Input source, refusals, and the split rule are
/// the section header's.
#[inline(never)]
fn cmd_read(con: u64, arg: Option<&str>) {
    // Context census first — a read that cannot see input bytes
    // refuses before any prompt or binding: mid-pipe or stage 0
    // (PIPE_CAP — output is captured, not console), inside a
    // `$( )` span (SUBST_CAP), or a `[[tool:script]]` row
    // (SCRIPT_CAP).
    if unsafe { PIPE_CAP || SUBST_CAP || SCRIPT_CAP } {
        u34_err(con, b"no-stdin");
        return;
    }
    // Flag + name parse: `-r` the sanctioned no-op, `-p` takes the
    // NEXT token verbatim, any other `-x` in flag position →
    // `read: flag`; once a name lands, `-x` is a name whose shape
    // refusal rides u19's `malformed name` below.
    let mut prompt: Option<&str> = None;
    let mut names: [&str; READ_VARS_MAX] = [""; READ_VARS_MAX];
    let mut nnames = 0usize;
    let mut flags_done = false;
    let mut over_names = false;
    let mut missing_prompt_arg = false;
    if let Some(s) = arg {
        let mut it = s.split(' ').filter(|w| !w.is_empty());
        while let Some(w) = it.next() {
            if !flags_done && w.len() > 1 && w.as_bytes()[0] == b'-' {
                match w {
                    "-r" => continue,
                    "-p" => match it.next() {
                        Some(p) => {
                            prompt = Some(p);
                            continue;
                        }
                        None => {
                            missing_prompt_arg = true;
                            break;
                        }
                    },
                    _ => {
                        u34_err(con, b"flag");
                        return;
                    }
                }
            }
            flags_done = true;
            if nnames >= READ_VARS_MAX {
                over_names = true;
            } else {
                names[nnames] = w;
                nnames += 1;
            }
        }
    }
    if missing_prompt_arg || over_names || nnames == 0 {
        u34_err(con, b"args");
        return;
    }
    if let Some(p) = prompt {
        if p.len() > READ_PROMPT_MAX {
            u34_err(con, b"too-long");
            return;
        }
    }
    // Pre-validate every name BEFORE input is consumed — a doomed
    // bind never eats a console line (the refusal classes are
    // u19_assign's own, in its own order).
    for nm in &names[..nnames] {
        let nb = nm.as_bytes();
        if !u19_name_shape(nb) {
            con_write(con, b"read");
            refuse_line(con, ": malformed name");
            return;
        }
        if nb.len() > SHELL_VAR_NAME_MAX {
            con_write(con, b"read");
            refuse_line(con, ": name exceeds the 24-byte bound");
            return;
        }
    }
    if let Some(p) = prompt {
        con_write(con, p.as_bytes());
    }
    // ONE line: staged rows when a pipeline's last stage armed
    // `PIPE_IN`, else the console's `con_read_line` (its over-cap
    // `usize::MAX` verdict → `read: too-long`; it polls forever on
    // an empty rx ring — the console has no EOF).
    let mut lbuf = [0u8; READ_LINE_MAX];
    let (llen, eof_tail) = match pipe_in() {
        Some(staged) => {
            if staged.is_empty() {
                u34_err(con, b"eof");
                return;
            }
            let rest = staged;
            let (take, term) = match rest.iter().position(|&b| b == b'\n') {
                Some(i) => (i, true),
                None => (rest.len(), false),
            };
            let mut row = &rest[..take];
            if row.last() == Some(&b'\r') {
                row = &row[..row.len() - 1];
            }
            // Wire-pad hygiene: `cat` stages the 8B-word pad as NULs —
            // a shell var can't hold NUL bytes, so a staged row drops
            // them along with the line terminator.
            while row.last() == Some(&0) {
                row = &row[..row.len() - 1];
            }
            if row.len() > READ_LINE_MAX {
                u34_err(con, b"too-long");
                return;
            }
            lbuf[..row.len()].copy_from_slice(row);
            (row.len(), !term)
        }
        None => {
            match con_read_line(con, &mut lbuf) {
                usize::MAX => {
                    u34_err(con, b"too-long");
                    return;
                }
                n => (n, false),
            }
        }
    };
    let line = &lbuf[..llen];
    // IFS trim, then split: earlier names take one field each, the
    // LAST takes the remainder verbatim; short counts bind empty.
    let mut lo = 0usize;
    let mut hi = line.len();
    while lo < hi && u34_ifs(line[lo]) {
        lo += 1;
    }
    while hi > lo && u34_ifs(line[hi - 1]) {
        hi -= 1;
    }
    let mut rest = &line[lo..hi];
    for (i, nm) in names[..nnames].iter().enumerate() {
        let val: &[u8] = if i + 1 == nnames {
            rest
        } else {
            let end = rest
                .iter()
                .position(|&b| u34_ifs(b))
                .unwrap_or(rest.len());
            let field = &rest[..end];
            let mut adv = end;
            while adv < rest.len() && u34_ifs(rest[adv]) {
                adv += 1;
            }
            rest = &rest[adv..];
            field
        };
        if !u19_assign(con, "read", nm.as_bytes(), val) {
            return;
        }
    }
    if eof_tail {
        print("[SHELL] read eof-tail\n");
        fail();
    }
}

/// Expansion failures — the segment never dispatches; the chain
/// sees a refused command (`fail()` marked at print time).
enum U19ExpandErr {
    /// Output would pass `LINE_CAP` — never truncated silent.
    TooLong,
    /// `${` without a closing `}` inside the segment.
    Unterminated,
    /// `$(` whose span the connector scan didn't close — the
    /// shared walker's defensive twin (unreachable on a scanned
    /// line; the parse-time refusal is the real door).
    SubstUnclosed,
    /// `$(` nested inside a `$(...)` span or an already-armed
    /// capture — ONE level is the bound.
    SubstTooDeep,
    /// corr/shell-surface-r1 (F-SS-3): a `$(` expanding while an
    /// outer PIPELINE is mid-stage — arming `SUBST_CAP` there would
    /// splice empty AND let the inner dispatch write the outer
    /// stage's `PIPE_*` statics, so it refuses `subst: nested`.
    SubstNested,
    /// The substitution's captured output passed `SUBST_MAX_OUT`.
    SubstCap,
    /// U33: `$((expr))`'s evaluator refused — the `arith: <tag>`
    /// tail verbatim.
    Arith(&'static [u8]),
}

/// `$`-expansion for one chain segment — see the U19 header for the
/// grammar (`$$`, `$?`, `${NAME}`, `$NAME`, `$(cmd)`, `$((expr))`,
/// literal `$`) plus U32's positional reads (`$N`, `${N}`, `$#`,
/// `$@`, `$*`, `${#}`/`${@}`/`${*}`) — the live `source` frame's args
/// at this same stage, `0`/empty outside one. Writes the expanded
/// command into `out`, returns the used length. `$(cmd)` runs the
/// inner text through `dispatch_line` on `con` with `SUBST_CAP` armed
/// — the capture splices in normalized. `$((expr))` evaluates through
/// the U33 descent and splices the i64 decimal in like any `$`-word.
#[inline(never)]
fn u19_expand(con: u64, seg: &[u8], out: &mut [u8; LINE_CAP]) -> Result<usize, U19ExpandErr> {
    let mut w = 0usize;
    let mut i = 0usize;
    let mut emit = |w: &mut usize, s: &[u8]| -> bool {
        if *w + s.len() > LINE_CAP {
            return false;
        }
        out[*w..*w + s.len()].copy_from_slice(s);
        *w += s.len();
        true
    };
    while i < seg.len() {
        if seg[i] != b'$' {
            if !emit(&mut w, &seg[i..i + 1]) {
                return Err(U19ExpandErr::TooLong);
            }
            i += 1;
            continue;
        }
        match seg.get(i + 1).copied() {
            // `$$` — the literal-`$` escape (payload text's way to
            // keep a dollar byte).
            Some(b'$') => {
                if !emit(&mut w, b"$") {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 2;
            }
            // `$?` — the last executed command's recorded result:
            // the runner clears `CMD_FAILED` only AFTER this call,
            // so the flag read here is the previous segment's.
            Some(b'?') => {
                let st: &[u8] = if unsafe { CMD_FAILED } { b"1" } else { b"0" };
                if !emit(&mut w, st) {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 2;
            }
            // `$\x03` — a `?` quoted in the source arrives as its
            // glob sentinel; a `?` reaching expansion right after a
            // stored `$` is the `$?` status form, never a glob meta
            // (the uniform-$ convention — quotes guard metas and
            // connectors, never `$`-syntax: `'$v'` expands too).
            Some(GLOB_QQUEST) => {
                let st: &[u8] = if unsafe { CMD_FAILED } { b"1" } else { b"0" };
                if !emit(&mut w, st) {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 2;
            }
            // U32 — `$#`/`$@`/`$*` read the innermost live `source`
            // frame at this SAME stage: the remaining count, and the
            // remaining args space-joined. Outside any run they read
            // the empty frame (`$#`→`0`, the joins→``).
            Some(b'#') => {
                let mut d = [0u8; 3];
                let dl = u32_pos_count_bytes(&mut d);
                if !emit(&mut w, &d[..dl]) {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 2;
            }
            Some(b'@') | Some(b'*') => {
                if !emit(&mut w, u32_pos_joined()) {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 2;
            }
            // `${NAME}` — braces bound the name; no `}` is the
            // unterminated refusal.
            Some(b'{') => {
                let close = seg[i + 2..]
                    .iter()
                    .position(|&b| b == b'}')
                    .map(|p| i + 2 + p);
                let Some(close) = close else {
                    return Err(U19ExpandErr::Unterminated);
                };
                // U32 — braces also bound the positional reads:
                // `${N}` (all digits) is arg N of the live frame;
                // `${#}`/`${@}`/`${*}` are the count/joined twins of
                // the unbraced forms. Anything else stays a name
                // lookup (`${#foo}` is NOT POSIX length — a name
                // lookup that misses empty like any other).
                let name = &seg[i + 2..close];
                if name == b"#" {
                    let mut d = [0u8; 3];
                    let dl = u32_pos_count_bytes(&mut d);
                    if !emit(&mut w, &d[..dl]) {
                        return Err(U19ExpandErr::TooLong);
                    }
                } else {
                    let val: &[u8] = if let Some(n) = u32_pos_index(name) {
                        u32_pos(n)
                    } else if name == b"@" || name == b"*" {
                        u32_pos_joined()
                    } else {
                        u19_lookup(&seg[i + 2..close])
                    };
                    if !emit(&mut w, val) {
                        return Err(U19ExpandErr::TooLong);
                    }
                }
                i = close + 1;
            }
            // `$((expr))` — U33 arithmetic: the shared `$(` span
            // grammar already closed it (the inner `(` just
            // depth-counts, so the expr slice is the inner
            // `( ... )` wall), the descent evaluates, the decimal
            // splices in like any `$`-word — refusals carry the
            // `arith:` tag through `U19ExpandErr::Arith`.
            Some(b'(') if seg.get(i + 2) == Some(&b'(') => {
                let close = match u25_subst_close(seg, i) {
                    U25Close::Closed(c) => c,
                    U25Close::TooDeep => {
                        return Err(U19ExpandErr::SubstTooDeep);
                    }
                    U25Close::Unclosed => {
                        return Err(U19ExpandErr::SubstUnclosed);
                    }
                };
                match u33_eval(&seg[i + 3..close - 1]) {
                    Ok(v) => {
                        let mut nb = [0u8; 24];
                        let nlen = u33_fmt_i64(v, &mut nb);
                        if !emit(&mut w, &nb[..nlen]) {
                            return Err(U19ExpandErr::TooLong);
                        }
                        i = close + 1;
                    }
                    Err(tag) => return Err(U19ExpandErr::Arith(tag)),
                }
            }
            // `$(cmd)` — U25 command substitution: the span is
            // already grammar-cleared by the connector scan (ONE
            // level, always closed), so this arm only runs the
            // capture: the inner text re-enters `dispatch_line`
            // with `SUBST_CAP` armed, then the staged output
            // splices in whitespace-normalized. `CMD_FAILED` is
            // saved and restored unconditionally — the
            // substitution's own result never reaches `$?`; the
            // flag the rest of the line sees is the outer
            // command's verdict.
            Some(b'(') => {
                if unsafe { SUBST_CAP } {
                    return Err(U19ExpandErr::SubstTooDeep);
                }
                // corr/shell-surface-r1 (F-SS-3): never arm a
                // capture while an outer PIPELINE is mid-stage —
                // the inner dispatch's con_write would write the
                // outer stage's PIPE_OUT while this splice got
                // nothing. `pipe: nested` already refuses the
                // inner-pipeline arm; a `$(` at u23_run_segment's
                // top expands before any pipe statics arm, so the
                // only reach here is a nested `dispatch_line` leg
                // (xargs/eval/time/source/trap text).
                if unsafe { PIPE_CAP || PIPE_IN_ACTIVE } {
                    return Err(U19ExpandErr::SubstNested);
                }
                let close = match u25_subst_close(seg, i) {
                    U25Close::Closed(c) => c,
                    U25Close::TooDeep => {
                        return Err(U19ExpandErr::SubstTooDeep);
                    }
                    U25Close::Unclosed => {
                        return Err(U19ExpandErr::SubstUnclosed);
                    }
                };
                let saved = unsafe { CMD_FAILED };
                unsafe {
                    SUBST_CAP = true;
                    SUBST_LEN = 0;
                    SUBST_OFLOW = false;
                }
                // `exit`/`quit` inside a substitution only ends the
                // inner dispatch — the splice completes regardless;
                // the outer REPL keeps running (the POSIX subshell
                // shape carried).
                let _ = dispatch_line(con, &seg[i + 2..close]);
                unsafe { SUBST_CAP = false; }
                let oflow = unsafe { SUBST_OFLOW };
                let clen = unsafe { SUBST_LEN };
                unsafe { CMD_FAILED = saved; }
                if oflow {
                    return Err(U19ExpandErr::SubstCap);
                }
                // Whitespace-normalize the capture into the token
                // stream: every ` \t\r\n` run folds to one space,
                // the edges trim (a captured newline can never
                // reach the verb — the runner splits on spaces).
                // Control bytes fold into the run too — a writer's
                // padded `\0` tail (cat's approx buffer emits one)
                // must normalize away, never dispatch as a verb.
                let mut k = 0usize;
                let mut pending_space = false;
                while k < clen {
                    let c = unsafe { (&*(&raw const SUBST_OUT))[k] };
                    if c <= b' ' {
                        pending_space = true;
                    } else {
                        if pending_space && w > 0 {
                            if !emit(&mut w, b" ") {
                                return Err(U19ExpandErr::TooLong);
                            }
                        }
                        pending_space = false;
                        if !emit(&mut w, &[c]) {
                            return Err(U19ExpandErr::TooLong);
                        }
                    }
                    k += 1;
                }
                i = close + 1;
            }
            // U32 — `$N` unbraced is ONE positional digit: `$12`
            // reads arg 1 then a literal `2` (the `${12}` brace is
            // the two-digit form). `$0`/past-the-end read empty, and
            // outside any `source` run every `$<digit>` reads empty
            // — the positional read supersedes U19's literal-digit
            // fold.
            Some(c) if c.is_ascii_digit() => {
                if !emit(&mut w, u32_pos((c - b'0') as usize)) {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 2;
            }
            // `$NAME` — a name-start char begins a name scan;
            // anything else leaves the `$` literal (`$-`, `$x-`).
            Some(c) if c.is_ascii_alphabetic() || c == b'_' => {
                let mut j = i + 2;
                while j < seg.len()
                    && (seg[j].is_ascii_alphanumeric() || seg[j] == b'_')
                {
                    j += 1;
                }
                if !emit(&mut w, u19_lookup(&seg[i + 1..j])) {
                    return Err(U19ExpandErr::TooLong);
                }
                i = j;
            }
            _ => {
                if !emit(&mut w, b"$") {
                    return Err(U19ExpandErr::TooLong);
                }
                i += 1;
            }
        }
    }
    Ok(w)
}

/// `NAME=VAL` command-shape probe for `dispatch`'s leading-assign
/// loop: an `=` past a name-shaped head. Value bound/shape checks
/// stay `u19_assign`'s (the refusal classes live there).
// a-shell-r3-corr: the shape test is the shared crate's
// `tc::run_assign_shape` — the same predicate `script_stage_class`'s
// xargs arm skips on (`stage_verb_rest`), so the census and dispatch
// can never disagree on which leading words are assigns. The (n, v)
// split below is only for the assign side effect itself.
fn u19_assign_shape(head: &[u8]) -> Option<(&[u8], &[u8])> {
    if !tc::run_assign_shape(head) {
        return None;
    }
    let eq = head.iter().position(|&b| b == b'=')?;
    Some((&head[..eq], &head[eq + 1..]))
}

/// A U17 command's provider epoch + its operand marker — `fs_open`'s
/// arm under the verb tag; the `not registered` refusal stays the
/// sibling shape. `Some(ep)` owns the door cap — the caller releases.
#[inline(never)]
fn u17_epoch(con: u64, verb: &str, svc: &str, path: &str) -> Option<u64> {
    let Some(ep) = fs_open(svc) else {
        con_write(con, verb.as_bytes());
        con_write(con, b": ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return None;
    };
    print("[SHELL] ");
    print(svc);
    print(" epoch bound\n");
    print("[SHELL] ");
    print(verb);
    print(" name=");
    print(path);
    Some(ep)
}

/// STAT + OPEN inside a bound epoch — the `head` preflight shape:
/// `is-dir` and a byte-bound over `byte_max` refuse typed BEFORE the
/// open leg (pass `u64::MAX` for verbs whose window is the bound).
/// `Some((fd, flen))` owns the descriptor; `None` already printed.
#[inline(never)]
fn u17_stat_open(
    con: u64,
    verb: &str,
    ep: u64,
    path: &str,
    byte_max: u64,
) -> Option<(u64, u64)> {
    let (flen, ty) = match fs_stat_typed(ep, path) {
        Ok(pair) => pair,
        Err(w) => {
            print(" refused\n");
            u17_err(con, verb, d3_vfs_err_code(w));
            return None;
        }
    };
    if ty == D3_VFS_TYPE_DIR {
        print(" is-dir\n");
        con_write(con, verb.as_bytes());
        refuse_line(con, ": is-dir");
        return None;
    }
    if flen > byte_max {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": too-large");
        print(" verdict=too-large flen=");
        print_dec(flen);
        print("\n");
        return None;
    }
    match fs_open_name(ep, path) {
        Ok(fd) => Some((fd, flen)),
        Err(w) => {
            print(" refused\n");
            u17_err(con, verb, d3_vfs_err_code(w));
            None
        }
    }
}

/// fd close + epoch close + the COM1 release marker — verbatim.
#[inline(never)]
fn u17_release(ep: u64, fd: Option<u64>) {
    vfs_bye(ep, fd);
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

/// Read exactly `want` bytes into `out` through `vfs_read_bulk`'s
/// armed windows (the fs_copy `want`=remaining idiom — a short fill
/// is the wire's `io` class, never a silent hole).
#[inline(never)]
fn u17_read_bytes(
    ep: u64,
    fd: u64,
    want: u64,
    out: &mut [u8],
) -> Result<(), u64> {
    let mut scanned: u64 = 0;
    let mut buf = [0u8; D3_BULK_MAX];
    while scanned < want {
        let n = core::cmp::min(D3_BULK_MAX as u64, want - scanned);
        match userland_rt::vfs_read_bulk(ep, fd, n, &mut buf) {
            Ok(got) if got >= n => {
                out[scanned as usize..scanned as usize + n as usize]
                    .copy_from_slice(&buf[..n as usize]);
                scanned += n;
            }
            Ok(_) => return Err(D3_VFS_ERR_IO),
            Err(code) => return Err(code),
        }
    }
    Ok(())
}

/// `scan_lines`' U17 twin — the same armed-window line grammar with
/// the row bound parameterized (`max_lines` × `DIFF_LINE_LEN`). The
/// bounds check runs BEFORE each delivery — the `max_lines`+1 line
/// or `DIFF_LINE_LEN`+1 byte is `TooLarge`, never a silent drop.
#[inline(never)]
fn u17_scan_lines(
    ep: u64,
    fd: u64,
    flen: u64,
    max_lines: usize,
    on_line: &mut dyn FnMut(&[u8]),
) -> LineScan {
    let mut scanned: u64 = 0;
    let mut lines: usize = 0;
    let mut llen: usize = 0;
    let mut lbuf = [0u8; DIFF_LINE_LEN];
    let mut buf = [0u8; D3_BULK_MAX];
    while scanned < flen {
        let want = core::cmp::min(D3_BULK_MAX as u64, flen - scanned);
        let n = match userland_rt::vfs_read_bulk(ep, fd, want, &mut buf) {
            Ok(n) => n,
            Err(code) => return LineScan::Err { code },
        };
        if n < want {
            return LineScan::Err { code: D3_VFS_ERR_IO };
        }
        scanned += want;
        for &b in &buf[..want as usize] {
            if b == b'\n' {
                lines += 1;
                if lines > max_lines {
                    return LineScan::TooLarge { lines };
                }
                on_line(&lbuf[..llen]);
                llen = 0;
            } else {
                if llen >= DIFF_LINE_LEN {
                    return LineScan::TooLarge { lines };
                }
                lbuf[llen] = b;
                llen += 1;
            }
        }
    }
    // A last line without a trailing newline still counts.
    if llen > 0 {
        lines += 1;
        if lines > max_lines {
            return LineScan::TooLarge { lines };
        }
        on_line(&lbuf[..llen]);
    }
    LineScan::Done { lines }
}

/// Stage `path`'s line rows into `rows`/`lens` through one
/// per-command epoch — the `diff` shared arm. `Some(n)` staged rows;
/// `None` already printed its typed refusal on the console.
#[inline(never)]
fn u17_stage_lines(
    con: u64,
    verb: &str,
    svc: &str,
    path: &str,
    byte_max: u64,
    rows: &mut [[u8; DIFF_LINE_LEN]],
    lens: &mut [u16],
) -> Option<usize> {
    let Some(ep) = u17_epoch(con, verb, svc, path) else {
        return None;
    };
    let Some((fd, flen)) = u17_stat_open(con, verb, ep, path, byte_max)
    else {
        u17_release(ep, None);
        return None;
    };
    let mut n = 0usize;
    let verdict =
        u17_scan_lines(ep, fd, flen, rows.len(), &mut |line: &[u8]| {
            lens[n] = line.len() as u16;
            rows[n][..line.len()].copy_from_slice(line);
            n += 1;
        });
    u17_release(ep, Some(fd));
    match verdict {
        LineScan::Done { .. } => Some(n),
        LineScan::TooLarge { lines } => {
            con_write(con, verb.as_bytes());
            refuse_line(con, ": too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
            None
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u17_err(con, verb, code);
            None
        }
    }
}

/// Stage `path`'s whole body into `out` through one per-command
/// epoch — the `cmp` shared arm (`out.len()` IS the byte bound).
/// `Some(n)` is the byte count; `None` printed its refusal.
#[inline(never)]
fn u17_stage_bytes(
    con: u64,
    verb: &str,
    svc: &str,
    path: &str,
    out: &mut [u8],
) -> Option<usize> {
    let Some(ep) = u17_epoch(con, verb, svc, path) else {
        return None;
    };
    let Some((fd, flen)) =
        u17_stat_open(con, verb, ep, path, out.len() as u64)
    else {
        u17_release(ep, None);
        return None;
    };
    let r = u17_read_bytes(ep, fd, flen, out);
    u17_release(ep, Some(fd));
    match r {
        Ok(()) => Some(flen as usize),
        Err(code) => {
            print(" refused\n");
            u17_err(con, verb, code);
            None
        }
    }
}

/// The shared two-operand preflight — `<verb> <a> <b>` split, ns
/// resolution, and both 32-byte name bounds checked before a door
/// opens. `Some(((svc_a, path_a), (svc_b, path_b)))`.
///
/// U37's flag rule rides here — any `-x` token in the operand text
/// is the unsupported-flag refusal `verb: flag` (`diff` admits no
/// flags; `cmp`'s one flag, `-s`, is already stripped by its
/// caller). Flags lead operands in this grammar; a dash-named file
/// stays reachable through its `tmp:`/`blk:` prefix, which never
/// leads with the dash.
///
/// a-wave5-corr / n-WAVE5-3: the `--` end-of-flags terminator joins
/// — the `done` arm sed/comm/join/fold carry verbatim. Tokens
/// before it are the flag region; `--` itself is consumed; a
/// dash-led token past it is an operand spelling (a dash-named
/// file's own name, never `verb: flag`).
fn u17_two_names<'a>(
    con: u64,
    verb: &str,
    arg: Option<&'a str>,
) -> Option<(&'static str, &'a str, &'static str, &'a str)> {
    let mut ops: [&'a str; 2] = ["", ""];
    let mut nops = 0usize;
    let mut done = false;
    if let Some(raw) = arg {
        for tok in raw.split(' ').filter(|t| !t.is_empty()) {
            if !done && tok == "--" {
                done = true;
            } else if !done && tok.len() > 1 && tok.starts_with('-')
            {
                con_write(con, verb.as_bytes());
                refuse_line(con, ": flag");
                return None;
            } else {
                if nops < ops.len() {
                    ops[nops] = tok;
                }
                nops += 1;
            }
        }
    }
    if nops != 2 {
        con_write(con, b"usage: ");
        con_write(con, verb.as_bytes());
        refuse_line(con, " <a> <b>");
        return None;
    }
    let (a, b) = (ops[0], ops[1]);
    let (svc_a, path_a) = resolve_ns(a);
    let (svc_b, path_b) = resolve_ns(b);
    if path_a.is_empty()
        || path_a.len() > VFS_NAME_CAP
        || path_b.is_empty()
        || path_b.len() > VFS_NAME_CAP
    {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": name exceeds the 32-byte wire bound");
        return None;
    }
    Some((svc_a, path_a, svc_b, path_b))
}

/// `diff <a> <b>` — line-oriented difference on the staged halves:
/// `---` marks each hunk, `< ` rows are lines found only in `a`,
/// `> ` rows lines found only in `b`, then the `files differ` /
/// `files identical` verdict. The matcher is greedy and bounded —
/// smallest `(di+dj)` ≤ `2*DIFF_SYNC_MAX` whose rows compare equal
/// resyncs; a stalemate drains both remainders as the closing hunk.
/// Not minimal-edit (named honest) — every emitted row is still a
/// real staged line. No flags — a `-x` token is `u17_two_names`'s
/// `diff: flag` refusal (U37).
#[inline(never)]
fn cmd_diff(con: u64, arg: Option<&str>) {
    let Some((svc_a, path_a, svc_b, path_b)) =
        u17_two_names(con, "diff", arg)
    else {
        return;
    };
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (rows_a, rows_b) = stage.split_at_mut(DIFF_MAX_LINES);
    let (lens_a, lens_b) = lens.split_at_mut(DIFF_MAX_LINES);
    let Some(na) = u17_stage_lines(
        con, "diff", svc_a, path_a, DIFF_MAX_BYTES, rows_a, lens_a,
    ) else {
        return;
    };
    let Some(nb) = u17_stage_lines(
        con, "diff", svc_b, path_b, DIFF_MAX_BYTES, rows_b, lens_b,
    ) else {
        return;
    };
    let mut i = 0usize;
    let mut j = 0usize;
    let mut differ = false;
    while i < na || j < nb {
        if i < na
            && j < nb
            && lens_a[i] == lens_b[j]
            && rows_a[i][..lens_a[i] as usize]
                == rows_b[j][..lens_b[j] as usize]
        {
            i += 1;
            j += 1;
            continue;
        }
        // Bounded resync — the smallest di+dj with an equal pair at
        // (i+di, j+dj); none found drains the remainders verbatim.
        let mut sync: Option<(usize, usize)> = None;
        let mut dsum = 1usize;
        while dsum <= 2 * DIFF_SYNC_MAX && sync.is_none() {
            let mut di = 0usize;
            while di <= DIFF_SYNC_MAX && di <= dsum {
                let dj = dsum - di;
                if dj <= DIFF_SYNC_MAX
                    && i + di < na
                    && j + dj < nb
                    && lens_a[i + di] == lens_b[j + dj]
                    && rows_a[i + di][..lens_a[i + di] as usize]
                        == rows_b[j + dj][..lens_b[j + dj] as usize]
                {
                    sync = Some((di, dj));
                    break;
                }
                di += 1;
            }
            dsum += 1;
        }
        let (di, dj) = sync.unwrap_or((na - i, nb - j));
        con_line(con, "---");
        for k in 0..di {
            con_write(con, b"< ");
            con_write_utf8(con, &rows_a[i + k][..lens_a[i + k] as usize]);
            con_write(con, b"\r\n");
        }
        for k in 0..dj {
            con_write(con, b"> ");
            con_write_utf8(con, &rows_b[j + k][..lens_b[j + k] as usize]);
            con_write(con, b"\r\n");
        }
        differ = true;
        i += di;
        j += dj;
    }
    if differ {
        fail();
    }
    con_line(con, if differ { "files differ" } else { "files identical" });
    print(" verdict=");
    print(if differ { "differ" } else { "identical" });
    print("\n");
}

/// `cmp [-s] <a> <b>` — byte compare on two staged flat halves: the
/// first mismatch reports `differ: byte N line M` (1-based POSIX
/// offsets, the line counted in `a`); an equal common prefix of
/// unequal lengths reports `EOF on <shorter> byte N line M`;
/// `identical` closes the equal case. `CMP_MAX_BYTES` is the
/// staging bound.
///
/// U37's minimal flag subset — a leading `-s` arms the silent leg:
/// verdict by `$?` alone, console rows suppressed, COM1 journals
/// still carried. `-l` and every other `-x` token refuse
/// `cmp: flag` inside `u17_two_names`.
#[inline(never)]
fn cmd_cmp(con: u64, arg: Option<&str>) {
    let mut rest = arg.unwrap_or("").trim_start();
    let mut silent = false;
    while let Some(r) = rest.strip_prefix("-s") {
        if !r.is_empty() && !r.starts_with(' ') {
            break;
        }
        silent = true;
        rest = r.trim_start();
    }
    let arg = if silent { Some(rest) } else { arg };
    let Some((svc_a, path_a, svc_b, path_b)) =
        u17_two_names(con, "cmp", arg)
    else {
        return;
    };
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let flat = unsafe {
        core::slice::from_raw_parts_mut(
            stage.as_mut_ptr().cast::<u8>(),
            SORT_LINE_MAX * SORT_LINE_LEN,
        )
    };
    let (a_buf, b_buf) = flat.split_at_mut(CMP_MAX_BYTES as usize);
    let Some(alen) = u17_stage_bytes(con, "cmp", svc_a, path_a, a_buf)
    else {
        return;
    };
    let Some(blen) = u17_stage_bytes(con, "cmp", svc_b, path_b, b_buf)
    else {
        return;
    };
    let n = core::cmp::min(alen, blen);
    let mut off = 0usize;
    while off < n && a_buf[off] == b_buf[off] {
        off += 1;
    }
    if off == n && alen == blen {
        if !silent {
            con_line(con, "cmp: identical");
        }
        print(" verdict=identical\n");
        return;
    }
    let mut line_no = 1u64;
    for &b in &a_buf[..off] {
        if b == b'\n' {
            line_no += 1;
        }
    }
    fail();
    if !silent {
        if off == n {
            let shorter = if alen < blen { path_a } else { path_b };
            con_write(con, b"cmp: EOF on ");
            con_write(con, shorter.as_bytes());
        } else {
            con_write(con, b"cmp: differ");
        }
        con_write(con, b" byte ");
        print_dec_sid(con, off as u32 + 1);
        con_write(con, b" line ");
        print_dec_sid(con, line_no as u32);
        con_write(con, b"\r\n");
    }
    print(" verdict=differ off=");
    print_dec(off as u64);
    print("\n");
}

/// `-f`'s comma list — 1-based decimal indices, ≤`CUT_FIELDS_MAX`
/// entries; a `-` is the unexpressible range shape (`cut: ranges not
/// wire-expressible`), a non-decimal or a list over the bound is its
/// own verbatim refusal. `Some(n)` wrote `fields[..n]`.
fn u17_cut_fields(
    con: u64,
    list: &str,
    fields: &mut [u64; CUT_FIELDS_MAX],
) -> Option<usize> {
    if list.is_empty() {
        refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
        return None;
    }
    if list.contains('-') {
        refuse_line(con, "cut: ranges not wire-expressible");
        return None;
    }
    let mut n = 0usize;
    for tok in list.split(',') {
        if tok.is_empty()
            || !tok.bytes().all(|b| b.is_ascii_digit())
        {
            refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
            return None;
        }
        if n >= CUT_FIELDS_MAX {
            refuse_line(con, "cut: field list exceeds the 8-field bound");
            return None;
        }
        let mut v = 0u64;
        for b in tok.bytes() {
            // F-SHELL-1-4: the fold is checked — a >20-digit index
            // usage-refuses like any other bad `-f` spec instead of
            // wrapping to a wrong field.
            let Some(w) = v
                .checked_mul(10)
                .and_then(|v| v.checked_add((b - b'0') as u64))
            else {
                refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
                return None;
            };
            v = w;
        }
        if v == 0 {
            refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
            return None;
        }
        fields[n] = v;
        n += 1;
    }
    Some(n)
}

/// The `f`th `d`-delimited field of `line` (1-based) — `None` when
/// the line has fewer fields (the caller still emits the delimiter).
fn u17_nth_field<'a>(line: &'a [u8], d: u8, f: u64) -> Option<&'a [u8]> {
    let mut start = 0usize;
    let mut cur = 1u64;
    for (i, &b) in line.iter().enumerate() {
        if b == d {
            if cur == f {
                return Some(&line[start..i]);
            }
            cur += 1;
            start = i + 1;
        }
    }
    if cur == f {
        return Some(&line[start..]);
    }
    None
}

/// `cut -d <c> -f <n[,m..]> <name>` — field extraction over the
/// bounded line stream: `-d` is exactly one literal char, a line
/// without it prints verbatim (POSIX's no-`-s` arm), selected fields
/// rejoin on the delimiter (absent indices emit empty — `a:` for
/// `-f1,3` on `a:b`, the POSIX shape).
#[inline(never)]
fn cmd_cut(con: u64, arg: Option<&str>) {
    // U21: an absent `<name>` reads `PIPE_IN` when armed — the
    // `-d/-f` grammar is unchanged; an explicit name always wins
    // (file-arg-beats-stdin).
    let arg = arg.unwrap_or("").trim();
    if arg.is_empty() && pipe_in().is_none() {
        refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
        return;
    }
    let mut delim: Option<u8> = None;
    let mut fields = [0u64; CUT_FIELDS_MAX];
    let mut nfields = 0usize;
    let mut name: Option<&str> = None;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if tok == "-d" {
            match toks.next() {
                Some(d) if d.len() == 1 => {
                    delim = Some(d.as_bytes()[0]);
                }
                Some(_) => {
                    refuse_line(con, "cut: delimiter must be one char");
                    return;
                }
                None => {
                    refuse_line(
                        con,
                        "usage: cut -d <c> -f <n[,m..]> <name>",
                    );
                    return;
                }
            }
        } else if tok.len() > 2 && tok.starts_with("-d") {
            let d = &tok[2..];
            if d.len() == 1 {
                delim = Some(d.as_bytes()[0]);
            } else {
                refuse_line(con, "cut: delimiter must be one char");
                return;
            }
        } else if tok == "-f" {
            match toks.next() {
                Some(l) => match u17_cut_fields(con, l, &mut fields) {
                    Some(n) => nfields = n,
                    None => return,
                },
                None => {
                    refuse_line(
                        con,
                        "usage: cut -d <c> -f <n[,m..]> <name>",
                    );
                    return;
                }
            }
        } else if tok.len() > 2 && tok.starts_with("-f") {
            match u17_cut_fields(con, &tok[2..], &mut fields) {
                Some(n) => nfields = n,
                None => return,
            }
        } else if tok.starts_with('-') || name.is_some() {
            refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
            return;
        } else {
            name = Some(tok);
        }
    }
    let Some(d) = delim else {
        refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
        return;
    };
    // The name is optional iff a pipe arms it — an explicit token
    // still wins over the staged rows.
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
        return;
    }
    if nfields == 0 {
        refuse_line(con, "usage: cut -d <c> -f <n[,m..]> <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "cut: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = u17_epoch(con, "cut", svc, path) else {
            return;
        };
        ep = ep_;
        let Some((fd_, flen_)) =
            u17_stat_open(con, "cut", ep, path, CUT_MAX_BYTES)
        else {
            u17_release(ep, None);
            return;
        };
        fd = fd_;
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] cut name=-\n");
    }
    // The field-printer is shared — the wire's `u17_scan_lines` and
    // the pipe's `u21_pipe_lines` both deliver raw lines under the
    // same `CUT_LINE_MAX` bound.
    let mut on_line = |line: &[u8]| {
        if !line.contains(&d) {
            con_write_utf8(con, line);
            con_write(con, b"\r\n");
            return;
        }
        for (k, &f) in fields[..nfields].iter().enumerate() {
            if k > 0 {
                let _ = con_write(con, &[d]);
            }
            if let Some(fb) = u17_nth_field(line, d, f) {
                con_write_utf8(con, fb);
            }
        }
        con_write(con, b"\r\n");
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, CUT_LINE_MAX, &mut on_line),
        None => u17_scan_lines(ep, fd, flen, CUT_LINE_MAX, &mut on_line),
    };
    match verdict {
        LineScan::Done { lines } => {
            print(" lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "cut: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u17_err(con, "cut", code);
        }
    }
    if ep != u64::MAX {
        u17_release(ep, Some(fd));
    }
}

/// `tr <a> <b> < <name>` / `tr -d <set> < <name>` — single-literal
/// translation or literal-set deletion over the first `TR_MAX_BYTES`
/// (one armed pull in, ≤the same out per leg). Ranges, classes and
/// escapes are unexpressible — the refusal names the bound; a file
/// past the window prints its transformed prefix plus `+? more`.
#[inline(never)]
fn cmd_tr(con: u64, arg: Option<&str>) {
    // U21: the `<`-grammar is the file arm; without it an armed
    // pipe feeds the staged rows (file-arg-beats-stdin — an
    // explicit `<name>` always wins).
    let arg = arg.unwrap_or("").trim();
    let (ops, name): (&str, &str) = match arg.find('<') {
        Some(lt) => (arg[..lt].trim(), arg[lt + 1..].trim()),
        None => (arg, ""),
    };
    if !name.is_empty() && name.contains(' ') {
        refuse_line(con, "usage: tr <a> <b> < <name> | tr -d <set> < <name>");
        return;
    }
    let pipe = if name.is_empty() { pipe_in() } else { None };
    if name.is_empty() && pipe.is_none() {
        refuse_line(con, "usage: tr <a> <b> < <name> | tr -d <set> < <name>");
        return;
    }
    let mut toks = ops.split(' ').filter(|t| !t.is_empty());
    // Delete set (≤`TR_SET_MAX` literals) or a translate pair.
    let mut set = [0u8; TR_SET_MAX];
    let mut nset = 0usize;
    let mut pair = (0u8, 0u8);
    match toks.next() {
        Some("-d") => {
            let Some(s) = toks.next() else {
                refuse_line(
                    con,
                    "usage: tr <a> <b> < <name> | tr -d <set> < <name>",
                );
                return;
            };
            if toks.next().is_some() {
                refuse_line(
                    con,
                    "usage: tr <a> <b> < <name> | tr -d <set> < <name>",
                );
                return;
            }
            if s.is_empty() || s.len() > TR_SET_MAX {
                refuse_line(con, "tr: -d set exceeds the 8-char bound");
                return;
            }
            if !s.is_ascii()
                || s.bytes().any(|b| {
                    matches!(b, b'-' | b'[' | b']' | b'\\' | b':' | b'=')
                })
            {
                refuse_line(con, "tr: literal set only - no ranges/classes");
                return;
            }
            set[..s.len()].copy_from_slice(s.as_bytes());
            nset = s.len();
        }
        Some(a) => {
            let Some(b) = toks.next() else {
                refuse_line(
                    con,
                    "usage: tr <a> <b> < <name> | tr -d <set> < <name>",
                );
                return;
            };
            if toks.next().is_some() || a.len() != 1 || b.len() != 1 {
                refuse_line(con, "tr: literal single chars only - no ranges");
                return;
            }
            pair = (a.as_bytes()[0], b.as_bytes()[0]);
        }
        None => {
            refuse_line(con, "usage: tr <a> <b> < <name> | tr -d <set> < <name>");
            return;
        }
    }
    let mut ibuf = [0u8; TR_MAX_BYTES as usize];
    // U21: the staged rows are the input — the same `TR_MAX_BYTES`
    // bound applies (a longer stage transforms its prefix and
    // `+? more` names the tail); no fs door opens (R-U-4).
    let (n, flen): (usize, u64) = if let Some(pb) = pipe {
        let m = core::cmp::min(pb.len(), TR_MAX_BYTES as usize);
        ibuf[..m].copy_from_slice(&pb[..m]);
        print("[SHELL] tr name=-\n");
        (m, pb.len() as u64)
    } else {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "tr: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep) = u17_epoch(con, "tr", svc, path) else {
            return;
        };
        let Some((fd, flen_)) =
            u17_stat_open(con, "tr", ep, path, u64::MAX)
        else {
            u17_release(ep, None);
            return;
        };
        let want = core::cmp::min(flen_, TR_MAX_BYTES);
        let r = u17_read_bytes(ep, fd, want, &mut ibuf);
        u17_release(ep, Some(fd));
        match r {
            Ok(()) => (want as usize, flen_),
            Err(code) => {
                print(" refused\n");
                u17_err(con, "tr", code);
                return;
            }
        }
    };
    let mut obuf = [0u8; TR_MAX_BYTES as usize];
    let mut olen = 0usize;
    if nset > 0 {
        for &b in &ibuf[..n] {
            if !set[..nset].contains(&b) {
                obuf[olen] = b;
                olen += 1;
            }
        }
    } else {
        for &b in &ibuf[..n] {
            obuf[olen] = if b == pair.0 { pair.1 } else { b };
            olen += 1;
        }
    }
    let _ = con_write(con, &obuf[..olen]);
    if flen > TR_MAX_BYTES {
        con_line(con, "+? more");
    }
    print(" in=");
    print_dec(n as u64);
    print(" out=");
    print_dec(olen as u64);
    print(" more=");
    print_dec((flen > TR_MAX_BYTES) as u64);
    print("\n");
}

/// `file <name>` — the honest heuristic: `empty` on a zero STAT
/// length, `ASCII text` when the ≤`FILE_SAMPLE_MAX`-byte sample is
/// all printable + whitespace, `data` otherwise — magic-free (named,
/// never a sniffed type claim).
#[inline(never)]
fn cmd_file(con: u64, arg: Option<&str>) {
    let Some(name) = arg else {
        refuse_line(con, "usage: file <name>");
        return;
    };
    let (svc, path) = resolve_ns(name);
    if path.is_empty() || path.len() > VFS_NAME_CAP {
        refuse_line(con, "file: name exceeds the 32-byte wire bound");
        return;
    }
    let Some(ep) = u17_epoch(con, "file", svc, path) else {
        return;
    };
    let Some((fd, flen)) = u17_stat_open(con, "file", ep, path, u64::MAX)
    else {
        u17_release(ep, None);
        return;
    };
    if flen == 0 {
        con_write(con, name.as_bytes());
        con_line(con, ": empty");
        print(" verdict=empty\n");
        u17_release(ep, Some(fd));
        return;
    }
    let mut sbuf = [0u8; FILE_SAMPLE_MAX as usize];
    let want = core::cmp::min(flen, FILE_SAMPLE_MAX);
    let r = u17_read_bytes(ep, fd, want, &mut sbuf);
    u17_release(ep, Some(fd));
    match r {
        Ok(()) => {
            let ascii = sbuf[..want as usize].iter().all(|&b| {
                (0x20..0x7f).contains(&b)
                    || b == b'\n'
                    || b == b'\r'
                    || b == b'\t'
            });
            con_write(con, name.as_bytes());
            con_write(con, b": ");
            con_line(con, if ascii { "ASCII text" } else { "data" });
            print(" verdict=");
            print(if ascii { "ascii" } else { "data" });
            print(" sample=");
            print_dec(want);
            print("\n");
        }
        Err(code) => {
            print(" refused\n");
            u17_err(con, "file", code);
        }
    }
}

// ── U39: the text-reshape verbs — nl/tac/rev/fold/comm/join ───────
//
// Six POSIX row-shapers over the shared staging discipline: `nl`
// numbers lines, `tac` reverses line order, `rev` reverses each
// line's bytes, `fold` hard-wraps at a width, `comm` prints the
// three-column compare of two sorted files, `join` equijoins two
// sorted files on a key field. `nl`/`tac`/`rev`/`fold` are U21 pipe
// consumers (an absent `[name]` reads `PIPE_IN` — file-arg-beats-
// stdin); `comm`/`join` take two required file operands and join
// the produce-only census. Every input rides the U17 staged arms —
// `u17_scan_lines`/`u17_stage_lines`/`u21_pipe_lines` under
// `U39_MAX_LINES` × `DIFF_LINE_LEN` rows and `U39_MAX_BYTES` on the
// wire — and every over-bound or unsupported form types its refusal
// (never a silent clamp, never a panic). Flag grammar per U37: any
// `-x` token outside the verb's own set is `<verb>: flag`; `--`
// terminates flags; operands ride after flags; a dash-named file
// stays reachable through its `tmp:`/`blk:` prefix.

/// U39: the shared staged-line bound — the same `DIFF_MAX_LINES`
/// the `diff` halves rent (256 rows of ≤`DIFF_LINE_LEN`); `comm`/
/// `join` stage one operand per `SORT_LINES` half exactly like
/// `diff`, the streaming verbs bound their row census by it.
const U39_MAX_LINES: usize = DIFF_MAX_LINES;
/// U39: the operand byte cap — `DIFF_MAX_BYTES` verbatim (256 rows
/// × 128+newline): a longer file can never fit the stage, so the
/// preflight refuses `too-large` before a byte moves.
const U39_MAX_BYTES: u64 = DIFF_MAX_BYTES;
/// U39: `fold`'s default width — the POSIX 80 columns.
const FOLD_W_DEFAULT: u64 = 80;
/// U39: `fold`'s max width — a `-w` past `DIFF_LINE_LEN` (a staged
/// row's own bound) can never wrap, so it refuses `bad width`
/// rather than parsing as a no-op.
const FOLD_W_MAX: u64 = DIFF_LINE_LEN as u64;

/// `nl [-b t|a] [name]` — line numbering over the bounded line
/// stream: `-b t` (the default) numbers only non-empty rows,
/// `-b a` numbers every row; a numbered row prints
/// `<n>\t<line>` — the 1-based index, a tab, the row bytes. A `-b`
/// outside {`t`,`a`} is `nl: bad style`, a `-`-word outside
/// {-b,--} is the U37-class `nl: flag` refusal, a second operand
/// is `nl: too many operands`, an absent operand reads the armed
/// pipe or types `usage:`.
#[inline(never)]
fn cmd_nl(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut all = false;
    let mut name: Option<&str> = None;
    let mut done = false;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok == "-b" {
            match toks.next() {
                Some("t") => {}
                Some("a") => all = true,
                _ => {
                    refuse_line(con, "nl: bad style");
                    return;
                }
            }
        } else if !done && tok.len() > 2 && tok.starts_with("-b") {
            match tok[2..].strip_prefix('=').unwrap_or(&tok[2..]) {
                "t" => {}
                "a" => all = true,
                _ => {
                    refuse_line(con, "nl: bad style");
                    return;
                }
            }
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"nl");
            refuse_line(con, ": flag");
            return;
        } else if name.is_none() {
            name = Some(tok);
        } else {
            refuse_line(con, "nl: too many operands");
            return;
        }
    }
    // U21: an absent `[name]` reads `PIPE_IN` when armed — an
    // explicit operand always wins (file-arg-beats-stdin).
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: nl [-b t|a] [name]");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "nl: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = u17_epoch(con, "nl", svc, path) else {
            return;
        };
        ep = ep_;
        let Some((fd_, flen_)) =
            u17_stat_open(con, "nl", ep, path, U39_MAX_BYTES)
        else {
            u17_release(ep, None);
            return;
        };
        fd = fd_;
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] nl name=-\n");
    }
    let mut n: u64 = 0;
    let mut on_line = |line: &[u8]| {
        if all || !line.is_empty() {
            n += 1;
            print_dec_sid(con, n as u32);
            con_write(con, b"\t");
        }
        con_write_utf8(con, line);
        con_write(con, b"\r\n");
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, U39_MAX_LINES, &mut on_line),
        None => u17_scan_lines(ep, fd, flen, U39_MAX_LINES, &mut on_line),
    };
    match verdict {
        LineScan::Done { lines } => {
            print(" lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "nl: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u17_err(con, "nl", code);
        }
    }
    if ep != u64::MAX {
        u17_release(ep, Some(fd));
    }
}

/// `tac [name]` — the line-order reversal: stage the operand's rows
/// (≤`U39_MAX_LINES` × `DIFF_LINE_LEN`, ≤`U39_MAX_BYTES` on the
/// wire — an oversized operand refuses honestly) into a
/// `SORT_LINES` half and emit them last-to-first. No flags — any
/// `-x` is the `tac: flag` refusal (U37); input is the optional
/// file operand or the armed pipe.
#[inline(never)]
fn cmd_tac(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut name: Option<&str> = None;
    let mut done = false;
    for tok in arg.split(' ').filter(|t| !t.is_empty()) {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"tac");
            refuse_line(con, ": flag");
            return;
        } else if name.is_none() {
            name = Some(tok);
        } else {
            refuse_line(con, "tac: too many operands");
            return;
        }
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: tac [name]");
        return;
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (rows, _) = stage.split_at_mut(U39_MAX_LINES);
    let (rlens, _) = lens.split_at_mut(U39_MAX_LINES);
    let n = match name {
        Some(nm) => {
            let (svc, path) = resolve_ns(nm);
            if path.is_empty() || path.len() > VFS_NAME_CAP {
                refuse_line(
                    con,
                    "tac: name exceeds the 32-byte wire bound",
                );
                return;
            }
            match u17_stage_lines(
                con, "tac", svc, path, U39_MAX_BYTES, rows, rlens,
            ) {
                Some(n) => n,
                None => return,
            }
        }
        None => {
            let pb = pipe.unwrap();
            print("[SHELL] tac name=-");
            let mut n = 0usize;
            let mut s = 0usize;
            let mut over = false;
            for i in 0..pb.len() {
                if pb[i] == b'\n' {
                    let l = &pb[s..i];
                    if l.len() > DIFF_LINE_LEN || n >= U39_MAX_LINES {
                        over = true;
                        break;
                    }
                    rows[n][..l.len()].copy_from_slice(l);
                    rlens[n] = l.len() as u16;
                    n += 1;
                    s = i + 1;
                }
            }
            if !over && s < pb.len() {
                let l = &pb[s..];
                if l.len() > DIFF_LINE_LEN || n >= U39_MAX_LINES {
                    over = true;
                } else {
                    rows[n][..l.len()].copy_from_slice(l);
                    rlens[n] = l.len() as u16;
                    n += 1;
                }
            }
            if over {
                con_write(con, b"tac");
                refuse_line(con, ": too-large");
                return;
            }
            n
        }
    };
    for i in (0..n).rev() {
        con_write_utf8(con, &rows[i][..rlens[i] as usize]);
        con_write(con, b"\r\n");
    }
    print(" lines=");
    print_dec(n as u64);
    print("\n");
}

/// `rev [name]` — the per-line byte reversal (ASCII bytes; the line
/// structure survives — row order and the `U39_MAX_LINES`/
/// `DIFF_LINE_LEN` bounds are unchanged). No flags — any `-x` is
/// `rev: flag`; input is the optional file operand or the armed
/// pipe.
#[inline(never)]
fn cmd_rev(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut name: Option<&str> = None;
    let mut done = false;
    for tok in arg.split(' ').filter(|t| !t.is_empty()) {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"rev");
            refuse_line(con, ": flag");
            return;
        } else if name.is_none() {
            name = Some(tok);
        } else {
            refuse_line(con, "rev: too many operands");
            return;
        }
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: rev [name]");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "rev: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = u17_epoch(con, "rev", svc, path) else {
            return;
        };
        ep = ep_;
        let Some((fd_, flen_)) =
            u17_stat_open(con, "rev", ep, path, U39_MAX_BYTES)
        else {
            u17_release(ep, None);
            return;
        };
        fd = fd_;
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] rev name=-\n");
    }
    let mut on_line = |line: &[u8]| {
        let mut r = [0u8; DIFF_LINE_LEN];
        for (i, &b) in line.iter().enumerate() {
            r[line.len() - 1 - i] = b;
        }
        con_write_utf8(con, &r[..line.len()]);
        con_write(con, b"\r\n");
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, U39_MAX_LINES, &mut on_line),
        None => u17_scan_lines(ep, fd, flen, U39_MAX_LINES, &mut on_line),
    };
    match verdict {
        LineScan::Done { lines } => {
            print(" lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "rev: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u17_err(con, "rev", code);
        }
    }
    if ep != u64::MAX {
        u17_release(ep, Some(fd));
    }
}

/// `fold [-w N] [name]` — the hard wrap at column `N` (default
/// `FOLD_W_DEFAULT` = 80): each input row emits as `⌈len/w⌉`
/// consecutive output rows of ≤`w` bytes — bytes `0..w`, then
/// `w..2w`, no word-boundary care (the POSIX hard shape).
/// `-w N`/`-wN`/`-w=N` all parse; a non-decimal, `0`, or
/// >`FOLD_W_MAX` width is `fold: bad width`; other flags are
/// `fold: flag`. Input is the optional file operand or the armed
/// pipe under the shared line bounds.
#[inline(never)]
fn cmd_fold(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut w: usize = FOLD_W_DEFAULT as usize;
    let mut name: Option<&str> = None;
    let mut done = false;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok == "-w" {
            match toks.next().and_then(|v| v.parse::<u64>().ok()) {
                Some(v) if (1..=FOLD_W_MAX).contains(&v) => {
                    w = v as usize;
                }
                _ => {
                    refuse_line(con, "fold: bad width");
                    return;
                }
            }
        } else if !done && tok.len() > 2 && tok.starts_with("-w") {
            let v = tok[2..].strip_prefix('=').unwrap_or(&tok[2..]);
            match v.parse::<u64>() {
                Ok(v) if (1..=FOLD_W_MAX).contains(&v) => {
                    w = v as usize;
                }
                _ => {
                    refuse_line(con, "fold: bad width");
                    return;
                }
            }
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"fold");
            refuse_line(con, ": flag");
            return;
        } else if name.is_none() {
            name = Some(tok);
        } else {
            refuse_line(con, "fold: too many operands");
            return;
        }
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: fold [-w N] [name]");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(
                con,
                "fold: name exceeds the 32-byte wire bound",
            );
            return;
        }
        let Some(ep_) = u17_epoch(con, "fold", svc, path) else {
            return;
        };
        ep = ep_;
        let Some((fd_, flen_)) =
            u17_stat_open(con, "fold", ep, path, U39_MAX_BYTES)
        else {
            u17_release(ep, None);
            return;
        };
        fd = fd_;
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] fold name=-\n");
    }
    let mut on_line = |line: &[u8]| {
        if line.is_empty() {
            con_write(con, b"\r\n");
            return;
        }
        let mut i = 0usize;
        while i < line.len() {
            let e = core::cmp::min(i + w, line.len());
            con_write_utf8(con, &line[i..e]);
            con_write(con, b"\r\n");
            i = e;
        }
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, U39_MAX_LINES, &mut on_line),
        None => u17_scan_lines(ep, fd, flen, U39_MAX_LINES, &mut on_line),
    };
    match verdict {
        LineScan::Done { lines } => {
            print(" lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "fold: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u17_err(con, "fold", code);
        }
    }
    if ep != u64::MAX {
        u17_release(ep, Some(fd));
    }
}

/// `comm [-1] [-2] [-3] <a> <b>` — the three-column compare of two
/// sorted files: column 1 holds `a`-only rows, column 2 `b`-only,
/// column 3 the common rows; each `-N` suppresses its column and
/// the surviving columns' leading tabs shrink left (the GNU shape —
/// `comm -12` emits clean intersections). `-1`/`-2`/`-3` combine in
/// one token (`-12`) or separate ones; a `-x` outside `123` is
/// `comm: flag`. Both operands are required files (never the pipe
/// seat — produce-only); they stage into the two `SORT_LINES`
/// halves ≤`U39_MAX_LINES` each, and a row below its file's
/// previous is `comm: unsorted`.
#[inline(never)]
fn cmd_comm(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut sup = [false; 3];
    let mut ops: [&str; 2] = ["", ""];
    let mut nops = 0usize;
    let mut done = false;
    for tok in arg.split(' ').filter(|t| !t.is_empty()) {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            let mut ok = true;
            for &b in &tok.as_bytes()[1..] {
                match b {
                    b'1' => sup[0] = true,
                    b'2' => sup[1] = true,
                    b'3' => sup[2] = true,
                    _ => ok = false,
                }
            }
            if !ok {
                con_write(con, b"comm");
                refuse_line(con, ": flag");
                return;
            }
        } else if nops < ops.len() {
            ops[nops] = tok;
            nops += 1;
        } else {
            refuse_line(con, "comm: too many operands");
            return;
        }
    }
    if nops < 2 {
        refuse_line(con, "usage: comm [-123] <a> <b>");
        return;
    }
    let (svc_a, path_a) = resolve_ns(ops[0]);
    let (svc_b, path_b) = resolve_ns(ops[1]);
    if path_a.is_empty()
        || path_a.len() > VFS_NAME_CAP
        || path_b.is_empty()
        || path_b.len() > VFS_NAME_CAP
    {
        refuse_line(con, "comm: name exceeds the 32-byte wire bound");
        return;
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (rows_a, rows_b) = stage.split_at_mut(U39_MAX_LINES);
    let (lens_a, lens_b) = lens.split_at_mut(U39_MAX_LINES);
    let Some(na) = u17_stage_lines(
        con, "comm", svc_a, path_a, U39_MAX_BYTES, rows_a, lens_a,
    ) else {
        return;
    };
    let Some(nb) = u17_stage_lines(
        con, "comm", svc_b, path_b, U39_MAX_BYTES, rows_b, lens_b,
    ) else {
        return;
    };
    // The contract is sorted inputs — a row strictly below its
    // file's previous types `comm: unsorted` (equal rows are the
    // duplicate-line arm, not disorder).
    for i in 1..na {
        if line_lt(
            &rows_a[i][..lens_a[i] as usize],
            &rows_a[i - 1][..lens_a[i - 1] as usize],
        ) {
            refuse_line(con, "comm: unsorted");
            return;
        }
    }
    for i in 1..nb {
        if line_lt(
            &rows_b[i][..lens_b[i] as usize],
            &rows_b[i - 1][..lens_b[i - 1] as usize],
        ) {
            refuse_line(con, "comm: unsorted");
            return;
        }
    }
    let (mut i, mut j) = (0usize, 0usize);
    let mut common = 0u64;
    while i < na || j < nb {
        if j >= nb
            || (i < na
                && line_lt(
                    &rows_a[i][..lens_a[i] as usize],
                    &rows_b[j][..lens_b[j] as usize],
                ))
        {
            if !sup[0] {
                con_write_utf8(con, &rows_a[i][..lens_a[i] as usize]);
                con_write(con, b"\r\n");
            }
            i += 1;
        } else if i >= na
            || line_lt(
                &rows_b[j][..lens_b[j] as usize],
                &rows_a[i][..lens_a[i] as usize],
            )
        {
            if !sup[1] {
                if !sup[0] {
                    let _ = con_write(con, b"\t");
                }
                con_write_utf8(con, &rows_b[j][..lens_b[j] as usize]);
                con_write(con, b"\r\n");
            }
            j += 1;
        } else {
            if !sup[2] {
                for _ in 0..((!sup[0] as usize) + (!sup[1] as usize)) {
                    let _ = con_write(con, b"\t");
                }
                con_write_utf8(con, &rows_a[i][..lens_a[i] as usize]);
                con_write(con, b"\r\n");
            }
            common += 1;
            i += 1;
            j += 1;
        }
    }
    print(" common=");
    print_dec(common);
    print("\n");
}

/// Emit one `join` output row: the shared key first, then `a`'s
/// fields except its key field, then `b`'s except its — every later
/// field preceded by `sep`. A field index past the line's count
/// emits empty (the byte-split grammar mints empty fields on
/// doubled separators; default `sep` is the space).
fn u39_join_row(
    con: u64,
    a: &[u8],
    f1: u64,
    b: &[u8],
    f2: u64,
    sep: u8,
    key: &[u8],
) {
    con_write_utf8(con, key);
    let an = 1 + a.iter().filter(|&&x| x == sep).count() as u64;
    for k in 1..=an {
        if k != f1 {
            let _ = con_write(con, &[sep]);
            if let Some(f) = u17_nth_field(a, sep, k) {
                con_write_utf8(con, f);
            }
        }
    }
    let bn = 1 + b.iter().filter(|&&x| x == sep).count() as u64;
    for k in 1..=bn {
        if k != f2 {
            let _ = con_write(con, &[sep]);
            if let Some(f) = u17_nth_field(b, sep, k) {
                con_write_utf8(con, f);
            }
        }
    }
    con_write(con, b"\r\n");
}

/// `join [-1 F] [-2 F] [-t C] <a> <b>` — the equijoin on field `F`
/// (default 1) of two sorted files: rows whose key fields compare
/// equal emit `<key><sep><a's other fields><sep><b's other
/// fields>`; equal-key runs cross-product (the POSIX shape).
/// `-t` sets the field separator to exactly one byte (default
/// space; longer is `join: separator must be one char`); a
/// non-decimal or `0` field number is `join: bad field`; a key
/// below its file's previous is `join: unsorted`; other flags are
/// `join: flag`. Both operands are required files — the verb sits
/// in the produce-only census.
#[inline(never)]
fn cmd_join(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut f1: u64 = 1;
    let mut f2: u64 = 1;
    let mut sep: u8 = b' ';
    let mut ops: [&str; 2] = ["", ""];
    let mut nops = 0usize;
    let mut done = false;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if !done && tok == "--" {
            done = true;
        } else if !done && (tok == "-1" || tok == "-2") {
            let v = match toks.next().and_then(|v| v.parse::<u64>().ok())
            {
                Some(v) if v >= 1 => v,
                _ => {
                    refuse_line(con, "join: bad field");
                    return;
                }
            };
            if tok == "-1" {
                f1 = v;
            } else {
                f2 = v;
            }
        } else if !done
            && tok.len() > 2
            && (tok.starts_with("-1") || tok.starts_with("-2"))
        {
            let v = match tok[2..]
                .strip_prefix('=')
                .unwrap_or(&tok[2..])
                .parse::<u64>()
            {
                Ok(v) if v >= 1 => v,
                _ => {
                    refuse_line(con, "join: bad field");
                    return;
                }
            };
            if tok.starts_with("-1") {
                f1 = v;
            } else {
                f2 = v;
            }
        } else if !done && tok == "-t" {
            match toks.next() {
                Some(v) if v.len() == 1 => sep = v.as_bytes()[0],
                Some(_) => {
                    refuse_line(
                        con,
                        "join: separator must be one char",
                    );
                    return;
                }
                None => {
                    refuse_line(con, "join: bad separator");
                    return;
                }
            }
        } else if !done && tok.len() > 2 && tok.starts_with("-t") {
            let v = tok[2..].strip_prefix('=').unwrap_or(&tok[2..]);
            if v.len() == 1 {
                sep = v.as_bytes()[0];
            } else {
                refuse_line(con, "join: separator must be one char");
                return;
            }
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"join");
            refuse_line(con, ": flag");
            return;
        } else if nops < ops.len() {
            ops[nops] = tok;
            nops += 1;
        } else {
            refuse_line(con, "join: too many operands");
            return;
        }
    }
    if nops < 2 {
        refuse_line(con, "usage: join [-1 F] [-2 F] [-t C] <a> <b>");
        return;
    }
    let (svc_a, path_a) = resolve_ns(ops[0]);
    let (svc_b, path_b) = resolve_ns(ops[1]);
    if path_a.is_empty()
        || path_a.len() > VFS_NAME_CAP
        || path_b.is_empty()
        || path_b.len() > VFS_NAME_CAP
    {
        refuse_line(con, "join: name exceeds the 32-byte wire bound");
        return;
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (rows_a, rows_b) = stage.split_at_mut(U39_MAX_LINES);
    let (lens_a, lens_b) = lens.split_at_mut(U39_MAX_LINES);
    let Some(na) = u17_stage_lines(
        con, "join", svc_a, path_a, U39_MAX_BYTES, rows_a, lens_a,
    ) else {
        return;
    };
    let Some(nb) = u17_stage_lines(
        con, "join", svc_b, path_b, U39_MAX_BYTES, rows_b, lens_b,
    ) else {
        return;
    };
    // Sortedness rides the KEYS — a key strictly below its file's
    // previous types `join: unsorted` (equal keys are the equijoin's
    // run arm, not disorder).
    for i in 1..na {
        let p = u17_nth_field(
            &rows_a[i - 1][..lens_a[i - 1] as usize],
            sep,
            f1,
        )
        .unwrap_or(b"");
        let k = u17_nth_field(&rows_a[i][..lens_a[i] as usize], sep, f1)
            .unwrap_or(b"");
        if line_lt(k, p) {
            refuse_line(con, "join: unsorted");
            return;
        }
    }
    for i in 1..nb {
        let p = u17_nth_field(
            &rows_b[i - 1][..lens_b[i - 1] as usize],
            sep,
            f2,
        )
        .unwrap_or(b"");
        let k = u17_nth_field(&rows_b[i][..lens_b[i] as usize], sep, f2)
            .unwrap_or(b"");
        if line_lt(k, p) {
            refuse_line(con, "join: unsorted");
            return;
        }
    }
    let (mut i, mut j) = (0usize, 0usize);
    let mut joined = 0u64;
    while i < na && j < nb {
        let ka =
            u17_nth_field(&rows_a[i][..lens_a[i] as usize], sep, f1)
                .unwrap_or(b"");
        let kb =
            u17_nth_field(&rows_b[j][..lens_b[j] as usize], sep, f2)
                .unwrap_or(b"");
        if line_lt(ka, kb) {
            i += 1;
        } else if line_lt(kb, ka) {
            j += 1;
        } else {
            // Equal keys: the a-run × b-run cross product.
            let mut i2 = i + 1;
            while i2 < na
                && u17_nth_field(
                    &rows_a[i2][..lens_a[i2] as usize],
                    sep,
                    f1,
                )
                .unwrap_or(b"")
                    == ka
            {
                i2 += 1;
            }
            let mut j2 = j + 1;
            while j2 < nb
                && u17_nth_field(
                    &rows_b[j2][..lens_b[j2] as usize],
                    sep,
                    f2,
                )
                .unwrap_or(b"")
                    == kb
            {
                j2 += 1;
            }
            for ai in i..i2 {
                for bj in j..j2 {
                    u39_join_row(
                        con,
                        &rows_a[ai][..lens_a[ai] as usize],
                        f1,
                        &rows_b[bj][..lens_b[bj] as usize],
                        f2,
                        sep,
                        ka,
                    );
                    joined += 1;
                }
            }
            i = i2;
            j = j2;
        }
    }
    print(" joined=");
    print_dec(joined);
    print("\n");
}

// ── U40: the small file/stream verbs — `paste`/`split`/`fmt`/`seq`/
// `yes`/`mktemp`/`time`/`uname` ──────────────────────────────────
//
// The remaining POSIX file/stream tail, all client-side over the
// existing legs: `paste`/`split`/`fmt` ride the u17 read arm
// (STAT+OPEN+bounded scan) exactly like `comm`/`join`/`fold`;
// `seq`/`yes`/`uname` emit staged rows with no file leg at all;
// `mktemp` writes through the tmpfs write discipline `write`/
// `mkdir` carry (gate + STAT + CREATE); `time` re-enters
// `dispatch_line` like `eval` and reads the kernel telemetry
// page's `cpu_ticks` — the RO page every domain's vspace maps
// (`TELEMETRY_USER_VA`, kernel/src/loader/mod.rs).
//
// Every bound is a reused constant and every refusal is the U37
// typed shape (`<verb>: flag`, `usage:`, `<verb>: <class>`):
//   * `paste [-d LIST] <a> <b>` — side-by-side merge, TAB default
//     delimiter, the `-d` byte list cycles per junction (`\t`,
//     `\n`, `\\`, `\0`=empty escapes). Exactly two operands — the
//     staged halves bound it (a third is `paste: too many
//     operands`); a missing file is the shared `err <tag>`.
//   * `split [-l N] <file> [prefix]` — N-line chunks (default
//     1000) into `tmp:<prefix>aa..`. The whole chunk plan
//     preflights BEFORE the first CREATE: chunk count over the
//     tmpfs slot cap (8) or a malformed name refuses typed with
//     zero writes; a mid-write ERR deletes the partial chunk
//     (the `fs_copy` posture) but earlier chunks stay — named in
//     the report, POSIX's own partial-write shape.
//   * `fmt [-w N] [name]` — greedy word reflow at width N
//     (default 75, bound `DIFF_LINE_LEN` like `fold`); blank
//     rows break the paragraph verbatim; `-x` outside `-w`/`--`
//     is `fmt: flag` (POSIX's `-s`/`other` included — unsupported
//     is refused, never ignored).
//   * `seq [FIRST [INC]] LAST` — i64 rows; `inc=0` is
//     `seq: zero increment`, a non-numeric operand `seq: bad
//     number`, a `-x` that fails the i64 parse `seq: flag`
//     (negative operands stay reachable — `-5` IS a number).
//     Rows cap at `U40_ROW_MAX` with the `+<N> more` tail.
//   * `yes [STR]` — repeats the raw arg tail (default `y`) until
//     `U40_ROW_MAX` rows stage, then `+? more` — an infinite
//     stream's honest cap (never a hang; `yes` takes no flags —
//     a `-x` arg IS the repeated text, the POSIX/GNU shape).
//   * `mktemp [TEMPLATE]` — the trailing `X` run fills with hex
//     digits of a per-shell counter (`U40_MKTEMP_CTR` — the shell
//     holds no RNG; uniqueness comes from the bounded
//     STAT-not-found + CREATE retry loop ≤`MKTEMP_TRIES`, the
//     digits just pick candidates). `tmp:`-prefix strips; a
//     `blk:`/`/` template or a name over the wire bound refuses
//     `mktemp: bad template`.
//   * `time <cmd...>` — `cpu_ticks` before/after the inner line's
//     `dispatch_line`, then `real <delta>` on the console; the
//     inner verdict propagates like `eval`'s (a `quit` inside
//     exits the REPL) and the shared `EVAL_DEPTH` bound still
//     holds (`time` spending it is the same re-entry the
//     guard exists for).
//   * `uname [-a]` — `veridian`; `-a` adds the fixed
//     `<release> x86_64` identity row; other `-x` flags are
//     `uname: flag`.
//
// Pipe census: `fmt` joins `U21_CONSUME` (file-or-pipe like
// `fold`); `paste`/`split`/`seq`/`yes`/`mktemp`/`uname` join
// `U21_PRODUCE_ONLY` (file/arg operands only — `paste`'s and
// `split`'s inputs are always files, `mktemp`'s a name mint,
// and none ever read `PIPE_IN`, so only the stage-0 seat fits);
// `time` stays unseated verbatim like `eval` — it re-dispatches
// the inner line itself.
// Script census: `split`/`mktemp`/`time` join `script_head_class`'s
// Mutating arm (the `eval`/`source` precedent — `time` mints an
// uncensused re-dispatch like `eval`); the rest ride ReadOnly.

/// U40: the staged-input line bound — `DIFF_MAX_LINES` verbatim.
const U40_MAX_LINES: usize = DIFF_MAX_LINES;
/// U40: the operand byte cap — `DIFF_MAX_BYTES` verbatim.
const U40_MAX_BYTES: u64 = DIFF_MAX_BYTES;
/// U40: the emitted-row bound for `seq`/`yes` — the same
/// `DIFF_MAX_LINES` budget a row-shaper already stages.
const U40_ROW_MAX: usize = DIFF_MAX_LINES;
/// `fmt`'s default width — the POSIX 75 columns.
const FMT_W_DEFAULT: u64 = 75;
/// `fmt`'s max width — a `-w` past `DIFF_LINE_LEN` can never
/// reflow a staged row, so it refuses `bad width` rather than
/// parsing as a no-op (`FOLD_W_MAX`'s rule verbatim).
const FMT_W_MAX: u64 = DIFF_LINE_LEN as u64;
/// `split`'s default lines-per-chunk — the POSIX 1000 (staged
/// input can never reach it; the operand parses for shape and
/// the stage carries the real bound).
const SPLIT_L_DEFAULT: u64 = 1000;
/// `split`'s chunk-plan bound — tmpfs's own file cap
/// (`TMPFS_MAX_FILES`, mirrored at `DF_TMPFS_SLOTS`): a plan
/// needing more chunks refuses before a single write mints.
const U40_TMPFS_SLOTS: u64 = DF_TMPFS_SLOTS;
/// `mktemp`'s candidate-retry bound — a census that can't find a
/// fresh name in `MKTEMP_TRIES` refuses `mktemp: too many tries`.
const MKTEMP_TRIES: u64 = 32;
/// shellverbs-r1-corr (F-SV1-1): the trailing-X fill rides one
/// u64 counter — `(u64::BITS / 4)` hex nibbles is its full
/// entropy. A template asking for more X's than the counter can
/// uniquely name refuses `mktemp: too many X` instead of shifting
/// `u64` by ≥64 (debug panic / release masked-shift degradation).
const MKTEMP_X_MAX: usize = (u64::BITS / 4) as usize;
/// The `mktemp` candidate base — one monotonic counter inside the
/// shell, the documented fallback (a census finds no RNG surface
/// in shell.elf: uniqueness is enforced by the bounded
/// STAT-not-found retry, never by the digits' spread).
static mut U40_MKTEMP_CTR: u64 = 0;
/// The release field `uname` prints — the kernel banner's own
/// version (`VeridianOS Microkernel v0.1.0`, kernel/src/main.rs).
const UNAME_RELEASE: &str = "0.1.0";
/// The shared telemetry page — `TELEMETRY_USER_VA`
/// (kernel/src/loader/mod.rs `0x7FFF_FF00_0000`), RO-mapped into
/// every spawned domain's vspace; `cpu_ticks` is byte offset 24
/// in the frozen `repr(C) TelemetryData` (the fourth AtomicU64).
const U40_TELEMETRY_VA: u64 = 0x7FFF_FF00_0000;
const U40_TICKS_OFF: u64 = 24;

/// One `cpu_ticks` read off the RO telemetry page — a volatile
/// u64, no syscall (the page is a published read-only mapping).
fn u40_ticks() -> u64 {
    unsafe {
        core::ptr::read_volatile(
            (U40_TELEMETRY_VA + U40_TICKS_OFF) as *const u64,
        )
    }
}

/// `paste [-d LIST] <a> <b>` — the side-by-side merge: row `i` of
/// `a`, the cycled delimiter byte, row `i` of `b`; a short side
/// emits empty rows so the delimiter shape holds (the GNU shape —
/// `a<TAB>` for an exhausted `b`). `-d LIST`/`-dLIST` carry the
/// delim bytes (`\t`→TAB, `\n`→LF, `\\`→`\`, a `\x` emits `x`,
/// `\0` emits nothing — an all-`\0` list abuts columns); other
/// `-x` tokens are `paste: flag`, `--` ends flags. Exactly two
/// operands — the `SORT_LINES` halves bound the stage (a third
/// operand is `paste: too many operands`); each side rides
/// `U40_MAX_LINES`/`U40_MAX_BYTES`.
#[inline(never)]
fn cmd_paste(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut dlist = [0u8; 32];
    let mut nd: usize = 0;
    let mut dset = false;
    let mut ops: [&str; 2] = ["", ""];
    let mut nops = 0usize;
    let mut done = false;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if !done && tok == "--" {
            done = true;
        } else if !done && (tok == "-d" || (tok.len() > 2 && tok.starts_with("-d"))) {
            // `-d LIST` two-token and `-dLIST` fused both parse —
            // the list text feeds the escape walk below.
            let list = if tok == "-d" {
                match toks.next() {
                    Some(t) => t,
                    None => {
                        refuse_line(con, "usage: paste [-d LIST] <a> <b>");
                        return;
                    }
                }
            } else {
                &tok[2..]
            };
            if dset {
                refuse_line(con, "paste: bad delimiters");
                return;
            }
            dset = true;
            let lb = list.as_bytes();
            let mut i = 0usize;
            while i < lb.len() {
                if lb[i] == b'\\' && i + 1 < lb.len() {
                    let d = match lb[i + 1] {
                        b't' => b'\t',
                        b'n' => b'\n',
                        b'0' => 0,
                        c => c,
                    };
                    if nd < dlist.len() {
                        dlist[nd] = d;
                        nd += 1;
                    } else {
                        refuse_line(con, "paste: bad delimiters");
                        return;
                    }
                    i += 2;
                } else {
                    if nd < dlist.len() {
                        dlist[nd] = lb[i];
                        nd += 1;
                    } else {
                        refuse_line(con, "paste: bad delimiters");
                        return;
                    }
                    i += 1;
                }
            }
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"paste");
            refuse_line(con, ": flag");
            return;
        } else if nops < ops.len() {
            ops[nops] = tok;
            nops += 1;
        } else {
            refuse_line(con, "paste: too many operands");
            return;
        }
    }
    if nops < 2 {
        refuse_line(con, "usage: paste [-d LIST] <a> <b>");
        return;
    }
    if !dset {
        // The default delimiter is a single TAB — the POSIX shape.
        dlist[0] = b'\t';
        nd = 1;
    }
    let (svc_a, path_a) = resolve_ns(ops[0]);
    let (svc_b, path_b) = resolve_ns(ops[1]);
    if path_a.is_empty()
        || path_a.len() > VFS_NAME_CAP
        || path_b.is_empty()
        || path_b.len() > VFS_NAME_CAP
    {
        refuse_line(con, "paste: name exceeds the 32-byte wire bound");
        return;
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (rows_a, rows_b) = stage.split_at_mut(U40_MAX_LINES);
    let (lens_a, lens_b) = lens.split_at_mut(U40_MAX_LINES);
    let Some(na) = u17_stage_lines(
        con, "paste", svc_a, path_a, U40_MAX_BYTES, rows_a, lens_a,
    ) else {
        return;
    };
    let Some(nb) = u17_stage_lines(
        con, "paste", svc_b, path_b, U40_MAX_BYTES, rows_b, lens_b,
    ) else {
        return;
    };
    let n = na.max(nb);
    for i in 0..n {
        if i < na {
            con_write_utf8(con, &rows_a[i][..lens_a[i] as usize]);
        }
        if nd > 0 {
            let d = dlist[i % nd];
            if d != 0 {
                let _ = con_write(con, &[d]);
            }
        }
        if i < nb {
            con_write_utf8(con, &rows_b[i][..lens_b[i] as usize]);
        }
        con_write(con, b"\r\n");
    }
    print(" rows=");
    print_dec(n as u64);
    print("\n");
}

/// The chunk suffix — POSIX's `aa`..`zz` two-letter tail; callers
/// bound `i` ≤ 8 (`U40_TMPFS_SLOTS`) so `ah` is the deepest real
/// spelling, the general shape stays honest for any plan.
fn u40_suffix(i: u64) -> [u8; 2] {
    [b'a' + ((i / 26) % 26) as u8, b'a' + (i % 26) as u8]
}

/// `split [-l N] <file> [prefix]` — write the file as N-line chunks
/// `tmp:<prefix>aa`, `tmp:<prefix>ab`, … (default `x`, `-l`
/// default `SPLIT_L_DEFAULT` = 1000 — the staged 256-row bound is
/// the real reach). `-l N`/`-lN`/`-l=N` parse; `0`/non-numeric is
/// `split: bad count`; other `-x` is `split: flag`; `--` ends
/// flags. Atomicity: the WHOLE plan is judged before the first
/// CREATE — a chunk count over the tmpfs slot cap
/// (`U40_TMPFS_SLOTS` = `TMPFS_MAX_FILES`) is `split: too many
/// chunks` and a `/`/`:`/empty/over-bound prefix is `split: bad
/// prefix`, both before a single write; a mid-write ERR deletes
/// the partial chunk (the `fs_copy` posture) and a full-slot
/// CREATE answers `err slots-full` with already-written chunks
/// standing (POSIX's own partial shape, named in the report).
#[inline(never)]
fn cmd_split(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut per: u64 = SPLIT_L_DEFAULT;
    let mut ops: [&str; 2] = ["", ""];
    let mut nops = 0usize;
    let mut done = false;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok == "-l" {
            match toks.next().and_then(|v| v.parse::<u64>().ok()) {
                Some(v) if v >= 1 => {
                    per = v;
                }
                _ => {
                    refuse_line(con, "split: bad count");
                    return;
                }
            }
        } else if !done && tok.len() > 2 && tok.starts_with("-l") {
            let v = tok[2..].strip_prefix('=').unwrap_or(&tok[2..]);
            match v.parse::<u64>() {
                Ok(v) if v >= 1 => {
                    per = v;
                }
                _ => {
                    refuse_line(con, "split: bad count");
                    return;
                }
            }
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"split");
            refuse_line(con, ": flag");
            return;
        } else if nops < ops.len() {
            ops[nops] = tok;
            nops += 1;
        } else {
            refuse_line(con, "split: too many operands");
            return;
        }
    }
    if nops == 0 {
        refuse_line(con, "usage: split [-l N] <file> [prefix]");
        return;
    }
    let (svc, path) = resolve_ns(ops[0]);
    if path.is_empty() || path.len() > VFS_NAME_CAP {
        refuse_line(con, "split: name exceeds the 32-byte wire bound");
        return;
    }
    let prefix = if nops == 2 { ops[1] } else { "x" };
    // The prefix is a tmpfs name FRAGMENT — the verb synthesizes
    // `tmp:<prefix><suffix>` itself, so `:`/`/` can never appear
    // inside it (a `tmp:` operand already stripped to `path` is
    // the read side; the write side's gate is the synthesized
    // name's own bound).
    if prefix.is_empty()
        || prefix.len() + 2 > VFS_NAME_CAP
        || prefix.contains('/')
        || prefix.contains(':')
    {
        refuse_line(con, "split: bad prefix");
        return;
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let lens = unsafe { &mut *(&raw mut SORT_LENS) };
    let Some(nl) = u17_stage_lines(
        con,
        "split",
        svc,
        path,
        U40_MAX_BYTES,
        &mut stage[..U40_MAX_LINES],
        &mut lens[..U40_MAX_LINES],
    ) else {
        return;
    };
    // The chunk plan lands whole BEFORE the write epoch opens —
    // count over the slot cap refuses with zero writes minted.
    let chunks = if nl == 0 {
        0u64
    } else {
        // shellverbs-r1-corr (F-SV1-2): div_ceil over the unchecked
        // `nl + per - 1` — `per` parses any u64 ≥ 1, and the plain
        // sum overflowed for `per > u64::MAX - nl` (debug panic /
        // release `chunks=0` silent-skip). div_ceil divides first
        // and cannot overflow; an absurd `-l` then resolves to the
        // correct one-chunk plan (or the slot-cap refusal).
        (nl as u64).div_ceil(per)
    };
    if chunks > U40_TMPFS_SLOTS {
        refuse_line(con, "split: too many chunks");
        print(" verdict=too-many-chunks chunks=");
        print_dec(chunks);
        print("\n");
        return;
    }
    let Some(ep) = fs_open("tmpfs") else {
        refuse_line(con, "split: tmpfs not registered");
        return;
    };
    print("[SHELL] split chunks=");
    print_dec(chunks);
    print("\n");
    let mut wrote = 0u64;
    for i in 0..chunks {
        let suf = u40_suffix(i);
        let mut name = [0u8; VFS_NAME_CAP];
        name[..prefix.len()].copy_from_slice(prefix.as_bytes());
        name[prefix.len()..prefix.len() + 2].copy_from_slice(&suf);
        let nlen = prefix.len() + 2;
        let name = match core::str::from_utf8(&name[..nlen]) {
            Ok(s) => s,
            Err(_) => {
                refuse_line(con, "split: bad prefix");
                u17_release(ep, None);
                return;
            }
        };
        let start = (i * per) as usize;
        let end = core::cmp::min(start + per as usize, nl);
        let fd = match fs_create(ep, name) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u17_err(con, "split", d3_vfs_err_code(w));
                u17_release(ep, None);
                return;
            }
        };
        let mut bad = false;
        for j in start..end {
            let row = &stage[j][..lens[j] as usize];
            let mut line = [0u8; DIFF_LINE_LEN + 1];
            line[..row.len()].copy_from_slice(row);
            line[row.len()] = b'\n';
            if let Err(w) = fs_write_all(ep, fd, &line[..row.len() + 1])
            {
                fs_close_fd(ep, fd);
                let _ = fs_delete(ep, name);
                print(" refused\n");
                u17_err(con, "split", d3_vfs_err_code(w));
                u17_release(ep, None);
                bad = true;
                break;
            }
        }
        if bad {
            return;
        }
        fs_close_fd(ep, fd);
        wrote += 1;
        print("[SHELL] split wrote=");
        print(name);
        print("\n");
    }
    u17_release(ep, None);
    con_write(con, b"split: wrote ");
    print_dec_sid(con, wrote as u32);
    con_line(con, " chunks");
}

/// Emit one `fmt` output row — the accumulated word buffer plus
/// CRLF; a no-op call on an empty buffer.
fn u40_fmt_emit(con: u64, out: &[u8; DIFF_LINE_LEN], olen: usize) {
    if olen > 0 {
        con_write_utf8(con, &out[..olen]);
        con_write(con, b"\r\n");
    }
}

/// Feed one whitespace-split word into `fmt`'s greedy line —
/// `w < width` always fits on a fresh line; `w >= width` emits
/// the word alone on its own row (the POSIX over-width arm).
fn u40_fmt_word(
    con: u64,
    out: &mut [u8; DIFF_LINE_LEN],
    olen: &mut usize,
    w: u64,
    word: &[u8],
) {
    if word.is_empty() {
        return;
    }
    if word.len() as u64 >= w {
        u40_fmt_emit(con, out, *olen);
        *olen = 0;
        con_write_utf8(con, word);
        con_write(con, b"\r\n");
        return;
    }
    let need = *olen + (*olen > 0) as usize + word.len();
    if need as u64 > w {
        u40_fmt_emit(con, out, *olen);
        *olen = 0;
    }
    if *olen > 0 {
        out[*olen] = b' ';
        *olen += 1;
    }
    out[*olen..*olen + word.len()].copy_from_slice(word);
    *olen += word.len();
}

/// `fmt [-w N] [name]` — the greedy paragraph reflow at width N
/// (default `FMT_W_DEFAULT` = 75, bound `FMT_W_MAX` =
/// `DIFF_LINE_LEN`): consecutive non-blank rows' words rewrap
/// greedily (each word joins if `len+1+word ≤ w` else flushes),
/// blank rows flush the paragraph and emit verbatim. `-w N`/`-wN`/
/// `-w=N` parse; `0`/non-decimal/over-bound is `fmt: bad width`;
/// `-s` and every other `-x` is `fmt: flag`; a second operand is
/// `fmt: too many operands`; an absent operand reads the armed
/// pipe (the `fold` shape — file-arg-beats-stdin).
#[inline(never)]
fn cmd_fmt(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut w: u64 = FMT_W_DEFAULT;
    let mut name: Option<&str> = None;
    let mut done = false;
    let mut toks = arg.split(' ').filter(|t| !t.is_empty());
    while let Some(tok) = toks.next() {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok == "-w" {
            match toks.next().and_then(|v| v.parse::<u64>().ok()) {
                Some(v) if (1..=FMT_W_MAX).contains(&v) => {
                    w = v;
                }
                _ => {
                    refuse_line(con, "fmt: bad width");
                    return;
                }
            }
        } else if !done && tok.len() > 2 && tok.starts_with("-w") {
            let v = tok[2..].strip_prefix('=').unwrap_or(&tok[2..]);
            match v.parse::<u64>() {
                Ok(v) if (1..=FMT_W_MAX).contains(&v) => {
                    w = v;
                }
                _ => {
                    refuse_line(con, "fmt: bad width");
                    return;
                }
            }
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"fmt");
            refuse_line(con, ": flag");
            return;
        } else if name.is_none() {
            name = Some(tok);
        } else {
            refuse_line(con, "fmt: too many operands");
            return;
        }
    }
    let pipe = if name.is_none() { pipe_in() } else { None };
    if name.is_none() && pipe.is_none() {
        refuse_line(con, "usage: fmt [-w N] [name]");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if let Some(name) = name {
        let (svc, path) = resolve_ns(name);
        if path.is_empty() || path.len() > VFS_NAME_CAP {
            refuse_line(con, "fmt: name exceeds the 32-byte wire bound");
            return;
        }
        let Some(ep_) = u17_epoch(con, "fmt", svc, path) else {
            return;
        };
        ep = ep_;
        let Some((fd_, flen_)) =
            u17_stat_open(con, "fmt", ep, path, U40_MAX_BYTES)
        else {
            u17_release(ep, None);
            return;
        };
        fd = fd_;
        flen = flen_;
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] fmt name=-\n");
    }
    let mut out = [0u8; DIFF_LINE_LEN];
    let mut olen = 0usize;
    let mut on_line = |line: &[u8]| {
        if line.is_empty() {
            // The blank-row paragraph break — flush, then the
            // verbatim blank row.
            u40_fmt_emit(con, &out, olen);
            olen = 0;
            con_write(con, b"\r\n");
            return;
        }
        let mut i = 0usize;
        while i < line.len() {
            while i < line.len()
                && (line[i] == b' ' || line[i] == b'\t')
            {
                i += 1;
            }
            let s = i;
            while i < line.len()
                && line[i] != b' '
                && line[i] != b'\t'
            {
                i += 1;
            }
            u40_fmt_word(con, &mut out, &mut olen, w, &line[s..i]);
        }
    };
    let verdict = match pipe {
        Some(pb) => u21_pipe_lines(pb, U40_MAX_LINES, &mut on_line),
        None => {
            u17_scan_lines(ep, fd, flen, U40_MAX_LINES, &mut on_line)
        }
    };
    match verdict {
        LineScan::Done { lines } => {
            // EOF flushes the open paragraph.
            u40_fmt_emit(con, &out, olen);
            print(" lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::TooLarge { lines } => {
            refuse_line(con, "fmt: too-large");
            print(" verdict=too-large lines=");
            print_dec(lines as u64);
            print("\n");
        }
        LineScan::Err { code } => {
            print(" refused\n");
            u17_err(con, "fmt", code);
        }
    }
    if ep != u64::MAX {
        u17_release(ep, Some(fd));
    }
}

/// `seq [FIRST [INC]] LAST` — the i64 integer rows: defaults
/// FIRST=1, INC=1; a negative INC counts down to LAST; `inc=0`
/// is `seq: zero increment`; a non-numeric operand is
/// `seq: bad number`; a `-x` token that fails the i64 parse is
/// `seq: flag` (negative operands stay reachable — `-5` IS a
/// number, `--` still ends the flag region); a fourth operand is
/// `seq: too many operands`. Rows cap at `U40_ROW_MAX` with the
/// `+<N> more` tail; i64 overflow ends the run honestly (the
/// checked-add reaching no carry IS the sequence's end).
#[inline(never)]
fn cmd_seq(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut vals: [i64; 3] = [0, 0, 0];
    let mut nops = 0usize;
    let mut done = false;
    for tok in arg.split(' ').filter(|t| !t.is_empty()) {
        if !done && tok == "--" {
            done = true;
            continue;
        }
        match tok.parse::<i64>() {
            Ok(v) => {
                if nops < 3 {
                    vals[nops] = v;
                }
                nops += 1;
            }
            Err(_) => {
                if !done && tok.len() > 1 && tok.starts_with('-') {
                    con_write(con, b"seq");
                    refuse_line(con, ": flag");
                } else {
                    refuse_line(con, "seq: bad number");
                }
                return;
            }
        }
    }
    if nops == 0 {
        refuse_line(con, "usage: seq [FIRST [INC]] LAST");
        return;
    }
    if nops > 3 {
        refuse_line(con, "seq: too many operands");
        return;
    }
    let (first, inc, last) = match nops {
        1 => (1i64, 1i64, vals[0]),
        2 => (vals[0], 1i64, vals[1]),
        _ => (vals[0], vals[1], vals[2]),
    };
    if inc == 0 {
        refuse_line(con, "seq: zero increment");
        return;
    }
    let mut cur = first;
    let mut rows = 0usize;
    let mut buf = [0u8; 24];
    loop {
        if (inc > 0 && cur > last) || (inc < 0 && cur < last) {
            break;
        }
        if rows >= U40_ROW_MAX {
            // The tail count — the rows that WOULD follow. Abs
            // norms make the inc<0 shape the same formula (the
            // loop guard already proved sign agreement), and i128
            // keeps `seq MIN 1 MAX` from wrapping.
            let rem = ((cur as i128 - last as i128).abs()
                / (inc as i128).abs())
                + 1;
            let rem = if rem > u64::MAX as i128 {
                u64::MAX
            } else {
                rem as u64
            };
            con_write(con, b"+");
            let l = push_dec(&mut buf, 0, rem);
            let _ = con_write(con, &buf[..l]);
            con_line(con, " more");
            print(" verdict=capped rows=");
            print_dec(rows as u64);
            print("\n");
            return;
        }
        let l = u33_fmt_i64(cur, &mut buf);
        let _ = con_write(con, &buf[..l]);
        con_write(con, b"\r\n");
        rows += 1;
        match cur.checked_add(inc) {
            Some(n) => cur = n,
            None => break,
        }
    }
    print(" rows=");
    print_dec(rows as u64);
    print("\n");
}

/// `yes [STR]` — repeat the arg tail verbatim (default `y`) until
/// `U40_ROW_MAX` rows stage, then `+? more` — an infinite
/// stream's honest cap: the verb is never a hang, the truncation
/// is always named. No flags exist in `yes`'s grammar — a `-x`
/// arg IS the repeated text (the POSIX/GNU literal-operand
/// shape, documented).
#[inline(never)]
fn cmd_yes(con: u64, arg: Option<&str>) {
    let s = arg.unwrap_or("").trim();
    let s = if s.is_empty() { "y" } else { s };
    for _ in 0..U40_ROW_MAX {
        con_write_utf8(con, s.as_bytes());
        con_write(con, b"\r\n");
    }
    con_line(con, "+? more");
    print("[SHELL] yes capped rows=");
    print_dec(U40_ROW_MAX as u64);
    print("\n");
}

/// `mktemp [TEMPLATE]` — mint a fresh tmpfs name from the
/// template's trailing `X` run (default `u40XXXXXX`), each `X`
/// taking one hex digit of `U40_MKTEMP_CTR + try`. The shell
/// holds no RNG surface (the census finding — inventing none):
/// uniqueness rides the bounded STAT-not-found + CREATE retry —
/// `MKTEMP_TRIES` candidates, a live name retries, a free one
/// creates-and-prints `tmp:<name>`; a template without trailing
/// `X`, or a `blk:`/`/`/`:`-bearing or over-bound result, is
/// `mktemp: bad template`; the run that never lands a free name
/// is `mktemp: too many tries`.
#[inline(never)]
fn cmd_mktemp(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut op: Option<&str> = None;
    let mut done = false;
    for tok in arg.split(' ').filter(|t| !t.is_empty()) {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            con_write(con, b"mktemp");
            refuse_line(con, ": flag");
            return;
        } else if op.is_none() {
            op = Some(tok);
        } else {
            refuse_line(con, "usage: mktemp [TEMPLATE]");
            return;
        }
    }
    let mut tpl = op.unwrap_or("u40XXXXXX");
    // A `tmp:` prefix strips to the bare wire name — the mint is
    // tmpfs-only either way (R-U-4's write grammar).
    if let Some(rest) = tpl.strip_prefix("tmp:") {
        tpl = rest;
    }
    if tpl.is_empty()
        || tpl.len() > VFS_NAME_CAP
        || tpl.contains('/')
        || tpl.contains(':')
    {
        refuse_line(con, "mktemp: bad template");
        return;
    }
    // The trailing X-run — POSIX's replacement span; a template
    // ending elsewhere has no fill site.
    let xrun = tpl.bytes().rev().take_while(|&b| b == b'X').count();
    if xrun == 0 || xrun > MKTEMP_X_MAX {
        refuse_line(
            con,
            if xrun == 0 {
                "mktemp: bad template"
            } else {
                "mktemp: too many X"
            },
        );
        return;
    }
    let Some(ep) = fs_open("tmpfs") else {
        refuse_line(con, "mktemp: tmpfs not registered");
        return;
    };
    print("[SHELL] mktemp tpl=");
    print(tpl);
    print("\n");
    for t in 0..MKTEMP_TRIES {
        let base = unsafe { *(&raw const U40_MKTEMP_CTR) }
            .wrapping_add(t);
        unsafe { U40_MKTEMP_CTR += 1; }
        let mut name = [0u8; VFS_NAME_CAP];
        let head = tpl.len() - xrun;
        name[..head].copy_from_slice(&tpl.as_bytes()[..head]);
        let mut k = 0usize;
        while k < xrun {
            let d = ((base >> (4 * (xrun - 1 - k) as u64)) & 0xf) as u8;
            name[head + k] = if d < 10 { b'0' + d } else { b'a' + d - 10 };
            k += 1;
        }
        let nlen = head + xrun;
        let name = match core::str::from_utf8(&name[..nlen]) {
            Ok(s) => s,
            Err(_) => {
                refuse_line(con, "mktemp: bad template");
                u17_release(ep, None);
                return;
            }
        };
        match fs_stat_typed(ep, name) {
            Ok(_) => {
                // A live name — next candidate.
                continue;
            }
            Err(w) => {
                if d3_vfs_err_code(w)
                    == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
                {
                    match fs_create(ep, name) {
                        Ok(fd) => {
                            fs_close_fd(ep, fd);
                            u17_release(ep, None);
                            con_write(con, b"tmp:");
                            con_line(con, name);
                            print(" verdict=made\n");
                            return;
                        }
                        Err(c) => {
                            print(" refused\n");
                            u17_err(con, "mktemp", d3_vfs_err_code(c));
                            u17_release(ep, None);
                            return;
                        }
                    }
                } else {
                    print(" refused\n");
                    u17_err(con, "mktemp", d3_vfs_err_code(w));
                    u17_release(ep, None);
                    return;
                }
            }
        }
    }
    u17_release(ep, None);
    refuse_line(con, "mktemp: too many tries");
}

/// `time <cmd...>` — run the arg tail as one line through
/// `dispatch_line` (the `eval` shape verbatim: chains, pipes,
/// and the quit family inside all behave) and print
/// `real <delta>` — the kernel telemetry page's `cpu_ticks`
/// delta read before/after (`U40_TELEMETRY_VA`+24, the RO map
/// every domain carries). A bare `time` is `usage:`; the inner
/// verdict returns like `eval`'s (`quit` propagates) and
/// `EVAL_DEPTH` still bounds the re-entry (`time` spending a
/// level is the same recursion the guard exists for).
#[inline(never)]
fn cmd_time(con: u64, arg: Option<&str>) -> bool {
    let Some(arg) = arg else {
        refuse_line(con, "usage: time <cmd...>");
        return true;
    };
    if arg.trim().is_empty() {
        refuse_line(con, "usage: time <cmd...>");
        return true;
    }
    if unsafe { EVAL_DEPTH } >= EVAL_DEPTH_MAX {
        u26_refuse(con, "time", ": too deep");
        return true;
    }
    print("[SHELL] time line=");
    print(arg.trim());
    print("\n");
    let t0 = u40_ticks();
    unsafe { EVAL_DEPTH += 1; }
    let keep = dispatch_line(con, arg.trim().as_bytes());
    unsafe { EVAL_DEPTH -= 1; }
    let delta = u40_ticks().saturating_sub(t0);
    con_write(con, b"real ");
    let mut buf = [0u8; 24];
    let l = push_dec(&mut buf, 0, delta);
    let _ = con_write(con, &buf[..l]);
    con_write(con, b" ticks");
    con_write(con, b"\r\n");
    print(" ticks=");
    print_dec(delta);
    print("\n");
    keep
}

/// `uname [-a]` — the fixed identity row: bare prints `veridian`,
/// `-a` prints `veridian <release> x86_64` (`UNAME_RELEASE` is
/// the kernel banner's own version); any other `-x` is
/// `uname: flag`, extra operands are `usage: uname [-a]`.
#[inline(never)]
fn cmd_uname(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut all = false;
    let mut nops = 0usize;
    let mut done = false;
    for tok in arg.split(' ').filter(|t| !t.is_empty()) {
        if !done && tok == "--" {
            done = true;
        } else if !done && tok.len() > 1 && tok.starts_with('-') {
            if tok == "-a" && !all {
                all = true;
            } else {
                con_write(con, b"uname");
                refuse_line(con, ": flag");
                return;
            }
        } else {
            nops += 1;
        }
    }
    if nops > 0 {
        refuse_line(con, "usage: uname [-a]");
        return;
    }
    if all {
        con_write(con, b"veridian ");
        con_write(con, UNAME_RELEASE.as_bytes());
        con_line(con, " x86_64");
    } else {
        con_line(con, "veridian");
    }
}

// ── assistant client legs (the G5-deferred second client) ─────────

/// The shell's conversation sid — one persistent v2 session whose
/// turns the next `ask` continues (0 = none minted yet). Stored
/// here, not on the stack, because `ask` is a per-line command and
/// the conversation outlives the command.
static mut ASK_SID: u32 = 0;

/// Bind the persistent conversation session — the `ask`/`tool`/
/// `toolrep` verbs all share this sid. Probe the live sid (a
/// non-consuming ABORT answers bad-sid once the epoch lapsed), else
/// mint — RESUME first so a persisted transcript continues the
/// conversation, a typed refusal falling back to a fresh v2 session.
/// `Some((ep, sid))` owns the door cap; the caller revokes.
#[inline(never)]
fn ask_bind(con: u64) -> Option<(u64, u32)> {
    let ep = lookup_service(REG, "assistant", LOOKUP_RETRIES);
    if ep == u64::MAX {
        refuse_line(con, "ask: assistant not registered");
        return None;
    }
    let mut sid = unsafe { *(&raw mut ASK_SID) };
    if sid != 0 {
        let probe = call_words(ep, &[ac::ASSIST_OP_ABORT, sid as u64, 0, 0, 0, 0, 0, 0]);
        let (pclass, pcode) = ac::assist_reply_split(probe);
        if pclass == ac::ASSIST_OP_ERR && pcode == ac::ASSIST_ERR_BAD_SID {
            sid = 0;
        }
    }
    if sid == 0 {
        let mut w = [0u64; 8];
        w[0] = ac::ASSIST_OP_HELLO;
        w[1] = (ac::ASSIST_VERSION_MIN as u64)
            | ((ac::ASSIST_VERSION_MAX as u64) << 32);
        w[3] = ac::ASSIST_FLAG_RESUME;
        let reply = call_words(ep, &w);
        let (class, s) = ac::assist_reply_split(reply);
        if class == ac::ASSIST_OP_SESSION {
            sid = s;
            print("[SHELL] ask resumed sid=");
            print_dec(sid as u64);
            print("\n");
        } else {
            w[3] = 0;
            let reply = call_words(ep, &w);
            let (class, s) = ac::assist_reply_split(reply);
            if class != ac::ASSIST_OP_SESSION {
                con_write(con, b"ask: HELLO refused (ERR ");
                print_dec_sid(con, s);
                refuse_line(con, ")");
                let _ = cnode_revoke(ep);
                return None;
            }
            sid = s;
        }
        unsafe {
            *(&raw mut ASK_SID) = sid;
        }
    }
    print("[SHELL] ask sid=");
    print_dec(sid as u64);
    print("\n");
    Some((ep, sid))
}

/// SAVE the persistent transcript — the tool turns (`t\n` records)
/// ride the same per-sid file as ordinary turns (G-corr-2 semantics).
#[inline(never)]
fn ask_save(con: u64, ep: u64, sid: u32) {
    let reply = call_words(ep, &[ac::ASSIST_OP_SAVE, sid as u64, 0, 0, 0, 0, 0, 0]);
    let (class, saved) = ac::assist_reply_split(reply);
    if class == ac::ASSIST_OP_ACK {
        print("[SHELL] ask save bytes=");
        print_dec(saved as u64);
        print("\n");
    } else if class == ac::ASSIST_OP_ERR {
        con_write(con, b"ask: save skipped (ERR ");
        print_dec_sid(con, saved);
        refuse_line(con, ")");
    }
}

// ── G.17: `[[tool:run]]` — the shell-side confirm gate ──────────
//
// The mutation proposal a parsed `run` call carries never executes
// off the emission: `propose` prints the line on the console and
// requires the user's literal `y` keystroke on the bounded
// `con_read_line` (any other answer — `n`, empty, a longer line —
// denies). `exec_line` runs an APPROVED line through
// `dispatch_line` — the SAME machinery a typed command takes (the
// chain scan, `$` expansion, per-segment `CMD_FAILED` verdicts, and
// every verb's own `u14_write_gate`/`u14_parent_check`/`D3_VFS_*`
// arms — single mechanism, no parallel impl). An `exit`-family
// segment inside a run line (keep == false) refuses typed — the
// gate never parks the caller's REPL from inside a tool turn.
struct ShellConfirmGate {
    con: u64,
}

/// The confirm answer's line bound — a bounded `con_read_line`; a
/// longer line still reads whole and denies (anything but the
/// literal `y` is Deny).
const CONFIRM_LINE_MAX: usize = 8;

/// Escaped console write for the consent display (F-LLM-1-16):
/// bytes outside printable ASCII render `\xNN` — what the user
/// approves is byte-exact what is displayed, so a forged line can
/// no longer hide content inside control bytes.
fn con_write_escaped(con: u64, line: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut esc = [0u8; tc::TOOL_RUN_LINE_MAX * 4];
    let mut en = 0usize;
    for &b in line {
        let (wide, bytes): (usize, [u8; 4]) = if (0x20..=0x7e).contains(&b) {
            (1, [b, 0, 0, 0])
        } else {
            (
                4,
                [b'\\', b'x', HEX[(b >> 4) as usize], HEX[(b & 0xf) as usize]],
            )
        };
        if en + wide > esc.len() {
            let _ = con_write(con, &esc[..en]);
            en = 0;
        }
        esc[en..en + wide].copy_from_slice(&bytes[..wide]);
        en += wide;
    }
    if en > 0 {
        let _ = con_write(con, &esc[..en]);
    }
}

impl toolcall::ConfirmGate for ShellConfirmGate {
    fn propose(&mut self, line: &[u8]) -> toolcall::GateVerdict {
        // corr/shell-surface-r1 (F-SS-4): a confirm prompt needs
        // real console stdin — under a capture (mid-pipe output,
        // `$( )`, `[[tool:script]]`) `con_read_line` would hang on
        // bytes that never come while the prompt corrupts the
        // capture buffer. `read`'s gate verbatim: typed `no-stdin`
        // evidence in the capture, then Deny — never a blind prompt.
        if unsafe { PIPE_CAP || SUBST_CAP || SCRIPT_CAP } {
            let _ = con_write(self.con, b"confirm: no-stdin\r\n");
            print("[SHELL] confirm no-stdin\n");
            return toolcall::GateVerdict::Deny;
        }
        let _ = con_write(self.con, b"\r\nassist-run: ");
        con_write_escaped(self.con, line);
        let _ = con_write(self.con, b"\r\nconfirm? [y/n] ");
        con_flush(self.con);
        let mut ans = [0u8; CONFIRM_LINE_MAX];
        let n = con_read_line(self.con, &mut ans);
        let _ = con_write(self.con, b"\r\n");
        if n == 1 && ans[0] == b'y' {
            toolcall::GateVerdict::Approve
        } else {
            toolcall::GateVerdict::Deny
        }
    }

    fn exec_line(&mut self, line: &[u8], out: &mut [u8]) -> toolcall::ExecOut {
        unsafe { CMD_FAILED = false; }
        // U25: a raw `$(` CAN reach this line — tag-sourced
        // `[[tool:run|line]]` text arrives with substitution live
        // (u19_expand's `$(` arm dispatches the inner text inside
        // this same dispatch), unlike the typed `tool run` intake
        // whose args arrive post-splice. The gate — `run_line_ok`
        // — is therefore the shared authority over the FULL
        // connector grammar (`;`/`&&`/`||`/`|`/`$(` alike) for
        // BOTH typed and tag-sourced dispatch (F-LLM-REV-1-1);
        // `proposed=` still displays the final command.
        // U27: the same holds for glob — `tmp:` patterns expanded
        // in the outer line's expansion, so the displayed text is
        // already post-glob (the operator gates the real names).
        let ran = dispatch_line(self.con, line);
        if !ran {
            let n = push_str(out, 0, tc::TOOL_REFUSED_DISPATCH);
            return toolcall::ExecOut::RefusedReason("dispatch", n);
        }
        if unsafe { CMD_FAILED } {
            let n = push_str(out, 0, tc::TOOL_REFUSED_DISPATCH);
            toolcall::ExecOut::RefusedReason("dispatch", n)
        } else {
            let n = push_str(out, 0, b"applied");
            toolcall::ExecOut::Ok(n)
        }
    }

    /// `[[tool:edit|…]]`'s approved apply (G.21) — the SAME
    /// propose→apply shape `exec_line` carries, routed through the
    /// staging+write machinery the interactive `edit` reads with
    /// (`ed_stage`/`ed_write` — single mechanism, never a parallel
    /// impl): the `ns` verdict enforces R-U-4 before any door leg
    /// (a non-`tmp:` path never resolves), the spec census
    /// re-verifies on the confirmed shape (a forged `confirm:edit|…`
    /// re-entry still lands typed), the line# binds against the
    /// staged length, and the op's row transform + `ed_write` land
    /// the file.
    fn exec_edit(&mut self, spec: &tc::EditSpec<'_>, out: &mut [u8]) -> toolcall::ExecOut {
        unsafe { CMD_FAILED = false; }
        // R-U-4 — tmpfs writes only: a path outside `tmp:` refuses
        // before the name gate resolves a door (never `blk:`).
        if !spec.path.starts_with("tmp:") {
            let n = push_str(out, 0, tc::TOOL_REFUSED_NS);
            return toolcall::ExecOut::RefusedReason("ns", n);
        }
        if !tc::edit_op_ok(spec.op) || !tc::edit_arity_ok(spec) {
            let n = push_str(out, 0, tc::TOOL_REFUSED_BAD_OP);
            return toolcall::ExecOut::RefusedReason("bad-op", n);
        }
        let lineno = if spec.op == "append" {
            None
        } else {
            match tc::edit_lineno(spec.arg) {
                Some(v) => Some(v),
                None => {
                    let n = push_str(out, 0, tc::TOOL_REFUSED_BAD_LINE);
                    return toolcall::ExecOut::RefusedReason("bad-line", n);
                }
            }
        };
        let Some((svc, path)) = u14_write_gate(self.con, "edit", spec.path) else {
            let n = push_str(out, 0, tc::TOOL_REFUSED_DISPATCH);
            return toolcall::ExecOut::RefusedReason("dispatch", n);
        };
        if u14_parent_check(self.con, "edit", path) {
            let n = push_str(out, 0, tc::TOOL_REFUSED_DISPATCH);
            return toolcall::ExecOut::RefusedReason("dispatch", n);
        }
        let stage = unsafe { &mut *(&raw mut SORT_LINES) };
        let slens = unsafe { &mut *(&raw mut SORT_LENS) };
        let (buf, _) = stage.split_at_mut(EDIT_MAX_LINES);
        let (elens, _) = slens.split_at_mut(EDIT_MAX_LINES);
        let Some(n) = ed_stage(self.con, svc, path, buf, elens) else {
            let r = push_str(out, 0, tc::TOOL_REFUSED_DISPATCH);
            return toolcall::ExecOut::RefusedReason("dispatch", r);
        };
        // The line#'s REAL bound — the staged length is the only
        // honest reference; `insert` admits `n+1` (the append slot),
        // `replace`/`delete` bind at `n`.
        if let Some(v) = lineno {
            let ok = if spec.op == "insert" {
                v <= n as u64 + 1
            } else {
                v <= n as u64
            };
            if !ok {
                let r = push_str(out, 0, tc::TOOL_REFUSED_BAD_LINE);
                return toolcall::ExecOut::RefusedReason("bad-line", r);
            }
        }
        // The op's row transform — every text payload rides the
        // staged-line bound; the op census already passed, so only
        // the four members reach this match.
        let text: &[u8] = match spec.op {
            "append" => spec.arg.as_bytes(),
            _ => spec.text.unwrap_or("").as_bytes(),
        };
        let mut wrote_n = n;
        match spec.op {
            "append" => {
                if n >= EDIT_MAX_LINES || text.len() > EDIT_MAX_LINE {
                    let r = push_str(out, 0, tc::TOOL_REFUSED_TOO_LARGE);
                    return toolcall::ExecOut::RefusedReason("too-large", r);
                }
                buf[n][..text.len()].copy_from_slice(text);
                elens[n] = text.len() as u16;
                wrote_n = n + 1;
            }
            "insert" => {
                if n >= EDIT_MAX_LINES || text.len() > EDIT_MAX_LINE {
                    let r = push_str(out, 0, tc::TOOL_REFUSED_TOO_LARGE);
                    return toolcall::ExecOut::RefusedReason("too-large", r);
                }
                let at = (lineno.unwrap_or(1) - 1) as usize;
                for i in (at..n).rev() {
                    buf[i + 1] = buf[i];
                    elens[i + 1] = elens[i];
                }
                buf[at][..text.len()].copy_from_slice(text);
                elens[at] = text.len() as u16;
                wrote_n = n + 1;
            }
            "replace" => {
                if text.len() > EDIT_MAX_LINE {
                    let r = push_str(out, 0, tc::TOOL_REFUSED_TOO_LARGE);
                    return toolcall::ExecOut::RefusedReason("too-large", r);
                }
                let at = (lineno.unwrap_or(1) - 1) as usize;
                buf[at][..text.len()].copy_from_slice(text);
                elens[at] = text.len() as u16;
            }
            "delete" => {
                let at = (lineno.unwrap_or(1) - 1) as usize;
                for i in at..n - 1 {
                    buf[i] = buf[i + 1];
                    elens[i] = elens[i + 1];
                }
                wrote_n = n - 1;
            }
            _ => {
                let r = push_str(out, 0, tc::TOOL_REFUSED_BAD_OP);
                return toolcall::ExecOut::RefusedReason("bad-op", r);
            }
        }
        if !ed_write(self.con, svc, path, spec.path, buf, elens, wrote_n) {
            let r = push_str(out, 0, tc::TOOL_REFUSED_DISPATCH);
            return toolcall::ExecOut::RefusedReason("dispatch", r);
        }
        let r = push_str(out, 0, b"applied");
        toolcall::ExecOut::Ok(r)
    }

    /// `[[tool:script|…]]`'s run (G.22) — every non-empty row
    /// dispatches through the SAME leg `u26_run_file`/`source`
    /// take (`u26_dispatch_row` → `dispatch_line` — never a second
    /// executor: the G.17 lesson is that a parallel dispatch
    /// duplicates every bound), so a row's `;`/`&&`/`||` chains,
    /// `|` stages, `$(…)` captures, `NAME=VAL` assigns and
    /// `if`/`for`/`while` constructs mean exactly what the REPL's
    /// own grammar says. The union census already ran upstream —
    /// this leg only runs rows and counts their verdicts, the
    /// `rc_lines=N rc_err=K` journal convention carried per call
    /// (`[SHELL] script_lines=N script_err=K` on COM1, the same
    /// census inline at the reply's tail). `SCRIPT_CAP`'s tee
    /// arms before the first row: the operator watches the script
    /// live while the caller's bounded copy splices into the
    /// result — per-line typed refusals included (the shell's own
    /// `err` journal convention carried into the reply). Bounds:
    /// the row-count/byte caps refuse typed at the census before
    /// this ever runs; a row byte the console's line discipline
    /// can't produce is `script: bad byte` inline (u26's own
    /// arm); `quit`/`exit` can't park the REPL mid-tool — a
    /// keep=false row stops the run on the run-line convention's
    /// `refused dispatch` row, err-counted like any line.
    fn exec_script(&mut self, lines: &[u8], out: &mut [u8]) -> toolcall::ExecOut {
        unsafe { CMD_FAILED = false; }
        unsafe {
            SCRIPT_CAP = true;
            SCRIPT_LEN = 0;
            SCRIPT_OFLOW = false;
        }
        let mut nlines = 0usize;
        let mut errs = 0usize;
        let mut i = 0usize;
        while i < lines.len() {
            let start = i;
            while i < lines.len() && lines[i] != b'\n' && lines[i] != b'\r' {
                i += 1;
            }
            let row = &lines[start..i];
            if i < lines.len() {
                // `\r\n` is ONE terminator, `\r` alone and `\n`
                // alone each terminate — u26's row scan verbatim.
                if lines[i] == b'\r' && lines.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                i += 1;
            }
            if row.iter().all(|&b| b == b' ' || b == b'\t') {
                continue;
            }
            // u26's bad-byte arm — a row byte the console's line
            // discipline can't produce refuses `script: bad byte`
            // inline; the row never dispatches.
            if row.iter().any(|&b| !(0x20..=0x7e).contains(&b)) {
                u26_refuse(self.con, "script", ": bad byte");
                errs += 1;
                continue;
            }
            nlines += 1;
            let keep = u26_dispatch_row(self.con, "script", false, row);
            if unsafe { CMD_FAILED } {
                errs += 1;
            }
            if !keep {
                u26_refuse(self.con, "script", ": refused dispatch");
                errs += 1;
                break;
            }
        }
        unsafe { SCRIPT_CAP = false; }
        let (cap_len, oflow) = unsafe { (SCRIPT_LEN, SCRIPT_OFLOW) };
        // The census row — the u26 journal convention's script
        // member, COM1-side.
        print("[SHELL] script_lines=");
        print_dec(nlines as u64);
        print(" script_err=");
        print_dec(errs as u64);
        print("\n");
        // Compose the result: the staged capture verbatim, the
        // `script: output cap` marker on overflow, then the census
        // row — SCRIPT_OUT_MAX reserves the tail rows so the
        // composition binds inside `out` by construction.
        let mut w = 0usize;
        unsafe {
            let staged = &*(&raw const SCRIPT_OUT);
            w = push_str(out, w, &staged[..cap_len]);
        }
        if oflow {
            w = push_str(out, w, tc::TOOL_SCRIPT_OUTPUT_CAP);
            w = push_str(out, w, b"\n");
        }
        w = push_str(out, w, b"script lines=");
        w = push_dec(out, w, nlines as u64);
        w = push_str(out, w, b" err=");
        w = push_dec(out, w, errs as u64);
        w = push_str(out, w, b"\n");
        toolcall::ExecOut::Ok(w)
    }

    /// a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the ReadOnly-consent
    /// exec — `exec_script`'s row loop verbatim under an armed
    /// `SCRIPT_RO` (armed before row 1's dispatch, restored by the
    /// guard's Drop on every exit path — early return, typed
    /// refusal, or a nested exec under the flag keeps the
    /// caller's posture).
    fn exec_script_ro(
        &mut self,
        lines: &[u8],
        out: &mut [u8],
    ) -> toolcall::ExecOut {
        let _ro = ScriptRoGuard::arm();
        self.exec_script(lines, out)
    }

    /// `[[tool:history[|N]]]`'s read (G.23) — the shell's OWN U28
    /// ring staged as the `<e> line` rows the U28 history builtin
    /// prints: a
    /// bare tag stages the whole live ring (`u28_oldest()..=
    /// HISTORY_TOTAL` — absolute entry numbers, eviction-surviving);
    /// `|N` slices the LAST n entries (the upstream arg census
    /// already bound n ≤ HISTORY_MAX). A READ arm — no mutation
    /// rides it (the `-c` byte never reaches here: `history: bad
    /// arg` refuses upstream). Whole rows only — a row past `out`'s
    /// room counts into the `+N more` can't-know tail (the
    /// emit_more_rows marker's exact-count member verbatim), never
    /// a mid-row clip.
    fn exec_history(&mut self, n: Option<u64>, out: &mut [u8]) -> toolcall::ExecOut {
        unsafe { CMD_FAILED = false; }
        let (total, oldest) = unsafe { (HISTORY_TOTAL, u28_oldest()) };
        let first = match n {
            Some(n) => total
                .saturating_sub((n as usize).saturating_sub(1))
                .max(oldest),
            None => oldest,
        };
        // Rows stage whole — `starts` records each emitted row's
        // head so the `+N more` marker drops only full rows.
        let mut w = 0usize;
        let mut starts = [0usize; HISTORY_MAX];
        let mut rows = 0usize;
        let mut e = first;
        let mut more = 0u64;
        while e <= total {
            if let Some(s) = u28_entry(e) {
                let mut dv = e;
                let mut dlen = 1usize;
                while dv >= 10 {
                    dv /= 10;
                    dlen += 1;
                }
                if w + dlen + 1 + s.len() + 1 > out.len() {
                    more = (total - e + 1) as u64;
                    break;
                }
                starts[rows] = w;
                rows += 1;
                w = push_dec(out, w, e as u64);
                w = push_str(out, w, b" ");
                w = push_str(out, w, s);
                w = push_str(out, w, b"\n");
            }
            e += 1;
        }
        while more > 0 {
            let mut m = [0u8; 24];
            m[0] = b'+';
            let mut l = push_dec(&mut m, 1, more);
            l = push_str(&mut m, l, b" more\n");
            if w + l <= out.len() {
                w = push_str(out, w, &m[..l]);
                break;
            }
            if rows == 0 {
                // corr/shell-surface-r1 (F-SS-10): no row staged to
                // trade for the marker — stop rather than underflow
                // `rows` into an out-of-bounds `starts` read.
                break;
            }
            rows -= 1;
            w = starts[rows];
            more += 1;
        }
        // The census row — the u26 journal convention's history
        // member, COM1-side.
        print("[SHELL] history_rows=");
        print_dec(rows as u64);
        print("\n");
        toolcall::ExecOut::Ok(w)
    }

    /// `[[tool:vars[|<sel>]]]`'s read (G.24) — the shell's OWN U19
    /// SHELL_VAR table staged as the `NAME=VAL` rows `u19_list`
    /// prints: a bare tag stages the whole live table (the dense
    /// prefix, insertion order); `|<n>` the FIRST n live entries
    /// (the upstream arg census already bound n ≤ SHELL_VARS_MAX);
    /// `|<name>` the single var's slot (a miss stages the typed
    /// empty read — zero rows, never a refusal). A READ arm — no
    /// mutation rides it (the writers stay REPL-side: `set`/
    /// `export`/`unset`/`NAME=VAL` never mint through the tool
    /// alphabet — every arg outside the three shapes refused
    /// `vars: bad arg` upstream). Whole rows only — a row past
    /// `out`'s room counts into the `+N more` can't-know tail
    /// (the emit_more_rows marker's exact-count member verbatim),
    /// never a mid-row clip.
    fn exec_vars(
        &mut self,
        sel: Option<tc::VarsSel<'_>>,
        out: &mut [u8],
    ) -> toolcall::ExecOut {
        unsafe { CMD_FAILED = false; }
        let names = unsafe { &*(&raw const SHELL_VAR_NAMES) };
        let vals = unsafe { &*(&raw const SHELL_VAR_VALS) };
        let nlens = unsafe { &*(&raw const SHELL_VAR_NLENS) };
        let vlens = unsafe { &*(&raw const SHELL_VAR_VLENS) };
        // The live-row count — the dense prefix's length (slots
        // never fragment: survivors shift on `unset`).
        let live = (0..SHELL_VARS_MAX).filter(|&i| nlens[i] > 0).count();
        // The selection's window: `want` bounds selected rows,
        // `only` binds the single named slot when present.
        let (want, only): (usize, Option<&[u8]>) = match sel {
            Some(tc::VarsSel::Name(name)) => (1, Some(name.as_bytes())),
            Some(tc::VarsSel::Count(n)) => (live.min(n as usize), None),
            None => (live, None),
        };
        // Rows stage whole — `starts` records each emitted row's
        // head so the `+N more` marker drops only full rows.
        let mut w = 0usize;
        let mut starts = [0usize; SHELL_VARS_MAX];
        let mut rows = 0usize;
        let mut taken = 0usize;
        let mut more = 0u64;
        for i in 0..SHELL_VARS_MAX {
            if taken >= want {
                break;
            }
            if nlens[i] == 0 {
                continue;
            }
            if let Some(name) = only {
                if &names[i][..nlens[i] as usize] != name {
                    continue;
                }
            }
            taken += 1;
            let row_len = nlens[i] as usize + 1 + vlens[i] as usize + 1;
            if w + row_len > out.len() {
                more = (want - taken + 1) as u64;
                break;
            }
            starts[rows] = w;
            rows += 1;
            w = push_str(out, w, &names[i][..nlens[i] as usize]);
            w = push_str(out, w, b"=");
            w = push_str(out, w, &vals[i][..vlens[i] as usize]);
            w = push_str(out, w, b"\n");
        }
        while more > 0 {
            let mut m = [0u8; 24];
            m[0] = b'+';
            let mut l = push_dec(&mut m, 1, more);
            l = push_str(&mut m, l, b" more\n");
            if w + l <= out.len() {
                w = push_str(out, w, &m[..l]);
                break;
            }
            if rows == 0 {
                // corr/shell-surface-r1 (F-SS-10): no row staged to
                // trade for the marker — stop rather than underflow
                // `rows` into an out-of-bounds `starts` read.
                break;
            }
            rows -= 1;
            w = starts[rows];
            more += 1;
        }
        // The census row — the u26 journal convention's vars
        // member, COM1-side.
        print("[SHELL] vars_rows=");
        print_dec(rows as u64);
        print("\n");
        toolcall::ExecOut::Ok(w)
    }
}

/// `ask <text>` — the shell's conversation session: prompt, pull,
/// then the G.11 tool loop scans the emission for a `[[tool:..]]`
/// tag — a parsed call executes read-only through the shell's own
/// vfs/registry/pm doors and splices `t\n<call>\n<result>` back as
/// the next turn, on the ordinary wire — zero new ops, the assistant
/// domain stays claims-free. G.17's `run` proposals present on the
/// console and require the user's `y` before the confirmed line
/// rides `dispatch_line` (ShellConfirmGate). `TOOL_LIVE tag=`
/// records whether the live model's emission carried a real call
/// (parsed) or only chatted (prose — the honest bound, never
/// faked). The sid persists (no close) so the conversation
/// continues across commands.
#[inline(never)]
fn cmd_ask(con: u64, text: Option<&str>) {
    let Some(text) = text else {
        refuse_line(con, "usage: ask <prompt text>");
        return;
    };
    if text.is_empty() || text.len() > ac::ASSIST_MAX_PROMPT_BYTES as usize {
        refuse_line(con, "ask: prompt empty or over the 1024B stage bound");
        return;
    }
    let Some((ep, sid)) = ask_bind(con) else {
        return;
    };
    let mut emit = [0u8; ac::ASSIST_MAX_OUT_BYTES as usize];
    let mut res = [0u8; tc::TOOL_RESULT_MAX];
    let mut callb = [0u8; tc::TOOL_CALL_MAX];
    let mut turn = [0u8; ac::ASSIST_MAX_PROMPT_BYTES as usize];
    let mut sink = |b: &[u8]| {
        let _ = con_write(con, b);
    };
    let mut gate = ShellConfirmGate { con };
    let t = toolcall::assist_turn(ep, sid, text.as_bytes(), &mut emit, &mut sink);
    let _ = con_write(con, b"\r\n");
    if t.lapsed {
        print("[SHELL] ask prompt-lapsed\n");
        refuse_line(con, "ask: prompt leg lapsed the reply deadline");
    }
    // U-5: a mid-drain lapse is typed once — never a clean DONE.
    if t.drain_lapsed {
        print("[SHELL] ask session-lapsed sid=");
        print_dec(sid as u64);
        print("\n");
    }
    if t.refused != 0 {
        con_write(con, b"ask: PROMPT refused (ERR ");
        print_dec_sid(con, t.refused);
        refuse_line(con, ")");
    }
    let out = toolcall::tool_loop(
        ep,
        sid,
        t.captured,
        &toolcall::Emit::Model,
        "SHELL",
        &mut emit,
        &mut res,
        &mut callb,
        &mut turn,
        &mut sink,
        &mut gate,
    );
    print("[SHELL] TOOL_LIVE tag=");
    print(if out.calls > 0 { "parsed" } else { "prose" });
    print(" calls=");
    print_dec(out.calls as u64);
    print(" runs=");
    print_dec(out.runs as u64);
    print("\n");
    ask_save(con, ep, sid);
    let _ = cnode_revoke(ep);
    print("[SHELL] ask done bytes=");
    print_dec(t.pulled + out.pulled);
    print("\n");
}

/// `tool <call>` / `toolrep <call>` — the G.11 scripted emitter: the
/// canned `[[tool:<call>]]` text flows the identical
/// parse→exec→splice→pull path a model emission would — only the
/// emit step is scripted (the test double the machinery legs run on).
/// `toolrep` re-emits the tag every round until TOOL_BUDGET binds —
/// the named-budget leg. G.17's `run`/`confirm:` calls take the
/// confirm gate too — `tool run write tmp:x hi` proposes on the
/// console and the user's `y` arms the same `dispatch_line` a typed
/// `write` takes (the scripted emission is the proposal; the
/// keystroke is the real interactive path). The real turns and the
/// tool records land in the same persistent sid's transcript.
/// G.18's `toolseq <text>` emits the arg verbatim — the sequence's
/// own tags ride in the text — so a multi-tag run walks the same
/// 'seq loop a live model emission would.
#[inline(never)]
fn cmd_tool(con: u64, arg: Option<&str>, repeat: bool, raw: bool) {
    let Some(arg) = arg else {
        refuse_line(con, "usage: tool <call> | toolrep <call> | toolseq <text>");
        return;
    };
    // The inner-span bound, not the whole tag — TOOL_TAG_MAX is the
    // `]]`-search window, so args past TOOL_TAG_INNER_MAX (the dead
    // 95–96 band) could never parse; the gate refuses them typed
    // rather than admitting a silent calls=0 (m-G3-2).
    // `raw` args carry their own tags — bound at the 128B script
    // stage (the largest multi run fits: MULTI_MAX tags × ~24B).
    let bound = if raw { 120usize } else { tc::TOOL_TAG_INNER_MAX };
    if arg.is_empty() || arg.len() > bound {
        refuse_line(con, "tool: call empty or over the stage bound");
        return;
    }
    let mut script = [0u8; 128];
    let mut slen = 0usize;
    if raw {
        script[..arg.len()].copy_from_slice(arg.as_bytes());
        slen = arg.len();
    } else {
        for part in [b"[[tool:" as &[u8], arg.as_bytes(), b"]]"] {
            if slen + part.len() <= script.len() {
                script[slen..slen + part.len()].copy_from_slice(part);
                slen += part.len();
            }
        }
    }
    let Some((ep, sid)) = ask_bind(con) else {
        return;
    };
    print(if raw {
        "[SHELL] TOOL_EMIT scripted seq=\""
    } else {
        "[SHELL] TOOL_EMIT scripted tag=\""
    });
    print(arg);
    print("\"\n");
    let mut emit = [0u8; ac::ASSIST_MAX_OUT_BYTES as usize];
    let mut res = [0u8; tc::TOOL_RESULT_MAX];
    let mut callb = [0u8; tc::TOOL_CALL_MAX];
    let mut turn = [0u8; ac::ASSIST_MAX_PROMPT_BYTES as usize];
    let mut sink = |b: &[u8]| {
        let _ = con_write(con, b);
    };
    let mode = if repeat {
        toolcall::Emit::Every(&script[..slen])
    } else {
        toolcall::Emit::Once(&script[..slen])
    };
    let mut gate = ShellConfirmGate { con };
    let out = toolcall::tool_loop(
        ep,
        sid,
        0,
        &mode,
        "SHELL",
        &mut emit,
        &mut res,
        &mut callb,
        &mut turn,
        &mut sink,
        &mut gate,
    );
    let _ = con_write(con, b"\r\n");
    ask_save(con, ep, sid);
    let _ = cnode_revoke(ep);
    print("[SHELL] tool done calls=");
    print_dec(out.calls as u64);
    print(" runs=");
    print_dec(out.runs as u64);
    print(" bytes=");
    print_dec(out.pulled);
    print("\n");
}

#[inline(never)]
fn print_dec_sid(con: u64, v: u32) {
    let mut num = [0u8; 10];
    let mut i = 10;
    let mut v = v;
    loop {
        i -= 1;
        num[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    con_write(con, &num[i..]);
}

// ── U20: `edit` — the in-shell line editor (ed-subset) ────────────
//
// `edit <tmp:path>` stages the file's lines in the shared
// `SORT_LINES`/`SORT_LENS` arena (no new statics — the sibling wave's
// staging discipline verbatim) and enters a sub-REPL on the shell's
// own line discipline (`con_read_line`), prompting `ed> ` until `q`.
// Every print is numbered (`<n>\t<line>` — always numbered, no `n`
// toggle: the documented choice over a numbering flag). The command
// set is the bounded ed-subset: `p` print current, `l` list all,
// `N`/`$`/`.` addresses = select + print (a bare newline is ed's
// `+1`: advance + print), `a`/`i` append/insert input-mode ended by
// `.` alone, `d` delete current, `s/OLD/NEW/[g]` the `sed`-grammar
// literal substitute on the current line (first match, `g` all —
// literals only, no regex: the named bound), `w` write back + byte
// count, `q` quit, `=` print the current number. Anything malformed
// answers `?` and re-prompts — never a panic, never a silent no-op.
// A modified-and-unwritten buffer warns on `q` (`?` + COM1
// `ed warn`): a second consecutive `q` exits, `q!` force-quits —
// the two-key ed convention verbatim. `edit` on an absent name
// opens an empty buffer — `w` CREATEs the file (the ed convention);
// a file past `EDIT_MAX_LINES`/`EDIT_MAX_BYTES` refuses
// `edit: too-large` typed, never a silent truncate. The write gate
// is `u14_write_gate` — bare names are read-path; `blk:` stages
// read-only and `w` earns the wire's `read-only` (R-U-4 intact:
// tmpfs-only writes through the same `fs_create`/`fs_write_all`
// door `cp`/`write`/`sed` use). Zero wire-shape changes: every leg
// composes the D3 ops already carried.

/// `edit`'s staged-line bound — sibling-class row cap on the same
/// `SORT_LINES` staging the other verbs rent.
const EDIT_MAX_LINES: usize = 256;
/// `edit`'s per-line bound — the shared line-grammar span (the
/// command line IS `LINE_CAP` bytes, so no stored or typed line can
/// outgrow it).
const EDIT_MAX_LINE: usize = LINE_CAP;
/// `edit`'s staged-byte bound — the `256 × (DIFF_LINE_LEN + 1)`
/// rows-plus-newlines envelope, same math as `SED_MAX_BYTES`.
const EDIT_MAX_BYTES: u64 =
    EDIT_MAX_LINES as u64 * (DIFF_LINE_LEN as u64 + 1);
/// The editor's prompt — distinct from `veridian> ` so the scripted
/// session and the log reader always know which REPL owns the line.
const EDIT_PROMPT: &[u8] = b"ed> ";

/// U20's typed refusals — the sibling convention verbatim:
/// `verb: err <tag>` on the console + the COM1 code/tag marker.
#[inline(never)]
fn u20_err(con: u64, verb: &str, code: u64) {
    fail();
    let tag = fs_err_tag(code);
    // One write per medium — a two-call verdict can interleave
    // with another domain's COM1 print and split the literal.
    let mut b = [0u8; 96];
    let m = push_str(&mut b, 0, verb.as_bytes());
    let m = push_str(&mut b, m, b": err ");
    let m = push_str(&mut b, m, tag);
    let m = push_str(&mut b, m, b"\r\n");
    con_write(con, &b[..m]);
    let mut l = [0u8; 128];
    let k = push_str(&mut l, 0, b"[SHELL] ");
    let k = push_str(&mut l, k, verb.as_bytes());
    let k = push_str(&mut l, k, b" err code=");
    let k = push_dec(&mut l, k, code);
    let k = push_str(&mut l, k, b" tag=");
    let k = push_str(&mut l, k, tag);
    let k = push_str(&mut l, k, b"\n");
    print(core::str::from_utf8(&l[..k]).unwrap_or("?\n"));
}

/// `<num>\t<line>` — the editor's numbered row shape (every print
/// carries the line number; no `n` toggle).
fn ed_row(con: u64, num: usize, line: &[u8]) {
    // One write for the whole `num\tline` row — the console
    // verdicts are single-IPC lines so kernel-side prints can't
    // split a pinned literal.
    let mut b = [0u8; 24 + EDIT_MAX_LINE];
    let m = push_dec(&mut b, 0, num as u64);
    let m = push_str(&mut b, m, b"\t");
    let m = push_str(&mut b, m, line);
    let m = push_str(&mut b, m, b"\r\n");
    con_write(con, &b[..m]);
}

/// The ed `?` — a malformed or impossible command: print `?`, mark
/// the COM1 needle, re-prompt. Interactive responses — a stray `?`
/// is not the `edit` command failing, so `fail()` stays unmarked
/// here (open-time and `w`-time typed refusals mark; the session
//  itself is exit-0).
fn ed_bad(con: u64) {
    con_line(con, "?");
    print("[SHELL] ed bad\n");
}

/// `w` — write the buffer back through the tmpfs create+write path:
/// a fresh epoch, `fs_create` truncates/creates in place, one
/// `\n`-terminated row per staged line, the byte count printed.
/// Every wire refusal lands typed via `u20_err` and marks the
/// command failed (the `w` verdict IS a shell-level refusal, not a
/// `?`-class interactive note). Returns true when the write landed.
fn ed_write(
    con: u64,
    svc: &str,
    path: &str,
    name: &str,
    buf: &[[u8; SORT_LINE_LEN]],
    lens: &[u16],
    n: usize,
) -> bool {
    let Some(wep) = u17_epoch(con, "edit", svc, path) else {
        return false;
    };
    let wfd = match fs_create(wep, path) {
        Ok(fd) => fd,
        Err(w) => {
            print(" refused\n");
            u20_err(con, "edit", d3_vfs_err_code(w));
            u17_release(wep, None);
            return false;
        }
    };
    let mut wrote: u64 = 0;
    for i in 0..n {
        let l = &buf[i][..lens[i] as usize];
        if let Err(w) = fs_write_all(wep, wfd, l) {
            print(" refused\n");
            // F-SHELL-1-6: `fs_create` already minted/truncated the
            // destination — a mid-write ERR deletes the partial, the
            // same arm `fs_copy` carries.
            let _ = fs_delete(wep, path);
            u20_err(con, "edit", d3_vfs_err_code(w));
            u17_release(wep, Some(wfd));
            return false;
        }
        wrote += l.len() as u64;
        if let Err(w) = fs_write_all(wep, wfd, b"\n") {
            print(" refused\n");
            let _ = fs_delete(wep, path);
            u20_err(con, "edit", d3_vfs_err_code(w));
            u17_release(wep, Some(wfd));
            return false;
        }
        wrote += 1;
    }
    u17_release(wep, Some(wfd));
    let mut row = [0u8; 96];
    let m = push_str(&mut row, 0, b"edit: wrote ");
    let m = push_dec(&mut row, m, wrote);
    let m = push_str(&mut row, m, b" bytes to ");
    let m = push_str(&mut row, m, name.as_bytes());
    let m = push_str(&mut row, m, b"\r\n");
    con_write(con, &row[..m]);
    let mut l = [0u8; 48];
    let k = push_str(&mut l, 0, b"[SHELL] edit wrote=");
    let k = push_dec(&mut l, k, wrote);
    let k = push_str(&mut l, k, b"\n");
    print(core::str::from_utf8(&l[..k]).unwrap_or("?\n"));
    true
}

/// `edit`'s read leg — stage `<path>`'s rows into `buf`/`elens`
/// through one epoch; STAT distinguishes `not-found` (the new-file
/// arm — the write-back `w` CREATEs, the ed convention) from every
/// other typed refusal. `Some(n)` is the staged line count; every
/// refusal prints its verdict verbatim and returns `None`. The
/// gated `[[tool:edit]]` apply stages through this SAME leg —
/// single mechanism, never a parallel impl — so the tool's
/// `is-dir`/`too-large`/typed `dispatch` verdicts ride these arms.
fn ed_stage(
    con: u64,
    svc: &str,
    path: &str,
    buf: &mut [[u8; SORT_LINE_LEN]],
    elens: &mut [u16],
) -> Option<usize> {
    let mut n = 0usize;
    // Read leg — one epoch: STAT distinguishes `not-found` (the
    // new-file arm — `w` CREATEs on write, the ed convention) from
    // every other typed refusal.
    let Some(ep) = u17_epoch(con, "edit", svc, path) else {
        return None;
    };
    match fs_stat_typed(ep, path) {
        Ok((flen, ty)) => {
            if ty == D3_VFS_TYPE_DIR {
                print(" is-dir\n");
                fail();
                con_write(con, b"edit: is-dir\r\n");
                u17_release(ep, None);
                return None;
            }
            if flen > EDIT_MAX_BYTES {
                fail();
                con_write(con, b"edit: too-large\r\n");
                let mut l = [0u8; 64];
                let k = push_str(&mut l, 0, b" verdict=too-large flen=");
                let k = push_dec(&mut l, k, flen);
                let k = push_str(&mut l, k, b"\n");
                print(core::str::from_utf8(&l[..k]).unwrap_or("?\n"));
                u17_release(ep, None);
                return None;
            }
            match fs_open_name(ep, path) {
                Ok(fd) => {
                    let scan = u17_scan_lines(
                        ep,
                        fd,
                        flen,
                        EDIT_MAX_LINES,
                        &mut |l: &[u8]| {
                            buf[n][..l.len()].copy_from_slice(l);
                            elens[n] = l.len() as u16;
                            n += 1;
                        },
                    );
                    u17_release(ep, Some(fd));
                    match scan {
                        LineScan::Done { .. } => {
                            // ed prints the byte count on read —
                            // one COM1 line + one console write so
                            // a kernel print can't split either.
                            let mut l = [0u8; 96];
                            let k = push_str(&mut l, 0, b" staged lines=");
                            let k = push_dec(&mut l, k, n as u64);
                            let k = push_str(&mut l, k, b" bytes=");
                            let k = push_dec(&mut l, k, flen);
                            let k = push_str(&mut l, k, b"\n");
                            print(core::str::from_utf8(&l[..k])
                                .unwrap_or("?\n"));
                            let mut b = [0u8; 48];
                            let m = push_str(&mut b, 0, b"edit: ");
                            let m = push_dec(&mut b, m, flen);
                            let m = push_str(&mut b, m, b" bytes\r\n");
                            con_write(con, &b[..m]);
                            Some(n)
                        }
                        LineScan::TooLarge { .. } => {
                            fail();
                            con_write(con, b"edit: too-large\r\n");
                            None
                        }
                        LineScan::Err { code } => {
                            print(" refused\n");
                            u20_err(con, "edit", code);
                            None
                        }
                    }
                }
                Err(w) => {
                    print(" refused\n");
                    u20_err(con, "edit", d3_vfs_err_code(w));
                    u17_release(ep, None);
                    None
                }
            }
        }
        Err(w) => {
            if d3_vfs_err_code(w)
                == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
            {
                // The new-file arm — empty buffer; `w` CREATEs.
                print(" new-file\n");
                con_line(con, "edit: new file");
            } else {
                print(" refused\n");
                u20_err(con, "edit", d3_vfs_err_code(w));
                u17_release(ep, None);
                return None;
            }
            u17_release(ep, None);
            Some(0)
        }
    }
}

/// `edit <tmp:path>` (alias `ed`) — the line editor over the staged
/// buffer; see the U20 banner for the command set + conventions.
#[inline(never)]
fn cmd_edit(con: u64, arg: Option<&str>) {
    // corr/shell-surface-r1 (F-SS-4): `edit`'s sub-REPL needs real
    // console stdin — under a capture (mid-pipe output, `$( )`,
    // `[[tool:script]]`) there is none, and the prompt/editing
    // bytes would land in the capture buffer blind. The `read`
    // gate's own shape: `<verb>: no-stdin` before any REPL arms.
    if unsafe { PIPE_CAP || SUBST_CAP || SCRIPT_CAP } {
        fail();
        con_write(con, b"edit: no-stdin\r\n");
        print("[SHELL] edit no-stdin\n");
        return;
    }
    let Some(name) = arg else {
        refuse_line(con, "usage: edit <tmp:path>");
        return;
    };
    let name = name.trim();
    if name.is_empty() || name.contains(' ') {
        refuse_line(con, "usage: edit <tmp:path>");
        return;
    }
    let Some((svc, path)) = u14_write_gate(con, "edit", name) else {
        return;
    };
    if u14_parent_check(con, "edit", path) {
        return;
    }
    let stage = unsafe { &mut *(&raw mut SORT_LINES) };
    let slens = unsafe { &mut *(&raw mut SORT_LENS) };
    let (buf, _) = stage.split_at_mut(EDIT_MAX_LINES);
    let (elens, _) = slens.split_at_mut(EDIT_MAX_LINES);
    let Some(mut n) = ed_stage(con, svc, path, buf, elens) else {
        return;
    };
    // The sub-REPL — `cur` is 1-based (0 on an empty buffer); `dirty`
    // arms the quit guard; `quit_warned` is the ed two-key warning.
    let mut cur: usize = n;
    let mut dirty = false;
    let mut quit_warned = false;
    print("[SHELL] edit repl\n");
    con_line(con, "ed: p print, l list, N goto, a/i add/insert (end with a lone .), d delete, s/OLD/NEW/, w save, q quit (q twice drops changes)");
    let mut eline = [0u8; EDIT_MAX_LINE];
    'repl: loop {
        let _ = con_write(con, EDIT_PROMPT);
        let len = con_read_line(con, &mut eline);
        if len == usize::MAX {
            // F-SHELL-1-1: the over-cap command already refused —
            // re-prompt, nothing staged.
            continue 'repl;
        }
        let mut cm = [0u8; 64 + EDIT_MAX_LINE];
        let t = push_str(&mut cm, 0, b"[SHELL] ed cmd=");
        let t = push_str(&mut cm, t, &eline[..len]);
        let t = push_str(&mut cm, t, b"\n");
        print(core::str::from_utf8(&cm[..t]).unwrap_or("?\n"));
        let cmd = &eline[..len];
        if len == 0 {
            // A bare newline is ed's `+1` — advance + print.
            if n == 0 {
                ed_bad(con);
                continue 'repl;
            }
            cur = if cur >= n { n } else { cur + 1 };
            ed_row(con, cur, &buf[cur - 1][..elens[cur - 1] as usize]);
            continue 'repl;
        }
        let mut was_q = false;
        match cmd[0] {
            b'p' | b'.' if len == 1 => {
                if cur == 0 {
                    ed_bad(con);
                    continue 'repl;
                }
                ed_row(con, cur, &buf[cur - 1][..elens[cur - 1] as usize]);
            }
            b'l' if len == 1 => {
                for i in 0..n {
                    ed_row(con, i + 1, &buf[i][..elens[i] as usize]);
                }
            }
            b'=' if len == 1 => {
                let mut b = [0u8; 24];
                let m = push_dec(&mut b, 0, cur as u64);
                let m = push_str(&mut b, m, b"\r\n");
                con_write(con, &b[..m]);
            }
            b'$' if len == 1 => {
                if n == 0 {
                    ed_bad(con);
                    continue 'repl;
                }
                cur = n;
                ed_row(con, cur, &buf[cur - 1][..elens[cur - 1] as usize]);
            }
            b'0'..=b'9' => {
                // N — an address: select + print (ed convention).
                let mut v = 0usize;
                let mut ok = true;
                for &b in cmd {
                    if !b.is_ascii_digit() {
                        ok = false;
                        break;
                    }
                    v = v.saturating_mul(10).saturating_add((b - b'0') as usize);
                    if v > EDIT_MAX_LINES {
                        ok = false;
                        break;
                    }
                }
                if !ok || v == 0 || v > n {
                    ed_bad(con);
                    continue 'repl;
                }
                cur = v;
                ed_row(con, cur, &buf[cur - 1][..elens[cur - 1] as usize]);
            }
            b'a' | b'i' if len == 1 => {
                // Input mode — each line stages until `.` alone.
                let ins_after = cmd[0] == b'a';
                loop {
                    let ilen = con_read_line(con, &mut eline);
                    if ilen == usize::MAX {
                        // F-SHELL-1-1: the over-cap input already
                        // refused — nothing staged, input mode stays.
                        continue;
                    }
                    let il = &eline[..ilen];
                    print("[SHELL] ed data\n");
                    if ilen == 1 && il[0] == b'.' {
                        break;
                    }
                    // `a` inserts after cur, `i` before (cur is
                    // 1-based; 0 means the empty buffer).
                    let at = if ins_after {
                        cur
                    } else {
                        cur.saturating_sub(1)
                    };
                    if n >= EDIT_MAX_LINES {
                        // The capacity refusal ends input mode —
                        // the named bound, never a silent drop.
                        ed_bad(con);
                        break;
                    }
                    buf.copy_within(at..n, at + 1);
                    elens.copy_within(at..n, at + 1);
                    buf[at][..ilen].copy_from_slice(il);
                    elens[at] = ilen as u16;
                    n += 1;
                    cur = at + 1;
                    dirty = true;
                }
            }
            b'd' if len == 1 => {
                if cur == 0 || n == 0 {
                    ed_bad(con);
                    continue 'repl;
                }
                buf.copy_within(cur..n, cur - 1);
                elens.copy_within(cur..n, cur - 1);
                n -= 1;
                if cur > n {
                    cur = n;
                }
                dirty = true;
            }
            b's' => {
                if cur == 0 || n == 0 {
                    ed_bad(con);
                    continue 'repl;
                }
                // `s`+delim+OLD+delim+NEW+delim+[`g`] — the `sed`
                // grammar verbatim, literals only.
                let e = cmd;
                let mut trail = e.len();
                let mut g = false;
                if trail > 1 && e[trail - 1] == b'g' {
                    g = true;
                    trail -= 1;
                }
                if trail < 4 || e[trail - 1] != e[1] {
                    ed_bad(con);
                    continue 'repl;
                }
                let d = e[1];
                let mut mid = 0usize;
                let mut i = 2;
                while i < trail - 1 {
                    if e[i] == d {
                        mid = i;
                        break;
                    }
                    i += 1;
                }
                if mid == 0 {
                    ed_bad(con);
                    continue 'repl;
                }
                let old = &e[2..mid];
                let new = &e[mid + 1..trail - 1];
                if old.is_empty() {
                    ed_bad(con);
                    continue 'repl;
                }
                let l = &buf[cur - 1][..elens[cur - 1] as usize];
                let mut out = [0u8; EDIT_MAX_LINE];
                let mut w = 0usize;
                let mut r = 0usize;
                let mut done = false;
                let mut hit = false;
                let mut overflow = false;
                while r <= l.len() {
                    if !done
                        && old.len() <= l.len() - r
                        && l[r..r + old.len()] == *old
                    {
                        if w + new.len() > EDIT_MAX_LINE {
                            overflow = true;
                            break;
                        }
                        out[w..w + new.len()].copy_from_slice(new);
                        w += new.len();
                        r += old.len();
                        hit = true;
                        done = !g;
                    } else if r < l.len() {
                        if w + 1 > EDIT_MAX_LINE {
                            overflow = true;
                            break;
                        }
                        out[w] = l[r];
                        w += 1;
                        r += 1;
                    } else {
                        r += 1;
                    }
                }
                if overflow || !hit {
                    // A substitution that can't fit the line bound,
                    // or no match at all — both are `?` (ed
                    // convention: no-match answers `?`).
                    ed_bad(con);
                    continue 'repl;
                }
                buf[cur - 1][..w].copy_from_slice(&out[..w]);
                elens[cur - 1] = w as u16;
                dirty = true;
            }
            b'w' if len == 1 => {
                if ed_write(con, svc, path, name, buf, elens, n) {
                    dirty = false;
                }
            }
            b'q' => {
                was_q = true;
                if len == 2 && cmd[1] == b'!' {
                    break 'repl;
                }
                if len == 1 {
                    if dirty && !quit_warned {
                        // The ed quit guard — `?` once; a second
                        // consecutive `q` exits.
                        quit_warned = true;
                        con_line(con, "?");
                        print("[SHELL] ed warn\n");
                        continue 'repl;
                    }
                    break 'repl;
                }
                ed_bad(con);
            }
            _ => ed_bad(con),
        }
        if !was_q {
            // Any command other than a bare `q` clears the warning —
            // the second `q` must be consecutive.
            quit_warned = false;
        }
    }
    print("[SHELL] edit closed\n");
    let _ = con_write(con, b"\r\n");
}

// ── command table ─────────────────────────────────────────────────

const HELP_TEXT: &str = "commands: help echo ls cat stat tail write append rm cp mv grep sort uniq du find df ask tool toolrep toolseq run jobs fg kill status ps domains mounts pwd hello quit mkdir touch chmod rmdir head wc diff cmp cut tr file true false : basename dirname sed set export env unset edit test [ if for while break continue source history od hexdump xxd strings case expr let eval shift read printf tee xargs trap getopts nl tac rev fold comm join paste split fmt seq yes mktemp time uname";

fn cmd_help(con: u64) {
    con_line(con, HELP_TEXT);
    con_line(con, "  help|? - this list; ed = edit; exit = quit; hello - greeting row; pwd - namespace root; mounts - provider status");
    con_line(con, "  ls [tmp:|blk:|disk:|<name>..] - enumerate (D3_VFS v2); bare = vfs + tmpfs (ls disk: for the persistent disk)");
    con_line(con, "  cat/stat <name> / tail [-n N] <name> - read path (bare=blk, tmp:=tmpfs)");
    con_line(con, "  write/append/rm tmp:<file> / echo <text> [> tmp:f|>> tmp:f] - tmpfs write path (blk:=ro); disk:<file> works too; write/append add NO newline, echo does");
    con_line(con, "  cp/mv <src> tmp:<file> - copy/move (no clobber; mv deletes src)");
    con_line(con, "  grep <pat> <name> - substring match over bulk read");
    con_line(con, "  mkdir/touch/rmdir tmp:<name> - flat dir verbs (rmdir refuses non-empty)");
    con_line(con, "  chmod +x|-x tmp:<name> - tmpfs exec grant; source/. refuse a tmp: file without it");
    con_line(con, "  head [-n N] / wc [-lwc] <name> - bounded reads (+? more = unread tail)");
    con_line(con, "  sort/uniq <name> - sort lines / adjacent-dedup (POSIX uniq, not sort|uniq)");
    con_line(con, "  du [-a] <path> - byte totals via LS/STAT (depth/entries bounded)");
    con_line(con, "  find <path> <substr> - name match (+dir named, hits bounded +? more)");
    con_line(con, "  df [tmp:|blk:] - tmpfs slots/arena vs used; blk capacity n/a (ro)");
    con_line(con, "  diff <a> <b> - line diff: --- hunks, </> rows, differ|identical");
    con_line(con, "  cmp [-s] <a> <b> - byte compare: differ byte/line, EOF, or identical");
    con_line(con, "  cut -d C -f N[,M..] <name> / tr A B|tr -d S < name - fields/translate");
    con_line(con, "  file <name> - empty|ASCII text|data on <=64B sample (magic-free)");
    con_line(con, "  a ; b | a && b | a || b - chain on success/fail (<=8 cmds); # comments");
    con_line(con, "  a | b | c - pipe staged rows to a filter (grep sort uniq head tail wc tr cut od hexdump xxd strings read tee xargs sed nl tac rev fold fmt; <=8 stages)");
    con_line(con, "  true/false/: - succeed/fail/succeed (chain probes)");
    con_line(con, "  basename/dirname <path> - final/leading component (pure string)");
    con_line(con, "  pwd - print the namespace root (/; flat wire: no cd until D3 carries directories)");
    con_line(con, "  sed [-n] [-e c].. <c> [tmp:f] - stream edit: [a[,a]]{p,d,s/x/y/[gp]} a=N|$|/lit/ (pipe-able)");
    con_line(con, "  nl [-b t|a] / tac / rev / fold [-w N] [name] - number/reverse-lines/reverse-bytes/wrap rows (pipe-able)");
    con_line(con, "  comm [-123] <a> <b> / join [-1 F] [-2 F] [-t C] <a> <b> - sorted-file column compare / field equijoin");
    con_line(con, "  paste [-d LIST] <a> <b> / split [-l N] <file> [prefix] - side-by-side merge / tmp: chunk fan (<=8)");
    con_line(con, "  fmt [-w N] [name] / seq [FIRST [INC]] LAST / yes [STR] - reflow/i64 sequence/capped repeat (pipe-able: fmt)");
    con_line(con, "  mktemp [TEMPLATE] / time <cmd...> / uname [-a] - unique tmp: name / tick-delta / identity row");
    con_line(con, "  set/export NAME=VAL, unset NAME, env - shell vars ($NAME ${N} $? $$)");
    con_line(con, "  $(cmd) - command substitution: splice cmd's output into the line (<=4KiB, one level)");
    con_line(con, "  $((expr)) / expr E / let n=e - i64 arithmetic on ONE evaluator: + - * / % ( ) cmp && || (arith:<tag> refusals)");
    con_line(con, "  tmp:* tmp:? tmp:[a-z] - glob tmpfs names after $-expansion (quote suppresses; sorted)");
    con_line(con, "  edit <tmp:path> - line editor (ed-subset: p l N a i d s/OLD/NEW w q = $)");
    con_line(con, "  test EXPR / [ EXPR ] - status-only test (-f -d -e -z -n = != -eq..-ge ! -a -o)");
    con_line(con, "  if C; then L; [else L;] fi / for N in W..; do L; done / while C; do L; done");
    con_line(con, "  case W in PAT[|PAT]..) L ;; .. esac - glob dispatch, first match wins (in-closers: ;;)");
    con_line(con, "  read [-r] [-p P] NAME.. - one console/pipe-tail line into vars: IFS split, last name takes remainder");
    con_line(con, "  break/continue - loop control inside for/while do-lists (else: not in a loop)");
    con_line(con, "  source/. <name> [args] - run a file's lines through the shell; args bind $1..$N $# $@ $* (tmp: needs chmod +x; tmp:rc also runs at startup)");
    con_line(con, "  shift [n] - rotate the live source frame's positional args (past the count refuses)");
    con_line(con, "  history [-c] [> tmp:f|>> tmp:f] - recorded rows; !n/!!/!prefix re-run (token-0)");
    con_line(con, "  eval [args...] - join args w/ spaces + re-parse the line (depth <=4; not a pipe stage)");
    con_line(con, "  trap [-p|-] [action] [SIG..] - trap table on EXIT/ERR/INT (action re-dispatches; reset = disarm)");
    con_line(con, "  getopts <spec> <name> [args] - option scan into vars: OPTIND/OPTARG, ':' silent + '?' reporting");
    con_line(con, "  od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N n] [-j n] / hexdump|xxd [-C] / strings [-n N] [-t x|d|o|n] <name> - byte views");
    con_line(con, "  ask <text> - ASSIST generate (stories260k model)");
    con_line(con, "  tool|toolrep|toolseq <call|text> - run a [[tool:..]] call / repeat it / walk a tag sequence");
    con_line(con, "  run [--bare] <name> [args] [&] - pm door: spawn name.elf, wait for its exit code (& = background: prints pid, prompt returns)");
    con_line(con, "  jobs / fg <pid> - background programs still alive / wait for one (^C kills it)");
    con_line(con, "  Up/Down recall history; Tab completes commands, programs, tmp:/disk: names (2nd Tab lists)");
    con_line(con, "  kill <pid> - pm door: terminate a spawned program");
    con_line(con, "  status <pid> - pm door: one proc row (sweep-fresh)");
    con_line(con, "  ps/domains - pm door LIST + band budget; probe fallback");
    con_line(con, "  quit|exit - release the console epoch and park (not a shutdown; then Ctrl-] leaves QEMU)");
    con_line(con, "  quiet [on|off] - hide/show the [SHELL] debug rows (interactive sessions turn it on); cd - refused: flat namespace");
}

#[inline(never)]
fn cmd_ps(con: u64) {
    if pm_ps(con) {
        return;
    }
    con_line(con, "domains by registry probe (no thread door - R-U-6):");
    for name in PROBE_NAMES {
        let up = registry_probe(name);
        con_write(con, b"  ");
        con_write(con, name.as_bytes());
        for _ in name.len()..11 {
            let _ = con_write(con, b" ");
        }
        con_line(con, if up { "registered" } else { "absent" });
    }
}

/// `pwd` -- the namespace root, and the honest boundary with it. The
/// D3 wire is FLAT: a name containing '/' is refused `not-found` by
/// `u14_parent_check` (the wire has no directory op to enter), so the
/// shell has exactly one root and no `cd`/cwd. A cwd would be a
/// fiction until the providers express directories.
#[inline(never)]
fn cmd_pwd(con: u64) {
    con_line(con, "/");
}

#[inline(never)]
fn cmd_mounts(con: u64) {
    con_line(con, "mounts - provider/probe status:");
    con_write(con, b"  blk   ");
    con_line(
        con,
        if registry_probe("blk") {
            "registered (virtio-blk, D3 provider)"
        } else {
            "not registered"
        },
    );
    con_write(con, b"  vfs   ");
    let ep = lookup_service(REG, "vfs", 4);
    if ep != u64::MAX {
        if vfs_hello(ep) {
            vfs_bye(ep, None);
            con_line(con, "registered - VRD1FS ro (registered implies mounted)");
        } else {
            con_line(con, "registered, epoch busy");
        }
        let _ = cnode_revoke(ep);
    } else {
        con_line(con, "not registered");
    }
    // A-U6-VFS (R-U-4): the RAM write-path provider on the same wire.
    con_write(con, b"  tmpfs ");
    let t = lookup_service(REG, "tmpfs", 4);
    if t != u64::MAX {
        if vfs_hello(t) {
            vfs_bye(t, None);
            con_line(con, "registered - RAM arena rw (64KiB, 8x8KiB)");
        } else {
            con_line(con, "registered, epoch busy");
        }
        let _ = cnode_revoke(t);
    } else {
        con_line(con, "not registered");
    }
}

/// Dispatch one edited line - the name is bytes up to the first space,
/// the rest is the single string argument.
fn dispatch(con: u64, line: &[u8]) -> bool {
    let mut line = line;
    // U19: leading `NAME=VAL` words assign before the verb runs —
    // bare `X=ok` IS the whole command (the `X=ok ; echo $X` leg);
    // `X=ok cmd` persists (the named carry — expansion already ran,
    // so `X=1 echo $X` still expands `$X` to the prior value, the
    // same left-to-right order sh uses). Each loop eats ≥`N=`+blank.
    // a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): under SCRIPT_RO an
    // effectful `NAME=VAL` refuses BEFORE the loop's first
    // `u19_assign` — fail closed, no partial install. The
    // minted-assign class (`x=$(…)`-expanded, `xargs X=$v`-reheaded,
    // `case`/`in`-arm interiors) lands here — where the expanded
    // bytes exist — not at the pre-expansion census.
    if unsafe { SCRIPT_CAP && SCRIPT_RO } {
        let head_end =
            line.iter().position(|&b| b == b' ').unwrap_or(line.len());
        if u19_assign_shape(&line[..head_end]).is_some() {
            u26_refuse(con, "script", ": read-only");
            return true;
        }
    }
    loop {
        let head_end = line
            .iter()
            .position(|&b| b == b' ')
            .unwrap_or(line.len());
        let Some((n, v)) = u19_assign_shape(&line[..head_end]) else {
            break;
        };
        if !u19_assign(con, "assign", n, v) {
            return true;
        }
        match line[head_end..]
            .iter()
            .position(|&b| b != b' ')
        {
            Some(p) => line = &line[head_end + p..],
            None => return true,
        }
    }
    let (name, arg) = match line.iter().position(|&b| b == b' ') {
        Some(i) => (&line[..i], {
            let rest = &line[i + 1..];
            let trimmed_len = rest
                .iter()
                .position(|&b| b != b' ')
                .map(|p| &rest[p..]);
            trimmed_len
        }),
        None => (line, None),
    };
    let Ok(name) = core::str::from_utf8(name) else {
        refuse_line(con, "non-utf8 input dropped");
        return true;
    };
    // F-SHELL-1-8: one posture — a non-UTF8 arg is the same typed
    // refusal for EVERY verb, before the per-arm `and_then` folds
    // could fold it to `None` (`echo` printed blank, `ls`/`du` ran
    // bare, the rest usage-refused).
    if let Some(r) = arg {
        if core::str::from_utf8(r).is_err() {
            refuse_line(con, "non-utf8 input dropped");
            return true;
        }
    }
    // R-G22-R1-REV-1-1 (g22-r2-corr): the union census's `$`
    // marker can only over-gate a minted head — `$(echo edit)`
    // or `x=edit; $x` lands Mutating where the SAME verb
    // as-written refuses `script: interactive`. The honest
    // verdict lives at the one site the post-expansion head
    // exists: inside the script exec (SCRIPT_CAP armed — the
    // REPL, `source`, rc, and the confirm-exec keep their own
    // posture) the head re-runs `script_head_class`; Interactive
    // refuses `script: interactive` inline, err-counted like
    // `script: bad byte` — a refusal, never a re-gate.
    if unsafe { SCRIPT_CAP }
        && tc::script_head_class(name.as_bytes()) == tc::ScriptClass::Interactive
    {
        print("[SHELL] script interactive head=");
        print(name);
        print("\n");
        u26_refuse(con, "script", ": interactive");
        return true;
    }
    // a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the dispatch-side
    // enforcement under a ReadOnly consent — the expanded head +
    // tail re-run the ONE shared stage census plus the read-only
    // alphabet and the minted-`>` twin (`tc::script_ro_stage_ok`).
    // A Mutating head, an unlisted head, `history -c`/a redirect
    // tail, a trap-install tail or an `xargs`-seated inner verb
    // refuse typed (`script: read-only`) with no effect — the
    // census the consent display ran stops being load-bearing for
    // completeness: `case`/`in` arm verbs, eval/source/xargs
    // re-entries and `$(` inner text all land in this same gate.
    if unsafe { SCRIPT_CAP && SCRIPT_RO }
        && !tc::script_ro_stage_ok(
            name.as_bytes(),
            arg.unwrap_or_default(),
            unsafe { PIPE_IN_ACTIVE },
        )
    {
        print("[SHELL] script ro head=");
        print(name);
        print("\n");
        u26_refuse(con, "script", ": read-only");
        return true;
    }
    print("[SHELL] cmd=");
    print(name);
    print("\n");
    match name {
        "help" | "?" => {
            if arg.is_some_and(|a| !a.is_empty()) {
                refuse_line(con, "usage: help");
            } else {
                cmd_help(con)
            }
        }
        "echo" => cmd_echo(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "hello" if arg.is_some_and(|a| !a.is_empty()) => refuse_line(con, "usage: hello"),
        "hello" => con_line(con, "hello from shell.elf - native userland"),
        "ls" => cmd_ls(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "cat" => cmd_cat(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "stat" => cmd_stat(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "tail" => cmd_tail(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "write" => cmd_write(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "append" => cmd_append(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "rm" => cmd_rm(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U13 file-utility verbs (A-U13-UTILS) ───
        "cp" => cmd_cp(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "mv" => cmd_mv(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "grep" => cmd_grep(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U14 file-utility verbs wave 2 (A-U14-FILEOPS) ───
        "mkdir" => cmd_mkdir(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "touch" => cmd_touch(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // tmpfs-exec (Wave B ruling 5): the exec grant verb.
        "chmod" => cmd_chmod(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "rmdir" => cmd_rmdir(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "head" => cmd_head(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "wc" => cmd_wc(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U15 file-utility verbs (A-U15-FILEOPS) ───
        "sort" => cmd_sort(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "uniq" => cmd_uniq(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "du" => cmd_du(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "find" => cmd_find(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "df" => cmd_df(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U17 file-utility verbs wave 5 (A-U17-FILEOPS) ───
        "diff" => cmd_diff(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "cmp" => cmd_cmp(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "cut" => cmd_cut(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "tr" => cmd_tr(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "file" => cmd_file(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U18 scripting verbs (chaining + path/staging) ───
        "true" | ":" => {}
        "false" => fail(),
        "basename" => cmd_basename(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "dirname" => cmd_dirname(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "sed" => cmd_sed(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U39 text-reshape verbs — the bounded row-shapers:
        // `nl`/`tac`/`rev`/`fold` stream one operand or the armed
        // pipe (U21 consumers); `comm`/`join` stage two sorted
        // operands in the shared arena's halves (produce-only) ───
        "nl" => cmd_nl(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "tac" => cmd_tac(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "rev" => cmd_rev(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "fold" => cmd_fold(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "comm" => cmd_comm(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "join" => cmd_join(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U40 file/stream verbs — `paste`/`fmt` stream the u17
        // read arm (`fmt` also consumes the pipe), `split`/`mktemp`
        // mint tmpfs names under the write gate, `seq`/`yes`/`uname`
        // emit bounded rows, `time` re-dispatches like `eval` ───
        "paste" => cmd_paste(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "split" => cmd_split(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "fmt" => cmd_fmt(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "seq" => cmd_seq(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "yes" => cmd_yes(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "mktemp" => cmd_mktemp(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "time" => {
            return cmd_time(con, arg.and_then(|r| core::str::from_utf8(r).ok()));
        }
        "uname" => cmd_uname(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U19 variable verbs — one table; `set`/`export` twins,
        // `env`/bare-`set` list, `unset` removes ───
        "set" => cmd_set(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "export" => cmd_export(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "env" => cmd_env(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "unset" => cmd_unset(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U33 arithmetic verbs — the shared evaluator's console
        // surface (the `$(( ))` arm itself sits inside
        // `u19_expand`); `expr` prints, `let` stores ───
        "expr" => cmd_expr(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "let" => cmd_let(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U34 interactive input — the POSIX `read` builtin on
        // the console's own `con_read_line` (or a last pipe stage's
        // staged rows through `PIPE_IN`) → `u19_assign` binds ───
        "read" => cmd_read(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U20 line editor (A-U20-EDIT) ───
        "edit" | "ed" => {
            cmd_edit(con, arg.and_then(|r| core::str::from_utf8(r).ok()))
        }
        // ─── U23 control flow — `test`/`[`/`break`/`continue` are
        // real verbs; the construct keywords reach this table only
        // unclaimed by `u23_census` (e.g. past its span scan), where
        // they refuse `<kw>: stray` ───
        "test" => cmd_test(con, arg, false),
        "[" => cmd_test(con, arg, true),
        "break" => cmd_break(con),
        "continue" => cmd_continue(con),
        "if" | "for" | "while" | "then" | "else" | "elif" | "fi" | "do"
        | "done" | "in" | "case" | "esac" => {
            con_write(con, name.as_bytes());
            refuse_line(con, ": stray");
        }
        // ─── U26 rc — `source`/`.` run a file through the SAME
        // leg the startup `tmp:rc` read takes (the shared runner,
        // not a second reader) ───
        "source" | "." => {
            return cmd_source(con, arg.and_then(|r| core::str::from_utf8(r).ok()));
        }
        // ─── U32 positional params — `shift` rotates the innermost
        // live `source` frame's arg base ───
        "shift" => cmd_shift(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "history" => cmd_history(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U29 byte-dump + printable-scan verbs (A-U29-DUMP) —
        // the same `from_utf8(..).ok()` arg fold every `&str` verb
        // rides: non-UTF8 INPUT BYTES are the payload (they dump
        // fine); a non-UTF8 ARG string folds to `None` and the
        // verbs usage-refuse — the a-shell-corr unified posture ───
        "od" => cmd_od(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "hexdump" => cmd_hexdump(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "xxd" => cmd_xxd(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "strings" => cmd_strings(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        // ─── U31 eval — the joined args re-parse through the SAME
        // line pipeline; the quit family inside propagates like a
        // `source`d mid-session row ───
        "eval" => {
            return cmd_eval(con, arg.and_then(|r| core::str::from_utf8(r).ok()));
        }
        // ─── U35 pipe/format verbs — `printf` formats, `tee` tees
        // the staged capture, `xargs` composes argv through the SAME
        // dispatch (the quit family inside propagates like eval's) ───
        "printf" => cmd_printf(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "tee" => cmd_tee(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "xargs" => {
            return cmd_xargs(con, arg.and_then(|r| core::str::from_utf8(r).ok()));
        }
        // ─── U36 trap/getopts — the last POSIX builtins: the
        // bounded trap table (opaque-code arms re-dispatch through
        // `dispatch_line`) and the getopts option scanner (var-table
        // binds through `u19_assign` — `read`'s own sanction) ───
        "trap" => cmd_trap(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "getopts" => cmd_getopts(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "ask" => cmd_ask(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "tool" => cmd_tool(
            con,
            arg.and_then(|r| core::str::from_utf8(r).ok()),
            false,
            false,
        ),
        "toolrep" => {
            cmd_tool(con, arg.and_then(|r| core::str::from_utf8(r).ok()), true, false)
        }
        "toolseq" => {
            cmd_tool(con, arg.and_then(|r| core::str::from_utf8(r).ok()), false, true)
        }
        "run" => cmd_run(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "kill" => cmd_kill(con, arg),
        "jobs" => cmd_jobs(con),
        "fg" => cmd_fg(con, arg),
        "status" => cmd_status(con, arg),
        "ps" | "domains" | "mounts" | "pwd" | "quit" | "exit"
            if arg.is_some_and(|a| !a.is_empty()) =>
        {
            con_write(con, b"usage: ");
            refuse_line(con, name);
        }
        "ps" | "domains" => cmd_ps(con),
        "mounts" => cmd_mounts(con),
        "pwd" => cmd_pwd(con),
        "cd" => cmd_cd(con),
        "quiet" => cmd_quiet(con, arg.and_then(|r| core::str::from_utf8(r).ok())),
        "quit" | "exit" => return false,
        "" => {}
        _ => {
            con_write(con, b"unknown command: ");
            con_write(con, name.as_bytes());
            refuse_line(con, " - try help");
        }
    }
    true
}

// ── U26 rc — startup script + `source`/`.` ────────────────────────
//
// The shell is programmable (U18 chains, U19 vars, U21 pipes, U23
// control flow) but every session starts empty — no exports persist,
// no prompt config, no startup wiring. Every real shell reads an rc:
// `tmp:rc` runs BEFORE the REPL's first prompt through the same
// STAT/OPEN/READ-BULK legs `cat`/`diff` take — client-executed
// inside the shell's own machinery over the existing D3 ops (zero
// wire changes, no new mints, R-U-4's read leg only). A missing file
// is silent-success — the `rc: no file` journal row still lands so
// TCG pins it — never a refusal.
//
// `source <name>` / `. <name>` runs a file mid-session through the
// SAME runner — the generalization, not a second reader — where the
// identical absence IS a typed refusal (`source: no file`). Isolation
// is POSIX-honest: a sourced file rides the SAME variable/loop
// context as the REPL — exports set inside are session-visible and
// `break`/`continue` earn the `not in a loop` refusal like any line.
//
// Every bound is a verbatim constant and a typed refusal:
// `RC_MAX_LINES` (the `rc: line cap` journal refusal — rows past it
// are skipped, the file still "runs"), `RC_LINE_MAX` = `LINE_CAP`
// (a longer row is `rc: line too long`), `SOURCE_DEPTH_MAX` (the
// recursive-source refusal `source: too deep`). A failing line never
// aborts the run — `dispatch_line` returns and the next row goes —
// but its `CMD_FAILED` is captured and the LAST line's verdict lands
// `$?` at the next prompt (the last-executed-command rule carried
// from U18). `quit`/`exit` inside rc can't wedge startup: the boot
// leg swallows it with a COM1 marker (the prompt must come up); a
// mid-session `source` propagates it POSIX-faithfully. One journal
// census row per run: `rc_lines=N rc_err=K` (TCG pins it verbatim).

/// Startup-script line bound — rows past it are skipped under the
/// `rc: line cap` journal refusal (the file still "runs" to the cap).
const RC_MAX_LINES: usize = 64;
/// One script row's byte bound — the console's own `LINE_CAP`.
const RC_LINE_MAX: usize = LINE_CAP;
/// `source` nesting bound — the third in-flight run refuses
/// `source: too deep` (rc itself is depth 1, one nested `source`
/// depth 2).
const SOURCE_DEPTH_MAX: usize = 2;
/// In-flight runs — rc's own leg plus nested `source` verbs.
static mut SOURCE_DEPTH: usize = 0;

/// The run's `<verb>: <tail>` refusal — the leg's own name plus the
/// family's `CMD_FAILED`-marking tail (`u23_refuse`'s shape).
fn u26_refuse(con: u64, verb: &str, tail: &str) {
    con_write(con, verb.as_bytes());
    refuse_line(con, tail);
}

/// One delivered row — the quit-family split between the boot leg
/// (swallowed with a COM1 marker: a stray `exit` can never wedge
/// the shell before its prompt) and a mid-session `source`
/// (POSIX-faithful propagation — `exit` in a sourced file ends the
/// run and the REPL). `CMD_FAILED` after the call is the row's own
/// verdict — the caller reads it for `rc_err` and leaves it for
/// `$?`.
fn u26_dispatch_row(con: u64, verb: &str, startup: bool, line: &[u8]) -> bool {
    let ran = dispatch_line(con, line);
    // U36: the row's own ERR delivery — a failed row fires the armed
    // ERR action (last-executed granularity), suppressed inside
    // `[[tool:script]]` runs (SCRIPT_CAP): the script's consent
    // display showed the as-written rows — a trap action is opaque
    // code beyond that display.
    if ran && unsafe { CMD_FAILED } && !unsafe { SCRIPT_CAP } {
        if !u36_trap_deliver(con, U36_TRAP_ERR) {
            return false;
        }
    }
    // F-SHELL-1-2: a provider-teardown leg inside this row (a verb's
    // own `vfs_bye`, or a `$(...)` leg's `vfs_release`) refused its
    // session close while this run held the provider — surface the
    // typed marker so the refusal is visible like every other row's.
    if userland_rt::d3_held_close_take() > 0 {
        // Name the row's own verb when legible — `bye: session busy`
        // reads truer than `source: session busy` for a `bye` row.
        let start = line
            .iter()
            .position(|&b| b != b' ')
            .unwrap_or(line.len());
        let end = line[start..]
            .iter()
            .position(|&b| b == b' ')
            .map(|p| start + p)
            .unwrap_or(line.len());
        match core::str::from_utf8(&line[start..end]) {
            Ok(h) if !h.is_empty() => u26_refuse(con, h, ": session busy"),
            _ => u26_refuse(con, verb, ": session busy"),
        }
    }
    if ran {
        return true;
    }
    if startup {
        print("[SHELL] ");
        print(verb);
        print(": quit suppressed\n");
        true
    } else {
        false
    }
}

/// Run `svc:path`'s lines through `dispatch_line` — the ONE shared
/// implementation behind the boot `tmp:rc` leg (`startup`, verb
/// `rc`) and `source`/`.` mid-session (verb `source`). Missing-file
/// is the only asymmetry: at boot it is `rc: no file` journal-only
/// and silent-success; mid-session it is `source: no file`, a typed
/// refusal. Every other leg failure names its own tag on both legs;
/// every returned row dispatches through the full grammar (vars,
/// chains, pipes, the U23 constructs all work inside a sourced
/// file). Returns `keep` — `false` only when a dispatched row
/// carried the quit family on a mid-session leg.
fn u26_run_file(con: u64, verb: &str, svc: &str, path: &str, startup: bool, args: &[&str]) -> bool {
    // The third in-flight run refuses BEFORE the epoch/CMD_FAILED
    // resets — a refused run isn't a run (no census row; the
    // enclosing line's own verdict stands via CMD_FAILED).
    if unsafe { SOURCE_DEPTH } >= SOURCE_DEPTH_MAX {
        u26_refuse(con, verb, ": too deep");
        return true;
    }
    // U32 — the run's positional frame installs at its own depth
    // slot (SOURCE_DEPTH at entry IS the run's index). A nested
    // `source` writes the NEXT slot, so the caller's frame survives
    // untouched and reads back the moment the inner run returns —
    // POSIX save/restore is structural here, no copy back.
    u32_pos_install(unsafe { SOURCE_DEPTH }, args);
    // The run's `$?` starts clean — an empty file or a missing-at-
    // boot rc is a success; the last dispatched row's verdict lands
    // the flag at the next prompt (the carried last-command rule).
    unsafe { CMD_FAILED = false; }
    let mut lines = 0usize;
    let mut errs = 0usize;
    let mut keep = true;
    'run: {
        let Some(ep) = u17_epoch(con, verb, svc, path) else {
            errs += 1;
            break 'run;
        };
        // STAT — the file's declared length arms the window loop
        // and the verdict splits the missing-file asymmetry.
        let (flen, ty) = match fs_stat_typed(ep, path) {
            Ok(pair) => pair,
            Err(w) => {
                let code = d3_vfs_err_code(w);
                u17_release(ep, None);
                if code == D3_VFS_ERR_NOT_FOUND {
                    if startup {
                        // Silent-success — a clean journal row for
                        // TCG, the console stays clean.
                        print("\n[SHELL] rc: no file\n");
                    } else {
                        print(" refused\n");
                        con_write(con, verb.as_bytes());
                        refuse_line(con, ": no file");
                        errs += 1;
                    }
                } else {
                    print(" refused\n");
                    u17_err(con, verb, code);
                    errs += 1;
                }
                break 'run;
            }
        };
        if ty == D3_VFS_TYPE_DIR {
            print(" is-dir\n");
            u17_release(ep, None);
            u26_refuse(con, verb, ": is-dir");
            errs += 1;
            break 'run;
        }
        // tmpfs-exec (Track-U Wave B ruling 5): a tmpfs file runs
        // only when its record carries `D3_VFS_ATTR_EXEC` — refuse-
        // unknown: CREATE mints `attrs == 0` and only a boot-class
        // ATTR grant (the `chmod +x` verb) sets the bit, so the bit
        // is the file's own declared permission, never an
        // implication of write authority. The query rides the run's
        // own session; `blk:` sourcing is ungated (the ruling scopes
        // the write-capable provider — the boot image carries no
        // attr surface and no write path).
        if svc == "tmpfs" {
            match fs_attr(ep, path, 0, 0) {
                Ok(attrs) if attrs & D3_VFS_ATTR_EXEC != 0 => {}
                Ok(_) => {
                    print(" not-exec\n");
                    u17_release(ep, None);
                    u26_refuse(con, verb, ": not executable");
                    errs += 1;
                    break 'run;
                }
                Err(w) => {
                    print(" refused\n");
                    u17_err(con, verb, d3_vfs_err_code(w));
                    u17_release(ep, None);
                    errs += 1;
                    break 'run;
                }
            }
        }
        let fd = match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u17_err(con, verb, d3_vfs_err_code(w));
                u17_release(ep, None);
                errs += 1;
                break 'run;
            }
        };
        // The run is in-flight — nested `source` verbs see the
        // raised depth; the dec balances every scan exit path.
        unsafe { SOURCE_DEPTH += 1; }
        // F-SHELL-1-2: the run's provider hold arms across the scan —
        // an inner leg's `D3_OP_CLOSE` on this provider refuses
        // (`session busy` typed via `u26_dispatch_row`) instead of
        // killing the session this `fd`/scan rides on. Disarm runs
        // just before the run's own release.
        userland_rt::d3_hold_provider(svc);
        // `u17_scan_lines`' armed-window grammar re-pointed at
        // dispatch: each `\n`-closed row ≤RC_LINE_MAX rides
        // `u26_dispatch_row`; a longer row is consumed to its `\n`
        // and refused `line too long`; a row carrying a byte the
        // console line discipline can't produce (any <0x20 control
        // byte — the 0x01-0x04 sentinels the scanner mints among
        // them — or DEL) is consumed the same way and refused
        // `bad byte` (F-SHELL-1-3 — the provider boundary is
        // sanitized so `dispatch_line`'s scan never sees raw
        // sentinels from a non-console source); `\r` counts as a row
        // terminator like the typed console treats it; rows past
        // `RC_MAX_LINES` stop the scan under the console-visible
        // `u26_refuse` `<verb>: line cap` — the same typed posture
        // as every other bound here (F-SHELL-1-7 — the file still
        // "ran").
        // The window is RC_LINE_MAX — nested `source` runs re-enter
        // this frame, so per-level stack must stay small.
        let mut scanned: u64 = 0;
        let mut lbuf = [0u8; RC_LINE_MAX];
        let mut llen = 0usize;
        let mut over = false;
        let mut badbyte = false;
        let mut skip_lf = false;
        let mut stopped = false;
        let mut buf = [0u8; RC_LINE_MAX];
        'scan: while scanned < flen {
            let want = core::cmp::min(RC_LINE_MAX as u64, flen - scanned);
            let n = match userland_rt::vfs_read_bulk(ep, fd, want, &mut buf) {
                Ok(n) => n,
                Err(code) => {
                    u17_err(con, verb, code);
                    errs += 1;
                    stopped = true;
                    break 'scan;
                }
            };
            if n < want {
                u17_err(con, verb, D3_VFS_ERR_IO);
                errs += 1;
                stopped = true;
                break 'scan;
            }
            scanned += want;
            for &b in &buf[..want as usize] {
                // A `\r\n` pair is ONE terminator — the `\r` already
                // closed the row, so the `\n` isn't a second (empty)
                // row.
                if skip_lf && b == b'\n' {
                    skip_lf = false;
                    continue;
                }
                skip_lf = false;
                if b != b'\n' && b != b'\r' {
                    if over || badbyte {
                        continue;
                    }
                    if !(0x20..=0x7e).contains(&b) {
                        // A byte no console line can carry — the tail
                        // is consumed, the refusal lands at `\n`.
                        badbyte = true;
                        continue;
                    }
                    if llen >= RC_LINE_MAX {
                        // The row passed the cap mid-byte — the tail
                        // is consumed, the refusal lands at `\n`.
                        over = true;
                        continue;
                    }
                    lbuf[llen] = b;
                    llen += 1;
                    continue;
                }
                if over || badbyte {
                    u26_refuse(
                        con,
                        verb,
                        if badbyte { ": bad byte" } else { ": line too long" },
                    );
                    errs += 1;
                    over = false;
                    badbyte = false;
                } else if lines >= RC_MAX_LINES {
                    // Row-count cap: rows past it are skipped, never
                    // dispatched — the typed refusal is run-level
                    // bookkeeping (census err + console text), NOT a
                    // dispatched row's verdict, so no `fail()` mark.
                    con_write(con, verb.as_bytes());
                    con_line(con, ": line cap");
                    errs += 1;
                    stopped = true;
                    break 'scan;
                } else {
                    keep = u26_dispatch_row(con, verb, startup, &lbuf[..llen]);
                    if unsafe { CMD_FAILED } {
                        errs += 1;
                    }
                    lines += 1;
                    if !keep {
                        stopped = true;
                        break 'scan;
                    }
                }
                skip_lf = b == b'\r';
                llen = 0;
            }
        }
        // A last row without its newline still counts — the same
        // verdicts in the same order.
        if !stopped && (over || badbyte) {
            u26_refuse(
                con,
                verb,
                if badbyte { ": bad byte" } else { ": line too long" },
            );
            errs += 1;
        } else if !stopped && llen > 0 {
            if lines >= RC_MAX_LINES {
                con_write(con, verb.as_bytes());
                con_line(con, ": line cap");
                errs += 1;
            } else {
                keep = u26_dispatch_row(con, verb, startup, &lbuf[..llen]);
                if unsafe { CMD_FAILED } {
                    errs += 1;
                }
                lines += 1;
            }
        }
        unsafe { SOURCE_DEPTH -= 1; }
        userland_rt::d3_unhold_provider(svc);
        u17_release(ep, Some(fd));
    }
    // The census row — emitted once per run, TCG pins it verbatim.
    print("[SHELL] ");
    print(verb);
    print("_lines=");
    print_dec(lines as u64);
    print(" ");
    print(verb);
    print("_err=");
    print_dec(errs as u64);
    print("\n");
    keep
}

/// `source <name> [args…]` / `. <name> [args…]` — run a file
/// through the shared runner mid-session (POSIX `.`): same context
/// as the REPL — exports set inside are session-visible,
/// `break`/`continue` ride the caller's loop flag like any line,
/// `exit` propagates. U32: the whitespace-cut tail binds the run's
/// positional frame (`$1..$N`, `$#`, `$@`/`$*`) — a list past
/// SOURCE_ARGV_MAX refuses `source: too many args`, never a silent
/// truncate.
fn cmd_source(con: u64, arg: Option<&str>) -> bool {
    let arg = arg.unwrap_or("").trim();
    // The first whitespace-cut word is the script; the tail is the
    // frame's argv.
    let (name, tail) = match arg.split_once(' ') {
        Some((n, t)) => (n, t.trim_start()),
        None => (arg, ""),
    };
    if name.is_empty() {
        refuse_line(con, "usage: source <name> [args]");
        return true;
    }
    let (svc, path) = resolve_ns(name);
    if path.len() > VFS_NAME_CAP || path.is_empty() {
        refuse_line(con, "source: name exceeds the 32-byte wire bound");
        return true;
    }
    // The arg list is a small bound — the SOURCE_ARGV_MAX'th-plus
    // word is a typed refusal, and empty words (space runs) never
    // count.
    let mut args: [&str; SOURCE_ARGV_MAX] = [""; SOURCE_ARGV_MAX];
    let mut argc = 0usize;
    for w in tail.split(' ') {
        if w.is_empty() {
            continue;
        }
        if argc >= SOURCE_ARGV_MAX {
            con_write(con, b"source");
            refuse_line(con, ": too many args");
            return true;
        }
        args[argc] = w;
        argc += 1;
    }
    u26_run_file(con, "source", svc, path, false, &args[..argc])
}

/// The startup leg — `tmp:rc` through the shared runner BEFORE the
/// REPL's first prompt (never after). Missing is silent-success;
/// the returned `keep` is always true — the boot leg swallows the
/// quit family itself so a stray `exit` can't wedge the shell.
/// rc gets an empty frame — `$1`/`$#`/`$@` inside it read the
/// documented empty expansion.
fn u26_rc_boot(con: u64) {
    let _ = u26_run_file(con, "rc", "tmpfs", "rc", true, &[]);
}

// ── U32: positional parameters — `source <name> [args…]` binds
// `$1..$N`, `$#`, `$@`/`$*`, `shift [n]` ─────────────────────────
//
// A sourced script is a function-by-convention: `source tmp:greet
// Alice` runs tmp:greet's lines with `$1`=`Alice`. The frame lives
// at the run's SOURCE_DEPTH slot — inner runs write the NEXT slot,
// so a nested `source` never has to save or restore anything: the
// outer frame reads back the moment the inner run ends (the POSIX
// shape). Outside any run the frame is empty — `$1`→``, `$#`→`0`,
// `$@`→`` — and `$$` stays the literal-`$` escape ahead of them.
// Positional vars expand inside `u19_expand` at the EXISTING `$VAR`
// stage — inside `$(...)` the enclosing frame is still the
// innermost live one, so captures see it (e.g. `echo $(echo $1)`).
//
// Bounds are all typed refusals, never silent truncates: arg lists
// past SOURCE_ARGV_MAX refuse `source: too many args`; `shift`
// past the remaining count refuses `shift: past count` (POSIX's
// failure); a non-numeric `shift` operand refuses `shift: bad
// count`; the run-depth bound stays U26's `source: too deep`. The
// arena is LINE_CAP — the tail rode in on a ≤LINE_CAP line, so the
// single-space join can never overflow it.
//
// `set`/`export`/`unset` cannot touch the frame — their names are
// `[A-Za-z_]`-shaped while positions are digits, so `unset 1` is
// the existing `unset: malformed name` refusal and `unset $1`
// expands arg 1's VALUE first, unsets that var, never the frame
// (the POSIX posture — positional params are unsettable-immune).

/// `source`'s arg-list bound — a 17th word refuses
/// `source: too many args`.
const SOURCE_ARGV_MAX: usize = 16;
/// The args arena per in-flight depth slot — the tail re-joined on
/// single spaces (the `$@`/`$*` wire shape verbatim).
static mut POS_ARGV: [[u8; LINE_CAP]; SOURCE_DEPTH_MAX] =
    [[0; LINE_CAP]; SOURCE_DEPTH_MAX];
/// Per-arg start offsets inside the slot's arena — arg i ends at
/// the next offset - 1 (the join space) or the used length.
static mut POS_ARGV_OFF: [[u8; SOURCE_ARGV_MAX]; SOURCE_DEPTH_MAX] =
    [[0; SOURCE_ARGV_MAX]; SOURCE_DEPTH_MAX];
/// Arena used bytes per slot (≤ LINE_CAP — the line's own bound).
static mut POS_ARGV_LEN: [u8; SOURCE_DEPTH_MAX] = [0; SOURCE_DEPTH_MAX];
/// Arg count per slot (≤ SOURCE_ARGV_MAX).
static mut POS_ARGC: [usize; SOURCE_DEPTH_MAX] = [0; SOURCE_DEPTH_MAX];
/// The `shift` base per slot — `$1` reads arg[base], `$#` counts
/// `argc - base`.
static mut POS_BASE: [usize; SOURCE_DEPTH_MAX] = [0; SOURCE_DEPTH_MAX];

/// The innermost live frame's slot — `None` outside any `source`
/// run (every positional read folds through this empty frame).
fn u32_frame() -> Option<usize> {
    match unsafe { SOURCE_DEPTH } {
        0 => None,
        d => Some(d - 1),
    }
}

/// Positional arg `k` (1-based) of the innermost live frame — empty
/// on no frame, on `$0`, or on an index the frame/shift doesn't
/// reach.
fn u32_pos(k: usize) -> &'static [u8] {
    let Some(d) = u32_frame() else { return b""; };
    if k == 0 {
        return b"";
    }
    let (argc, base) = unsafe { (POS_ARGC[d], POS_BASE[d]) };
    // a-shell-r3-corr: `k` arrives saturating-capped at usize::MAX on
    // a long `${N}` digit run — `base + k - 1` must never wrap into
    // an in-bounds but out-of-frame (shifted-away) slot
    // (R-SHELL-R3-REV-1-2). Checked add, out-of-frame on overflow.
    let idx = match base.checked_add(k - 1) {
        Some(i) => i,
        None => return b"",
    };
    if idx >= argc {
        return b"";
    }
    let (off, len) =
        unsafe { (POS_ARGV_OFF[d][idx] as usize, POS_ARGV_LEN[d] as usize) };
    let end = if idx + 1 < argc {
        (unsafe { POS_ARGV_OFF[d][idx + 1] as usize }) - 1
    } else {
        len
    };
    let argv = unsafe { &*(&raw const POS_ARGV) };
    &argv[d][off..end]
}

/// `$#` — the frame's remaining count (`0` outside any run and
/// after every arg shifted away).
fn u32_pos_count() -> usize {
    match u32_frame() {
        Some(d) => {
            let (argc, base) = unsafe { (POS_ARGC[d], POS_BASE[d]) };
            argc.saturating_sub(base)
        }
        None => 0,
    }
}

/// `$#`'s decimal bytes into `buf` — the count is ≤ SOURCE_ARGV_MAX
/// so a 3-byte scratch always fits (`print_dec`'s fold, buffer-side
/// for `emit`).
fn u32_pos_count_bytes(buf: &mut [u8; 3]) -> usize {
    let mut n = u32_pos_count();
    let mut i = 3usize;
    loop {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    let l = 3 - i;
    buf.copy_within(i..3, 0);
    l
}

/// `$@`/`$*` — the frame's remaining args space-joined (the arena's
/// own wire shape); empty outside any run or past the shift base.
fn u32_pos_joined() -> &'static [u8] {
    let Some(d) = u32_frame() else { return b""; };
    let (argc, base, len) =
        unsafe { (POS_ARGC[d], POS_BASE[d], POS_ARGV_LEN[d] as usize) };
    if base >= argc {
        return b"";
    }
    let off = unsafe { POS_ARGV_OFF[d][base] as usize };
    let argv = unsafe { &*(&raw const POS_ARGV) };
    &argv[d][off..len]
}

/// All-digits → the positional index for the `${N}` braces arm
/// (`None` on empty or any non-digit byte — those stay a name
/// lookup). Saturating: a long digit tail can never wrap.
fn u32_pos_index(name: &[u8]) -> Option<usize> {
    if name.is_empty() {
        return None;
    }
    let mut v = 0usize;
    for &b in name {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.saturating_mul(10).saturating_add((b - b'0') as usize);
    }
    Some(v)
}

/// Install the run's frame at slot `d` — args re-join single-spaced
/// into the slot's arena (the `$@`/`$*` read), offsets mark each
/// arg, the shift base starts at 0.
fn u32_pos_install(d: usize, args: &[&str]) {
    let argv = unsafe { &mut *(&raw mut POS_ARGV) };
    let offs = unsafe { &mut *(&raw mut POS_ARGV_OFF) };
    let mut len = 0usize;
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            argv[d][len] = b' ';
            len += 1;
        }
        offs[d][i] = len as u8;
        argv[d][len..len + a.len()].copy_from_slice(a.as_bytes());
        len += a.len();
    }
    unsafe {
        POS_ARGV_LEN[d] = len as u8;
        POS_ARGC[d] = args.len();
        POS_BASE[d] = 0;
    }
}

/// `shift [n]` — rotate the innermost live frame: `n` args drop and
/// `$1` re-points at the old `$n+1`. No arg is `shift 1`; `shift 0`
/// is a no-op success; `n` past the remaining count is POSIX's
/// failure — a typed `shift: past count` refusal, never a silent
/// clamp. Outside any run the count is `0`, so a nonzero `shift`
/// refuses the same way; a non-numeric operand is
/// `shift: bad count`.
fn cmd_shift(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let n = if arg.is_empty() {
        1
    } else {
        match u32_pos_index(arg.as_bytes()) {
            Some(v) => v,
            None => {
                con_write(con, b"shift");
                refuse_line(con, ": bad count");
                return;
            }
        }
    };
    if n == 0 {
        // POSIX's no-op success — even outside any frame.
        return;
    }
    let Some(d) = u32_frame() else {
        con_write(con, b"shift");
        refuse_line(con, ": past count");
        return;
    };
    let (argc, base) = unsafe { (POS_ARGC[d], POS_BASE[d]) };
    if n > argc - base {
        con_write(con, b"shift");
        refuse_line(con, ": past count");
        return;
    }
    unsafe { POS_BASE[d] = base + n; }
    // The COM1 marker is the TCG leg's record — like `var set`'s.
    print("[SHELL] shift ");
    print_dec(n as u64);
    print("\n");
}

// ── U28: command history — the in-RAM ring + `!` re-execution ────
//
// POSIX shells keep a bounded ring plus `!!`/`!n`/`!prefix`
// re-execution; this shell records at ONE site — the REPL's own
// read loop in `rust_entry`, BEFORE `dispatch_line` — so a
// `source`d file's inner rows (u26_dispatch_row → dispatch_line)
// and `edit`'s sub-REPL lines never land here (the `source <file>`
// line itself does — POSIX records the `source` command, not its
// innards). The ring is process-local RAM: zero wire changes, no
// mints, R-U-4 intact — the only fs leg is `history`'s own `>`
// arm, the same `u14_write_gate` shape `echo` carries (a write,
// never a read back — no save/load persistence).
//
// Grammar — token-0 only: a line whose FIRST non-space token is a
// `!` form expands at REPL entry; a `!` anywhere else (mid-line,
// inside quotes, past a connector) never expands — the read loop
// is the only expansion site, and it precedes `dispatch_line`'s
// connector scan (which owns `;`/`&&`/`|`/quotes).
//   `!!`       — the last recorded entry
//   `!n`       — absolute entry n (the printed `history` row
//                number, surviving eviction)
//   `!prefix`  — the most recent entry starting with prefix
// Expansion judges the ring BEFORE the typed line lands, so `!!`
// names the previous entry — never the line being typed. The
// typed line then records AS TYPED (`!3` stores `!3`, `history`
// stores `history` — POSIX records the original), the substituted
// text echoes `[!] <text>`, and it dispatches verbatim. Stored
// text itself starting with `!` refuses `history: nested bang` —
// expansion never recurses. A miss is `history: no such entry`
// (out-of-range n included); a substituted text past LINE_CAP is
// `history: expansion too long`. `!-n`/`!$`/`!str:subst` are
// dropped forms — `!-1` parses as the prefix `-1` and misses
// honestly. `history -c` records, then clears the ring (POSIX
// clears including the `-c` command itself).

const HISTORY_MAX: usize = 32;
/// The ring slots — entry `e` sits at `(e - 1) % HISTORY_MAX`.
static mut HISTORY: [[u8; LINE_CAP]; HISTORY_MAX] =
    [[0u8; LINE_CAP]; HISTORY_MAX];
/// Each slot's text length (`0` == never written).
static mut HISTORY_LENS: [usize; HISTORY_MAX] = [0; HISTORY_MAX];
/// Entries recorded ever — the printed row numbers count to here
/// (absolute numbering survives eviction: a full ring shows
/// `TOTAL - 31 ..= TOTAL`).
static mut HISTORY_TOTAL: usize = 0;

/// The oldest live entry number — a full ring evicted everything
/// below it (after 33 records, `2`).
#[inline(never)]
fn u28_oldest() -> usize {
    unsafe {
        if HISTORY_TOTAL > HISTORY_MAX {
            HISTORY_TOTAL - HISTORY_MAX + 1
        } else {
            1
        }
    }
}

/// Entry `e`'s stored text — `None` when unrecorded or evicted.
fn u28_entry(e: usize) -> Option<&'static [u8]> {
    unsafe {
        if e == 0 || e > HISTORY_TOTAL || e < u28_oldest() {
            return None;
        }
        let slot = (e - 1) % HISTORY_MAX;
        Some(&(&*(&raw const HISTORY))[slot]
            [..(&*(&raw const HISTORY_LENS))[slot]])
    }
}

/// Record one typed line BEFORE its dispatch — blank/empty lines
/// skip; the line stores AS TYPED (a `!` form stays a `!` form —
/// `!3` records `!3`, not its expansion — the POSIX shape,
/// documented). The read loop is the only caller: a `source`d
/// file's inner rows and `edit`'s sub-REPL lines never reach here
/// (the `source` line itself does), and a `;`/`$(` line records
/// WHOLE — one ring entry per input line, not per segment.
#[inline(never)]
fn u28_record(line: &[u8]) {
    // ux orch5: blank lines and a repeat of the newest entry skip.
    if !line_edit::should_record(&U28Ring, line) {
        return;
    }
    unsafe {
        let slot = HISTORY_TOTAL % HISTORY_MAX;
        (&mut *(&raw mut HISTORY))[slot][..line.len()]
            .copy_from_slice(line);
        (&mut *(&raw mut HISTORY_LENS))[slot] = line.len();
        HISTORY_TOTAL += 1;
    }
}

/// The ring as the line editor reads it (Up/Down recall).
struct U28Ring;

impl line_edit::Entries for U28Ring {
    fn total(&self) -> usize {
        unsafe { HISTORY_TOTAL }
    }
    fn oldest(&self) -> usize {
        u28_oldest()
    }
    fn get(&self, entry: usize) -> Option<&[u8]> {
        u28_entry(entry)
    }
}

/// The most recent entry whose leading-space-trimmed text starts
/// with `prefix` — `!prefix`'s match (newest wins, like POSIX).
fn u28_prefix(prefix: &[u8]) -> Option<&'static [u8]> {
    unsafe {
        let mut e = HISTORY_TOTAL;
        while e >= u28_oldest() {
            let s = u28_entry(e).expect("a live entry is Some");
            let at = s.iter().position(|&b| b != b' ').unwrap_or(s.len());
            if s.len() - at >= prefix.len()
                && &s[at..at + prefix.len()] == prefix
            {
                return Some(s);
            }
            e -= 1;
        }
        None
    }
}

/// A token-0 `!` verdict — `Same` dispatches the typed line;
/// `Run(n)` dispatches `out[..n]`; `Refuse(tail)` prints
/// `history: <tail>` (typed, `$?` set) and dispatches nothing.
enum U28Expand {
    Same,
    Run(usize),
    Refuse(&'static str),
}

/// Bang expansion at REPL entry — judged BEFORE `u28_record`, so
/// `!!` names the previous entry and `!n`/`!prefix` search only
/// already-stored lines. The stored text plus the input's
/// post-token tail splices into `out` (POSIX appends the tail:
/// `!2 extra` runs entry 2 plus ` extra`). A bare `!`, a miss, or
/// stored text leading with `!` each refuse — expansion never
/// recurses.
#[inline(never)]
fn u28_expand(line: &[u8], out: &mut [u8; LINE_CAP]) -> U28Expand {
    let start = line
        .iter()
        .position(|&b| b != b' ')
        .unwrap_or(line.len());
    let t = &line[start..];
    if t.first() != Some(&b'!') {
        return U28Expand::Same;
    }
    let tok_end = t.iter().position(|&b| b == b' ').unwrap_or(t.len());
    let spec = &t[1..tok_end];
    let stored: &[u8] = if spec == b"!" {
        // `!!` — the last recorded entry.
        match u28_entry(unsafe { HISTORY_TOTAL }) {
            Some(s) => s,
            None => return U28Expand::Refuse(": no such entry"),
        }
    } else if !spec.is_empty() && spec.iter().all(|&b| b.is_ascii_digit()) {
        // `!n` — the absolute entry number `history` prints.
        // corr/shell-surface-r1 (F-SS-1): the fold is CHECKED — an
        // unchecked `*10+digit` wraps mod 2^64 on an over-long
        // spec and could wrap-dispatch a stored command the
        // operator never named. Overflow refuses like any
        // out-of-range index: `history: no such entry`.
        let mut n = 0usize;
        for &b in spec {
            let Some(v) = n
                .checked_mul(10)
                .and_then(|v| v.checked_add((b - b'0') as usize))
            else {
                return U28Expand::Refuse(": no such entry");
            };
            n = v;
        }
        match u28_entry(n) {
            Some(s) => s,
            None => return U28Expand::Refuse(": no such entry"),
        }
    } else {
        // `!prefix` — the most recent entry starting with it; a
        // bare `!` lands here as an empty prefix — refuse it too.
        if spec.is_empty() {
            return U28Expand::Refuse(": no such entry");
        }
        match u28_prefix(spec) {
            Some(s) => s,
            None => return U28Expand::Refuse(": no such entry"),
        }
    };
    // A stored `!` line never re-expands — no recursion.
    let at = stored
        .iter()
        .position(|&b| b != b' ')
        .unwrap_or(stored.len());
    if stored[at..].first() == Some(&b'!') {
        return U28Expand::Refuse(": nested bang");
    }
    let tail = &t[tok_end..];
    let mut n = 0usize;
    for &b in stored.iter().chain(tail.iter()) {
        if n >= LINE_CAP {
            return U28Expand::Refuse(": expansion too long");
        }
        out[n] = b;
        n += 1;
    }
    U28Expand::Run(n)
}

/// `history: <tail>` — the bang/expansion refusal shape (typed,
/// `$?` set).
#[inline(never)]
fn u28_refuse(con: u64, tail: &str) {
    con_write(con, b"history");
    refuse_line(con, tail);
}

/// `e` as ASCII digits into `out` — the `N` of a `N line` row;
/// returns the digit count.
fn u28_dec(out: &mut [u8], e: usize) -> usize {
    let mut tmp = [0u8; 20];
    let mut i = 20;
    let mut v = e;
    loop {
        i -= 1;
        tmp[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let n = 20 - i;
    out[..n].copy_from_slice(&tmp[i..]);
    n
}

/// `history` — the recorded ring as `N line` rows using ABSOLUTE
/// entry numbers (a full ring's first visible row is >1 — the
/// oldest evicted). `-c` records-then-clears; `> tmp:<n>`/
/// `>> tmp:<n>` writes the rows through `echo`'s `u14_write_gate`
/// shape — the only fs leg, a write arm (the ring stays
/// process-local RAM: no read-back, no persistence). In a pipe it
/// is produce-side (`U21_PRODUCE_ONLY`); `-c` mutates only the
/// ring itself.
#[inline(never)]
fn cmd_history(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    if arg == "-c" {
        unsafe {
            HISTORY_TOTAL = 0;
            HISTORY_LENS = [0; HISTORY_MAX];
        }
        return;
    }
    // The `>` arm — `echo`'s redirect shape verbatim.
    if let Some(gt) = arg.find('>') {
        let (append, target) = if arg[gt..].starts_with(">>") {
            (true, &arg[gt + 2..])
        } else {
            (false, &arg[gt + 1..])
        };
        let target = target.trim();
        if target.is_empty() || target.contains(' ') || target.contains('>') {
            refuse_line(con, "usage: history [-c] [> tmp:name | >> tmp:name]");
            return;
        }
        u28_history_to_file(con, target, append);
        return;
    }
    if !arg.is_empty() {
        refuse_line(con, "usage: history [-c] [> tmp:name | >> tmp:name]");
        return;
    }
    unsafe {
        let mut e = u28_oldest();
        while e <= HISTORY_TOTAL {
            if let Some(s) = u28_entry(e) {
                print_dec_sid(con, e as u32);
                let _ = con_write(con, b" ");
                let _ = con_write(con, s);
                let _ = con_write(con, b"\r\n");
            }
            e += 1;
        }
    }
}

/// The `>`/`>>` arm — `echo`'s redirect legs verbatim (gate →
/// create-or-open → optional SEEK_END → write), streaming `N line`
/// rows through a bounded row buffer: ≤ `HISTORY_MAX` writes, each
/// ≤ LINE_CAP+16 bytes. `wrote|appended N bytes to <t>` is the
/// console verdict.
#[inline(never)]
fn u28_history_to_file(con: u64, target: &str, append: bool) {
    let Some((svc, path)) = u14_write_gate(con, "history", target) else {
        return;
    };
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"history: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] history name=");
    print(path);
    print(" op=");
    print(if append { "append" } else { "write" });
    if u14_parent_check(con, "history", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    // F-SHELL-1-6: `minted` names the cases where THIS write created
    // (or truncated) the destination — a mid-write ERR deletes the
    // partial like `fs_copy`'s arm; a genuine append keeps its tail.
    let mut minted = !append;
    let fd = if append {
        match fs_open_name(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                if d3_vfs_err_code(w)
                    == veridian_shared::d3_contract::D3_VFS_ERR_NOT_FOUND
                {
                    match fs_create(ep, path) {
                        Ok(fd) => {
                            minted = true;
                            fd
                        }
                        Err(w2) => {
                            print(" refused\n");
                            u16_err(con, "history", d3_vfs_err_code(w2));
                            vfs_bye(ep, None);
                            let _ = cnode_revoke(ep);
                            print("[SHELL] vfs epoch released\n");
                            return;
                        }
                    }
                } else {
                    print(" refused\n");
                    u16_err(con, "history", d3_vfs_err_code(w));
                    vfs_bye(ep, None);
                    let _ = cnode_revoke(ep);
                    print("[SHELL] vfs epoch released\n");
                    return;
                }
            }
        }
    } else {
        match fs_create(ep, path) {
            Ok(fd) => fd,
            Err(w) => {
                print(" refused\n");
                u16_err(con, "history", d3_vfs_err_code(w));
                vfs_bye(ep, None);
                let _ = cnode_revoke(ep);
                print("[SHELL] vfs epoch released\n");
                return;
            }
        }
    };
    if append {
        if let Err(w) = fs_seek(ep, fd, D3_VFS_SEEK_END, 0) {
            print(" refused\n");
            u16_err(con, "history", d3_vfs_err_code(w));
            vfs_bye(ep, Some(fd));
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            return;
        }
    }
    let mut wrote = 0u64;
    let mut bad = false;
    unsafe {
        let mut e = u28_oldest();
        while e <= HISTORY_TOTAL && !bad {
            if let Some(s) = u28_entry(e) {
                let mut row = [0u8; LINE_CAP + 16];
                let mut n = u28_dec(&mut row, e);
                row[n] = b' ';
                n += 1;
                row[n..n + s.len()].copy_from_slice(s);
                n += s.len();
                row[n] = b'\n';
                n += 1;
                match fs_write_all(ep, fd, &row[..n]) {
                    Ok(w) => wrote += w,
                    Err(w2) => {
                        print(" refused\n");
                        if minted {
                            let _ = fs_delete(ep, path);
                        }
                        u16_err(con, "history", d3_vfs_err_code(w2));
                        bad = true;
                    }
                }
            }
            e += 1;
        }
    }
    if !bad {
        con_write(con, if append { b"appended " } else { b"wrote " });
        print_dec_sid(con, wrote as u32);
        con_write(con, b" bytes to ");
        con_write(con, target.as_bytes());
        con_write(con, b"\r\n");
    }
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
    print("[SHELL] vfs epoch released\n");
}

// ── U29: byte-dump + printable-scan verbs ────────────────────────
//
// od / hexdump / xxd / strings — the shell is fully programmable
// (chains, vars, pipes, loops, subst, rc, glob, history, editor)
// but could not LOOK at binary content: every read verb is
// line/text shaped and `file` sniffs only a 64-byte head. These
// four verbs run client-side inside the shell's own machinery —
// the caller's bound `vfs_read_bulk` windows over `tmp:`/`blk:`/
// bare names, or the staged pipe rows — so zero wire changes,
// zero new mints, R-U-4 intact (every byte travels the existing
// read door; a name needing a door the verb lacks earns the typed
// refusal, never a silent empty dump).
//
// The bound posture is the head/wc sibling census verbatim — no
// third posture: windowed `vfs_read_bulk` pulls ≤VFS_READ_WINDOW,
// total source bytes ≤U29_DUMP_MAX_BYTES (= HEAD_MAX_BYTES), an
// `n < n_want` fold (sentinel content word, lapsed NEXT, got==0)
// is the a-urt-corr typed io refusal via u13_err, and a tail the
// bound or `-N` couldn't reach prints `+? more` — never silent.
// `-j` skip reads-and-drops FORWARD only (non-seekable — inside
// the same bound; a skip the read can't reach is the typed
// `skip-past-end` refusal, GNU's "cannot skip past end" class).
// Output rows stage in LINE_CAP buffers and ride con_write, so
// `od tmp:x | grep aa` composes through U21's staging — all four
// join U21_CONSUME (produce AND consume seats: `cat tmp:x |
// strings` reads the staged rows the POSIX stdin way).
//
// od (POSIX-lite): `od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N len]
// [-j skip] <name>`. `-A` picks the address radix — `x`/`d`/`o`
// print the GNU fixed-width zero-padded offset (6/7/7), `n`
// suppresses the column AND the trailing offset line. `-t`: `x1`
// hex bytes (the default — the alphabet carries no octal types),
// `x2` hex u16-LE units 8/row (a partial tail unit zero-pads the
// absent byte — the POSIX unit read), `c` chars (named escapes
// \0\a\b\f\n\r\t\v, printable verbatim, else 3-digit octal —
// 4-wide right-aligned), `d1`/`d2` signed decimals (4/6-wide
// right-aligned). `*` duplicate-row collapse stays OUT of the
// alphabet — minimal; every byte read prints its own row.
// `-N`/`-j` ride the checked `.parse::<u64>()` (F-SHELL-1-4 stays
// closed — overflow is the usage arm, never a silent fold).
//
// hexdump: `hexdump [-C] <name>` — the canonical -C layout only:
// `%08x` offset, 16 `hh ` fields (the extra space after byte 8),
// the `|ascii|` gutter emitting `·` (U+00B7) for non-printables,
// then the trailing offset line. `xxd <name>` ≡ the same layout —
// the cousins share the emitter; `xxd -r` un-dump writes are out
// of scope → `xxd: -r refused` (typed, never a write path).
//
// strings: `strings [-n min] [-t x|d|o|n] <name>` — printable runs
// (0x20..=0x7e) ≥min (default U29_STRINGS_MIN=4, operand bound
// U29_STRINGS_N_MAX=256 — the pending-run start stages `min`
// bytes). `-t` prints the run's offset 7-wide space-padded in the
// named radix; `n` (the default) omits it. A run over `min`
// streams its tail through con_write_utf8 chunked — never
// truncated, never buffered whole.

/// Source bytes a dump/scan verb reads per invocation — the
/// `head`/`wc` bound verbatim (`+? more` names the unread tail).
const U29_DUMP_MAX_BYTES: u64 = 16384;
/// Bytes per dump row — the canonical 16.
const U29_ROW_BYTES: usize = 16;
/// `strings` default run bound.
const U29_STRINGS_MIN: u64 = 4;
/// `strings -n` bound — the pending-run start stages `min` bytes,
/// so the operand caps at the run-buffer width (the head `n
/// exceeds` posture — a `-n` past it can't stage its own proof).
const U29_STRINGS_N_MAX: u64 = 256;
/// The lowercase hex table every dump field shares.
const U29_HEX: &[u8; 16] = b"0123456789abcdef";
/// The `od -t` format alphabet.
const U29_T_X1: u8 = 0;
const U29_T_X2: u8 = 1;
const U29_T_C: u8 = 2;
const U29_T_D1: u8 = 3;
const U29_T_D2: u8 = 4;

/// Append `v` at cursor `n` in `radix` (8/10/16), `pad`-filled to
/// `width` — the od address column's zero-padded fixed-width shape
/// and the strings `-t` column's space-padded one share this.
/// A value wider than `width` simply prints (never truncs).
fn u29_push_radix(
    row: &mut [u8],
    mut n: usize,
    mut v: u64,
    radix: u64,
    width: usize,
    pad: u8,
) -> usize {
    let mut tmp = [0u8; 22];
    let mut i = tmp.len();
    loop {
        i -= 1;
        tmp[i] = U29_HEX[(v % radix) as usize];
        v /= radix;
        if v == 0 {
            break;
        }
    }
    let digits = tmp.len() - i;
    for _ in digits..width {
        row[n] = pad;
        n += 1;
    }
    row[n..n + digits].copy_from_slice(&tmp[i..]);
    n + digits
}

/// The `-A`/`-t` radix letter → numeric radix (`x`16 `d`10 `o`8);
/// `n` never reaches here — the no-offset arm stays letter-tested.
fn u29_radix(r: u8) -> u64 {
    match r {
        b'x' => 16,
        b'o' => 8,
        _ => 10,
    }
}

/// The GNU address width — 7 for every `-A` radix.
fn u29_addr_width(_r: u8) -> usize {
    7
}

/// A signed decimal cell into `out` — `out.len()`-wide
/// right-aligned (`d1`: 4, `d2`: 6).
fn u29_d_cell(out: &mut [u8], v: i64) {
    out.fill(b' ');
    let (neg, mut mag) = if v < 0 {
        (true, (-(v as i128)) as u64)
    } else {
        (false, v as u64)
    };
    let mut tmp = [0u8; 20];
    let mut i = 20;
    loop {
        i -= 1;
        tmp[i] = b'0' + (mag % 10) as u8;
        mag /= 10;
        if mag == 0 {
            break;
        }
    }
    if neg {
        i -= 1;
        tmp[i] = b'-';
    }
    let len = 20 - i;
    let start = out.len() - len;
    out[start..].copy_from_slice(&tmp[i..]);
}

/// The `-t c` field for byte `b` into `out` — 3-wide right-aligned:
/// named escapes `\0 \a \b \f \n \r \t \v`, printable ASCII
/// verbatim, else the 3-digit octal code (GNU's ` 001` shape).
fn u29_c_cell(out: &mut [u8], b: u8) {
    out.fill(b' ');
    let field: &[u8] = match b {
        0 => b"\\0",
        7 => b"\\a",
        8 => b"\\b",
        12 => b"\\f",
        b'\n' => b"\\n",
        b'\r' => b"\\r",
        b'\t' => b"\\t",
        11 => b"\\v",
        0x20..=0x7e => {
            out[2] = b;
            return;
        }
        _ => {
            out[0] = b'0' + ((b >> 6) & 7);
            out[1] = b'0' + ((b >> 3) & 7);
            out[2] = b'0' + (b & 7);
            return;
        }
    };
    out[3 - field.len()..].copy_from_slice(field);
}

/// One `od` row into `row` — the address column (unless `-A n`)
/// then the `-t` fields over `chunk` (≤U29_ROW_BYTES). Returns the
/// row length; `x2`/`d2` tail units pad the absent byte as 0.
fn u29_od_row(
    row: &mut [u8],
    off: u64,
    aradix: u8,
    fmt: u8,
    chunk: &[u8],
) -> usize {
    let mut n = 0usize;
    if aradix != b'n' {
        n = u29_push_radix(row, 0, off, u29_radix(aradix), u29_addr_width(aradix), b'0');
    }
    match fmt {
        U29_T_X2 => {
            for pair in chunk.chunks(2) {
                let hi = pair.get(1).copied().unwrap_or(0);
                row[n] = b' ';
                row[n + 1] = U29_HEX[(hi >> 4) as usize];
                row[n + 2] = U29_HEX[(hi & 0xf) as usize];
                row[n + 3] = U29_HEX[(pair[0] >> 4) as usize];
                row[n + 4] = U29_HEX[(pair[0] & 0xf) as usize];
                n += 5;
            }
        }
        U29_T_C => {
            for &b in chunk {
                row[n] = b' ';
                u29_c_cell(&mut row[n + 1..n + 4], b);
                n += 4;
            }
        }
        U29_T_D1 => {
            for &b in chunk {
                row[n] = b' ';
                u29_d_cell(&mut row[n + 1..n + 5], b as i8 as i64);
                n += 5;
            }
        }
        U29_T_D2 => {
            for pair in chunk.chunks(2) {
                let hi = pair.get(1).copied().unwrap_or(0);
                row[n] = b' ';
                u29_d_cell(
                    &mut row[n + 1..n + 7],
                    i16::from_le_bytes([pair[0], hi]) as i64,
                );
                n += 7;
            }
        }
        _ => {
            // U29_T_X1 — one ` hh` field per byte.
            for &b in chunk {
                row[n] = b' ';
                row[n + 1] = U29_HEX[(b >> 4) as usize];
                row[n + 2] = U29_HEX[(b & 0xf) as usize];
                n += 3;
            }
        }
    }
    n
}

/// One canonical `-C` row into `row` — `%08x` + two spaces + 16
/// `hh ` fields (extra space after byte 8, missing fields padded so
/// `|` lands at a fixed column) + ` |ascii|` with `·` (U+00B7 =
/// C2 B7) for non-printables. hexdump AND xxd ride this emitter.
fn u29_c_row(row: &mut [u8], off: u64, chunk: &[u8]) -> usize {
    let mut n = u29_push_radix(row, 0, off, 16, 8, b'0');
    row[n] = b' ';
    row[n + 1] = b' ';
    n += 2;
    for i in 0..U29_ROW_BYTES {
        if i == 8 {
            row[n] = b' ';
            n += 1;
        }
        if i < chunk.len() {
            let b = chunk[i];
            row[n] = U29_HEX[(b >> 4) as usize];
            row[n + 1] = U29_HEX[(b & 0xf) as usize];
        } else {
            row[n] = b' ';
            row[n + 1] = b' ';
        }
        row[n + 2] = b' ';
        n += 3;
    }
    row[n] = b' ';
    row[n + 1] = b'|';
    n += 2;
    for &b in chunk {
        if (0x20..=0x7e).contains(&b) {
            row[n] = b;
            n += 1;
        } else {
            row[n] = 0xC2;
            row[n + 1] = 0xB7;
            n += 2;
        }
    }
    row[n] = b'|';
    n + 1
}

/// The shared open arm — `cmd_head`'s door sequence verbatim:
/// `resolve_ns` routing, the 32-byte wire bound, `fs_open` on the
/// routed provider, `fs_stat_typed` (`is-dir` refuses typed),
/// `fs_open_name`. `None` means the refusal already printed; the
/// caller owns the epoch release on `Some`.
fn u29_open(con: u64, verb: &str, name: &str) -> Option<(u64, u64, u64)> {
    let (svc, path) = resolve_ns(name);
    if path.is_empty() || path.len() > VFS_NAME_CAP {
        con_write(con, verb.as_bytes());
        refuse_line(con, ": name exceeds the 32-byte wire bound");
        return None;
    }
    let ep = fs_open(svc)?;
    if ep == u64::MAX {
        con_write(con, verb.as_bytes());
        con_write(con, b" ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return None;
    }
    print("[SHELL] ");
    print(verb);
    print(" name=");
    print(path);
    let (flen, ty) = match fs_stat_typed(ep, path) {
        Ok(pair) => pair,
        Err(w) => {
            print(" refused\n");
            u13_err(con, verb, d3_vfs_err_code(w));
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            return None;
        }
    };
    if ty == veridian_shared::d3_contract::D3_VFS_TYPE_DIR {
        print(" is-dir\n");
        con_write(con, verb.as_bytes());
        refuse_line(con, ": is-dir");
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return None;
    }
    match fs_open_name(ep, path) {
        Ok(fd) => Some((ep, fd, flen)),
        Err(w) => {
            print(" refused\n");
            u13_err(con, verb, d3_vfs_err_code(w));
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
            None
        }
    }
}

/// The bounded forward pull every dump/scan verb shares —
/// windowed `vfs_read_bulk` ≤VFS_READ_WINDOW over the open fd (or
/// the staged pipe slice, `pipe`-side reads never open a door),
/// `skip` source bytes read-and-dropped first (non-seekable,
/// inside the bound), at most `limit` post-skip bytes delivered to
/// `visit` (whose first arg is the chunk's ABSOLUTE source
/// offset). `n < n_want` earns the a-urt-corr typed io refusal.
/// Returns the TOTAL source bytes consumed — `consumed < flen` is
/// the caller's `+? more` (bound or `-N` cut), never a silent tail.
fn u29_pull(
    con: u64,
    verb: &str,
    ep: u64,
    fd: u64,
    flen: u64,
    pipe: Option<&[u8]>,
    skip: u64,
    limit: u64,
    visit: &mut dyn FnMut(u64, &[u8]),
) -> Option<u64> {
    let mut buf = [0u8; VFS_READ_WINDOW as usize];
    let mut consumed = 0u64;
    let mut skipped = 0u64;
    let mut delivered = 0u64;
    while consumed < flen && consumed < U29_DUMP_MAX_BYTES && delivered < limit {
        let n_want = core::cmp::min(VFS_READ_WINDOW, flen - consumed)
            .min(U29_DUMP_MAX_BYTES - consumed);
        // U21 pipe leg: the staged rows fill the same bounded
        // window — no fs door opens (R-U-4 read-side only).
        let got: Result<u64, u64> = match pipe {
            Some(pb) => {
                buf[..n_want as usize].copy_from_slice(
                    &pb[consumed as usize..(consumed + n_want) as usize],
                );
                Ok(n_want)
            }
            None => userland_rt::vfs_read_bulk(ep, fd, n_want, &mut buf),
        };
        let n = match got {
            Ok(n) => n,
            Err(code) => {
                print(" refused\n");
                u13_err(con, verb, code);
                return None;
            }
        };
        // a-urt-corr/F-URT-1-1: the folded short Ok — sentinel
        // content word or lapsed NEXT, the got==0 fold included —
        // is the wire's io class, never a silent hole mid-file.
        if n < n_want {
            print(" refused\n");
            u13_err(con, verb, D3_VFS_ERR_IO);
            return None;
        }
        // The wire word-pads `n` — only the head `flen`-clamped
        // span is real bytes (the `cat`/`head` real=min(n,flen-consumed)
        // arm); zero pad past EOF is never emitted as dump data.
        let real = core::cmp::min(n, flen - consumed);
        let mut chunk = &buf[..real as usize];
        let mut base = consumed;
        // `-j` reads-and-drops forward — never seeks.
        let drop = core::cmp::min(skip - skipped, real);
        if drop > 0 {
            chunk = &chunk[drop as usize..];
            base += drop;
            skipped += drop;
        }
        let avail = core::cmp::min(chunk.len() as u64, limit - delivered);
        if avail > 0 {
            visit(base, &chunk[..avail as usize]);
            delivered += avail;
        }
        consumed += real;
    }
    Some(consumed)
}

/// A row-forming dump's mid-stream state — bytes accumulate into
/// `pend` until U29_ROW_BYTES form a row (or the stream ends and
/// the partial row flushes). `pstart` is `pend[0]`'s absolute
/// source offset; `delivered` counts bytes visit() accepted so the
/// trailing address lands at `skip + delivered`.
struct U29Rows {
    pend: [u8; U29_ROW_BYTES],
    plen: usize,
    pstart: u64,
    delivered: u64,
}

/// `od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N len] [-j skip] <name>` —
/// the POSIX-lite byte dump. Rows are 16 bytes; `*` collapse is
/// deliberately absent (the minimal-alphabet decision, pinned).
#[inline(never)]
fn cmd_od(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut aradix = b'x';
    let mut fmt = U29_T_X1;
    let mut limit = u64::MAX;
    let mut skip = 0u64;
    let mut name = "";
    let mut it = arg.split(' ').filter(|t| !t.is_empty());
    let mut bad = false;
    while let Some(tok) = it.next() {
        if !tok.starts_with('-') {
            if name.is_empty() {
                name = tok;
            } else {
                bad = true;
                break;
            }
            continue;
        }
        if tok.len() < 2 {
            bad = true;
            break;
        }
        let flag = &tok[..2];
        let rest = tok[2..].strip_prefix('=').unwrap_or(&tok[2..]);
        let val = if rest.is_empty() {
            it.next().unwrap_or("")
        } else {
            rest
        };
        match flag {
            "-A" => {
                aradix = match val {
                    "x" => b'x',
                    "d" => b'd',
                    "o" => b'o',
                    "n" => b'n',
                    _ => {
                        bad = true;
                        break;
                    }
                };
            }
            "-t" => {
                fmt = match val {
                    "x1" => U29_T_X1,
                    "x2" => U29_T_X2,
                    "c" => U29_T_C,
                    "d1" => U29_T_D1,
                    "d2" => U29_T_D2,
                    _ => {
                        bad = true;
                        break;
                    }
                };
            }
            "-N" => {
                // F-SHELL-1-4 stays closed — the checked fold.
                let Ok(v) = val.parse::<u64>() else {
                    bad = true;
                    break;
                };
                limit = v;
            }
            "-j" => {
                let Ok(v) = val.parse::<u64>() else {
                    bad = true;
                    break;
                };
                skip = v;
            }
            _ => {
                bad = true;
                break;
            }
        }
    }
    if bad || name.contains(' ') {
        refuse_line(con, "usage: od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N len] [-j skip] <name>");
        return;
    }
    // U21: an absent `<name>` reads PIPE_IN when armed — `od` and
    // flagged `od` both take the staged rows; an explicit name
    // always wins (file-arg-beats-stdin).
    let pipe = if name.is_empty() { pipe_in() } else { None };
    if name.is_empty() && pipe.is_none() {
        refuse_line(con, "usage: od [-A x|d|o|n] [-t x1|x2|c|d1|d2] [-N len] [-j skip] <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if !name.is_empty() {
        let Some((e, f, l)) = u29_open(con, "od", name) else {
            return;
        };
        ep = e;
        fd = f;
        flen = l;
        print(" a=");
        print_dec(aradix as u64);
        print(" t=");
        print_dec(fmt as u64);
        print(" j=");
        print_dec(skip);
        print("\n");
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] od name=-\n");
    }
    let mut st = U29Rows {
        pend: [0u8; U29_ROW_BYTES],
        plen: 0,
        pstart: 0,
        delivered: 0,
    };
    let mut visit = |base: u64, chunk: &[u8]| {
        for (i, &b) in chunk.iter().enumerate() {
            if st.plen == 0 {
                st.pstart = base + i as u64;
            }
            st.pend[st.plen] = b;
            st.plen += 1;
            st.delivered += 1;
            if st.plen == U29_ROW_BYTES {
                let mut row = [0u8; LINE_CAP];
                let rn = u29_od_row(&mut row, st.pstart, aradix, fmt, &st.pend);
                con_write(con, &row[..rn]);
                con_write(con, b"\r\n");
                st.plen = 0;
            }
        }
    };
    let consumed = u29_pull(con, "od", ep, fd, flen, pipe, skip, limit, &mut visit);
    let Some(consumed) = consumed else {
        if ep != u64::MAX {
            vfs_bye(ep, Some(fd));
            let _ = cnode_revoke(ep);
            print("[SHELL] vfs epoch released\n");
        }
        return;
    };
    // A `-j` the read could not reach (past EOF or past the bound)
    // is the typed `skip-past-end` refusal — GNU's "cannot skip
    // past end of combined input" class, never a silent empty dump.
    let skipped_ok = skip <= consumed;
    if !skipped_ok {
        refuse_line(con, "od: skip-past-end");
    } else {
        if st.plen > 0 {
            let mut row = [0u8; LINE_CAP];
            let rn =
                u29_od_row(&mut row, st.pstart, aradix, fmt, &st.pend[..st.plen]);
            con_write(con, &row[..rn]);
            con_write(con, b"\r\n");
        }
        // The trailing offset line — POSIX's end-address row;
        // `-A n` suppresses it with the column.
        if aradix != b'n' {
            let mut row = [0u8; 16];
            let rn = u29_push_radix(
                &mut row,
                0,
                skip + st.delivered,
                u29_radix(aradix),
                u29_addr_width(aradix),
                b'0',
            );
            con_write(con, &row[..rn]);
            con_write(con, b"\r\n");
        }
        let more = (consumed < flen) as u64;
        if more == 1 {
            con_line(con, "+? more");
        }
        print(" rows-end=");
        print_dec(skip + st.delivered);
        print(" more=");
        print_dec(more);
        print("\n");
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

/// `hexdump [-C] <name>` — the canonical -C layout only; bare
/// `hexdump <name>` ≡ `-C` (the cousin alias arm `xxd` shares the
/// emitter through cmd_xxd).
#[inline(never)]
fn cmd_hexdump(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut name = arg;
    if let Some(rest) = arg.strip_prefix("-C") {
        let rest = rest.strip_prefix('=').unwrap_or(rest).trim_start();
        name = rest;
    } else if arg.starts_with('-') {
        refuse_line(con, "usage: hexdump [-C] <name>");
        return;
    }
    u29_dump_c(con, "hexdump", name, "usage: hexdump [-C] <name>");
}

/// `xxd <name>` ≡ the hexdump -C layout (the cousins share one
/// emitter); `xxd -r` un-dump writes are out of scope — typed
/// refusal, never a write path.
#[inline(never)]
fn cmd_xxd(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    if arg == "-r" || arg.starts_with("-r ") {
        refuse_line(con, "xxd: -r refused");
        return;
    }
    if arg.starts_with('-') {
        refuse_line(con, "usage: xxd <name>");
        return;
    }
    u29_dump_c(con, "xxd", arg, "usage: xxd <name>");
}

/// The canonical -C dump body hexdump/xxd share — 16-byte rows of
/// `%08x` + `hh ` fields + ` |ascii|`, the trailing `%08x` line,
/// `+? more` for the unread tail.
fn u29_dump_c(con: u64, verb: &str, name: &str, usage: &str) {
    let name = name.trim();
    if name.is_empty() && pipe_in().is_none() {
        refuse_line(con, usage);
        return;
    }
    if !name.is_empty() && name.contains(' ') {
        refuse_line(con, usage);
        return;
    }
    let pipe = if name.is_empty() { pipe_in() } else { None };
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if !name.is_empty() {
        let Some((e, f, l)) = u29_open(con, verb, name) else {
            return;
        };
        ep = e;
        fd = f;
        flen = l;
        print("\n");
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] ");
        print(verb);
        print(" name=-\n");
    }
    let mut st = U29Rows {
        pend: [0u8; U29_ROW_BYTES],
        plen: 0,
        pstart: 0,
        delivered: 0,
    };
    let mut visit = |base: u64, chunk: &[u8]| {
        for (i, &b) in chunk.iter().enumerate() {
            if st.plen == 0 {
                st.pstart = base + i as u64;
            }
            st.pend[st.plen] = b;
            st.plen += 1;
            st.delivered += 1;
            if st.plen == U29_ROW_BYTES {
                let mut row = [0u8; LINE_CAP];
                let rn = u29_c_row(&mut row, st.pstart, &st.pend);
                con_write(con, &row[..rn]);
                con_write(con, b"\r\n");
                st.plen = 0;
            }
        }
    };
    let consumed =
        u29_pull(con, verb, ep, fd, flen, pipe, 0, u64::MAX, &mut visit);
    if let Some(consumed) = consumed {
        if st.plen > 0 {
            let mut row = [0u8; LINE_CAP];
            let rn = u29_c_row(&mut row, st.pstart, &st.pend[..st.plen]);
            con_write(con, &row[..rn]);
            con_write(con, b"\r\n");
        }
        let mut row = [0u8; 16];
        let rn = u29_push_radix(&mut row, 0, st.delivered, 16, 8, b'0');
        con_write(con, &row[..rn]);
        con_write(con, b"\r\n");
        let more = (consumed < flen) as u64;
        if more == 1 {
            con_line(con, "+? more");
        }
        print(" rows-end=");
        print_dec(st.delivered);
        print(" more=");
        print_dec(more);
        print("\n");
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

/// `strings [-n min] [-t x|d|o|n] <name>` — printable runs
/// (0x20..=0x7e) ≥min with an optional 7-wide space-padded offset
/// column. The run's first `min` bytes stage in `runbuf`; a run
/// past `min` streams its tail through con_write_utf8 — never
/// truncated, never buffered whole.
#[inline(never)]
fn cmd_strings(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut min = U29_STRINGS_MIN;
    let mut radix = b'n';
    let mut name = "";
    let mut it = arg.split(' ').filter(|t| !t.is_empty());
    let mut bad = false;
    while let Some(tok) = it.next() {
        if !tok.starts_with('-') {
            if name.is_empty() {
                name = tok;
            } else {
                bad = true;
                break;
            }
            continue;
        }
        if tok.len() < 2 {
            bad = true;
            break;
        }
        let flag = &tok[..2];
        let rest = tok[2..].strip_prefix('=').unwrap_or(&tok[2..]);
        let val = if rest.is_empty() {
            it.next().unwrap_or("")
        } else {
            rest
        };
        match flag {
            "-n" => {
                let Ok(v) = val.parse::<u64>() else {
                    bad = true;
                    break;
                };
                if v == 0 || v > U29_STRINGS_N_MAX {
                    refuse_line(
                        con,
                        "strings: n exceeds the 256-byte run bound",
                    );
                    return;
                }
                min = v;
            }
            "-t" => {
                radix = match val {
                    "x" => b'x',
                    "d" => b'd',
                    "o" => b'o',
                    "n" => b'n',
                    _ => {
                        bad = true;
                        break;
                    }
                };
            }
            _ => {
                bad = true;
                break;
            }
        }
    }
    if bad || name.contains(' ') {
        refuse_line(con, "usage: strings [-n min] [-t x|d|o|n] <name>");
        return;
    }
    let pipe = if name.is_empty() { pipe_in() } else { None };
    if name.is_empty() && pipe.is_none() {
        refuse_line(con, "usage: strings [-n min] [-t x|d|o|n] <name>");
        return;
    }
    let mut ep = u64::MAX;
    let mut fd = u64::MAX;
    let flen: u64;
    if !name.is_empty() {
        let Some((e, f, l)) = u29_open(con, "strings", name) else {
            return;
        };
        ep = e;
        fd = f;
        flen = l;
        print(" n=");
        print_dec(min);
        print("\n");
    } else {
        flen = pipe.unwrap().len() as u64;
        print("[SHELL] strings name=-\n");
    }
    // Run state across the pull windows: the first `min` bytes of
    // a run stage in `runbuf` (proof before ANY byte prints); the
    // byte reaching `min` emits the offset column + staged start,
    // then the tail streams through `tailbuf` whole — never
    // truncated, never buffered whole. A run dying under `min`
    // drops silent (POSIX).
    let mut runbuf = [0u8; U29_STRINGS_N_MAX as usize];
    let mut rlen = 0u64;
    let mut rstart = 0u64;
    let mut tailbuf = [0u8; LINE_CAP];
    let mut tn = 0usize;
    let mut visit = |base: u64, chunk: &[u8]| {
        for (i, &b) in chunk.iter().enumerate() {
            if (0x20..=0x7e).contains(&b) {
                if rlen == 0 {
                    rstart = base + i as u64;
                }
                if rlen < min {
                    runbuf[rlen as usize] = b;
                } else {
                    tailbuf[tn] = b;
                    tn += 1;
                    if tn == tailbuf.len() {
                        con_write_utf8(con, &tailbuf[..tn]);
                        tn = 0;
                    }
                }
                rlen += 1;
                if rlen == min {
                    // The run just proved itself — offset column
                    // (7-wide space-padded, GNU) + the staged start
                    // emit BEFORE the first tail byte can stream.
                    if radix != b'n' {
                        let mut off = [0u8; 8];
                        let on = u29_push_radix(
                            &mut off,
                            0,
                            rstart,
                            u29_radix(radix),
                            7,
                            b' ',
                        );
                        con_write(con, &off[..on]);
                        con_write(con, b" ");
                    }
                    con_write_utf8(con, &runbuf[..min as usize]);
                }
            } else {
                // Run end — a proved run flushes its tail + newline;
                // a short one drops silent.
                if rlen >= min {
                    if tn > 0 {
                        con_write_utf8(con, &tailbuf[..tn]);
                        tn = 0;
                    }
                    con_write(con, b"\r\n");
                } else {
                    tn = 0;
                }
                rlen = 0;
            }
        }
    };
    let consumed =
        u29_pull(con, "strings", ep, fd, flen, pipe, 0, u64::MAX, &mut visit);
    if let Some(consumed) = consumed {
        // EOF is a run boundary too — a proved tail run flushes.
        if rlen >= min {
            if tn > 0 {
                con_write_utf8(con, &tailbuf[..tn]);
            }
            con_write(con, b"\r\n");
        }
        let more = (consumed < flen) as u64;
        if more == 1 {
            con_line(con, "+? more");
        }
        print(" more=");
        print_dec(more);
        print("\n");
    }
    if ep != u64::MAX {
        vfs_bye(ep, Some(fd));
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
    }
}

// ── U31: `eval` — re-parse the joined args through the line pipeline
//
// `eval [args...]` is the last POSIX metaprogramming primitive: its
// args join with single spaces and the joined text re-enters
// `dispatch_line` — the SAME pipeline a typed line takes (connector
// scan, u19 expansion, glob, pipe split, the U23 construct census —
// the gate/census machinery applies identically, so ShellConfirmGate's
// confirmed-line grammar and `tool run`'s union gate see eval'd
// content exactly like the typed line that produced it). vars +
// `$(cmd)` + `source` landed (U19/U25/U26), so `eval "$CMD"`,
// `eval echo $$X` (`$$` is the shell's only $-escape — the literal
// `$` re-parses into expansion), and `for v in a b; do eval "$v=1";
// done` close the dynamic-scripting grammar. All client-side — zero
// wire changes, no new mints, R-U-4 intact.
//
// The bound posture is the rc census sibling: `EVAL_DEPTH_MAX`
// in-flight eval frames — the (max+1)th refuses `eval: too deep`
// BEFORE the join, so a refused eval isn't an eval (the enclosing
// line's own verdict stands via CMD_FAILED, the `source: too deep`
// shape). The joined text is LINE_CAP-bound by construction — the
// args are a slice of a LINE_CAP segment and the join only removes
// bytes, so no new line bound exists; the inner dispatch's own
// per-class bounds apply verbatim. Nested eval therefore terminates
// typed, never silently.
//
// `eval` alone succeeds (POSIX exit 0 — no join, no dispatch, the
// segment-cleared flag stands). `eval "exit"` propagates the quit
// family like a mid-session `source`'s row (cmd_eval returns the
// inner verdict). `false; eval "echo $?"` prints 1 — the `$?` expands
// on the OUTER segment before dispatch, reading `false`'s flag, the
// same left-to-right order sh's word expansion takes.
//
// Named divergences, each the honest typed refusal:
//   * eval never rides a pipe stage — `eval 'a|b' | c` would run the
//     inner dispatch's pipe-staging reset inside the outer stage's
//     capture, releasing it silently, so `eval` stays out of
//     U21_CONSUME/U21_PRODUCE_ONLY and an `|`-stage headed by it is
//     `pipe: err unsupported` at census. `eval 'a | b'` and
//     `$(eval 'a | b')` still run inner pipes — SUBST_CAP is a
//     separate capture door.
//   * `tool run eval …` refuses at the union gate — the payload's
//     verbs hide behind the join, so the head census can't prove the
//     line mutates nothing (the `edit`/`lookup`/`mem`/`source`
//     exclusion class — a refused head never reaches exec_line).

/// In-flight eval bound — the fifth nested eval refuses `eval: too
/// deep` typed (rc's `source: too deep` posture: a refused eval isn't
/// an eval; the enclosing line's verdict stands).
const EVAL_DEPTH_MAX: usize = 4;
/// In-flight eval frames — the dec balances every dispatch exit path.
static mut EVAL_DEPTH: usize = 0;

/// `eval [args...]` — join the args with single spaces and re-dispatch
/// the result through `dispatch_line`. No-arg is POSIX success; the
/// joined text only shrinks off a LINE_CAP segment so the bound holds
/// by construction; `exit`/quit inside propagates the keep verdict
/// like a `source`d mid-session row.
fn cmd_eval(con: u64, arg: Option<&str>) -> bool {
    let Some(arg) = arg else {
        // eval with no args — POSIX exit 0 (the cleared flag stands).
        return true;
    };
    if unsafe { EVAL_DEPTH } >= EVAL_DEPTH_MAX {
        u26_refuse(con, "eval", ": too deep");
        return true;
    }
    // The POSIX join — words ride single spaces; consecutive blanks
    // collapse. The join only removes bytes off the LINE_CAP segment,
    // so `joined` can never overflow.
    let mut joined = [0u8; LINE_CAP];
    let mut jlen = 0usize;
    for word in arg.split(' ') {
        if word.is_empty() {
            continue;
        }
        if jlen > 0 {
            joined[jlen] = b' ';
            jlen += 1;
        }
        joined[jlen..jlen + word.len()].copy_from_slice(word.as_bytes());
        jlen += word.len();
    }
    if jlen == 0 {
        // All-whitespace args — the same no-op success as no args.
        return true;
    }
    // The journal arm — the joined text is the leg TCG pins, like
    // `[!]` echoing the bang-expanded line (the rx type-echo never
    // renders the re-parsed text contiguously on COM1).
    print("[SHELL] eval line=");
    print(core::str::from_utf8(&joined[..jlen]).unwrap_or("?"));
    print("\n");
    // The frame is in-flight — a nested `eval` sees the raised depth;
    // the dec balances every dispatch exit path.
    unsafe { EVAL_DEPTH += 1; }
    let keep = dispatch_line(con, &joined[..jlen]);
    unsafe { EVAL_DEPTH -= 1; }
    keep
}

// ── U35: the pipe/format verbs — `printf`/`tee`/`xargs` ───────────
//
// The three scripting-critical POSIX primitives that were left.
// Everything is client-side — zero wire ops, zero new mints, R-U-4's
// tmpfs-only write grammar intact (`tee` rides the same
// `u14_write_gate`/`u14_parent_check`/routed-fs legs `write` takes).
//
//   * `printf <fmt> [args...]` — formatted output: `%s`/`%d`/`%x`/
//     `%%` specs and `\n`/`\t` escapes (a `\` before any other byte
//     emits that byte literally — `\%` spells the literal percent).
//     `\n` emits the console newline `\r\n`. An unknown spec or a
//     dangling `\`/`%` is `printf: bad format` — typed, never a
//     silent literal. Quote bytes strip before dispatch, so
//     `printf 'A=%s n=%d\n' hi 3` arrives flat and the fmt/arg
//     boundary must be rebuilt from the spec census — the fmt is
//     the FIRST leading word-run whose `%`-spec count covers the
//     trailing word count (POSIX's quoted-format shape recovered
//     exactly); a fmt-heavy arg keeps the whole text as fmt and
//     missing args read POSIX's empty (`%s`) or `0` (`%d`/`%x`),
//     while a non-numeric `%d`/`%x` word is `printf: bad format`
//     (the shared evaluator's `not-numeric` posture — never
//     POSIX's silent `0`).
//   * `tee <tmp:|blk:name>` — the POSIX tee: the staged capture
//     writes to `<name>` AND passes through to the next stage /
//     the wire verbatim (the staged rows ARE stdin here). One
//     operand only — multi-file tee is out of the flat
//     namespace's grammar (`usage: tee <file>`); outside a pipe
//     there is no stdin to read — the same usage refusal (a
//     silent empty write would mint a file nobody asked for —
//     the named divergence from POSIX's tty-read).
//   * `xargs <verb> [args...]` — the staged capture's lines
//     become argv appended AFTER the verb's own args, and the
//     composed line re-enters `dispatch` — the SAME verb census
//     and code path every typed line takes, never a second
//     executor (`xargs rm` mutates exactly like `rm`; `xargs
//     quit` exits like the quit family). The join binds at
//     `LINE_CAP` — an over-cap composition is `xargs: too many
//     args`, typed, never a silent cut. `xargs` with no verb is
//     `usage: xargs <verb>`; an empty or absent capture still
//     runs the verb once — POSIX's every-time rule. Nested
//     `xargs` composes through the same arm — bounded by
//     construction (each level spends ≥6 bytes of the
//     `LINE_CAP` line).
//
// Pipe seats: `printf` joins `U21_PRODUCE_ONLY` (it never reads a
// capture — `a | printf` stays `pipe: err unsupported`), `tee` and
// `xargs` join `U21_CONSUME` (both consume and produce — tee's
// pass-through and xargs' inner-verb output stage onward exactly
// like `grep` mid-pipe). Mutation census (shared/assist_toolcall):
// `tee` joins `TOOL_RUN_VERBS` — the mutate family wherever the
// write class sits (`tool run` proposals and `[[tool:script]]`'s
// union gate alike); `printf` stays ReadOnly, and `xargs`
// re-classifies on the inner verb's head — `xargs rm` Mutating,
// `xargs echo` ReadOnly — the SAME census dispatch applies, never
// a second judge.

/// `%`-spec census inside a fmt candidate — only the real specs
/// (`%s`/`%d`/`%x`) count toward the boundary; `%%` and every
/// `\`-escape are literals (a `\` consumes two bytes so an
/// escaped `%` never mints a spec). Unknown specs don't count —
/// the emit-side validation owns `printf: bad format`.
fn u35_fmt_specs(fmt: &[u8]) -> usize {
    let mut n = 0usize;
    let mut i = 0usize;
    while i < fmt.len() {
        match fmt[i] {
            b'%' => match fmt.get(i + 1) {
                Some(b's') | Some(b'd') | Some(b'x') => {
                    n += 1;
                    i += 2;
                }
                Some(b'%') => i += 2,
                _ => i += 1,
            },
            b'\\' => i += 2,
            _ => i += 1,
        }
    }
    n
}

/// The fmt/arg boundary — quote bytes strip before dispatch, so
/// `printf 'A=%s n=%d\n' hi 3` arrives as one flat arg and the
/// boundary is rebuilt, never guessed: walk words left-to-right
/// and take the FIRST leading run whose spec count covers the
/// trailing word count. Returns `(fmt_end, argc)` — fmt is
/// `arg[..fmt_end]`, the args the last `argc` words. A fmt-heavy
/// arg (specs outnumber words at every split) keeps the whole
/// arg as fmt — the missing args read POSIX's empty/`0`.
fn u35_printf_split(arg: &[u8]) -> (usize, usize) {
    let mut words = 0usize;
    let mut in_word = false;
    for &b in arg {
        if b == b' ' {
            in_word = false;
        } else if !in_word {
            in_word = true;
            words += 1;
        }
    }
    let mut k = 0usize;
    let mut i = 0usize;
    while i < arg.len() {
        while i < arg.len() && arg[i] == b' ' {
            i += 1;
        }
        if i == arg.len() {
            break;
        }
        let mut j = i;
        while j < arg.len() && arg[j] != b' ' {
            j += 1;
        }
        k += 1;
        if u35_fmt_specs(&arg[..j]) >= words - k {
            return (j, words - k);
        }
        i = j;
    }
    (arg.len(), 0)
}

/// The upfront validation — every `%` must carry `s`/`d`/`x`/`%`
/// and every `\` must carry a byte; the first offender refuses
/// `printf: bad format` BEFORE a single byte emits (a partial row
/// never lands — the format is judged whole).
fn u35_fmt_ok(fmt: &[u8]) -> bool {
    let mut i = 0usize;
    while i < fmt.len() {
        match fmt[i] {
            b'%' => match fmt.get(i + 1) {
                Some(b's') | Some(b'd') | Some(b'x') | Some(b'%') => i += 2,
                _ => return false,
            },
            b'\\' => {
                if fmt.get(i + 1).is_none() {
                    return false;
                }
                i += 2;
            }
            _ => i += 1,
        }
    }
    true
}

/// u64 → lowercase hex ASCII in a caller buffer — the
/// `u33_fmt_i64` shape verbatim (fills from the end, returns the
/// start index). `%x` reinterprets the parsed i64 as u64 —
/// POSIX's unsigned conversion (`%x` on `-1` prints
/// `ffffffffffffffff`).
fn u35_fmt_hex(v: u64, out: &mut [u8; 24]) -> usize {
    let mut i = 24usize;
    let mut v = v;
    loop {
        i -= 1;
        if let Some(slot) = out.get_mut(i) {
            *slot = U29_HEX[(v & 0xF) as usize];
        }
        v >>= 4;
        if v == 0 {
            break;
        }
    }
    i
}

/// A `%d`/`%x` word → i64 — leading/trailing blanks ride
/// (POSIX's whitespace tolerance); a non-numeric word is the
/// typed `bad format` class, never POSIX's silent `0`. The
/// shared evaluator's own parse posture (`u33_prim`'s
/// `not-numeric` arm) verbatim.
fn u35_fmt_num(arg: &[u8]) -> Result<i64, ()> {
    let mut a = 0usize;
    let mut b = arg.len();
    while a < b && arg[a] == b' ' {
        a += 1;
    }
    while b > a && arg[b - 1] == b' ' {
        b -= 1;
    }
    if a == b {
        return Ok(0);
    }
    core::str::from_utf8(&arg[a..b])
        .ok()
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or(())
}

/// The emitter — walks the validated fmt once, flushing literal
/// runs and substituting specs left-to-right. `\n` emits the
/// console newline `\r\n`, `\t` a tab, `\X` any other byte `X`
/// literally. `%s` consumes a word verbatim (missing → empty);
/// `%d`/`%x` parse the word as i64 (missing → `0`, non-numeric
/// → `false` — the caller prints `printf: bad format`) and emit
/// decimal/lower-hex.
fn u35_fmt_emit(con: u64, fmt: &[u8], args: &[&[u8]]) -> bool {
    let mut ai = 0usize;
    let mut i = 0usize;
    let mut lit = 0usize;
    let mut num = [0u8; 24];
    while i < fmt.len() {
        let b = fmt[i];
        if b == b'\\' {
            con_write(con, &fmt[lit..i]);
            match fmt.get(i + 1) {
                Some(b'n') => {
                    con_write(con, b"\r\n");
                }
                Some(b't') => {
                    con_write(con, b"\t");
                }
                Some(&c) => {
                    con_write(con, &[c]);
                }
                None => {}
            }
            i += 2;
            lit = i;
            continue;
        }
        if b == b'%' {
            con_write(con, &fmt[lit..i]);
            match fmt.get(i + 1) {
                Some(b's') => {
                    if let Some(a) = args.get(ai) {
                        con_write(con, a);
                    }
                    ai += 1;
                }
                Some(spec @ (b'd' | b'x')) => {
                    let v = match args.get(ai) {
                        Some(a) => match u35_fmt_num(a) {
                            Ok(v) => v,
                            Err(()) => return false,
                        },
                        None => 0,
                    };
                    ai += 1;
                    if *spec == b'd' {
                        let n = u33_fmt_i64(v, &mut num);
                        con_write(con, &num[..n]);
                    } else {
                        let at = u35_fmt_hex(v as u64, &mut num);
                        con_write(con, &num[at..]);
                    }
                }
                Some(b'%') => {
                    con_write(con, b"%");
                }
                _ => {}
            }
            i += 2;
            lit = i;
            continue;
        }
        i += 1;
    }
    con_write(con, &fmt[lit..]);
    true
}

/// `printf <fmt> [args...]` — formatted output; the spec census
/// rebuilds the fmt/arg boundary the stripped quotes lost (the
/// lane comment's shape). Bare arg is the usage refusal; an
/// unknown spec or dangling escape is `printf: bad format`.
#[inline(never)]
fn cmd_printf(con: u64, arg: Option<&str>) {
    let Some(arg) = arg else {
        refuse_line(con, "usage: printf <fmt> [args...]");
        return;
    };
    let arg = arg.as_bytes();
    let (fmt_end, argc) = u35_printf_split(arg);
    let fmt = &arg[..fmt_end];
    if !u35_fmt_ok(fmt) {
        refuse_line(con, "printf: bad format");
        return;
    }
    // The arg words — the `argc` tails past `fmt_end`; bounded by
    // LINE_CAP's own construction (a word is ≥1 byte plus its
    // space, so the word count can never pass LINE_CAP/2 + 1).
    let mut args = [&b""[..]; LINE_CAP];
    let mut n = 0usize;
    let mut i = fmt_end;
    while i < arg.len() && n < argc {
        while i < arg.len() && arg[i] == b' ' {
            i += 1;
        }
        if i == arg.len() {
            break;
        }
        let mut j = i;
        while j < arg.len() && arg[j] != b' ' {
            j += 1;
        }
        if let Some(slot) = args.get_mut(n) {
            *slot = &arg[i..j];
        }
        n += 1;
        i = j;
    }
    if !u35_fmt_emit(con, fmt, &args[..n]) {
        refuse_line(con, "printf: bad format");
    }
}

/// `tee <tmp:|blk:name>` — the staged capture writes to `<name>`
/// AND passes through verbatim (the lane comment's POSIX shape —
/// the staged rows ARE stdin). Outside a pipe there is no stdin:
/// the usage refusal, never a silent empty file.
#[inline(never)]
fn cmd_tee(con: u64, arg: Option<&str>) {
    let Some(arg) = arg else {
        refuse_line(con, "usage: tee <file>");
        return;
    };
    let name = arg.trim();
    if name.is_empty() || name.contains(' ') {
        refuse_line(con, "usage: tee <file>");
        return;
    }
    let Some(pb) = pipe_in() else {
        refuse_line(con, "usage: tee <file>");
        return;
    };
    let Some((svc, path)) = u14_write_gate(con, "tee", name) else {
        return;
    };
    let Some(ep) = fs_open(svc) else {
        con_write(con, b"tee: ");
        con_write(con, svc.as_bytes());
        refuse_line(con, " not registered");
        return;
    };
    print("[SHELL] tee name=");
    print(path);
    if u14_parent_check(con, "tee", path) {
        vfs_bye(ep, None);
        let _ = cnode_revoke(ep);
        print("[SHELL] vfs epoch released\n");
        return;
    }
    let fd = match fs_create(ep, path) {
        Ok(fd) => fd,
        Err(w) => {
            print(" refused\n");
            fs_err_show(con, "tee", w);
            vfs_bye(ep, None);
            let _ = cnode_revoke(ep);
            return;
        }
    };
    match fs_write_all(ep, fd, pb) {
        Ok(n) => {
            // The pass-through — POSIX tee's stdout leg: the
            // staged bytes land verbatim (mid-pipe they stage
            // onward through the same con_write door).
            con_write(con, pb);
            print(" bytes=");
            print_dec(n);
            print("\n");
        }
        Err(w) => {
            print(" refused\n");
            // F-SHELL-1-6's minted-destination arm: a mid-write
            // ERR deletes the partial, the `write` convention.
            let _ = fs_delete(ep, path);
            fs_err_show(con, "tee", w);
        }
    }
    vfs_bye(ep, Some(fd));
    let _ = cnode_revoke(ep);
}

/// `xargs <verb> [args...]` — staged lines become argv appended
/// after the verb's own args; the composed line re-enters
/// `dispatch` — the SAME census every typed line takes, never a
/// second executor. The join binds at LINE_CAP (over-cap →
/// `xargs: too many args`); the verb runs even on an empty
/// capture (POSIX's every-time rule).
#[inline(never)]
fn cmd_xargs(con: u64, arg: Option<&str>) -> bool {
    let Some(arg) = arg else {
        refuse_line(con, "usage: xargs <verb>");
        return true;
    };
    let arg = arg.trim();
    if arg.is_empty() {
        refuse_line(con, "usage: xargs <verb>");
        return true;
    }
    let pb = pipe_in().unwrap_or(b"");
    // The composed line — verb + own args verbatim, then one word
    // per staged line; bounded at LINE_CAP (arg itself already
    // came off a LINE_CAP segment, so the copy always fits).
    let mut joined = [0u8; LINE_CAP];
    let mut jlen = arg.len().min(LINE_CAP);
    joined[..jlen].copy_from_slice(&arg.as_bytes()[..jlen]);
    let mut over = false;
    let scan = u21_pipe_lines(pb, usize::MAX, &mut |line: &[u8]| {
        // u26's row grammar — the wire's `\r\n` terminator folds
        // back before the row becomes argv.
        let l = match line.last() {
            Some(b'\r') => &line[..line.len() - 1],
            _ => line,
        };
        if l.is_empty() {
            return;
        }
        if jlen + 1 + l.len() > LINE_CAP {
            over = true;
            return;
        }
        joined[jlen] = b' ';
        joined[jlen + 1..jlen + 1 + l.len()].copy_from_slice(l);
        jlen += 1 + l.len();
    });
    if over || matches!(scan, LineScan::TooLarge { .. }) {
        refuse_line(con, "xargs: too many args");
        return true;
    }
    print("[SHELL] xargs line=");
    print(core::str::from_utf8(&joined[..jlen]).unwrap_or("?"));
    print("\n");
    dispatch(con, &joined[..jlen])
}

// ── U36: `trap` + `getopts` — the last two POSIX builtins ─────────
//
// `trap` — the bounded trap table (the shell's own signal-class
// machinery, bounded to the classes THIS userland can deliver):
//   * `trap` / `trap -p` — list armed slots as POSIX `trap --
//     <action> <SIG>` rows; unarmed slots never print.
//   * `trap -` — reset every slot; `trap - <sig>...` — reset each
//     named slot (POSIX's dash arm).
//   * `trap <sig>...` — the condition-only operand: reset each
//     named slot (POSIX's single-condition shape carried to the
//     bounded list — there is no default-condition arm).
//   * `trap <action> <sig>...` — arm the action on each named
//     slot. The action/sig boundary rebuilds from the END — the
//     maximal trailing run of signal names is the condition list,
//     the text before it the action (`trap 'a b' EXIT` arrives
//     flat as `a b EXIT` — the quote-strip precedent the u35
//     printf boundary rebuild carries verbatim).
//   * `trap '' <sig>` — POSIX's ignore form is UNREACHABLE here:
//     the quote-strip grammar erases an empty quoted operand (the
//     `echo ''` rule verbatim), so it arrives identical to
//     `trap <sig>` = reset — behaviorally the same disarm in a
//     shell that boots unarmed (documented bound).
//   * Admitted names: EXIT, ERR, INT, `0`→EXIT, `SIGINT`→INT — the
//     classes THIS userland can name. Hardware signals don't
//     exist: EXIT delivers once, when the REPL's dispatch keeps
//     the quit verdict (`quit`/`exit`/a propagated `source`/`eval`
//     exit), before the epoch close; ERR delivers on a line's
//     last-executed failure at the shell's own legs (REPL rows +
//     `source`/rc rows — `$(…)`/eval'd text counts through the
//     enclosing line; `[[tool:script]]` rows and the `[[tool:run]]`
//     exec never deliver — the consent display showed the
//     as-written text and a trap action is opaque code beyond it);
//     INT is an admitted-but-dead slot — nothing in this userland
//     raises it. A mid-line failure a later segment covers never
//     fires (line granularity — POSIX's per-command rule is the
//     documented divergence).
//   * The action re-dispatches through `dispatch_line` — the SAME
//     grammar every line takes, never a second executor.
//     `TRAP_BUSY` keeps delivery flat (an action's own failure
//     can't re-fire ERR); `$?` is preserved across delivery.
//   * Bounds: TRAP_MAX=3 slots; action ≤ LINE_CAP by construction;
//     a sig list per call > TRAP_MAX is `trap: too many sigs`;
//     unknown names `trap: bad signal`; flag/arity shapes
//     `trap: usage`.
//   * Class: set/reset arms Mutating in `script_stage_class`
//     (opaque code + audit-table mutation — `source`'s precedent);
//     `trap`/`-p` list ReadOnly.
//
// `getopts <optstring> <name> [args]` — the POSIX option scanner:
//   * optstring — leading `:` = silent mode; then letters each
//     optionally `:`-marked (argument required). Anything else —
//     empty, a non-letter, a `:` where a letter sits — is
//     `getopts: bad optstring`.
//   * Without `[args]` the scan rides the innermost live `source`
//     frame's positional params (the U32 machinery — `$1..$N`,
//     `shift`-rotated, honoring POS_BASE); with args, the explicit
//     word list (> GETOPTS_ARGV_MAX → `getopts: too many args`).
//   * OPTIND/OPTARG/name all bind through `u19_assign` — the
//     var-table sanction verbatim (`read`'s own path, same refusal
//     classes: `getopts: malformed name`, `... table full (16
//     vars)`, ...); POSIX's unset legs ride `u19_unset`.
//   * OPTIND reads back per call — unset → 1, digits → index
//     (saturating `u32_pos_index`), anything else `getopts: bad
//     optind`. The intra-arg pointer POSIX carries internally is
//     GETOPT_INNER; a caller-set OPTIND resets it (GETOPT_SEEN
//     mismatch — POSIX's own reset rule).
//   * End of options — a non-option arg (left in place, OPTIND
//     points AT it so `shift $((OPTIND-1))` leaves operands), a
//     consumed `--` (OPTIND past it), or exhaustion — binds
//     name=`?`, unsets OPTARG, returns nonzero (the loop-end
//     status — a `fail()`, never a refusal row).
//   * Reporting verbatim: unknown option — non-silent prints
//     `getopts: illegal option -- <c>` + name=`?` + OPTARG unset;
//     silent binds name=`?` + OPTARG=<c>. Missing argument —
//     non-silent prints `getopts: option requires an argument --
//     <c>` + name=`?` + OPTARG unset; silent binds name=`:` +
//     OPTARG=<c>.
//   * Class: Mutating — it IS the var-table sanction (OPTIND/
//     OPTARG/name writes through `u19_assign`, and `read`/`set`/
//     `export`/`unset`'s own table-mutation class since
//     a-shell-r3cc-corr). corr/shell-surface-r1 (F-SS-12): the
//     stale ReadOnly claim contradicted `script_head_class`.
//   * Pipe seats: `trap` joins U21_PRODUCE_ONLY (the list form
//     emits rows like `env`/`history`; a `| trap` consume leg
//     refuses census-side `pipe: err unsupported`); `getopts`
//     produces nothing — unseated, same census refusal.
//   * All client-side — zero wire ops, no new op minted, R-U-4
//     (tmpfs-only) intact.

/// The bounded trap table — one slot per admitted class (the
/// deliverable set is closed by construction: a fourth name is
/// `trap: bad signal`, never a table write).
const TRAP_MAX: usize = 3;
/// The class names each slot prints in `trap`/`trap -p` rows.
const U36_TRAP_NAMES: [&str; TRAP_MAX] = ["EXIT", "ERR", "INT"];
const U36_TRAP_EXIT: usize = 0;
const U36_TRAP_ERR: usize = 1;
const U36_TRAP_INT: usize = 2;
/// Action bytes per slot — an action is a shell line, bound at the
/// grammar's own LINE_CAP (the arg tail can never outgrow it).
static mut TRAP_ACT: [[u8; LINE_CAP]; TRAP_MAX] = [[0; LINE_CAP]; TRAP_MAX];
/// Per-slot armed length — 0 is the default/unset state (delivers
/// nothing, never lists). The POSIX ignore state (`trap ''`) is
/// unreachable under the quote-strip grammar — the section header.
static mut TRAP_LEN: [usize; TRAP_MAX] = [0; TRAP_MAX];
/// Delivery guard — flat delivery: a trap action's own failure
/// can't re-fire ERR, and a deliver-in-progress never nests.
static mut TRAP_BUSY: bool = false;
/// The getopts intra-arg scan index — the next option char inside
/// the arg at GETOPT_SEEN (POSIX carries this pointer internally;
/// OPTIND alone can't express it).
static mut GETOPT_INNER: usize = 1;
/// The OPTIND GETOPT_INNER belongs to — a caller-set OPTIND resets
/// the inner index (POSIX's own reset rule).
static mut GETOPT_SEEN: usize = 0;
/// The explicit `[args]` bound — a longer list is `getopts: too
/// many args` (the `source` argv bound verbatim).
const GETOPTS_ARGV_MAX: usize = SOURCE_ARGV_MAX;

/// Signal-name → slot — the admitted spellings: the three class
/// names, `0` for EXIT (POSIX's pseudo-signal), `SIGINT` for INT
/// (the SIG-prefixed form POSIX admits). Anything else is the
/// caller's `trap: bad signal`.
fn u36_trap_sig(w: &[u8]) -> Option<usize> {
    match w {
        b"EXIT" | b"0" => Some(U36_TRAP_EXIT),
        b"ERR" => Some(U36_TRAP_ERR),
        b"INT" | b"SIGINT" => Some(U36_TRAP_INT),
        _ => None,
    }
}

/// The trap/getopts family's typed refusal — `<verb>: <tag>` on
/// the console + the serial tag (the `u34_err` shape verbatim).
fn u36_err(con: u64, verb: &'static [u8], tag: &'static [u8]) {
    fail();
    con_write(con, verb);
    con_write(con, b": ");
    con_write(con, tag);
    con_write(con, b"\r\n");
    print("[SHELL] ");
    print(core::str::from_utf8(verb).unwrap_or("?"));
    print(" tag=");
    print(core::str::from_utf8(tag).unwrap_or("err"));
    print("\n");
}

/// Deliver the armed action for `sig` — ONE mechanism: the action
/// bytes re-dispatch through `dispatch_line`, the same grammar
/// every line takes (never a second executor). Flat delivery:
/// `TRAP_BUSY` stops the action's own failure from re-firing ERR
/// and any nested delivery. `$?` survives — the trap observes the
/// verdict, it doesn't rewrite it. Returns `keep` — the quit
/// family inside an action propagates (`exit` in an ERR trap
/// exits the shell, the `source`/`eval` propagation verbatim).
fn u36_trap_deliver(con: u64, sig: usize) -> bool {
    if unsafe { TRAP_BUSY } {
        return true;
    }
    let len = unsafe { TRAP_LEN[sig] };
    if len == 0 {
        return true;
    }
    let acts = unsafe { &*(&raw const TRAP_ACT) };
    let mut line = [0u8; LINE_CAP];
    line[..len].copy_from_slice(&acts[sig][..len]);
    print("[SHELL] trap deliver ");
    print(U36_TRAP_NAMES[sig]);
    print("\n");
    let saved = unsafe { CMD_FAILED };
    unsafe { TRAP_BUSY = true; }
    let keep = dispatch_line(con, &line[..len]);
    unsafe { TRAP_BUSY = false; }
    unsafe { CMD_FAILED = saved; }
    keep
}

/// One `trap -- '<action>' <SIG>` row — the POSIX `-p` display
/// shape verbatim (the row re-evaluates into the same set form in
/// a quote-preserving shell; the quote-strip grammar here makes
/// the quotes cosmetic). Unarmed slots print `trap -- '' <SIG>`.
fn u36_trap_row(con: u64, s: usize) {
    let len = unsafe { TRAP_LEN[s] };
    con_write(con, b"trap -- '");
    if len > 0 {
        let acts = unsafe { &*(&raw const TRAP_ACT) };
        con_write(con, &acts[s][..len]);
    }
    con_write(con, b"' ");
    con_write(con, U36_TRAP_NAMES[s].as_bytes());
    con_write(con, b"\r\n");
}

/// `trap` — the section header's grammar: bare or `-p` lists;
/// `-` resets (all, or each named slot); a signal-name run alone
/// resets each; `<action> <sig>...` arms.
#[inline(never)]
fn cmd_trap(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    if arg.is_empty() {
        // The bare list — POSIX `-p` rows for armed slots only
        // (unset names never print here).
        for i in 0..TRAP_MAX {
            if unsafe { TRAP_LEN[i] } == 0 {
                continue;
            }
            u36_trap_row(con, i);
        }
        return;
    }
    // Word census — LINE_CAP/2 bounds any word list (each word is
    // ≥1 byte + its separator).
    let mut words: [&str; LINE_CAP / 2] = [""; LINE_CAP / 2];
    let mut n = 0usize;
    for w in arg.split(' ') {
        if w.is_empty() {
            continue;
        }
        if n >= words.len() {
            break; // unreachable — arg ≤ LINE_CAP
        }
        words[n] = w;
        n += 1;
    }
    // The trailing signal-name run — the maximal suffix of sig
    // names is the condition list, the text before it the action.
    let mut tail = n;
    while tail > 0 && u36_trap_sig(words[tail - 1].as_bytes()).is_some() {
        tail -= 1;
    }
    let nsig = n - tail;
    if words[0] == "-p" {
        // `-p` — alone lists the armed slots (POSIX's print form);
        // each named slot prints armed-or-not (the filtered print,
        // same row shape — an unarmed slot's `''` row is the
        // honest empty display). A non-name operand is the bad
        // signal.
        if tail != 1 {
            u36_err(con, b"trap", b"bad signal");
            return;
        }
        if nsig == 0 {
            for i in 0..TRAP_MAX {
                if unsafe { TRAP_LEN[i] } == 0 {
                    continue;
                }
                u36_trap_row(con, i);
            }
            return;
        }
        for &w in &words[1..n] {
            let s = match u36_trap_sig(w.as_bytes()) {
                Some(s) => s,
                None => continue, // unreachable — the run is names
            };
            u36_trap_row(con, s);
        }
        return;
    }
    if words[0] == "-" {
        // Reset form — the dash arm's operands are names only; a
        // non-name in the list is the bad signal itself.
        if tail != 1 {
            u36_err(con, b"trap", b"bad signal");
            return;
        }
        if nsig == 0 {
            for i in 0..TRAP_MAX {
                unsafe { TRAP_LEN[i] = 0; }
            }
            print("[SHELL] trap reset all\n");
        } else {
            for &w in &words[1..n] {
                let s = match u36_trap_sig(w.as_bytes()) {
                    Some(s) => s,
                    None => continue, // unreachable — the run is names
                };
                unsafe { TRAP_LEN[s] = 0; }
                print("[SHELL] trap reset ");
                print(U36_TRAP_NAMES[s]);
                print("\n");
            }
        }
        return;
    }
    if nsig == 0 {
        // No signal name at the tail — the last word is the bad
        // spec (single-word `trap foo` names itself; `trap a FOO`
        // names FOO).
        u36_err(con, b"trap", b"bad signal");
        return;
    }
    if nsig > TRAP_MAX {
        u36_err(con, b"trap", b"too many sigs");
        return;
    }
    // Action = the text before the trailing run — empty is the
    // condition-only reset; the span is slice-offset, never a
    // re-split (the u35 printf boundary trick verbatim).
    let action = if tail == 0 {
        ""
    } else {
        let off = words[tail].as_ptr() as usize - arg.as_ptr() as usize;
        arg[..off].trim_end()
    };
    if action.is_empty() {
        for &w in &words[..n] {
            let s = match u36_trap_sig(w.as_bytes()) {
                Some(s) => s,
                None => continue, // unreachable
            };
            unsafe { TRAP_LEN[s] = 0; }
            print("[SHELL] trap reset ");
            print(U36_TRAP_NAMES[s]);
            print("\n");
        }
        return;
    }
    for &w in &words[tail..n] {
        let s = match u36_trap_sig(w.as_bytes()) {
            Some(s) => s,
            None => continue, // unreachable — the run is names
        };
        let acts = unsafe { &mut *(&raw mut TRAP_ACT) };
        acts[s][..action.len()].copy_from_slice(action.as_bytes());
        unsafe { TRAP_LEN[s] = action.len(); }
        print("[SHELL] trap set ");
        print(U36_TRAP_NAMES[s]);
        print("\n");
    }
}

/// OPTIND's decimal write — the index is small (a ≤17 arg index or
/// the caller's own digit var) so a 20-byte scratch always fits
/// (`push_dec` carries the conversion).
fn u36_optind_store(con: u64, name_optind: usize) {
    let mut v = [0u8; 20];
    let l = push_dec(&mut v, 0, name_optind as u64);
    let _ = u19_assign(con, "getopts", b"OPTIND", &v[..l]);
}

/// The end-of-options close — name=`?`, OPTARG unset (POSIX's own
/// unset leg), OPTIND at `i`, nonzero status (the loop-end
/// verdict — a `fail()`, never a refusal row).
fn u36_getopts_end(con: u64, name: &[u8], i: usize) {
    let _ = u19_assign(con, "getopts", name, b"?");
    u19_unset(b"OPTARG");
    u36_optind_store(con, i);
    fail();
}

/// `getopts <optstring> <name> [args]` — the section header's
/// POSIX subset: OPTIND/OPTARG/name through the var table, `:`/
/// `?` reporting verbatim, `--` end-of-options, operands left.
#[inline(never)]
fn cmd_getopts(con: u64, arg: Option<&str>) {
    let arg = arg.unwrap_or("").trim();
    let mut words = arg.split(' ').filter(|w| !w.is_empty());
    let (spec, name) = match (words.next(), words.next()) {
        (Some(s), Some(n)) => (s, n),
        _ => {
            refuse_line(con, "usage: getopts <optstring> <name> [args]");
            return;
        }
    };
    // Optstring validation — leading `:` = silent mode; then each
    // letter optionally `:`-marked. Anything else — empty body, a
    // non-letter, a `:` where a letter sits — is the typed
    // refusal, never a half-parsed spec.
    let sb = spec.as_bytes();
    let silent = sb.first() == Some(&b':');
    let body = if silent { &sb[1..] } else { sb };
    if body.is_empty() {
        u36_err(con, b"getopts", b"bad optstring");
        return;
    }
    let mut vi = 0usize;
    while vi < body.len() {
        if !body[vi].is_ascii_alphabetic() {
            u36_err(con, b"getopts", b"bad optstring");
            return;
        }
        vi += 1;
        if vi < body.len() && body[vi] == b':' {
            vi += 1;
        }
    }
    // `name` pre-validation — the doomed bind never consumes the
    // arg (the `read` precedent verbatim; the table-full class
    // still rides `u19_assign` itself).
    if !u19_name_shape(name.as_bytes()) {
        con_write(con, b"getopts");
        refuse_line(con, ": malformed name");
        return;
    }
    if name.len() > SHELL_VAR_NAME_MAX {
        con_write(con, b"getopts");
        refuse_line(con, ": name exceeds the 24-byte bound");
        return;
    }
    // The explicit argv — the word list past `name`, bounded.
    let mut argv: [&str; GETOPTS_ARGV_MAX] = [""; GETOPTS_ARGV_MAX];
    let mut argc = 0usize;
    for w in words {
        if argc >= GETOPTS_ARGV_MAX {
            u36_err(con, b"getopts", b"too many args");
            return;
        }
        argv[argc] = w;
        argc += 1;
    }
    // OPTIND — the caller's scan index through the var table:
    // unset → 1, digits → the index, anything else the typed
    // refusal (`u32_pos_index` saturates — a digit run can't wrap).
    let optind = match u19_lookup(b"OPTIND") {
        b"" => 1usize,
        v => match u32_pos_index(v) {
            Some(v) if v >= 1 => v,
            _ => {
                u36_err(con, b"getopts", b"bad optind");
                return;
            }
        },
    };
    // A caller-changed OPTIND resets the intra-arg pointer —
    // POSIX's own reset rule (the state's OPTIND is the witness).
    if optind != unsafe { GETOPT_SEEN } {
        unsafe { GETOPT_INNER = 1; }
        unsafe { GETOPT_SEEN = optind; }
    }
    // The scan list — explicit argv or the positional frame's
    // remaining args (`u32_pos` honors the `shift` base verbatim).
    let count = if argc > 0 { argc } else { u32_pos_count() };
    let i = optind;
    if i > count {
        u36_getopts_end(con, name.as_bytes(), i);
        return;
    }
    let cur: &[u8] = if argc > 0 {
        argv[i - 1].as_bytes()
    } else {
        u32_pos(i)
    };
    if cur == b"--" {
        // `--` ends options AND is consumed — OPTIND lands past it.
        u36_getopts_end(con, name.as_bytes(), i + 1);
        return;
    }
    if cur.len() < 2 || cur[0] != b'-' {
        // A non-option (or a lone `-` operand) ends options and
        // stays — OPTIND points AT it for the `shift` idiom.
        u36_getopts_end(con, name.as_bytes(), i);
        return;
    }
    // The intra-arg char — a state/arg desync (a user-set OPTIND
    // mid-group, or a positional frame swap) resets to the head.
    let mut inner = unsafe { GETOPT_INNER };
    if inner >= cur.len() || inner < 1 {
        inner = 1;
    }
    let c = cur[inner];
    // `body` lookup — the char's spec position and its `:` marker.
    let mut found: Option<(usize, bool)> = None;
    {
        let mut k = 0usize;
        while k < body.len() {
            let req = k + 1 < body.len() && body[k + 1] == b':';
            if body[k] == c {
                found = Some((k, req));
                break;
            }
            k += 1 + req as usize;
        }
    }
    // Advance — the next char in this arg, else the next arg.
    let mut next_i = i;
    let mut next_inner = inner + 1;
    if next_inner >= cur.len() {
        next_i = i + 1;
        next_inner = 1;
    }
    match found {
        None => {
            // Unknown option — `?` reporting verbatim per mode.
            if silent {
                let _ = u19_assign(con, "getopts", name.as_bytes(), b"?");
                let _ = u19_assign(con, "getopts", b"OPTARG", &cur[inner..inner + 1]);
            } else {
                con_write(con, b"getopts: illegal option -- ");
                con_write(con, &cur[inner..inner + 1]);
                con_write(con, b"\r\n");
                let _ = u19_assign(con, "getopts", name.as_bytes(), b"?");
                u19_unset(b"OPTARG");
            }
        }
        Some((_, false)) => {
            // Optional flag — name=<c>, OPTARG unset.
            let _ = u19_assign(con, "getopts", name.as_bytes(), &cur[inner..inner + 1]);
            u19_unset(b"OPTARG");
        }
        Some((_, true)) => {
            // Argument required — rest-of-arg attaches, else the
            // NEXT arg is the value, else the missing-arg report.
            if inner + 1 < cur.len() {
                let _ = u19_assign(con, "getopts", name.as_bytes(), &cur[inner..inner + 1]);
                let _ = u19_assign(con, "getopts", b"OPTARG", &cur[inner + 1..]);
                next_i = i + 1;
                next_inner = 1;
            } else if i + 1 <= count {
                let val: &[u8] = if argc > 0 {
                    argv[i].as_bytes()
                } else {
                    u32_pos(i + 1)
                };
                let _ = u19_assign(con, "getopts", name.as_bytes(), &cur[inner..inner + 1]);
                let _ = u19_assign(con, "getopts", b"OPTARG", val);
                next_i = i + 2;
                next_inner = 1;
            } else if silent {
                let _ = u19_assign(con, "getopts", name.as_bytes(), b":");
                let _ = u19_assign(con, "getopts", b"OPTARG", &cur[inner..inner + 1]);
            } else {
                con_write(con, b"getopts: option requires an argument -- ");
                con_write(con, &cur[inner..inner + 1]);
                con_write(con, b"\r\n");
                let _ = u19_assign(con, "getopts", name.as_bytes(), b"?");
                u19_unset(b"OPTARG");
            }
        }
    }
    u36_optind_store(con, next_i);
    unsafe { GETOPT_INNER = next_inner; }
    unsafe { GETOPT_SEEN = next_i; }
}

// ── domain entry ──────────────────────────────────────────────────

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    let rdi = entry_rdi();
    if rdi != DDENV_MAP_VADDR {
        print("[SHELL] SHELL_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print("\n");
        park();
    }
    print("[SHELL] SHELL_RDI_MATCH rdi=");
    print_hex(rdi);
    print("\n");
    if !corroborate_ddenv_zero(DDENV_MAP_VADDR) {
        print("[SHELL] SHELL_DDENV_FAIL reason=nonzero-entry\n");
        park();
    }
    print("[SHELL] SHELL_DDENV_CORROBORATED devices=0\n");

    if !register_service(REG, "shell", SVC_EP, LOOKUP_RETRIES) {
        print("[SHELL] FAIL reason=shell-register\n");
        park();
    }
    print("[SHELL] shell registered\n");

    let con = lookup_service(REG, "console", LOOKUP_RETRIES);
    if con == u64::MAX {
        print("[SHELL] FAIL reason=console-absent\n");
        park();
    }
    print("[SHELL] console door=");
    print_dec(con);
    print("\n");

    if !con_hello(con) {
        print("[SHELL] FAIL reason=console-hello\n");
        park();
    }
    print("[SHELL] console hello ack ver=1\n");

    let _ = con_write(
        con,
        b"\r\nveridian shell (u4) - type help\r\n",
    );
    // U26: the rc startup leg — `tmp:rc` runs BEFORE the REPL's
    // first prompt (never after the first prompt prints, never
    // after the first `con_read_line`), through the same runner
    // `source`/`.` takes mid-session. Missing is silent-success
    // and a fully-refused rc still leaves the prompt reachable.
    u26_rc_boot(con);
    let _ = con_write(con, PROMPT);
    con_flush(con);
    print("[SHELL] prompt up\n");

    let mut line = [0u8; LINE_CAP];
    loop {
        // rx already echoed the newline; dispatch, re-prompt.
        unsafe { REPL_LINE = true };
        let len = con_read_line(con, &mut line);
        if len == usize::MAX {
            // F-SHELL-1-1: the over-cap line refused inside
            // `con_read_line` — nothing records, nothing dispatches.
            let _ = con_write(con, PROMPT);
            continue;
        }
        let mut keep = if len > 0 {
            // U28: bang expansion judges the ring BEFORE the typed
            // line lands (`!!` = the previous entry), and the
            // record point precedes `dispatch_line` — a `source`d
            // file's inner rows and `edit`'s sub-REPL never reach
            // it. A refused `!` line still records as typed.
            let mut eff = [0u8; LINE_CAP];
            let expanded = u28_expand(&line[..len], &mut eff);
            u28_record(&line[..len]);
            match expanded {
                U28Expand::Same => dispatch_line(con, &line[..len]),
                U28Expand::Run(n) => {
                    let _ = con_write(con, b"[!] ");
                    let _ = con_write(con, &eff[..n]);
                    let _ = con_write(con, b"\r\n");
                    dispatch_line(con, &eff[..n])
                }
                U28Expand::Refuse(tail) => {
                    u28_refuse(con, tail);
                    true
                }
            }
        } else {
            true
        };
        // U36: a failed line fires the armed ERR trap — the same
        // last-executed granularity the sourced-row leg takes; the
        // quit family inside the action propagates (`exit` in an
        // ERR trap exits the shell).
        if keep && unsafe { CMD_FAILED } {
            keep = u36_trap_deliver(con, U36_TRAP_ERR);
        }
        if !keep {
            // U36: the EXIT trap fires once — the shell's only
            // observable exit; the action's own quit verdict is
            // moot at the park leg.
            let _ = u36_trap_deliver(con, U36_TRAP_EXIT);
            con_line(
                con,
                "shell: console epoch released, parking (not a shutdown)",
            );
            con_line(
                con,
                "shell parked - this session no longer reads input; press Ctrl-] to leave QEMU",
            );
            con_flush(con);
            let _ = call_words(
                con,
                &[cc::CONSOLE_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0],
            );
            print("[SHELL] parked\n");
            park();
        }
        let _ = con_write(con, PROMPT);
    }
}
