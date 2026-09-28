//! `userland_rt::toolcall` — the door-side half of ASSIST-TOOL v1
//! (Track G.11): the `[[tool:..]]` convention's client executor plus
//! the shared ask-turn driver `shell`/`user-ask` both wire through.
//!
//! A parsed call executes through the calling client's OWN doors —
//! fresh lookup + epoch per call, ordinary D3 paths, CLOSE+revoke on
//! the way out. The tool surface is read-only *by construction*: the
//! only providers this module can reach are the ones the ruling
//! permits (vfs `LS`/`CAT`, registry `LOOKUP`, pm `LIST`/`STATUS`) —
//! no write/create/delete/kill/run op exists here to reach. A refused
//! leg writes its typed refusal INTO the result buffer — the spliced
//! `t\n` turn carries `refused code=<n>` back to the model, never a
//! fabricated success.
//!
//! `assist_turn` is the prompt+pull half the clients shared verbatim:
//! inline PROMPT ≤40B else PROMPT_CHUNK+PROMPT_COMMIT, the TCG
//! settle-then-drain recovery on a lapsed reply, one NEXT pull armed
//! per commit — captured into `emit_buf` AND streamed to `sink`
//! verbatim (the bytes the console shows are the bytes the parser
//! scans).
//!
//! `tool_loop` is the emit→exec→splice→pull cycle: a parsed call
//! executes, its result splices into a `t\n` turn on the same sid,
//! and the model's next pull answers grounded. `Emit` selects the
//! emission source — `Model` (the real pulled text — the live legs),
//! `Once`/`Every` (a scripted/synthetic tag: the test double the
//! machinery legs run on — emit is scripted, everything downstream is
//! the production path).
//!
//! Track G.17 adds the sanctioned WRITE side: `[[tool:run <verb>
//! <args>]]` carries a mutation PROPOSAL — it never executes off the
//! emission. The client's `ConfirmGate` presents the line (the
//! shell's console prints it + the user's literal `y`/`n` keystroke
//! on the bounded `con_read_line`; a client with no user-confirm
//! path — `NoConfirm`, user/ask's console-less spawn — answers
//! `NoPath` → `refused confirm-required`). Only an `Approve` arms
//! the confirmed dispatch — the gate's own `[[tool:confirm:<line>]]`
//! re-enters `parse_emission` (the confirm reply re-parses through
//! the same parser — no second grammar) and `gate.exec_line` runs
//! the line through the client's OWN dispatch (the shell's
//! `dispatch_line` → the same `cmd_*` + `u14_write_gate` +
//! `u14_parent_check` + routed `D3_VFS_*` arms a typed command
//! takes — single mechanism, no parallel impl). A `confirm:` tag
//! parsed off a raw emission refuses `confirm-required` — the wire
//! never authenticates a mutation. `TOOL_RUN_MAX` bounds the
//! proposals per turn; its verdict splices `refused run-bound` and
//! ends the loop like TOOL_BUDGET's.
//!
//! Track G.19's `memsearch` rides the same read-only surface: the
//! `[memory]` inject block evicts whole records under a tight
//! stage by design, and `[[tool:memsearch|<pattern>]]` pulls an
//! evicted `assist_mem_*` memory back on demand — the inject
//! census's own drain plus the read arms' windowed read, literal
//! substring over names and content lines under its own
//! `MEMSEARCH_RESULT_MAX` bound + `+? more`/`no memory match`
//! rows — never a mutation, never the confirm gate.

use libveridian::ipc::ServiceName;
use libveridian::syscalls::{cnode_revoke, print, yield_now};
use veridian_shared::assist_contract as ac;
use veridian_shared::assist_toolcall as tc;
use veridian_shared::d3_contract as d3;
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;
use veridian_shared::spawn_contract as sc;
use veridian_shared::syscall_abi::TelemetryData;

use crate::{
    call_words, d3_pull_bounded, d3_pull_word, lookup_service, print_dec,
    pull_bounded, spawn_pull_word, PullDrain,
};

/// Registry door (frozen service band — same slot every claims-free
/// domain carries).
const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;
/// Bounded retries for the bring-up races (the clients' convention).
const LOOKUP_RETRIES: u32 = 256;
/// Yield spins covering a TCG-paced generate after a lapsed PROMPT —
/// the door is synchronous, so the pull arms only once it returns.
const ASK_SETTLE_SPINS: u32 = 65536;
/// Bound on ERR/lapsed NEXT legs inside one pull drain.
const ASK_STALE_MAX: u32 = 64;
/// The shell's `ask` token bound per generate.
const ASK_MAX_NEW: u64 = 32;

// ── small shared utilities ─────────────────────────────────────────

/// COM1 marker line — `[<tag>] <rest>` one print atom at a time.
fn mark(tag: &str, parts: &[&str]) {
    print("[");
    print(tag);
    print("] ");
    for p in parts {
        print(p);
    }
    print("\n");
}

/// `[<tag>] <key=v>` — the value-carrying marker, one line; the
/// `=` is part of the key text so the marker spells match.
fn mark_n(tag: &str, key: &str, v: u64) {
    print("[");
    print(tag);
    print("] ");
    print(key);
    print_dec(v);
    print("\n");
}

/// A reply word is a typed ERR (v2 `op | code<<32`) or the call
/// sentinels — never a data word by protocol position.
fn is_err_word(w: u64) -> bool {
    w & 0xffff_ffff == ac::ASSIST_OP_ERR || w == u64::MAX || w == u64::MAX - 1
}

/// Decimal append into `buf` at cursor `n` — the print_dec shape.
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
    let take = (buf.len() - n).min(d.len());
    buf[n..n + take].copy_from_slice(&d[..take]);
    n + take
}

/// Byte-slice append — bounded by remaining room.
fn push_str(buf: &mut [u8], n: usize, s: &[u8]) -> usize {
    let take = (buf.len() - n).min(s.len());
    buf[n..n + take].copy_from_slice(&s[..take]);
    n + take
}

/// The `+N more` truncation marker — always lands INSIDE the result
/// budget: trailing rows are dropped to make room and each drop
/// counts into `more`, so the model never reads a truncated listing
/// as complete (m-G3-3). `starts` records each emitted row's start
/// offset so drops reclaim the row's whole span.
fn emit_more_rows(
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    more: &mut u32,
    starts: &[usize; tc::TOOL_ROW_MAX as usize],
) {
    while *more > 0 {
        let mut m = [0u8; 24];
        m[0] = b'+';
        let mut l = push_dec(&mut m, 1, *more as u64);
        l = push_str(&mut m, l, b" more\n");
        if *n + l <= out.len() {
            *n = push_str(out, *n, &m[..l]);
            return;
        }
        // a-wave5-corr / n-WAVE5-1: the counter floor
        // `emit_more_unknowable` carries — no row left to drop
        // means the marker lands bounded by `push_str` itself,
        // never a `u32` underflow into `starts[u32::MAX]`.
        if *rows > 0 {
            *rows -= 1;
            *n = starts[*rows as usize];
            *more += 1;
        } else {
            *n = push_str(out, *n, &m[..l]);
            return;
        }
    }
}

/// The byte-counted variant for `cat` — `more` counts file bytes
/// the window couldn't carry; tail bytes drop one at a time until
/// the marker fits (≤ ~15 bytes, always lands).
fn emit_more_bytes(out: &mut [u8], n: &mut usize, mut more: u64) {
    while more > 0 {
        let mut m = [0u8; 24];
        m[0] = b'+';
        let mut l = push_dec(&mut m, 1, more);
        l = push_str(&mut m, l, b" more\n");
        if *n + l <= out.len() {
            *n = push_str(out, *n, &m[..l]);
            return;
        }
        // a-wave5-corr / n-WAVE5-1: the same floor — at `*n == 0`
        // no tail byte is left to drop, so the marker lands
        // bounded by `push_str` rather than underflowing `usize`.
        if *n > 0 {
            *n -= 1;
            more += 1;
        } else {
            *n = push_str(out, *n, &m[..l]);
            return;
        }
    }
}

// ── the ask turn (prompt + armed pull, captured and streamed) ──────

/// One turn's outcome — `pulled` counts drained wire bytes
/// (8-granular), `captured` the bytes staged into `emit_buf` (≤ buf
/// len — a longer emission streams past the capture bound, honest),
/// `staged` the TOKEN payload (or `pulled` once lapsed-recovered),
/// `refused` the typed ERR code (0 = generated).
pub struct TurnOut {
    pub pulled: u64,
    pub captured: usize,
    pub staged: u64,
    pub lapsed: bool,
    /// U-5: the NEXT drain died on the session's own lapse — a
    /// mid-drain `BAD_SID` (the epoch tag means a stale sid can never
    /// resolve the slot's re-minted twin, so the reply is provably
    /// ours, not armable data) or the stale-window bound. Typed once
    /// by the caller; the same sid is never retried.
    pub drain_lapsed: bool,
    pub refused: u32,
}

/// Send `text` as one turn on `sid` and drain the answer — inline
/// PROMPT when it fits a message, CHUNK+COMMIT past it. Pulled bytes
/// append to `emit_buf` (capture cap `emit_buf.len()`) AND stream to
/// `sink` verbatim — the parse and the user see the same bytes.
/// On a refused/lapsed commit the pull still runs when armed — a
/// `refused != 0` return carries the typed code for the caller's own
/// refusal line.
pub fn assist_turn(
    ep: u64,
    sid: u32,
    text: &[u8],
    emit_buf: &mut [u8],
    sink: &mut dyn FnMut(&[u8]),
) -> TurnOut {
    // G.14 — the turn's PROMPT bytes compose `preamble + [memory] +
    // history + turn` on one tmpfs census epoch. The callers carry
    // no preamble/history sections today (the transcript history is
    // the domain's own — its whole-turn eviction is the "existing
    // eviction" the bound ordering names); the rendered block rides
    // the ordinary PROMPT path as opaque bytes — zero wire change.
    let mut composed = [0u8; ac::ASSIST_MAX_PROMPT_BYTES as usize];
    let clen = inject_compose(&mut composed, &[], &[], text);
    let text = &composed[..clen];
    let mut out = TurnOut {
        pulled: 0,
        captured: 0,
        staged: 0,
        lapsed: false,
        drain_lapsed: false,
        refused: 0,
    };
    let mut armed = false;
    if text.len() <= ac::ASSIST_CHUNK_BYTES as usize {
        let mut w = [0u64; 8];
        w[0] = ac::ASSIST_OP_PROMPT;
        w[1] = sid as u64;
        w[2] = text.len() as u64 | (ASK_MAX_NEW << 32);
        for j in 0..ac::ASSIST_CHUNK_WORDS {
            let mut word = 0u64;
            for k in 0..8usize {
                if let Some(&b) = text.get(j * 8 + k) {
                    word |= (b as u64) << (k * 8);
                }
            }
            if let Some(slot) = w.get_mut(3 + j) {
                *slot = word;
            }
        }
        let reply = call_words(ep, &w);
        let (class, code) = ac::assist_reply_split(reply);
        armed = class == ac::ASSIST_OP_TOKEN;
        if armed {
            out.staged = code as u64;
        } else if reply == u64::MAX || reply == u64::MAX - 1 {
            out.lapsed = true;
        } else {
            out.refused = code;
        }
    } else {
        let mut chunks_ok = true;
        for (off, chunk) in text.chunks(ac::ASSIST_CHUNK_BYTES as usize).enumerate() {
            let mut w = [0u64; 8];
            w[0] = ac::ASSIST_OP_PROMPT_CHUNK;
            w[1] = sid as u64;
            w[2] = (off * ac::ASSIST_CHUNK_BYTES as usize) as u64;
            for j in 0..ac::ASSIST_CHUNK_WORDS {
                let mut word = 0u64;
                for k in 0..8usize {
                    if let Some(&b) = chunk.get(j * 8 + k) {
                        word |= (b as u64) << (k * 8);
                    }
                }
                if let Some(slot) = w.get_mut(3 + j) {
                    *slot = word;
                }
            }
            let reply = call_words(ep, &w);
            let (class, _) = ac::assist_reply_split(reply);
            if class != ac::ASSIST_OP_ACK {
                chunks_ok = false;
                out.refused = ac::assist_reply_split(reply).1;
                break;
            }
        }
        if chunks_ok {
            let mut w = [0u64; 8];
            w[0] = ac::ASSIST_OP_PROMPT_COMMIT;
            w[1] = sid as u64;
            w[2] = text.len() as u64 | (ASK_MAX_NEW << 32);
            let reply = call_words(ep, &w);
            let (class, code) = ac::assist_reply_split(reply);
            armed = class == ac::ASSIST_OP_TOKEN;
            if armed {
                out.staged = code as u64;
            } else if reply == u64::MAX || reply == u64::MAX - 1 {
                out.lapsed = true;
            } else {
                out.refused = code;
            }
        }
    }
    // NEXT pull: staged words until DONE — the TCG settle covers the
    // synchronous door's generate on a lapsed reply; early NEXTs that
    // still land pre-arm take the instant bad-state ERR and retry a
    // bounded few times (the committed workaround, verbatim).
    if armed || out.lapsed {
        if out.lapsed {
            for _ in 0..ASK_SETTLE_SPINS {
                yield_now();
            }
        }
        // DONE-tail rule (contract :102-105): inside the armed
        // length a staged word that happens to equal DONE or an ERR
        // word is data, never a status — the pull is bounded by
        // TOKEN's len and only the terminal reply classifies. A
        // lapsed prompt declared no length — its recovery drain
        // stays sentinel-bound (pre-arm NEXTs still land the
        // instant bad-state ERR — bounded retries, verbatim).
        let bound: u64 = if armed { out.staged } else { u64::MAX };
        let mut stale = 0u32;
        loop {
            let w = call_words(
                ep,
                &[ac::ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0],
            );
            if out.pulled >= bound {
                // Past the armed length this reply is the terminal
                // one — DONE normally; the pull is drained either
                // way.
                break;
            }
            if !armed {
                // U-5: the sid carries its mint epoch — a stale sid
                // never resolves the slot's re-minted twin inside the
                // epoch horizon (2^24 mints per slot, the bounded-wrap
                // bound A-U5-1 records; past the wrap the sid MAY
                // collide), so a BAD_SID on an UNARMED drain is THIS
                // session's lapse, never armable data. a-wave4-corr
                // (m-WAVE4-1): the classify lives INSIDE the `!armed`
                // gate — within an armed pull window every word is
                // payload-opaque verbatim (the DONE-tail rule at
                // contract :102-105), so a staged TOKEN data word
                // like `0x000000040000005c` cannot type a lapse and
                // truncate a live emission. Typed once via
                // `drain_lapsed`; the same sid is never retried.
                if w & 0xffff_ffff == ac::ASSIST_OP_ERR
                    && ac::assist_reply_split(w).1 == ac::ASSIST_ERR_BAD_SID
                {
                    out.drain_lapsed = true;
                    break;
                }
                if w == ac::ASSIST_OP_DONE {
                    break;
                }
                if is_err_word(w) {
                    stale += 1;
                    if stale > ASK_STALE_MAX {
                        // n-U-4: the bound break is no longer silent —
                        // typed via `drain_lapsed` — and the pull arm
                        // does not stay hot on the epoch: one ABORT
                        // lapses it (a dead sid's ABORT is BAD_SID,
                        // never the twin's).
                        out.drain_lapsed = true;
                        let _ = call_words(
                            ep,
                            &[ac::ASSIST_OP_ABORT, sid as u64, 0, 0, 0, 0, 0, 0],
                        );
                        break;
                    }
                    yield_now();
                    continue;
                }
            }
            let b = w.to_le_bytes();
            // a-urt-corr/F-URT-1-4: TOKEN's declared byte len bounds
            // the capture, not just the termination — the last
            // word's ≤7 slack bytes are stage pad, never emission
            // content. Unbounded (lapsed) pulls still take the
            // whole word.
            let take = (bound - out.pulled).min(8) as usize;
            sink(&b[..take]);
            for &byte in &b[..take] {
                if let Some(slot) = emit_buf.get_mut(out.captured) {
                    *slot = byte;
                    out.captured += 1;
                }
            }
            out.pulled += 8;
            stale = 0;
        }
    }
    // A lapsed prompt that never armed reports the door-side length
    // as unknown — the pulled bytes are still the wire's truth.
    if out.lapsed {
        out.staged = out.pulled;
    }
    out
}

// ── the tool executors (read arms + the one bounded write arm) ─────

/// The refusal class a marker line names — the provider's wire code,
/// the absent-provider sentinel, or the write arm's own named bound
/// (`bad-name` / `too-large` / `mem-bound`).
pub enum Refused {
    Code(u64),
    Absent,
    Reason(&'static str),
}

/// The exec outcome — the result-or-refusal text is already in the
/// caller's `out` either way (never fabricated success).
pub enum ExecOut {
    Ok(usize),
    RefusedCode(u64, usize),
    RefusedAbsent(usize),
    RefusedReason(&'static str, usize),
}

impl ExecOut {
    /// Refusal verdict for the caller's marker line.
    pub fn refused(&self) -> Option<Refused> {
        match self {
            ExecOut::Ok(_) => None,
            ExecOut::RefusedCode(c, _) => Some(Refused::Code(*c)),
            ExecOut::RefusedAbsent(_) => Some(Refused::Absent),
            ExecOut::RefusedReason(r, _) => Some(Refused::Reason(*r)),
        }
    }
    /// Bytes staged into the result buffer.
    pub fn len(&self) -> usize {
        match self {
            ExecOut::Ok(n)
            | ExecOut::RefusedCode(_, n)
            | ExecOut::RefusedAbsent(n)
            | ExecOut::RefusedReason(_, n) => *n,
        }
    }
}

/// lookup + HELLO on a D3_VFS provider — `Some(ep)` is a bound epoch.
fn vfs_bind(svc: &str) -> Option<u64> {
    let ep = lookup_service(REG, svc, LOOKUP_RETRIES);
    if ep == u64::MAX {
        return None;
    }
    for _ in 0..LOOKUP_RETRIES {
        if call_words(ep, &[d3::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0]) == d3::D3_OP_ACK {
            crate::d3_epoch_note(ep, svc);
            return Some(ep);
        }
        yield_now();
    }
    crate::d3_epoch_forget(ep);
    let _ = cnode_revoke(ep);
    None
}

/// fd close (optional) + epoch close + door revoke — the sequential
/// requester handoff every tool leg ends with. F-SHELL-1-2: the epoch
/// close is refused (marked) while `ep`'s provider is run-held — a
/// `$(...)`/tool leg inside a `source` run can't tear down the run's
/// shared session; the fd close still lands.
fn vfs_release(ep: u64, fd: Option<u64>) {
    if let Some(fd) = fd {
        let _ = call_words(ep, &[d3::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
    }
    if crate::d3_ep_provider_held(ep) {
        crate::d3_held_close_mark();
    } else {
        let _ = call_words(ep, &[d3::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    }
    crate::d3_epoch_forget(ep);
    let _ = cnode_revoke(ep);
}

/// Is a D3 reply a typed ERR?
fn fs_is_err(w: u64) -> bool {
    w & 0xffff_ffff == d3::D3_OP_ERR || w == u64::MAX || w == u64::MAX - 1
}

/// The typed refusal text for a sentinel-class word inside an armed
/// pull window (A-G1-1): `refused wire-ambiguity` — there is no
/// provider code; the wire itself couldn't tell data from terminator.
/// The `ExecOut::RefusedCode(0, ..)` marker reads `code=0` — out of
/// the providers' 1..=12 band, meaning wire-level.
fn push_refuse_ambiguity(out: &mut [u8], n: usize) -> usize {
    push_str(out, n, b"refused wire-ambiguity")
}

/// `ls` on one bound provider: LS → NEXT pulls of 6-word dirent rows
/// `[name0..3, byte_len, type]` → `name bytes type\n` lines into
/// `out`, bounded by `TOOL_ROW_MAX` and the result buffer. The pull
/// always drains to DONE even once `out` fills (the honest cursor
/// shape — a mid-pull bail leaves the pull armed).
fn ls_rows(
    ep: u64,
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    more: &mut u32,
    starts: &mut [usize; tc::TOOL_ROW_MAX as usize],
    ambiguous: &mut bool,
) -> Result<(), u64> {
    let r = call_words(ep, &[d3::D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != d3::D3_OP_CHUNK {
        // a-d3-corr/F-D3-A-6: `err_code` only decodes an actual ERR
        // reply — a lapse or garbage answer folds to the typed IO
        // fault instead of a fabricated code.
        return Err(if d3::d3_vfs_err_reply(r) {
            d3::d3_vfs_err_code(r)
        } else {
            d3::D3_VFS_ERR_IO
        });
    }
    let mut row = [0u64; d3::D3_VFS_DIRENT_WORDS];
    // A-G1-1: the LS armed length is never told — every row-boundary
    // terminator is ambiguous (end-of-window or a sentinel-shaped
    // dirent word), recorded as the `+? more` bound; a sentinel
    // INSIDE a row can't be a real terminator (armed windows are
    // 6-word multiples), so a mid-row sentinel is a proven
    // collision — `Err(0)` carries the wire-level refusal class.
    let drain = pull_bounded(
        || call_words(ep, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        usize::MAX,
        d3_pull_word,
        |i, w| {
            let j = i % d3::D3_VFS_DIRENT_WORDS;
            row[j] = w;
            if j == d3::D3_VFS_DIRENT_WORDS - 1 {
                if *rows < tc::TOOL_ROW_MAX {
                    starts[*rows as usize] = *n;
                    *rows += 1;
                    let mut nameb = [0u8; 32];
                    for j in 0..4 {
                        if let Some(w) = row.get(j) {
                            nameb[j * 8..j * 8 + 8].copy_from_slice(&w.to_le_bytes());
                        }
                    }
                    let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
                    *n = push_str(out, *n, &nameb[..nlen]);
                    *n = push_str(out, *n, b" ");
                    *n = push_dec(out, *n, row[4]);
                    *n = push_str(out, *n, b" ");
                    *n = push_dec(out, *n, row[5]);
                    *n = push_str(out, *n, b"\n");
                } else {
                    // Past the row bound — the pull still drains the
                    // cursor honestly, and the suppression counts so
                    // the `+N more` marker names it (m-G3-3).
                    *more += 1;
                }
            }
        },
    );
    match drain {
        // Boundary terminator — the undeliverable tail is unknowable.
        PullDrain::Ambiguous { got, .. } if got % d3::D3_VFS_DIRENT_WORDS == 0 => {
            *ambiguous = true;
            Ok(())
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => Err(0),
        PullDrain::Lapsed { .. } => Ok(()),
        PullDrain::Done { .. } => Ok(()),
    }
}

/// `cat <ns:name>` — OPEN + one READ_BULK pull into `out` (the whole
/// tool window fits a single bulk request; the fall-back chunked leg
/// isn't needed on the v2 providers the fabric serves).
fn exec_cat(path: &str, out: &mut [u8]) -> ExecOut {
    let (svc, name) = tc::resolve_ns(path);
    let mut n = 0usize;
    if name.len() > 32 || name.is_empty() {
        n += tc::push_refusal_code(&mut out[n..], 1); // malformed
        return ExecOut::RefusedCode(1, n);
    }
    let Some(ep) = vfs_bind(svc) else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    let mut w = [0u64; 8];
    w[0] = d3::D3_VFS_OPEN;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fs_is_err(fd) {
        // a-d3-corr/F-D3-A-6: `err_code` only on an actual ERR reply —
        // a lapsed/garbage answer is the typed IO fault class.
        let code = if d3::d3_vfs_err_reply(fd) {
            d3::d3_vfs_err_code(fd)
        } else {
            d3::D3_VFS_ERR_IO
        };
        vfs_release(ep, None);
        n += tc::push_refusal_code(&mut out[n..], code);
        return ExecOut::RefusedCode(code, n);
    }
    // A-G1-1: the armed length is learned out-of-band — SEEK_END
    // declares the file's len, the pull bounds by it, and only the
    // post-window reply classifies: a sentinel inside the window is
    // `refused wire-ambiguity`, never a silent hole. A provider that
    // can't SEEK keeps the can't-know path — `+N more` (the audit's
    // own self-heal) is the recorded bound.
    let flen = {
        let mut w2 = [0u64; 8];
        w2[0] = d3::D3_VFS_SEEK;
        w2[1] = fd;
        w2[2] = d3::D3_VFS_SEEK_END;
        let r2 = call_words(ep, &w2);
        if !fs_is_err(r2) && r2 & 0xffff_ffff == d3::D3_OP_ACK {
            Some(d3::d3_vfs_val_payload(r2))
        } else {
            None
        }
    };
    let mut more = 0u64;
    if let Some(flen) = flen {
        // Rewind — SEEK_END left the cursor at append position.
        let mut w3 = [0u64; 8];
        w3[0] = d3::D3_VFS_SEEK;
        w3[1] = fd;
        w3[2] = d3::D3_VFS_SEEK_SET;
        let r3 = call_words(ep, &w3);
        if fs_is_err(r3) || r3 & 0xffff_ffff != d3::D3_OP_ACK {
            let code = if d3::d3_vfs_err_reply(r3) {
                d3::d3_vfs_err_code(r3)
            } else {
                d3::D3_VFS_ERR_IO
            };
            vfs_release(ep, Some(fd));
            n += tc::push_refusal_code(&mut out[n..], code);
            return ExecOut::RefusedCode(code, n);
        }
        let r = call_words(
            ep,
            &[d3::D3_VFS_READ_BULK, fd, out.len() as u64, 0, 0, 0, 0, 0],
        );
        if r != d3::D3_OP_CHUNK {
            // a-d3-corr/F-D3-A-6: `err_code` only on an actual ERR
            // reply — a lapse/garbage answer is the IO fault class.
            let code = if d3::d3_vfs_err_reply(r) {
                d3::d3_vfs_err_code(r)
            } else {
                d3::D3_VFS_ERR_IO
            };
            vfs_release(ep, Some(fd));
            n += tc::push_refusal_code(&mut out[n..], code);
            return ExecOut::RefusedCode(code, n);
        }
        let armed = flen.min(out.len() as u64) as usize;
        match d3_pull_bounded(ep, armed.div_ceil(8), out) {
            PullDrain::Done { tail, .. } if tail == d3::D3_OP_DONE => {
                n = armed.min(out.len());
                more = flen - armed as u64;
            }
            PullDrain::Done { tail, .. } => {
                // The window delivered but the terminator was a
                // refusal, not DONE — typed. a-d3-corr/F-D3-A-6:
                // `err_code` only on an actual ERR-class word.
                let code = if d3::d3_vfs_err_reply(tail) {
                    d3::d3_vfs_err_code(tail)
                } else {
                    d3::D3_VFS_ERR_IO
                };
                vfs_release(ep, Some(fd));
                n += tc::push_refusal_code(&mut out[n..], code);
                return ExecOut::RefusedCode(code, n);
            }
            PullDrain::Lapsed { got } => {
                // Transport fault after a partial window — the
                // landed bytes are honest, `more` names the rest.
                n = (got * 8).min(out.len());
                more = flen.saturating_sub(n as u64);
            }
            PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
                vfs_release(ep, Some(fd));
                n = push_refuse_ambiguity(out, n);
                return ExecOut::RefusedCode(0, n);
            }
        }
    } else {
        let r = call_words(
            ep,
            &[d3::D3_VFS_READ_BULK, fd, out.len() as u64, 0, 0, 0, 0, 0],
        );
        if r != d3::D3_OP_CHUNK {
            // a-d3-corr/F-D3-A-6: `err_code` only on an actual ERR
            // reply — a lapse/garbage answer is the IO fault class.
            let code = if d3::d3_vfs_err_reply(r) {
                d3::d3_vfs_err_code(r)
            } else {
                d3::D3_VFS_ERR_IO
            };
            vfs_release(ep, Some(fd));
            n += tc::push_refusal_code(&mut out[n..], code);
            return ExecOut::RefusedCode(code, n);
        }
        let got = match d3_pull_bounded(ep, usize::MAX, out) {
            PullDrain::Ambiguous { got, .. }
            | PullDrain::Done { got, .. }
            | PullDrain::Overrun { got, .. }
            | PullDrain::Lapsed { got } => got,
        };
        n = (got * 8).min(out.len());
        // `more` = the file bytes the result window couldn't carry —
        // SEEK-END names the remainder exactly and the `+N more`
        // marker lands inside the budget (m-G3-3); a SEEK failure
        // leaves `more=0` — the content printed IS the complete pull.
        let mut w2 = [0u64; 8];
        w2[0] = d3::D3_VFS_SEEK;
        w2[1] = fd;
        w2[2] = d3::D3_VFS_SEEK_END;
        let r2 = call_words(ep, &w2);
        if !fs_is_err(r2) && r2 & 0xffff_ffff == d3::D3_OP_ACK {
            more = d3::d3_vfs_val_payload(r2).saturating_sub(n as u64);
        }
    }
    vfs_release(ep, Some(fd));
    emit_more_bytes(out, &mut n, more);
    ExecOut::Ok(n)
}

/// `ls` — the LS pull on the selected provider(s); `Both` prints a
/// `ns:` header per provider so the two roots never blend.
fn exec_ls(sel: tc::NsSel, out: &mut [u8]) -> ExecOut {
    let svcs: &[(&str, &[u8])] = match sel {
        tc::NsSel::Both => &[("vfs", b"vfs"), ("tmpfs", b"tmpfs")],
        tc::NsSel::Vfs => &[("vfs", b"vfs")],
        tc::NsSel::Tmpfs => &[("tmpfs", b"tmpfs")],
    };
    let mut n = 0usize;
    let mut rows = 0u32;
    let mut more = 0u32;
    let mut ambiguous = false;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    for (svc, tag) in svcs {
        let Some(ep) = vfs_bind(svc) else {
            n += tc::push_refusal_absent(&mut out[n..]);
            return ExecOut::RefusedAbsent(n);
        };
        if svcs.len() > 1 {
            n = push_str(out, n, tag);
            n = push_str(out, n, b":\n");
        }
        let res = ls_rows(
            ep, out, &mut n, &mut rows, &mut more, &mut starts, &mut ambiguous,
        );
        vfs_release(ep, None);
        if let Err(code) = res {
            if code == 0 {
                n = push_refuse_ambiguity(out, n);
            } else {
                n += tc::push_refusal_code(&mut out[n..], code);
            }
            return ExecOut::RefusedCode(code, n);
        }
    }
    emit_more_rows(out, &mut n, &mut rows, &mut more, &starts);
    if ambiguous {
        // A-G1-1: the listing's tail is unknowable on this wire —
        // `+? more` records the documented ambiguity as a bound,
        // inside the result budget like the `+N more` marker.
        let marker = b"+? more\n";
        while n + marker.len() > out.len() && rows > 0 {
            rows -= 1;
            n = starts[rows as usize];
        }
        n = push_str(out, n, marker);
    }
    ExecOut::Ok(n)
}

/// `lookup <name>` — a registry probe; `registered`/`absent`, the
/// deposited door cap revoked immediately (bounded child CSpace).
fn exec_lookup(name: &str, out: &mut [u8]) -> ExecOut {
    let slot = lookup_service(REG, name, 1);
    let mut n = 0usize;
    if slot == u64::MAX {
        n = push_str(out, n, b"absent\n");
    } else {
        let _ = cnode_revoke(slot);
        n = push_str(out, n, b"registered\n");
    }
    ExecOut::Ok(n)
}

/// pm epoch bind — LIST/STATUS are open to every caller class (the
/// M-U2-3 gate only fences RUN/KILL/BUDGET — the tool layer keeps
/// itself further inside that fence: it never names those ops).
fn pm_bind() -> Option<u64> {
    let ep = lookup_service(REG, "pm", LOOKUP_RETRIES);
    if ep == u64::MAX {
        return None;
    }
    for _ in 0..LOOKUP_RETRIES {
        let reply = call_words(
            ep,
            &[
                sc::SPAWN_OP_HELLO,
                (sc::SPAWN_VERSION_MIN as u64) | ((sc::SPAWN_VERSION_MAX as u64) << 32),
                0,
                0,
                0,
                0,
                0,
                0,
            ],
        );
        let (class, _) = sc::spawn_reply_split(reply);
        if class == sc::SPAWN_OP_ACK {
            return Some(ep);
        }
        yield_now();
    }
    let _ = cnode_revoke(ep);
    None
}

fn pm_release(ep: u64) {
    let _ = call_words(ep, &[sc::SPAWN_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
    let _ = cnode_revoke(ep);
}

/// One pm `[pid, state, name0..3]` row → `pid N state name\n`.
fn pm_row_line(row: &[u64; 6], out: &mut [u8], n: usize) -> usize {
    let mut nameb = [0u8; 32];
    for j in 0..4 {
        nameb[j * 8..j * 8 + 8].copy_from_slice(&row[2 + j].to_le_bytes());
    }
    let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
    // ADR-0013: the row's second word packs `state | code<<32` —
    // the class is the low half, the kernel-carried code the high.
    let state = row[1] & 0xFFFF_FFFF;
    let code = row[1] >> 32;
    let mut n = push_str(out, n, b"pid ");
    n = push_dec(out, n, row[0]);
    n = push_str(
        out,
        n,
        if state == sc::SPAWN_STATE_LIVE {
            b" live "
        } else if state == sc::SPAWN_STATE_EXITED {
            b" exit "
        } else if state == sc::SPAWN_STATE_KILLED {
            b" kill "
        } else if state == sc::SPAWN_STATE_FAULTED {
            b" fault "
        } else {
            b" ? "
        },
    );
    n = push_str(out, n, &nameb[..nlen]);
    if code != 0 {
        n = push_str(out, n, b" code=");
        n = push_dec(out, n, code);
    }
    push_str(out, n, b"\n")
}

/// `ps` — the pm LIST pull of proc rows.
fn exec_ps(out: &mut [u8]) -> ExecOut {
    let mut n = 0usize;
    let Some(ep) = pm_bind() else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    let reply = call_words(ep, &[sc::SPAWN_OP_LIST, 0, 0, 0, 0, 0, 0, 0]);
    let (class, count) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        pm_release(ep);
        n += tc::push_refusal_code(&mut out[n..], count as u64);
        return ExecOut::RefusedCode(count as u64, n);
    }
    let total = (count as u64) * sc::SPAWN_ROW_WORDS as u64;
    let mut row = [0u64; 6];
    let mut rows = 0u32;
    let mut more = 0u32;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    // A-G1-1: LIST's `count` declares the armed window exactly —
    // `want` words, only the post-window reply classifies; a sentinel
    // inside is `refused wire-ambiguity`, never a silent hole.
    let drain = pull_bounded(
        || call_words(ep, &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        total as usize,
        spawn_pull_word,
        |i, w| {
            let j = i % sc::SPAWN_ROW_WORDS;
            row[j] = w;
            if j == sc::SPAWN_ROW_WORDS - 1 {
                if rows < tc::TOOL_ROW_MAX {
                    starts[rows as usize] = n;
                    rows += 1;
                    n = pm_row_line(&row, out, n);
                } else {
                    more += 1;
                }
            }
        },
    );
    match drain {
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            pm_release(ep);
            n = push_refuse_ambiguity(out, n);
            return ExecOut::RefusedCode(0, n);
        }
        PullDrain::Done { .. } | PullDrain::Lapsed { .. } => {}
    }
    pm_release(ep);
    emit_more_rows(out, &mut n, &mut rows, &mut more, &starts);
    ExecOut::Ok(n)
}

/// `status <pid>` — the pm STATUS one-row pull.
fn exec_status(pid: u64, out: &mut [u8]) -> ExecOut {
    let mut n = 0usize;
    let Some(ep) = pm_bind() else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    let reply = call_words(ep, &[sc::SPAWN_OP_STATUS, pid, 0, 0, 0, 0, 0, 0]);
    let (class, payload) = sc::spawn_reply_split(reply);
    if class != sc::SPAWN_OP_ACK {
        pm_release(ep);
        n += tc::push_refusal_code(&mut out[n..], payload as u64);
        return ExecOut::RefusedCode(payload as u64, n);
    }
    let mut row = [0u64; sc::SPAWN_ROW_WORDS];
    // A-G1-1: STATUS arms exactly one row — `want` = SPAWN_ROW_WORDS;
    // a sentinel inside is `refused wire-ambiguity`, never silent.
    let drain = pull_bounded(
        || call_words(ep, &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        sc::SPAWN_ROW_WORDS,
        spawn_pull_word,
        |i, w| {
            if let Some(slot) = row.get_mut(i) {
                *slot = w;
            }
        },
    );
    match drain {
        PullDrain::Done { .. } => {
            n = pm_row_line(&row, out, n);
            pm_release(ep);
            ExecOut::Ok(n)
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            pm_release(ep);
            n = push_refuse_ambiguity(out, n);
            ExecOut::RefusedCode(0, n)
        }
        // A lapsed pull leaves nothing renderable — the empty
        // result stands as before.
        PullDrain::Lapsed { .. } => {
            pm_release(ep);
            ExecOut::Ok(n)
        }
    }
}

/// `assist_mem_*` census on one bound tmpfs epoch: LS dirents are
/// pulled bounded, counting names under `TOOL_WRITE_PREFIX`,
/// answering whether `name` already owns a slot, and copying up to
/// `names.len()` mem dirents' raw name words for the caller's own
/// follow-on ops (the inject leg's per-file pulls — census order is
/// the dirent's own slot order, so the collected names read
/// oldest-first). Returns `(mem, exists, filled)`. Runs BEFORE the
/// create leg inside the same epoch — the epoch binds this session,
/// The write arm's mem census — `mem_drain` without name collection
/// (the G.12 census answer: count + exists). Same ONE bounded drain;
/// declared ahead so the census→drain text stays contiguous.
fn mem_census(ep: u64, name: &str) -> Result<(u64, bool), u64> {
    mem_drain(ep, name, &mut []).map(|(mem, exists, _)| (mem, exists))
}

/// not the file table, so the hold orders only this caller's own
/// LS→CREATE legs; a foreign bound session's CREATE can still slip
/// between the census snapshot and ours. The provider's typed
/// `too-many-files` ERR is the real last bound, not the hold (m-G4-1).
fn mem_drain(
    ep: u64,
    name: &str,
    names: &mut [[u64; 4]],
) -> Result<(u64, bool, usize), u64> {
    let r = call_words(ep, &[d3::D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != d3::D3_OP_CHUNK {
        // a-d3-corr/F-D3-A-6: `err_code` only on an actual ERR reply.
        return Err(if d3::d3_vfs_err_reply(r) {
            d3::d3_vfs_err_code(r)
        } else {
            d3::D3_VFS_ERR_IO
        });
    }
    let mut row = [0u64; d3::D3_VFS_DIRENT_WORDS];
    let mut mem = 0u64;
    let mut exists = false;
    let mut filled = 0usize;
    // M-G4-1: the `usize::MAX` can't-know arm, same shape as
    // `ls_rows` — the LS armed length is never told, so every
    // terminator is ambiguous by position. A DONE at a row boundary
    // is the can't-know close (a sentinel-shaped dirent word0 — a
    // file named `5` — reads identically on this wire, so the
    // landed count stands with `too-many-files` as the last bound);
    // a sentinel INSIDE a row can't be a real terminator (armed
    // windows are 6-word multiples) — a proven collision, refused
    // typed. A truncated count is never an `Ok`: sentinel-shaped
    // dirent words (a 53/55-byte file's own row, mid-window), a
    // lapsed pull, and a mid-stream ERR all refuse, so the
    // MEM_FILES_MAX gate can't read a silent undercount.
    let drain = pull_bounded(
        || call_words(ep, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        usize::MAX,
        d3_pull_word,
        |i, w| {
            let j = i % d3::D3_VFS_DIRENT_WORDS;
            row[j] = w;
            if j == d3::D3_VFS_DIRENT_WORDS - 1 {
                let mut nameb = [0u8; 32];
                for j in 0..4 {
                    if let Some(w) = row.get(j) {
                        nameb[j * 8..j * 8 + 8].copy_from_slice(&w.to_le_bytes());
                    }
                }
                let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
                let nstr = core::str::from_utf8(&nameb[..nlen]).unwrap_or("");
                if nstr == name {
                    exists = true;
                }
                if nstr.starts_with(tc::TOOL_WRITE_PREFIX) {
                    mem += 1;
                    if let Some(slot) = names.get_mut(filled) {
                        slot.copy_from_slice(&row[..4]);
                        filled += 1;
                    }
                }
            }
        },
    );
    match drain {
        // Boundary DONE — the can't-know terminator (the `+? more`
        // class; the census surfaces no row text to mark it): a real
        // DONE and a sentinel-shaped dirent word0 read identically,
        // so the delivered count stands.
        PullDrain::Ambiguous { got, word }
            if got % d3::D3_VFS_DIRENT_WORDS == 0 && word == d3::D3_OP_DONE =>
        {
            Ok((mem, exists, filled))
        }
        // Every other sentinel — mid-row (proven collision) or
        // ERR-class at a boundary — refuses typed: a real ERR
        // surfaces its code, sentinel-shaped data lands `code=0`
        // (the wire-level refusal class, out of the 1..=12 band).
        PullDrain::Ambiguous { word, .. } => Err(if d3::d3_vfs_is_err(word) {
            d3::d3_vfs_err_code(word)
        } else {
            0
        }),
        PullDrain::Overrun { .. } | PullDrain::Lapsed { .. } => Err(0),
        PullDrain::Done { .. } => Ok((mem, exists, filled)),
    }
}

/// The inject census's name bound — tmpfs's own file bound caps the
/// `assist_mem_*` dirents any epoch can deliver.
const MEM_NAMES_MAX: usize = 8;
/// The inject line scratch — one rendered line is `slug + ": " +
/// MEM_INJECT_FILE_MAX + "+? more"` (~215B), times the dirent bound.
const MEM_SCRATCH_MAX: usize = MEM_NAMES_MAX * 224;

/// G.14 — collect + render the `[memory]` inject lines on ONE bound
/// tmpfs epoch: `mem_drain` runs the single LS pull, then each
/// collected dirent opens on its own raw name words and pulls its
/// text through a SEEK_END-armed window bounded to
/// `MEM_INJECT_FILE_MAX` (`+? more` when the file outgrows the cap —
/// the slice is honest about what it didn't carry). Lines render
/// into `scratch` census-order (oldest-first); `offs`/`lens` index
/// them for the composer. A census-leg refusal aborts the whole
/// leg (`[MEM] MEM_FAIL census=<code>`); a per-file fault skips
/// just that file (`[MEM] MEM_SKIP code=<n>`). Returns the line
/// count — the compose itself is never refused.
fn mem_collect(
    scratch: &mut [u8],
    offs: &mut [usize; MEM_NAMES_MAX],
    lens: &mut [usize; MEM_NAMES_MAX],
) -> usize {
    // The resolved-svc bind — the same surface the read ops take
    // (the literal `"tmpfs"` call site stays exec_write's alone).
    let svc = "tmpfs";
    let Some(ep) = vfs_bind(svc) else {
        mark("MEM", &["MEM_FAIL census=absent"]);
        return 0;
    };
    let mut names = [[0u64; 4]; MEM_NAMES_MAX];
    let found = match mem_drain(ep, "", &mut names) {
        Ok((_, _, got)) => got,
        Err(code) => {
            vfs_release(ep, None);
            print("[MEM] MEM_FAIL census=");
            print_dec(code);
            print("\n");
            return 0;
        }
    };
    let mut n = 0usize;
    let mut cur = 0usize;
    for name in names.iter().take(found) {
        // OPEN on the dirent's own name words — no re-encode.
        let mut w = [0u64; 8];
        w[0] = d3::D3_VFS_OPEN;
        w[1..5].copy_from_slice(name);
        let fd = call_words(ep, &w);
        if fs_is_err(fd) {
            print("[MEM] MEM_SKIP code=");
            // a-urt-corr/A-URT-1-9: the marker log takes the file's
            // own err_code_or_io — F-3's class, never a raw MAX.
            print_dec(err_code_or_io(fd));
            print("\n");
            continue;
        }
        // SEEK_END answers the file's length out-of-band — the
        // pull's armed window; the text cap binds it further. The
        // cursor lands at append position, so rewind before the read.
        w[0] = d3::D3_VFS_SEEK;
        w[1] = fd;
        w[2] = d3::D3_VFS_SEEK_END;
        w[3] = 0;
        let r2 = call_words(ep, &w);
        let flen = if !fs_is_err(r2) && r2 & 0xffff_ffff == d3::D3_OP_ACK {
            d3::d3_vfs_val_payload(r2)
        } else {
            print("[MEM] MEM_SKIP code=");
            // a-urt-corr/A-URT-1-9: `err_code` only on an actual
            // ERR reply — a lapse/garbage answer prints the IO
            // fault.
            print_dec(err_code_or_io(r2));
            print("\n");
            let _ = call_words(ep, &[d3::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            continue;
        };
        w[2] = d3::D3_VFS_SEEK_SET;
        w[3] = 0;
        let r3 = call_words(ep, &w);
        if fs_is_err(r3) || r3 & 0xffff_ffff != d3::D3_OP_ACK {
            print("[MEM] MEM_SKIP code=");
            // a-urt-corr/A-URT-1-9: `err_code` only on an actual
            // ERR reply — a lapse/garbage answer prints the IO
            // fault.
            print_dec(err_code_or_io(r3));
            print("\n");
            let _ = call_words(ep, &[d3::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            continue;
        }
        let cap = (flen as usize).min(tc::MEM_INJECT_FILE_MAX);
        // READ_BULK arms the window; the pull is word-granular like
        // the chunked path (the tail word's pad bytes never count —
        // the slice's used bytes are `min(got*8, cap)`).
        w[0] = d3::D3_VFS_READ_BULK;
        w[1] = fd;
        w[2] = cap as u64;
        let reply = call_words(ep, &w);
        if reply != d3::D3_OP_CHUNK {
            print("[MEM] MEM_SKIP code=");
            // a-d3-corr/F-D3-A-6 + a-urt-corr/A-URT-1-9: `err_code`
            // only on an actual ERR reply — a lapse/garbage answer
            // prints the IO fault.
            print_dec(err_code_or_io(reply));
            print("\n");
            let _ = call_words(ep, &[d3::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
            continue;
        }
        let mut text = [0u8; tc::MEM_INJECT_FILE_MAX + 8];
        let mut skip = false;
        let mut lapsed = false;
        let tlen = match d3_pull_bounded(ep, cap.div_ceil(8), &mut text)
        {
            PullDrain::Done { got, tail } if tail == d3::D3_OP_DONE => {
                (got * 8).min(cap)
            }
            PullDrain::Done { tail, .. } => {
                // The window delivered but the terminator was a
                // refusal, not DONE — typed.
                print("[MEM] MEM_SKIP code=");
                // a-urt-corr/A-URT-1-9: `err_code` only on an
                // actual ERR terminator — a lapse/garbage word
                // prints the IO fault.
                print_dec(err_code_or_io(tail));
                print("\n");
                skip = true;
                0
            }
            PullDrain::Lapsed { got } => {
                // Transport fault after a partial window — the
                // landed bytes are honest, the `+? more` mark names
                // the unknowable remainder.
                lapsed = true;
                (got * 8).min(cap)
            }
            PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
                print("[MEM] MEM_SKIP code=wire-ambiguity\n");
                skip = true;
                0
            }
        };
        let _ = call_words(ep, &[d3::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0]);
        if skip {
            continue;
        }
        // The slice's name — strip `assist_mem_` for the line.
        let mut nameb = [0u8; 32];
        for (i, word) in name.iter().enumerate() {
            nameb[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
        }
        let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
        let slug = if nameb[..nlen].starts_with(tc::TOOL_WRITE_PREFIX.as_bytes())
        {
            &nameb[tc::TOOL_WRITE_PREFIX.len()..nlen]
        } else {
            &nameb[..nlen]
        };
        offs[n] = cur;
        cur += tc::push_mem_line(
            &mut scratch[cur..],
            0,
            slug,
            &text[..tlen],
            flen > tlen as u64 || lapsed,
        );
        lens[n] = cur - offs[n];
        n += 1;
    }
    vfs_release(ep, None);
    n
}

/// G.14 — compose `preamble + [memory] + history + turn` into `out`:
/// `mem_collect` renders the inject lines on one census epoch, then
/// `tc::compose_prompt` applies the bounds (`MEM_INJECT_TOTAL_MAX`,
/// the prompt cap) with the lane's eviction ordering — history
/// pays first, memory drops oldest-first after. Markers:
/// `[MEM] mem_inject=<0|1> inject_bytes=<n>` and, only when the
/// bound actually evicted, `[MEM] MEM_INJECT_EVICT files=<d>
/// hist=<h>` — the absence of a block is `mem_inject=0`, never
/// silently. Returns the composed length.
fn inject_compose(
    out: &mut [u8],
    preamble: &[u8],
    history: &[u8],
    turn: &[u8],
) -> usize {
    let mut scratch = [0u8; MEM_SCRATCH_MAX];
    let mut offs = [0usize; MEM_NAMES_MAX];
    let mut lens = [0usize; MEM_NAMES_MAX];
    let n = mem_collect(&mut scratch, &mut offs, &mut lens);
    let mut lines: [&[u8]; MEM_NAMES_MAX] = [&[]; MEM_NAMES_MAX];
    for (i, line) in lines.iter_mut().enumerate().take(n) {
        *line = &scratch[offs[i]..offs[i] + lens[i]];
    }
    let comp =
        tc::compose_prompt(out, preamble, history, turn, &lines[..n]);
    print("[MEM] mem_inject=");
    print_dec(if comp.block_len > 0 { 1 } else { 0 });
    print(" inject_bytes=");
    print_dec(comp.block_len as u64);
    print("\n");
    if comp.mem_dropped > 0 || comp.hist_dropped > 0 {
        print("[MEM] MEM_INJECT_EVICT files=");
        print_dec(comp.mem_dropped as u64);
        print(" hist=");
        print_dec(comp.hist_dropped as u64);
        print("\n");
    }
    comp.len
}

/// `write|<name>|<text>` — the alphabet's one write arm (G.12). The
/// caller's own tmpfs door carries D3_VFS_CREATE + D3_VFS_WRITE —
/// the same surface the shell `write` command uses; nothing reaches
/// the assistant domain (R-AI-4) and no new kernel surface exists.
/// Every bound refuses typed INTO the result: `refused bad-name`
/// (the name grammar is the arm's whole fence), `refused too-large`,
/// `refused mem-bound`, `refused absent`, `refused code=<n>`.
fn exec_write(name: &str, text: &str, out: &mut [u8]) -> ExecOut {
    let mut n = 0usize;
    if !tc::mem_name_ok(name) {
        n += push_str(out, n, tc::TOOL_REFUSED_BAD_NAME);
        return ExecOut::RefusedReason("bad-name", n);
    }
    if text.len() > tc::TOOL_WRITE_TEXT_MAX {
        n += push_str(out, n, tc::TOOL_REFUSED_TOO_LARGE);
        return ExecOut::RefusedReason("too-large", n);
    }
    let Some(ep) = vfs_bind("tmpfs") else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    // Census before create, same epoch: re-writing an existing
    // `assist_mem_<slug>` overwrites its own slot (never a new file);
    // a NEW name past MEM_FILES_MAX is the namespace's typed bound.
    let (mem, exists) = match mem_census(ep, name) {
        Ok(v) => v,
        Err(code) => {
            vfs_release(ep, None);
            if code == 0 {
                n = push_refuse_ambiguity(out, n);
            } else {
                n += tc::push_refusal_code(&mut out[n..], code);
            }
            return ExecOut::RefusedCode(code, n);
        }
    };
    if !exists && mem >= tc::MEM_FILES_MAX {
        vfs_release(ep, None);
        n += push_str(out, n, tc::TOOL_REFUSED_MEM_BOUND);
        return ExecOut::RefusedReason("mem-bound", n);
    }
    // CREATE truncates the named file in place or takes a free slot —
    // the provider's own `too-many-files` ERR stays the typed refusal
    // if the shared tmpfs bound ever binds ahead of ours.
    let mut w = [0u64; 8];
    w[0] = d3::D3_VFS_CREATE;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fs_is_err(fd) {
        // a-d3-corr/F-D3-A-6: `err_code` only on an actual ERR reply —
        // a lapsed/garbage answer is the typed IO fault class.
        let code = if d3::d3_vfs_err_reply(fd) {
            d3::d3_vfs_err_code(fd)
        } else {
            d3::D3_VFS_ERR_IO
        };
        vfs_release(ep, None);
        n += tc::push_refusal_code(&mut out[n..], code);
        return ExecOut::RefusedCode(code, n);
    }
    // WRITE in ≤D3_VFS_WRITE_BYTES ops at the handle's cursor — the
    // data words are packed bytewise (the crate denies unsafe).
    let text = text.as_bytes();
    let mut off = 0usize;
    while off < text.len() {
        let take = (text.len() - off).min(d3::D3_VFS_WRITE_BYTES);
        let mut w = [0u64; 8];
        w[0] = d3::D3_VFS_WRITE;
        w[1] = fd;
        w[2] = take as u64;
        for j in 0..d3::D3_VFS_WRITE_DATA_WORDS {
            let mut wb = [0u8; 8];
            for (k, byte) in wb.iter_mut().enumerate() {
                if let Some(b) = text.get(off + j * 8 + k) {
                    *byte = *b;
                }
            }
            w[3 + j] = u64::from_le_bytes(wb);
        }
        let r = call_words(ep, &w);
        if fs_is_err(r) {
            // a-urt-corr/F-URT-1-3: `err_code` only on an actual ERR
            // reply — a lapsed WRITE answer is the typed IO fault,
            // never `code=4294967295` spliced out-of-band.
            let code = err_code_or_io(r);
            vfs_release(ep, Some(fd));
            n += tc::push_refusal_code(&mut out[n..], code);
            return ExecOut::RefusedCode(code, n);
        }
        off += take;
    }
    vfs_release(ep, Some(fd));
    n = push_str(out, n, b"ok ");
    n = push_dec(out, n, text.len() as u64);
    ExecOut::Ok(n)
}

// ── G.15 — the second observation wave ───────────────────────────
//
// Every verb below is a read arm: the same bind → drain → release
// shape on the caller's own doors, the same armed-length pull
// discipline (A-G1-1), and the same typed-refusal text. The
// alphabet's only mutating surface stays `write`'s.

/// A reply word's typed code, or the IO fault class when the word
/// isn't a decodable ERR (a-d3-corr/F-D3-A-6 — `err_code` decodes
/// only on an actual ERR reply).
fn err_code_or_io(w: u64) -> u64 {
    if d3::d3_vfs_err_reply(w) {
        d3::d3_vfs_err_code(w)
    } else {
        d3::D3_VFS_ERR_IO
    }
}

/// The wave-2 refusal funnel — code 0 is the wire-level class
/// (`refused wire-ambiguity`), anything else the provider's typed
/// code. One shared site keeps the ambiguity vocabulary verbatim.
fn push_refuse(out: &mut [u8], n: usize, code: u64) -> usize {
    if code == 0 {
        push_refuse_ambiguity(out, n)
    } else {
        n + tc::push_refusal_code(&mut out[n..], code)
    }
}

/// One bounded LS drain on `ep`, calling `on_row(name, byte_len,
/// type)` per dirent — the enumeration leg `df`/`find`/`mem` ride.
/// `ls_rows`' can't-know arm verbatim: `Ok(true)` records a
/// row-boundary terminator (the undeliverable tail is unknowable on
/// this wire), a mid-row sentinel is a proven collision (`Err(0)` —
/// armed windows are 6-word multiples), and the LS op's own typed
/// ERR/lapse folds to its code or the IO fault class.
fn ls_drain(
    ep: u64,
    mut on_row: impl FnMut(&[u8], u64, u64),
) -> Result<bool, u64> {
    let r = call_words(ep, &[d3::D3_VFS_LS, 0, 0, 0, 0, 0, 0, 0]);
    if r != d3::D3_OP_CHUNK {
        return Err(err_code_or_io(r));
    }
    let mut row = [0u64; d3::D3_VFS_DIRENT_WORDS];
    let drain = pull_bounded(
        || call_words(ep, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        usize::MAX,
        d3_pull_word,
        |i, w| {
            let j = i % d3::D3_VFS_DIRENT_WORDS;
            row[j] = w;
            if j == d3::D3_VFS_DIRENT_WORDS - 1 {
                let mut nameb = [0u8; 32];
                for j in 0..4 {
                    if let Some(w) = row.get(j) {
                        nameb[j * 8..j * 8 + 8].copy_from_slice(&w.to_le_bytes());
                    }
                }
                let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
                on_row(&nameb[..nlen], row[4], row[5]);
            }
        },
    );
    match drain {
        // Boundary terminator — the can't-know close.
        PullDrain::Ambiguous { got, .. } if got % d3::D3_VFS_DIRENT_WORDS == 0 => {
            Ok(true)
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => Err(0),
        PullDrain::Lapsed { .. } | PullDrain::Done { .. } => Ok(false),
    }
}

/// What a windowed read delivered — `got` staged bytes; `more_file`
/// records the file outgrowing the window (or the can't-know arm —
/// the un-pulled rest is unknowable either way, `+? more`).
struct WinOut {
    got: usize,
    more_file: bool,
}

/// A windowed read's refusal class.
enum WinFail {
    Code(u64),
    Absent,
}

/// OPEN + SEEK_END + reposition + ONE armed READ_BULK pull — the
/// shared leg the line verbs run (`tail = true` takes the trailing
/// window, else the leading). A-G1-1 verbatim: SEEK_END declares the
/// file's length out-of-band and the pull bounds by it, so a
/// sentinel inside the window is a proven collision, never a silent
/// hole. A SEEK fault keeps cat's self-heal on the leading arm —
/// a `usize::MAX` can't-know drain plus `more_file`; on the trailing
/// arm it refuses typed (an end window can't be placed can't-know).
fn read_window(path: &str, tail: bool, buf: &mut [u8]) -> Result<WinOut, WinFail> {
    let (svc, name) = tc::resolve_ns(path);
    if name.len() > 32 || name.is_empty() {
        return Err(WinFail::Code(1)); // malformed
    }
    let Some(ep) = vfs_bind(svc) else {
        return Err(WinFail::Absent);
    };
    let mut w = [0u64; 8];
    w[0] = d3::D3_VFS_OPEN;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let fd = call_words(ep, &w);
    if fs_is_err(fd) {
        let code = err_code_or_io(fd);
        vfs_release(ep, None);
        return Err(WinFail::Code(code));
    }
    // SEEK_END answers the file's length — the pull's armed bound.
    w[0] = d3::D3_VFS_SEEK;
    w[1] = fd;
    w[2] = d3::D3_VFS_SEEK_END;
    w[3] = 0;
    let r2 = call_words(ep, &w);
    let flen = if !fs_is_err(r2) && r2 & 0xffff_ffff == d3::D3_OP_ACK {
        Some(d3::d3_vfs_val_payload(r2))
    } else {
        None
    };
    let mut more_file;
    let win = match flen {
        Some(flen) => {
            let win = flen.min(buf.len() as u64);
            more_file = flen > win;
            // The trailing arm positions at `flen - win`; the leading
            // arm rewinds to 0 (SEEK_END left the cursor at append).
            w[2] = d3::D3_VFS_SEEK_SET;
            w[3] = if tail { flen - win } else { 0 };
            let r3 = call_words(ep, &w);
            if fs_is_err(r3) || r3 & 0xffff_ffff != d3::D3_OP_ACK {
                let code = err_code_or_io(r3);
                vfs_release(ep, Some(fd));
                return Err(WinFail::Code(code));
            }
            win
        }
        None => {
            if tail {
                // No can't-know arm exists for an end window — the
                // failed SEEK's code is the typed refusal.
                let code = err_code_or_io(r2);
                vfs_release(ep, Some(fd));
                return Err(WinFail::Code(code));
            }
            more_file = true;
            buf.len() as u64
        }
    };
    w[0] = d3::D3_VFS_READ_BULK;
    w[1] = fd;
    w[2] = win;
    let r = call_words(ep, &w);
    if r != d3::D3_OP_CHUNK {
        let code = err_code_or_io(r);
        vfs_release(ep, Some(fd));
        return Err(WinFail::Code(code));
    }
    // Armed length known → `want` is the window in words; the
    // can't-know arm pulls to the first sentinel and takes `got`
    // (exec_cat's fallback verbatim — the cursor is drained either
    // way).
    let want = if flen.is_some() {
        (win as usize).div_ceil(8)
    } else {
        usize::MAX
    };
    let mut got = 0usize;
    let err: Option<u64> = match d3_pull_bounded(ep, want, buf) {
        PullDrain::Done { got: g, tail } if tail == d3::D3_OP_DONE => {
            got = (g * 8).min(win as usize);
            None
        }
        PullDrain::Done { got: g, tail } => {
            if flen.is_some() {
                // The window delivered but its terminator was a
                // refusal, not DONE — typed.
                Some(err_code_or_io(tail))
            } else {
                got = (g * 8).min(win as usize);
                None
            }
        }
        PullDrain::Ambiguous { got: g, .. } | PullDrain::Overrun { got: g, .. } => {
            if flen.is_none() {
                got = (g * 8).min(win as usize);
                None
            } else {
                Some(0)
            }
        }
        PullDrain::Lapsed { got: g } => {
            // Transport fault after a partial window — the landed
            // bytes are honest, `more_file` names the rest.
            got = (g * 8).min(win as usize);
            more_file = true;
            None
        }
    };
    vfs_release(ep, Some(fd));
    if let Some(code) = err {
        return Err(WinFail::Code(code));
    }
    Ok(WinOut { got, more_file })
}

/// `WinFail`/`refusal` → the typed refusal text + ExecOut — the one
/// funnel every read verb shares.
fn win_refuse(err: WinFail, out: &mut [u8], n: usize) -> ExecOut {
    match err {
        WinFail::Absent => {
            let n = n + tc::push_refusal_absent(&mut out[n..]);
            ExecOut::RefusedAbsent(n)
        }
        WinFail::Code(code) => {
            let n = push_refuse(out, n, code);
            ExecOut::RefusedCode(code, n)
        }
    }
}

/// The `+? more` can't-know marker — drops trailing rows until it
/// fits (exec_ls's verbatim shape).
fn emit_more_unknowable(
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    starts: &[usize; tc::TOOL_ROW_MAX as usize],
) {
    let marker = b"+? more\n";
    while *n + marker.len() > out.len() && *rows > 0 {
        *rows -= 1;
        *n = starts[*rows as usize];
    }
    *n = push_str(out, *n, marker);
}

/// `df [tmp:|blk:]` — one bounded LS drain per selected provider
/// counts files/bytes against declared geometry: tmpfs reports its
/// own `slots=F/8 bytes=B/65536` (the provider's own consts, the
/// shell `df` row verbatim); vfs reports `files=F bytes=B
/// capacity=ro-na` — the wire carries no capacity op. `+? more`
/// names a can't-know tail on either provider.
fn exec_df(sel: tc::NsSel, out: &mut [u8]) -> ExecOut {
    let svcs: &[(&str, &[u8], bool)] = match sel {
        tc::NsSel::Both => &[("vfs", b"vfs", false), ("tmpfs", b"tmpfs", true)],
        tc::NsSel::Vfs => &[("vfs", b"vfs", false)],
        tc::NsSel::Tmpfs => &[("tmpfs", b"tmpfs", true)],
    };
    let mut n = 0usize;
    let mut rows = 0u32;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    for &(svc, tag, is_tmpfs) in svcs {
        let Some(ep) = vfs_bind(svc) else {
            n += tc::push_refusal_absent(&mut out[n..]);
            return ExecOut::RefusedAbsent(n);
        };
        if svcs.len() > 1 {
            n = push_str(out, n, tag);
            n = push_str(out, n, b":\n");
        }
        let mut files = 0u64;
        let mut bytes = 0u64;
        let res = ls_drain(ep, |_, len, _| {
            files += 1;
            bytes += len;
        });
        vfs_release(ep, None);
        let ambiguous = match res {
            Ok(a) => a,
            Err(code) => {
                n = push_refuse(out, n, code);
                return ExecOut::RefusedCode(code, n);
            }
        };
        if rows < tc::TOOL_ROW_MAX {
            starts[rows as usize] = n;
            rows += 1;
        }
        if is_tmpfs {
            n = push_str(out, n, b"slots=");
            n = push_dec(out, n, files);
            n = push_str(out, n, b"/8 bytes=");
            n = push_dec(out, n, bytes);
            n = push_str(out, n, b"/65536\n");
        } else {
            n = push_str(out, n, b"files=");
            n = push_dec(out, n, files);
            n = push_str(out, n, b" bytes=");
            n = push_dec(out, n, bytes);
            n = push_str(out, n, b" capacity=ro-na\n");
        }
        if ambiguous {
            emit_more_unknowable(out, &mut n, &mut rows, &starts);
        }
    }
    ExecOut::Ok(n)
}

/// `find [ns:]<substr>` — literal substring over dirent names on the
/// selected provider(s); rows print `tmp:<name>`/`blk:<name>` so
/// each hit is cat-routable as written. `no-match` on zero hits;
/// `+N more`/`+? more` name the suppression/can't-know bounds.
fn exec_find(sel: tc::NsSel, pat: &str, out: &mut [u8]) -> ExecOut {
    let svcs: &[(&str, &[u8])] = match sel {
        tc::NsSel::Both => &[("vfs", b"blk:"), ("tmpfs", b"tmp:")],
        tc::NsSel::Vfs => &[("vfs", b"blk:")],
        tc::NsSel::Tmpfs => &[("tmpfs", b"tmp:")],
    };
    let pat = pat.as_bytes();
    let mut n = 0usize;
    let mut rows = 0u32;
    let mut more = 0u32;
    let mut ambiguous = false;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    for &(svc, tag) in svcs {
        let Some(ep) = vfs_bind(svc) else {
            n += tc::push_refusal_absent(&mut out[n..]);
            return ExecOut::RefusedAbsent(n);
        };
        let res = ls_drain(ep, |name, _, _| {
            if name.windows(pat.len()).any(|w| w == pat) {
                if rows < tc::TOOL_ROW_MAX {
                    starts[rows as usize] = n;
                    rows += 1;
                    n = push_str(out, n, tag);
                    n = push_str(out, n, name);
                    n = push_str(out, n, b"\n");
                } else {
                    more += 1;
                }
            }
        });
        vfs_release(ep, None);
        match res {
            Ok(a) => ambiguous |= a,
            Err(code) => {
                n = push_refuse(out, n, code);
                return ExecOut::RefusedCode(code, n);
            }
        }
    }
    emit_more_rows(out, &mut n, &mut rows, &mut more, &starts);
    if ambiguous {
        emit_more_unknowable(out, &mut n, &mut rows, &starts);
    }
    if rows == 0 {
        n = push_str(out, n, b"no-match\n");
    }
    ExecOut::Ok(n)
}

/// `mem` — the `assist_mem_*` census on the caller's own tmpfs
/// epoch: one bounded LS drain filtered to the write arm's prefix —
/// the genuinely different path the verb adds over `ls tmp:` (it
/// sees only the memory namespace). Rows read `assist_mem_<slug>
/// <len>` in dirent order; `no-mem` on an empty namespace.
fn exec_mem(out: &mut [u8]) -> ExecOut {
    // The resolved-svc bind — the read ops' own shape (mem_collect's
    // verbatim; the literal `"tmpfs"` call site stays exec_write's).
    let svc = "tmpfs";
    let mut n = 0usize;
    let Some(ep) = vfs_bind(svc) else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    let mut rows = 0u32;
    let mut more = 0u32;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    let res = ls_drain(ep, |name, len, _| {
        if name.starts_with(tc::TOOL_WRITE_PREFIX.as_bytes()) {
            if rows < tc::TOOL_ROW_MAX {
                starts[rows as usize] = n;
                rows += 1;
                n = push_str(out, n, name);
                n = push_str(out, n, b" ");
                n = push_dec(out, n, len);
                n = push_str(out, n, b"\n");
            } else {
                more += 1;
            }
        }
    });
    vfs_release(ep, None);
    let ambiguous = match res {
        Ok(a) => a,
        Err(code) => {
            n = push_refuse(out, n, code);
            return ExecOut::RefusedCode(code, n);
        }
    };
    emit_more_rows(out, &mut n, &mut rows, &mut more, &starts);
    if ambiguous {
        emit_more_unknowable(out, &mut n, &mut rows, &starts);
    }
    if rows == 0 {
        n = push_str(out, n, b"no-mem\n");
    }
    ExecOut::Ok(n)
}

/// One `memsearch` hit row — `name` alone for a name hit,
/// `name:<leading ≤MEMSEARCH_LINE_MAX bytes of the hit line>` for
/// a content hit (the row names WHERE to `cat`/`grep`, never the
/// file). The row lands whole inside `bound` or not at all —
/// `false` tells the scan to stop: whatever remains unemitted is
/// can't-know (`+? more`), never a mid-row cut (the g18-r1-corr
/// convention — a truncated result still reads as whole rows +
/// the tail marker).
fn memsearch_hit(
    name: &str,
    line: Option<&[u8]>,
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    starts: &mut [usize; tc::TOOL_ROW_MAX as usize],
    bound: usize,
) -> bool {
    let take = line.map_or(0, |l| l.len().min(tc::MEMSEARCH_LINE_MAX));
    // `want` counts the row's full length before a byte moves — a
    // row too big for its own stage or the remaining bound is
    // refused whole (never emitted mid-form).
    let want = name.len() + line.map_or(0, |_| 1) + take + 1;
    let Some(slot) = starts.get_mut(*rows as usize) else {
        return false;
    };
    if *n + want > bound {
        return false;
    }
    *slot = *n;
    *rows += 1;
    *n = push_str(out, *n, name.as_bytes());
    if let Some(l) = line {
        *n = push_str(out, *n, b":");
        *n = push_str(out, *n, &l[..take]);
    }
    *n = push_str(out, *n, b"\n");
    true
}

/// `memsearch|<pattern>` — the G.19 recall arm: on-demand search
/// over the caller's own `assist_mem_*` tmpfs namespace (the
/// `[memory]` inject block's budget-evicted rows pull back on
/// demand — the N6 interplay made eviction load-bearing; this is
/// its recall side). One bounded drain — `mem_drain`, the inject
/// census's own door — collects the `assist_mem_*` dirents to
/// `MEM_NAMES_MAX`; each file's leading `TOOL_WIN_MAX` window then
/// matches the literal substring per LINE, and the NAME itself
/// matches as a hit. `mem_drain`'s `mem` count covers EVERY
/// namespace dirent it saw, so `mem > filled` names unexamined
/// files — the can't-know tail. A file that outgrew the window,
/// a name that can't decode, or a row that couldn't land stops
/// the scan the same way: `+? more`, the count never fabricated.
/// `no memory match` is the explicit empty row — never silence.
/// The pattern gate (empty, over `MEMSEARCH_PATTERN_MAX`, a glob
/// byte, or a non-printable byte) refuses `refused bad-pattern`
/// typed; every door leg's own refusal splices verbatim
/// (`refused absent` / `refused code=<n>`, the `find` idiom —
/// landed rows keep their place ahead of it).
fn exec_memsearch(pat: &str, out: &mut [u8]) -> ExecOut {
    let pat = pat.as_bytes();
    let mut n = 0usize;
    if pat.is_empty()
        || pat.len() > tc::MEMSEARCH_PATTERN_MAX
        || pat.iter().any(|&b| {
            !(0x20..=0x7e).contains(&b) || tc::MEMSEARCH_GLOB_BYTES.contains(&b)
        })
    {
        n = push_str(out, n, tc::TOOL_REFUSED_BAD_PATTERN);
        n = push_str(out, n, b"\n");
        return ExecOut::RefusedReason("bad-pattern", n);
    }
    // The scan's own result bound — a hit row lands only when it
    // fits inside `MEMSEARCH_RESULT_MAX` (or the caller's tighter
    // buffer), so the splice never reads a mid-row truncation.
    let bound = out.len().min(tc::MEMSEARCH_RESULT_MAX);
    let Some(ep) = vfs_bind("tmpfs") else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    let mut names = [[0u64; 4]; MEM_NAMES_MAX];
    let (mem_seen, filled) = match mem_drain(ep, "", &mut names) {
        Ok((mem, _, f)) => (mem, f),
        Err(code) => {
            vfs_release(ep, None);
            n = push_refuse(out, n, code);
            return ExecOut::RefusedCode(code, n);
        }
    };
    vfs_release(ep, None);
    let mut rows = 0u32;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    let mut window = [0u8; TOOL_WIN_MAX];
    let mut unknowable = mem_seen > filled as u64;
    'scan: for name_words in names.iter().take(filled) {
        let mut nameb = [0u8; 32];
        for (j, w) in name_words.iter().enumerate() {
            nameb[j * 8..j * 8 + 8].copy_from_slice(&w.to_le_bytes());
        }
        let nlen = nameb.iter().position(|&b| b == 0).unwrap_or(32);
        let Ok(name) = core::str::from_utf8(&nameb[..nlen]) else {
            // A dirent whose name can't decode can't be probed — its
            // content is unexamined → can't-know.
            unknowable = true;
            continue;
        };
        // The name itself is a substring target — `notes` finds
        // `assist_mem_notes` without reading it.
        if name.as_bytes().windows(pat.len()).any(|w| w == pat)
            && !memsearch_hit(
                name,
                None,
                out,
                &mut n,
                &mut rows,
                &mut starts,
                bound,
            )
        {
            unknowable = true;
            break 'scan;
        }
        // The content leg rides the read arms' own window — a read
        // that fails refuses its typed verdict after the landed
        // rows (the `find`/`ls` idiom verbatim).
        let mut pathb = [0u8; 4 + 32];
        pathb[..4].copy_from_slice(b"tmp:");
        pathb[4..4 + name.len()].copy_from_slice(name.as_bytes());
        let path =
            core::str::from_utf8(&pathb[..4 + name.len()]).unwrap_or("");
        let w = match read_window(path, false, &mut window) {
            Ok(w) => w,
            Err(e) => return win_refuse(e, out, n),
        };
        if w.more_file {
            // The file outgrew the window — its tail's lines are
            // unexamined → can't-know.
            unknowable = true;
        }
        for line in window[..w.got].split(|&b| b == b'\n') {
            if line.windows(pat.len()).any(|w| w == pat)
                && !memsearch_hit(
                    name,
                    Some(line),
                    out,
                    &mut n,
                    &mut rows,
                    &mut starts,
                    bound,
                )
            {
                unknowable = true;
                break 'scan;
            }
        }
    }
    if unknowable {
        emit_more_unknowable(&mut out[..bound], &mut n, &mut rows, &starts);
    } else if rows == 0 {
        if tc::TOOL_MEMSEARCH_NONE.len() <= bound {
            n = push_str(out, n, tc::TOOL_MEMSEARCH_NONE);
        } else {
            // The empty row itself can't land — can't-know is the
            // only honest tail left (a pathological <17B caller
            // buffer; the convention's own buffers are 896B).
            emit_more_unknowable(
                &mut out[..bound],
                &mut n,
                &mut rows,
                &starts,
            );
        }
    }
    ExecOut::Ok(n)
}

/// One `search` hit row — `tmp:<name>:<line>:<leading
/// ≤SEARCH_LINE_MAX bytes of the hit line>`; the row lands whole
/// inside `bound` or not at all (the `memsearch_hit` convention —
/// never a mid-row clip). `false` = the stage is full (row bound
/// `SEARCH_MAX_MATCHES` reached — the `starts` table's own width —
/// or the byte bound binds): the caller counts the suppressed hit
/// into `more` and keeps scanning the already-pulled window, so the
/// `+N more` tail stays counted, never can't-know.
fn search_hit(
    name: &[u8],
    lineno: u64,
    line: &[u8],
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    starts: &mut [usize; tc::TOOL_ROW_MAX as usize],
    bound: usize,
) -> bool {
    let take = line.len().min(tc::SEARCH_LINE_MAX);
    // `want` counts the row's full length before a byte moves —
    // `tmp:` + name + `:` + the line#'s digits + `:` + text + `\n`.
    let mut nd = [0u8; 20];
    let dlen = push_dec(&mut nd, 0, lineno);
    let want = 4 + name.len() + 1 + dlen + 1 + take + 1;
    if *rows >= tc::SEARCH_MAX_MATCHES {
        return false;
    }
    let Some(slot) = starts.get_mut(*rows as usize) else {
        return false;
    };
    if *n + want > bound {
        return false;
    }
    *slot = *n;
    *rows += 1;
    *n = push_str(out, *n, b"tmp:");
    *n = push_str(out, *n, name);
    *n = push_str(out, *n, b":");
    *n = push_str(out, *n, &nd[..dlen]);
    *n = push_str(out, *n, b":");
    *n = push_str(out, *n, &line[..take]);
    *n = push_str(out, *n, b"\n");
    true
}

/// One file's leading-window scan — per-LINE literal substring
/// (the `exec_grep` substrate verbatim: `windows(pat.len())`,
/// 1-based line numbers); each hit stages through `search_hit`,
/// a hit that can't land counts into `more` (the suppressed tail
/// stays counted — the `+N more` semantics), and a file the window
/// couldn't carry marks `unknowable` (the unexamined tail). The
/// read's own verdict returns on failure — the `find`/`ls` idiom:
/// landed rows keep their place ahead of the typed refusal.
#[allow(clippy::too_many_arguments)]
fn search_file(
    name: &str,
    pat: &[u8],
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    more: &mut u32,
    unknowable: &mut bool,
    starts: &mut [usize; tc::TOOL_ROW_MAX as usize],
    bound: usize,
    window: &mut [u8],
) -> Result<(), WinFail> {
    // a-wave5-corr / m-WAVE5-1: the name bound fires BEFORE the
    // `pathb` copy — `read_window`'s own malformed check can't run
    // first when the OOB slice is the path build itself. A
    // `tmp:`-scoped name past the wire's 4-word name bound takes
    // the same typed `refused code=1` `cat` reaches downstream.
    if name.len() > d3::D3_VFS_NAME_WORDS * 8 || name.is_empty() {
        return Err(WinFail::Code(1)); // malformed — read_window's own check
    }
    let mut pathb = [0u8; 4 + 32];
    pathb[..4].copy_from_slice(b"tmp:");
    pathb[4..4 + name.len()].copy_from_slice(name.as_bytes());
    let path = core::str::from_utf8(&pathb[..4 + name.len()]).unwrap_or("");
    let w = read_window(path, false, window)?;
    if w.more_file {
        // The file outgrew the window — its tail's lines are
        // unexamined → can't-know.
        *unknowable = true;
    }
    let mut lineno = 0u64;
    for line in window[..w.got].split(|&b| b == b'\n') {
        lineno += 1;
        if line.windows(pat.len()).any(|w| w == pat)
            && !search_hit(
                name.as_bytes(),
                lineno,
                line,
                out,
                n,
                rows,
                starts,
                bound,
            )
        {
            *more += 1;
        }
    }
    Ok(())
}

/// `search|<scope>|<needle>` — the G.26 recall arm over tmpfs FILE
/// CONTENT (the gap between `cat`'s one-file window and
/// `memsearch`'s `assist_mem_*`-only namespace): literal substring
/// per line — the `grep`/`memsearch` window-scan engine verbatim,
/// never a second matcher. `tmp:<name>` scans the one file; a bare
/// `tmp:` walks the provider's own dirent census bounded at
/// `SEARCH_MAX_FILES` (tmpfs's own slot cap — the namespace can
/// never deliver more, so the bound is the provider's). Rows print
/// `tmp:<name>:<line>:<text>`; suppressed hits count `+N more`;
/// a dirent the walk couldn't name or a window-cut file tail is
/// `+? more` can't-know; `no match` is the explicit empty row.
/// The scope census owns the R-U-4 boundary — a scope outside
/// `tmp:` refuses `refused ns` (the `edit` refusal verbatim); the
/// pattern gate refuses `refused bad-pattern` typed (the memsearch
/// census verbatim); every door leg's own refusal splices verbatim
/// (`refused absent` / `refused code=<n>` — landed rows keep their
/// place ahead of it).
fn exec_search(scope: &str, pat: &str, out: &mut [u8]) -> ExecOut {
    let pat = pat.as_bytes();
    let mut n = 0usize;
    if pat.is_empty()
        || pat.len() > tc::SEARCH_PATTERN_MAX
        || pat.iter().any(|&b| {
            !(0x20..=0x7e).contains(&b) || tc::MEMSEARCH_GLOB_BYTES.contains(&b)
        })
    {
        n = push_str(out, n, tc::TOOL_REFUSED_BAD_PATTERN);
        n = push_str(out, n, b"\n");
        return ExecOut::RefusedReason("bad-pattern", n);
    }
    // The scan's own result bound — a hit row lands only when it
    // fits inside `SEARCH_RESULT_MAX` (or the caller's tighter
    // buffer), so the splice never reads a mid-row truncation.
    let bound = out.len().min(tc::SEARCH_RESULT_MAX);
    let mut rows = 0u32;
    let mut more = 0u32;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    let mut unknowable = false;
    let mut window = [0u8; TOOL_WIN_MAX];
    if scope == "tmp:" {
        // The bounded walk — the provider's own dirent census; a
        // dirent past the file bound stays unexamined → can't-know.
        let Some(ep) = vfs_bind("tmpfs") else {
            n += tc::push_refusal_absent(&mut out[n..]);
            return ExecOut::RefusedAbsent(n);
        };
        let mut names = [[0u8; 32]; tc::SEARCH_MAX_FILES];
        let mut nlens = [0usize; tc::SEARCH_MAX_FILES];
        let mut collected = 0usize;
        let mut seen = 0u64;
        let res = ls_drain(ep, |name, _, _| {
            seen += 1;
            if let Some(slot) = names.get_mut(collected) {
                slot[..name.len()].copy_from_slice(name);
                nlens[collected] = name.len();
                collected += 1;
            }
        });
        vfs_release(ep, None);
        match res {
            // The drain's ambiguous terminator plus any dirent past
            // the collection bound are both the can't-know tail.
            Ok(ambiguous) => {
                unknowable = seen > collected as u64 || ambiguous;
            }
            Err(code) => {
                n = push_refuse(out, n, code);
                return ExecOut::RefusedCode(code, n);
            }
        }
        for (i, slot) in names.iter().enumerate().take(collected) {
            let Ok(name) = core::str::from_utf8(&slot[..nlens[i]]) else {
                // A dirent whose name can't decode can't be probed —
                // its content is unexamined → can't-know.
                unknowable = true;
                continue;
            };
            if let Err(e) = search_file(
                name,
                pat,
                out,
                &mut n,
                &mut rows,
                &mut more,
                &mut unknowable,
                &mut starts,
                bound,
                &mut window,
            ) {
                return win_refuse(e, out, n);
            }
        }
    } else if let Some(name) = scope.strip_prefix("tmp:") {
        // The single-file leg — an empty name walked it above; a
        // name's own verdicts (≤32B, the door's codes) are the read
        // arms' own (n-G3-2 — the exec layer owns the value).
        if let Err(e) = search_file(
            name,
            pat,
            out,
            &mut n,
            &mut rows,
            &mut more,
            &mut unknowable,
            &mut starts,
            bound,
            &mut window,
        ) {
            return win_refuse(e, out, n);
        }
    } else {
        // A scope outside `tmp:` is never probed — the R-U-4
        // boundary's own refusal (the `edit` `refused ns` verbatim).
        n = push_str(out, n, tc::TOOL_REFUSED_NS);
        n = push_str(out, n, b"\n");
        return ExecOut::RefusedReason("ns", n);
    }
    // The suppression tails land whole inside the bound — counted
    // `+N more` first, can't-know `+? more` after it.
    emit_more_rows(&mut out[..bound], &mut n, &mut rows, &mut more, &starts);
    if unknowable {
        emit_more_unknowable(&mut out[..bound], &mut n, &mut rows, &starts);
    }
    if rows == 0 && more == 0 && !unknowable {
        if tc::TOOL_SEARCH_NONE.len() <= bound {
            n = push_str(out, n, tc::TOOL_SEARCH_NONE);
        } else {
            // The empty row itself can't land — can't-know is the
            // only honest tail left (a pathological <9B caller
            // buffer; the convention's own buffers are 896B).
            emit_more_unknowable(&mut out[..bound], &mut n, &mut rows, &starts);
        }
    }
    ExecOut::Ok(n)
}

/// Split a staged window into its (offset,len) line table —
/// `\n`-bounded rows, each indexing the window verbatim (lines are
/// borrowed, never copied). A `cut` window (the file outgrew it)
/// drops its trailing un-newlined fragment — a window-cut line is
/// unprobed content, never a diff row; the caller's `+? more`
/// can't-know tail names it. `(staged, overflow)` — `overflow`
/// marks a window carrying more lines than `DIFF_LINES_MAX`, the
/// unexamined rows can't-know.
// a-class2-corr (F-CLASS-2-7): the `as u16` offsets/lengths below are
// sound only because every caller's window is `TOOL_WIN_MAX`-bounded —
// tie that to the narrowing so a wider `TOOL_WIN_MAX` fails to compile
// instead of silently truncating a line's position/extent.
const _: () = assert!(TOOL_WIN_MAX <= u16::MAX as usize);
fn stage_lines(
    win: &[u8],
    cut: bool,
    off: &mut [u16; tc::DIFF_LINES_MAX],
    len: &mut [u16; tc::DIFF_LINES_MAX],
) -> (usize, bool) {
    let mut n = 0usize;
    let mut start = 0usize;
    let mut over = false;
    for (i, &b) in win.iter().enumerate() {
        if b == b'\n' {
            match off.get_mut(n) {
                Some(o) => {
                    *o = start as u16;
                    len[n] = (i - start) as u16;
                    n += 1;
                }
                None => over = true,
            }
            start = i + 1;
        }
    }
    // The trailing fragment — a real last line only when the
    // window staged the whole file (a `cut` tail is mid-line).
    if start < win.len() && !cut {
        match off.get_mut(n) {
            Some(o) => {
                *o = start as u16;
                len[n] = (win.len() - start) as u16;
                n += 1;
            }
            None => over = true,
        }
    }
    (n, over)
}

/// One diff row — `<tag> <leading ≤SEARCH_LINE_MAX bytes>\n` —
/// lands only inside the row + byte budgets the recall arm carries
/// verbatim (`TOOL_ROW_MAX` via `starts`, `bound` via `n+want`); a
/// suppressed row returns false so the caller counts `+N more`.
fn diff_row(
    out: &mut [u8],
    n: &mut usize,
    rows: &mut u32,
    starts: &mut [usize; tc::TOOL_ROW_MAX as usize],
    bound: usize,
    tag: &[u8],
    line: &[u8],
) -> bool {
    let take = line.len().min(tc::SEARCH_LINE_MAX);
    let want = tag.len() + take + 1;
    let Some(slot) = starts.get_mut(*rows as usize) else {
        return false;
    };
    if *n + want > bound {
        return false;
    }
    *slot = *n;
    *rows += 1;
    *n = push_str(out, *n, tag);
    *n = push_str(out, *n, &line[..take]);
    *n = push_str(out, *n, b"\n");
    true
}

/// The table-indexed line slice — bounds-checked through the
/// staged table (offsets/lens are window-relative `u16`s the
/// splitter wrote).
fn diff_line<'w>(
    win: &'w [u8],
    off: &[u16; tc::DIFF_LINES_MAX],
    len: &[u16; tc::DIFF_LINES_MAX],
    k: usize,
) -> &'w [u8] {
    let o = off[k] as usize;
    &win[o..o + len[k] as usize]
}

/// `diff|<a-scope>|<b-scope>` — the G.27 verify arm: a read-only
/// line-diff of two `tmp:` files — the `search`/`edit` loop's
/// close. The scope census types every verdict BEFORE any probe —
/// an empty scope field (or `tmp:` naming nothing) is `refused
/// bad-scope`, a scope outside `tmp:` is `refused ns` (the `edit`
/// R-U-4 boundary verbatim); a name's own verdicts (>32B) are the
/// read arms' own (`refused code=1` before the door opens). Each
/// side stages its leading `TOOL_WIN_MAX` window through the
/// shared `read_window` leg (a file past the window diffs on the
/// probed head, `+? more` names the tail). The matcher is the
/// shell `cmd_diff`'s bounded greedy resync verbatim — equal-line
/// advance, else the smallest `(di+dj) ≤ 2*DIFF_SYNC_MAX`
/// equal-rows pair resyncs, stalemate drains both remainders as
/// the closing hunk (the shell arm's SORT_LINES/epoch statics have
/// no callable shared fn — same semantics re-implemented here,
/// documented at `TOOL_DIFF_PREFIX`). Rows print `- `/`+ `/`= `
/// bounded under the recall arm's own `SEARCH_RESULT_MAX`/
/// `TOOL_ROW_MAX`/`SEARCH_LINE_MAX` budgets; `+N more` counts the
/// suppressed tail; `no diff` is the explicit proven-equal empty
/// read — emitted ONLY when both windows staged whole and zero
/// hunks, never minted on a can't-know tail.
fn exec_diff(a: &str, b: &str, out: &mut [u8]) -> ExecOut {
    let mut n = 0usize;
    // The scope census — every verdict types BEFORE any probe:
    // an empty field is `bad-scope`, a non-`tmp:` scope is `ns`,
    // and `tmp:` carrying no name is `bad-scope` (n-G3-2 — the
    // exec layer owns the values the grammar admitted).
    for s in [a, b] {
        if s.is_empty() {
            n = push_str(out, n, tc::TOOL_REFUSED_BAD_SCOPE);
            n = push_str(out, n, b"\n");
            return ExecOut::RefusedReason("bad-scope", n);
        }
        if !s.starts_with("tmp:") {
            n = push_str(out, n, tc::TOOL_REFUSED_NS);
            n = push_str(out, n, b"\n");
            return ExecOut::RefusedReason("ns", n);
        }
        if s.len() == 4 {
            n = push_str(out, n, tc::TOOL_REFUSED_BAD_SCOPE);
            n = push_str(out, n, b"\n");
            return ExecOut::RefusedReason("bad-scope", n);
        }
    }
    let bound = out.len().min(tc::SEARCH_RESULT_MAX);
    let mut rows = 0u32;
    let mut more = 0u32;
    let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
    let mut unknowable = false;
    let mut wa = [0u8; TOOL_WIN_MAX];
    let mut wb = [0u8; TOOL_WIN_MAX];
    let aw = match read_window(a, false, &mut wa) {
        Ok(w) => w,
        Err(e) => return win_refuse(e, out, n),
    };
    let bw = match read_window(b, false, &mut wb) {
        Ok(w) => w,
        Err(e) => return win_refuse(e, out, n),
    };
    if aw.more_file || bw.more_file {
        unknowable = true;
    }
    let mut a_off = [0u16; tc::DIFF_LINES_MAX];
    let mut a_len = [0u16; tc::DIFF_LINES_MAX];
    let mut b_off = [0u16; tc::DIFF_LINES_MAX];
    let mut b_len = [0u16; tc::DIFF_LINES_MAX];
    let (na, a_over) =
        stage_lines(&wa[..aw.got], aw.more_file, &mut a_off, &mut a_len);
    let (nb, b_over) =
        stage_lines(&wb[..bw.got], bw.more_file, &mut b_off, &mut b_len);
    unknowable |= a_over || b_over;
    // The bounded greedy resync — cmd_diff's semantics verbatim:
    // equal lines emit `=` context; a mismatch probes the smallest
    // `(di+dj) ≤ 2*DIFF_SYNC_MAX` equal-rows pair and drains the
    // skipped sides as `-`/`+`; stalemate drains both remainders as
    // the closing hunk.
    let mut i = 0usize;
    let mut j = 0usize;
    let mut differ = false;
    while i < na || j < nb {
        if i < na
            && j < nb
            && diff_line(&wa, &a_off, &a_len, i)
                == diff_line(&wb, &b_off, &b_len, j)
        {
            if !diff_row(
                out,
                &mut n,
                &mut rows,
                &mut starts,
                bound,
                b"= ",
                diff_line(&wa, &a_off, &a_len, i),
            ) {
                more += 1;
            }
            i += 1;
            j += 1;
            continue;
        }
        differ = true;
        let mut sync = None;
        let mut dsum = 1usize;
        while dsum <= 2 * tc::DIFF_SYNC_MAX && sync.is_none() {
            let mut di = 0usize;
            while di <= tc::DIFF_SYNC_MAX && di <= dsum {
                let dj = dsum - di;
                if dj <= tc::DIFF_SYNC_MAX
                    && i + di < na
                    && j + dj < nb
                    && diff_line(&wa, &a_off, &a_len, i + di)
                        == diff_line(&wb, &b_off, &b_len, j + dj)
                {
                    sync = Some((di, dj));
                    break;
                }
                di += 1;
            }
            dsum += 1;
        }
        let (di, dj) = sync.unwrap_or((na - i, nb - j));
        for k in 0..di {
            if !diff_row(
                out,
                &mut n,
                &mut rows,
                &mut starts,
                bound,
                b"- ",
                diff_line(&wa, &a_off, &a_len, i + k),
            ) {
                more += 1;
            }
        }
        for k in 0..dj {
            if !diff_row(
                out,
                &mut n,
                &mut rows,
                &mut starts,
                bound,
                b"+ ",
                diff_line(&wb, &b_off, &b_len, j + k),
            ) {
                more += 1;
            }
        }
        i += di;
        j += dj;
    }
    if !differ && !unknowable {
        // Both windows staged whole and no hunk fired — proven
        // equal: the explicit `no diff` empty read stands in for
        // the context rows (the `no match` idiom's member here).
        if tc::TOOL_DIFF_NONE.len() <= bound {
            n = push_str(&mut out[..bound], 0, tc::TOOL_DIFF_NONE);
            return ExecOut::Ok(n);
        }
        // A pathological <8B caller buffer — can't-know is the
        // only honest tail left.
        emit_more_unknowable(&mut out[..bound], &mut n, &mut rows, &starts);
        return ExecOut::Ok(n);
    }
    // The suppression tails land whole inside the bound — counted
    // `+N more` first, can't-know `+? more` after it.
    emit_more_rows(&mut out[..bound], &mut n, &mut rows, &mut more, &starts);
    if unknowable {
        emit_more_unknowable(&mut out[..bound], &mut n, &mut rows, &starts);
    }
    ExecOut::Ok(n)
}

/// `stat <ns:name>` — D3_VFS_STAT's armed two-word pull rendered
/// `<name> <len> <type>` (the metadata row `ls` prints per dirent).
/// A mid-window sentinel is a proven collision (`refused
/// wire-ambiguity`); a lapsed pull renders each undelivered word as
/// `?` — the wire's truth, never a fabricated field.
fn exec_stat(path: &str, out: &mut [u8]) -> ExecOut {
    let (svc, name) = tc::resolve_ns(path);
    let mut n = 0usize;
    if name.len() > 32 || name.is_empty() {
        n += tc::push_refusal_code(&mut out[n..], 1); // malformed
        return ExecOut::RefusedCode(1, n);
    }
    let Some(ep) = vfs_bind(svc) else {
        n += tc::push_refusal_absent(&mut out[n..]);
        return ExecOut::RefusedAbsent(n);
    };
    let mut w = [0u64; 8];
    w[0] = d3::D3_VFS_STAT;
    let nw = ServiceName::from_str(name).into_words();
    w[1..5].copy_from_slice(&nw);
    let r = call_words(ep, &w);
    if r != d3::D3_OP_CHUNK {
        let code = err_code_or_io(r);
        vfs_release(ep, None);
        n = push_refuse(out, n, code);
        return ExecOut::RefusedCode(code, n);
    }
    let mut row = [0u64; d3::D3_VFS_STAT_WORDS];
    let drain = pull_bounded(
        || call_words(ep, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0]),
        d3::D3_VFS_STAT_WORDS,
        d3_pull_word,
        |i, w| {
            if let Some(slot) = row.get_mut(i) {
                *slot = w;
            }
        },
    );
    vfs_release(ep, None);
    let got = match drain {
        PullDrain::Done { got, tail } if tail == d3::D3_OP_DONE => got,
        PullDrain::Done { tail, .. } => {
            let code = err_code_or_io(tail);
            n = push_refuse(out, n, code);
            return ExecOut::RefusedCode(code, n);
        }
        PullDrain::Ambiguous { .. } | PullDrain::Overrun { .. } => {
            n = push_refuse(out, n, 0);
            return ExecOut::RefusedCode(0, n);
        }
        PullDrain::Lapsed { got } => got,
    };
    n = push_str(out, n, name.as_bytes());
    for (i, _) in row.iter().enumerate() {
        n = push_str(out, n, b" ");
        if got > i {
            n = push_dec(out, n, row[i]);
        } else {
            n = push_str(out, n, b"?");
        }
    }
    n = push_str(out, n, b"\n");
    ExecOut::Ok(n)
}

/// `file <ns:name>` — ≤64 leading bytes classify `empty` (zero
/// delivered) / `ASCII text` (every byte printable-or-whitespace) /
/// `data` — the shell's magic-free heuristic verbatim.
fn exec_file(path: &str, out: &mut [u8]) -> ExecOut {
    let mut buf = [0u8; 64];
    let mut n = 0usize;
    match read_window(path, false, &mut buf) {
        Err(err) => win_refuse(err, out, n),
        Ok(w) => {
            let (_, name) = tc::resolve_ns(path);
            n = push_str(out, n, name.as_bytes());
            n = push_str(out, n, b": ");
            let class: &[u8] = if w.got == 0 {
                b"empty"
            } else if buf[..w.got]
                .iter()
                .all(|&b| (0x20..=0x7e).contains(&b) || matches!(b, b'\n' | b'\r' | b'\t' | 0x0b | 0x0c))
            {
                b"ASCII text"
            } else {
                b"data"
            };
            n = push_str(out, n, class);
            n = push_str(out, n, b"\n");
            ExecOut::Ok(n)
        }
    }
}

/// `wc <ns:name>` — `<lines> <words> <bytes>` over the delivered
/// window (lines count `\n` verbatim, words count whitespace-run
/// starts — the shell's `wc` semantics verbatim); `+? more` names
/// the undelivered rest.
fn exec_wc(path: &str, out: &mut [u8]) -> ExecOut {
    let mut buf = [0u8; TOOL_WIN_MAX];
    let mut n = 0usize;
    match read_window(path, false, &mut buf) {
        Err(err) => win_refuse(err, out, n),
        Ok(w) => {
            let mut lines = 0u64;
            let mut words = 0u64;
            let mut in_word = false;
            for &b in &buf[..w.got] {
                if b == b'\n' {
                    lines += 1;
                }
                if matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
                    in_word = false;
                } else if !in_word {
                    in_word = true;
                    words += 1;
                }
            }
            n = push_dec(out, n, lines);
            n = push_str(out, n, b" ");
            n = push_dec(out, n, words);
            n = push_str(out, n, b" ");
            n = push_dec(out, n, w.got as u64);
            n = push_str(out, n, b"\n");
            if w.more_file {
                let marker = b"+? more\n";
                if n + marker.len() <= out.len() {
                    n = push_str(out, n, marker);
                }
            }
            ExecOut::Ok(n)
        }
    }
}

/// The line-verb cap — `head`/`tail` bound at the shell's own 10.
const TOOL_HEAD_LINES: u32 = 10;
/// The pull-window bound the file verbs read — the bulk pull's own
/// wire ceiling (no read verb pulls further by design).
const TOOL_WIN_MAX: usize = d3::D3_BULK_MAX;

/// `head <ns:name>` — the leading window's first ≤`TOOL_HEAD_LINES`
/// lines; suppressed in-window lines count `+N more`, the file's
/// undelivered rest `+? more` (both markers the convention's
/// verbatim).
fn exec_head(path: &str, out: &mut [u8]) -> ExecOut {
    let mut buf = [0u8; TOOL_WIN_MAX];
    let mut n = 0usize;
    match read_window(path, false, &mut buf) {
        Err(err) => win_refuse(err, out, n),
        Ok(w) => {
            let text = &buf[..w.got];
            let mut rows = 0u32;
            let mut more = 0u32;
            let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
            let mut pos = 0usize;
            for (i, &b) in text.iter().enumerate() {
                if b == b'\n' {
                    if rows < TOOL_HEAD_LINES {
                        starts[rows as usize] = n;
                        rows += 1;
                        n = push_str(out, n, &text[pos..=i]);
                    } else {
                        more += 1;
                    }
                    pos = i + 1;
                }
            }
            // A trailing unterminated span counts as a line.
            if pos < text.len() {
                if rows < TOOL_HEAD_LINES {
                    starts[rows as usize] = n;
                    rows += 1;
                    n = push_str(out, n, &text[pos..]);
                    n = push_str(out, n, b"\n");
                } else {
                    more += 1;
                }
            }
            emit_more_rows(out, &mut n, &mut rows, &mut more, &starts);
            if w.more_file {
                emit_more_unknowable(out, &mut n, &mut rows, &starts);
            }
            ExecOut::Ok(n)
        }
    }
}

/// `tail <ns:name>` — the trailing window's last ≤`TOOL_HEAD_LINES`
/// lines; in-window drops count `-N earlier` and the file's
/// pre-window content `-? earlier` (the coverage-cut marker — the
/// shell `tail`'s `-? earlier` verbatim).
fn exec_tail(path: &str, out: &mut [u8]) -> ExecOut {
    let mut buf = [0u8; TOOL_WIN_MAX];
    let mut n = 0usize;
    match read_window(path, true, &mut buf) {
        Err(err) => win_refuse(err, out, n),
        Ok(w) => {
            let text = &buf[..w.got];
            let mut total = 0u32;
            for &b in text.iter() {
                if b == b'\n' {
                    total += 1;
                }
            }
            if ends_mid_line(text) {
                total += 1;
            }
            let skip = total.saturating_sub(TOOL_HEAD_LINES);
            let mut seen = 0u32;
            let mut pos = 0usize;
            for (i, &b) in text.iter().enumerate() {
                if b == b'\n' {
                    if seen >= skip {
                        n = push_str(out, n, &text[pos..=i]);
                    }
                    seen += 1;
                    pos = i + 1;
                }
            }
            if pos < text.len() && seen >= skip {
                n = push_str(out, n, &text[pos..]);
                n = push_str(out, n, b"\n");
            }
            if skip > 0 && n + 30 <= out.len() {
                n = push_str(out, n, b"-");
                n = push_dec(out, n, skip as u64);
                n = push_str(out, n, b" earlier\n");
            }
            if w.more_file && n + 11 <= out.len() {
                n = push_str(out, n, b"-? earlier\n");
            }
            ExecOut::Ok(n)
        }
    }
}

/// The text ends mid-line (a non-empty, non-`\n`-terminated span).
fn ends_mid_line(text: &[u8]) -> bool {
    text.last() != Some(&b'\n') && !text.is_empty()
}

/// `grep <pat>:<ns:name>` — literal substring per line over the
/// leading window; `no-match` on zero hits, `+N more` suppressed
/// rows, `+? more` the file's undelivered rest.
fn exec_grep(pat: &str, path: &str, out: &mut [u8]) -> ExecOut {
    let mut buf = [0u8; TOOL_WIN_MAX];
    let mut n = 0usize;
    match read_window(path, false, &mut buf) {
        Err(err) => win_refuse(err, out, n),
        Ok(w) => {
            let pat = pat.as_bytes();
            let text = &buf[..w.got];
            let mut rows = 0u32;
            let mut more = 0u32;
            let mut starts = [0usize; tc::TOOL_ROW_MAX as usize];
            let mut pos = 0usize;
            for (i, &b) in text.iter().enumerate() {
                if b == b'\n' {
                    if text[pos..i].windows(pat.len()).any(|w| w == pat) {
                        if rows < tc::TOOL_ROW_MAX {
                            starts[rows as usize] = n;
                            rows += 1;
                            n = push_str(out, n, &text[pos..=i]);
                        } else {
                            more += 1;
                        }
                    }
                    pos = i + 1;
                }
            }
            if pos < text.len() && text[pos..].windows(pat.len()).any(|w| w == pat) {
                if rows < tc::TOOL_ROW_MAX {
                    starts[rows as usize] = n;
                    rows += 1;
                    n = push_str(out, n, &text[pos..]);
                    n = push_str(out, n, b"\n");
                } else {
                    more += 1;
                }
            }
            emit_more_rows(out, &mut n, &mut rows, &mut more, &starts);
            if w.more_file {
                emit_more_unknowable(out, &mut n, &mut rows, &starts);
            }
            if rows == 0 {
                n = push_str(out, n, b"no-match\n");
            }
            ExecOut::Ok(n)
        }
    }
}

// ── G.25 `sysinfo` — the fixed-layout census block ───────────────

/// The five `TelemetryData` counter fields off the RO telemetry
/// page — `create_new_vspace` maps the frame PRESENT|USER|NO_EXE-
/// CUTE into EVERY vspace at `TOOL_SYSINFO_TELEM_VA`, so the read
/// is a volatile load on the caller's own map, never a syscall or
/// a door (init's own telemetry legs read the same literal VA).
/// Returns `[cpu_ticks, online_cpus, context_switches,
/// syscall_count, page_faults]`.
#[allow(unsafe_code)]
fn telemetry_fields() -> [u64; 5] {
    let t = tc::TOOL_SYSINFO_TELEM_VA as *const TelemetryData;
    unsafe {
        [
            core::ptr::read_volatile(
                core::ptr::addr_of!((*t).cpu_ticks) as *const u64
            ),
            core::ptr::read_volatile(
                core::ptr::addr_of!((*t).online_cpus) as *const u64
            ),
            core::ptr::read_volatile(
                core::ptr::addr_of!((*t).context_switches) as *const u64
            ),
            core::ptr::read_volatile(
                core::ptr::addr_of!((*t).syscall_count) as *const u64
            ),
            core::ptr::read_volatile(
                core::ptr::addr_of!((*t).page_faults) as *const u64
            ),
        ]
    }
}

/// `sysinfo` — the read-only system-information pull: a fixed-
/// layout block whose every row rides a leg the caller already
/// owns (the RO telemetry page's volatile counters; the pm LIST
/// census's state counts — the spawned callers' open op, M-U2-3
/// fences only RUN/KILL/BUDGET; the vfs/tmpfs LS drains' file and
/// byte counts — the coarse memory watermark over the arena caps;
/// the registry probe list; the loop's own `sid` against
/// `ASSIST_MAX_SESSIONS`). `sid == 0` is the sid layout's own
/// unmintable no-session sentinel — the assist row prints
/// `sid=na` for it rather than a session claim the caller can't
/// make. A door that can't bind prints its row `=na` — the row
/// count is the layout constant, never a truncation — and the
/// metrics no existing leg exposes (free PMM frames — R-U-6 —
/// and the live ASSIST session census — no stats op on the frozen
/// wire) land on the `na` row named, never invented.
fn exec_sysinfo(sid: u32, out: &mut [u8]) -> ExecOut {
    let mut n = 0usize;
    let mut rows = 0u64;
    n = push_str(out, n, b"sysinfo v1\n");
    // Rows 1-2 — the telemetry page: volatile reads only.
    let [ticks, cpus, ctxs, sysc, pfs] = telemetry_fields();
    n = push_str(out, n, b"ticks=");
    n = push_dec(out, n, ticks);
    n = push_str(out, n, b" cpus=");
    n = push_dec(out, n, cpus);
    n = push_str(out, n, b"\n");
    rows += 1;
    n = push_str(out, n, b"ctx=");
    n = push_dec(out, n, ctxs);
    n = push_str(out, n, b" sys=");
    n = push_dec(out, n, sysc);
    n = push_str(out, n, b" pf=");
    n = push_dec(out, n, pfs);
    n = push_str(out, n, b"\n");
    rows += 1;
    // Row 3 — the assist row: the caller's own sid (0 is the
    // unmintable no-session sentinel → `na`, never a claim)
    // against the session cap const.
    n = push_str(out, n, b"assist sid=");
    if sid == 0 {
        n = push_str(out, n, b"na");
    } else {
        n = push_dec(out, n, sid as u64);
    }
    n = push_str(out, n, b" cap=");
    n = push_dec(out, n, ac::ASSIST_MAX_SESSIONS as u64);
    n = push_str(out, n, b"\n");
    rows += 1;
    // Row 4 — the pm LIST census: state counts only (the row text
    // stays `ps`'s own job). Bind/class/drain failure → `na`,
    // never a dropped row.
    match pm_bind() {
        None => {
            n = push_str(out, n, b"procs=na\n");
        }
        Some(ep) => {
            let reply =
                call_words(ep, &[sc::SPAWN_OP_LIST, 0, 0, 0, 0, 0, 0, 0]);
            let (class, count) = sc::spawn_reply_split(reply);
            if class != sc::SPAWN_OP_ACK {
                pm_release(ep);
                n = push_str(out, n, b"procs=na\n");
            } else {
                let total = (count as u64) * sc::SPAWN_ROW_WORDS as u64;
                let mut row = [0u64; 6];
                let (mut live, mut exit, mut kill, mut fault) = (0u64, 0u64, 0u64, 0u64);
                let drain = pull_bounded(
                    || {
                        call_words(
                            ep,
                            &[sc::SPAWN_OP_NEXT, 0, 0, 0, 0, 0, 0, 0],
                        )
                    },
                    total as usize,
                    spawn_pull_word,
                    |i, w| {
                        let j = i % sc::SPAWN_ROW_WORDS;
                        row[j] = w;
                        if j == sc::SPAWN_ROW_WORDS - 1 {
                            // ADR-0013: low half is the class — the
                            // packed code must not misclass a coded
                            // terminal row out of the census.
                            let state = row[1] & 0xFFFF_FFFF;
                            if state == sc::SPAWN_STATE_LIVE {
                                live += 1;
                            } else if state == sc::SPAWN_STATE_EXITED {
                                exit += 1;
                            } else if state == sc::SPAWN_STATE_KILLED {
                                kill += 1;
                            } else if state == sc::SPAWN_STATE_FAULTED {
                                fault += 1;
                            }
                        }
                    },
                );
                pm_release(ep);
                match drain {
                    // Only a clean Done census is a count — a
                    // sentinel inside the armed window (Ambiguous
                    // mid-row / Overrun) or a Lapsed pull makes
                    // the composite unknowable → `na`, never a
                    // lower bound printed as truth.
                    PullDrain::Done { .. } => {
                        n = push_str(out, n, b"procs live=");
                        n = push_dec(out, n, live);
                        n = push_str(out, n, b" exit=");
                        n = push_dec(out, n, exit);
                        n = push_str(out, n, b" kill=");
                        n = push_dec(out, n, kill);
                        n = push_str(out, n, b" fault=");
                        n = push_dec(out, n, fault);
                        n = push_str(out, n, b"\n");
                    }
                    _ => {
                        n = push_str(out, n, b"procs=na\n");
                    }
                }
            }
        }
    }
    rows += 1;
    // Rows 5-6 — the LS drains: tmpfs used slots/bytes over the
    // arena caps (the coarse memory watermark — census first,
    // never the PMM's own counter, which has no readable surface),
    // and the blk/vfs file census. `Ok(true)` is the can't-know
    // row-boundary close — the counts are a floor, marked `+?`.
    for (svc, name) in [("tmpfs", "tmpfs"), ("vfs", "blk")] {
        match vfs_bind(svc) {
            None => {
                n = push_str(out, n, name.as_bytes());
                n = push_str(out, n, b"=na\n");
            }
            Some(ep) => {
                let (mut files, mut bytes) = (0u64, 0u64);
                let drain = ls_drain(ep, |_, len, _| {
                    files += 1;
                    bytes = bytes.saturating_add(len);
                });
                vfs_release(ep, None);
                match drain {
                    Err(_) => {
                        n = push_str(out, n, name.as_bytes());
                        n = push_str(out, n, b"=na\n");
                    }
                    Ok(unk) => {
                        if svc == "tmpfs" {
                            n = push_str(out, n, b"tmpfs slots=");
                            n = push_dec(out, n, files);
                            n = push_str(out, n, b"/8 bytes=");
                            n = push_dec(out, n, bytes);
                            n = push_str(out, n, b"/65536");
                        } else {
                            n = push_str(out, n, b"blk files=");
                            n = push_dec(out, n, files);
                            n = push_str(out, n, b" bytes=");
                            n = push_dec(out, n, bytes);
                        }
                        if unk {
                            n = push_str(out, n, b" +?");
                        }
                        n = push_str(out, n, b"\n");
                    }
                }
            }
        }
        rows += 1;
    }
    // Row 7 — the registry probe list: which well-known names
    // resolve live right now (lookup + release, the `lookup` arm's
    // own leg). All-miss means the registry door itself is
    // unanswerable — `na`, never a false `0/6` claim.
    let mut up = 0u64;
    for name in tc::TOOL_SYSINFO_SVC {
        let slot = lookup_service(REG, name, LOOKUP_RETRIES);
        if slot != u64::MAX {
            up += 1;
            let _ = cnode_revoke(slot);
        }
    }
    if up == 0 {
        n = push_str(out, n, b"svc reg=na\n");
    } else {
        n = push_str(out, n, b"svc reg=");
        n = push_dec(out, n, up);
        n = push_str(out, n, b"/");
        n = push_dec(out, n, tc::TOOL_SYSINFO_SVC.len() as u64);
        n = push_str(out, n, b"\n");
    }
    rows += 1;
    // Row 8 — the honest bound: the metrics the work order names
    // but no existing leg exposes (free PMM frames — R-U-6 — the
    // live ASSIST session census — the frozen wire carries no
    // stats op), named rather than invented.
    n = push_str(out, n, b"na pmm-fr assist-live\n");
    rows += 1;
    // The census trailer — the row count IS the layout constant.
    n = push_str(out, n, b"sysinfo_rows=");
    n = push_dec(out, n, rows);
    n = push_str(out, n, b"\n");
    ExecOut::Ok(n)
}

/// Dispatch one parsed call through the caller's own doors — the
/// closed alphabet is the fence, and the write arm's fence is its
/// own name grammar + byte/file bounds (never a wider authority).
/// `sid` is the loop's own ASSIST sid for the census verbs that
/// name it (G.25's `sysinfo` — the only arm whose rows carry the
/// caller's own session).
pub fn exec(call: &tc::ToolCall, sid: u32, out: &mut [u8]) -> ExecOut {
    match call {
        tc::ToolCall::Ls(sel) => exec_ls(*sel, out),
        tc::ToolCall::Cat(path) => exec_cat(path, out),
        tc::ToolCall::Lookup(name) => exec_lookup(name, out),
        tc::ToolCall::Ps => exec_ps(out),
        tc::ToolCall::Status(pid) => exec_status(*pid, out),
        tc::ToolCall::Write { name, text } => exec_write(name, text, out),
        tc::ToolCall::Df(sel) => exec_df(*sel, out),
        tc::ToolCall::Find { sel, pat } => exec_find(*sel, pat, out),
        tc::ToolCall::Grep { pat, path } => exec_grep(pat, path, out),
        tc::ToolCall::Wc(path) => exec_wc(path, out),
        tc::ToolCall::Head(path) => exec_head(path, out),
        tc::ToolCall::Tail(path) => exec_tail(path, out),
        tc::ToolCall::Stat(path) => exec_stat(path, out),
        tc::ToolCall::File(path) => exec_file(path, out),
        tc::ToolCall::Mem => exec_mem(out),
        tc::ToolCall::MemSearch { pat } => exec_memsearch(pat, out),
        // G.25 — the `sysinfo` block is all door-side state (the
        // RO telemetry page, the pm LIST census, the LS drains,
        // the registry probes, the caller's own `sid`) — the exec
        // path owns it verbatim like the observation arms, on
        // EVERY client ungated: `sysinfo|<rest>` refuses
        // `sysinfo: bad arg` typed (the verb takes no args — every
        // `Some`), `sysinfo` bare stages the block.
        tc::ToolCall::SysInfo { arg } => match arg {
            None => exec_sysinfo(sid, out),
            Some(_) => {
                let n = push_str(out, 0, tc::TOOL_REFUSED_SYSINFO_ARG);
                ExecOut::RefusedReason("sysinfo: bad arg", n)
            }
        },
        // G.26 — `search` is a door verb like `grep`/`memsearch`:
        // `exec` runs it ungated on BOTH gate postures (the
        // tmpfs-content recall mutates nothing — never a proposal,
        // never the `confirm-required` arm).
        tc::ToolCall::Search { scope, pat } => exec_search(scope, pat, out),
        // G.27 — `diff` is a door verb like `search`: the
        // `search`/`edit` loop's verification close mutates nothing
        // (two read_window pulls only) — `exec` runs it ungated on
        // BOTH gate postures, never a proposal.
        tc::ToolCall::Diff { a, b } => exec_diff(a, b, out),
        // G.17/G.21/G.22/G.23 — the mutation family never reaches the
        // door arms: `tool_loop` intercepts `run`/`confirm:`/`edit`/
        // `script` at the confirm gate (`script`'s union census
        // decides which scripts ride it — the door arms still refuse
        // every shape that escapes), and `history` rides the gate's
        // own `exec_history` arm — the ring is client-side state the
        // door path can't name (`confirm-required` is the same
        // honest no-path verdict, not a mutation claim). `exec`
        // still answers typed for shape completeness — a call
        // escaping the gate refuses `confirm-required`, never a
        // silent mutation.
        tc::ToolCall::Run { .. }
        | tc::ToolCall::Confirm { .. }
        | tc::ToolCall::Edit(_)
        | tc::ToolCall::Script { .. }
        | tc::ToolCall::History { .. }
        | tc::ToolCall::Vars { .. } => {
            let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
            ExecOut::RefusedReason("confirm-required", n)
        }
    }
}

// ── the tool loop ───────────────────────────────────────────────────

/// What feeds the parser each round. `Model` is the real pulled text
/// (the live path); `Once`/`Every` carry the scripted emitter's tag —
/// the test double driving the machinery legs — `Once` emits the tag
/// exactly once then hands the stream back to the model's pull,
/// `Every` re-emits it each round until the named budget binds.
pub enum Emit<'a> {
    Model,
    Once(&'a [u8]),
    Every(&'a [u8]),
}

/// The gate's verdict on a presented mutation line (G.17).
pub enum GateVerdict {
    /// The user confirmed — the `confirm:` re-entry runs.
    Approve,
    /// The user refused (any non-`y` answer) — `confirm-denied`.
    Deny,
    /// This client has no user-confirm path — `confirm-required`.
    NoPath,
}

/// The client-confirm surface. `propose` presents `line` (the
/// proposed `verb args` span — a shell line for `run`, the
/// `edit|…` spec for `edit`, the `script|<lines>` payload for
/// `script` — emission bytes verbatim) and
/// answers the verdict — the shell shows it on the console and
/// reads the user's `y`/`n` keystroke. `exec_line` runs an
/// APPROVED line through the client's own dispatch machinery and
/// `exec_edit` applies an APPROVED edit spec through the client's
/// own staging+write machinery (the U20 ed-subset legs — single
/// mechanism), each staging the result text in `out` (ExecOut
/// verbatim) — they are only reached after an Approve; a
/// `Deny`/`NoPath` never touches them. G.22: `exec_script` runs
/// a WHOLE script payload — every newline-separated row through
/// the SAME dispatch leg `u26_run_file`/`cmd_*` take (never a
/// second executor) — reached on Approve for a mutating union OR
/// directly for a read-only union (the read-only verbs' posture).
/// G.23: `exec_history` stages the client's OWN command-history
/// ring — the U28 `N line` rows — reached directly for a read call
/// like the observation verbs' path (a ring read mutates nothing).
/// `n` slices the LAST n entries; `None` the whole live ring. A
/// console-less client owns no ring the verb could read — the
/// same `confirm-required` no-path verdict `exec_script` gives.
/// G.24: `exec_vars` stages the client's OWN SHELL_VAR table —
/// the U19 `NAME=VAL` rows — reached directly for a read call
/// like `exec_history` (a table read mutates nothing). `sel`
/// picks the selection: `None` the whole live table, `Count(n)`
/// the FIRST n entries (insertion order), `Name(n)` the single
/// var by name. A console-less client owns no table the verb
/// could read — the same `confirm-required` no-path verdict.
pub trait ConfirmGate {
    fn propose(&mut self, line: &[u8]) -> GateVerdict;
    fn exec_line(&mut self, line: &[u8], out: &mut [u8]) -> ExecOut;
    fn exec_edit(&mut self, spec: &tc::EditSpec<'_>, out: &mut [u8]) -> ExecOut;
    fn exec_script(&mut self, lines: &[u8], out: &mut [u8]) -> ExecOut;
    /// a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the ReadOnly-consent
    /// exec — `exec_script`'s own row loop under the dispatch-side
    /// SCRIPT_RO enforcement, so every re-entry refuses a Mutating
    /// head typed (`script: read-only`) instead of relying on the
    /// pre-expansion census's completeness.
    fn exec_script_ro(&mut self, lines: &[u8], out: &mut [u8]) -> ExecOut;
    fn exec_history(&mut self, n: Option<u64>, out: &mut [u8]) -> ExecOut;
    fn exec_vars(&mut self, sel: Option<tc::VarsSel<'_>>, out: &mut [u8]) -> ExecOut;
}

/// The always-closed gate — a client with no user-confirm path
/// (user/ask's console-less spawn). Every mutation proposal refuses
/// `confirm-required` typed; the exec arms exist only for the trait
/// shape and refuse the same way (they are never reached).
pub struct NoConfirm;
impl ConfirmGate for NoConfirm {
    fn propose(&mut self, _line: &[u8]) -> GateVerdict {
        GateVerdict::NoPath
    }

    fn exec_line(&mut self, _line: &[u8], out: &mut [u8]) -> ExecOut {
        let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
        ExecOut::RefusedReason("confirm-required", n)
    }

    fn exec_edit(&mut self, _spec: &tc::EditSpec<'_>, out: &mut [u8]) -> ExecOut {
        let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
        ExecOut::RefusedReason("confirm-required", n)
    }

    fn exec_script(&mut self, _lines: &[u8], out: &mut [u8]) -> ExecOut {
        let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
        ExecOut::RefusedReason("confirm-required", n)
    }

    fn exec_script_ro(&mut self, _lines: &[u8], out: &mut [u8]) -> ExecOut {
        let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
        ExecOut::RefusedReason("confirm-required", n)
    }

    fn exec_history(&mut self, _n: Option<u64>, out: &mut [u8]) -> ExecOut {
        let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
        ExecOut::RefusedReason("confirm-required", n)
    }

    fn exec_vars(&mut self, _sel: Option<tc::VarsSel<'_>>, out: &mut [u8]) -> ExecOut {
        let n = push_str(out, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
        ExecOut::RefusedReason("confirm-required", n)
    }
}

/// The loop's outcome — `pulled` sums every drained wire pull (the
/// grounded answers), `calls` the executed calls (≤ TOOL_BUDGET),
/// `runs` the admitted mutation proposals (≤ TOOL_RUN_MAX), and
/// `run_exhausted` records the run-bound verdict ending the turn.
pub struct LoopOut {
    pub pulled: u64,
    pub calls: u32,
    pub exhausted: bool,
    pub runs: u32,
    pub run_exhausted: bool,
}

/// Emit→exec→splice→pull on `sid`. The round-1 parse input is the
/// script under `Once`/`Every`, else `emit_buf[..first_len]` — the
/// real emission the caller just pulled (under `Model`, or the rounds
/// after a `Once` script). Subsequent pulls overwrite `emit_buf`, so
/// the parser and the sink see each round's own bytes. COM1 markers
/// name each step under `[<mark>]`: `TOOL_CALL` (parsed) →
/// `TOOL_EXEC`/`TOOL_REFUSED` (executed via the caller's own doors)
/// → `TOOL_SPLICED` (the `t\n` turn committed). `TOOL_BUDGET
/// exhausted` is the typed bound on a call arriving with the budget
/// spent; unrecognized or malformed tags are prose and never reach
/// the loop's error path.
pub fn tool_loop(
    ep: u64,
    sid: u32,
    first_len: usize,
    mode: &Emit<'_>,
    mark_prefix: &str,
    emit_buf: &mut [u8],
    res_buf: &mut [u8],
    call_buf: &mut [u8],
    turn_buf: &mut [u8],
    sink: &mut dyn FnMut(&[u8]),
    gate: &mut dyn ConfirmGate,
) -> LoopOut {
    let mut out = LoopOut {
        pulled: 0,
        calls: 0,
        exhausted: false,
        runs: 0,
        run_exhausted: false,
    };
    let mut cur_len = first_len;
    let mut round = 0u32;
    loop {
        // Resolve this round's parse input: the scripted emitter's
        // tag, else the model's last pull sitting in emit_buf.
        let cur: &[u8] = match mode {
            Emit::Every(tag) => tag,
            Emit::Once(tag) if round == 0 => tag,
            _ => &emit_buf[..cur_len],
        };
        round += 1;
        // G.18 — an emission may carry a bounded RUN of `[[tool:..]]`
        // tags. The stepper walks them in order (sequential-only —
        // the documented bound): each through the same grammar,
        // budget, and gate a solo call takes, accumulating ONE `t\n`
        // turn that threads every result, so call N reads calls
        // 1..N-1's outputs verbatim. G.20 — a span that matches the
        // `[[tool:`-ish envelope but fails the grammar gets ONE
        // bounded repair (the canonicalized candidate then takes the
        // same grammar/census/gate verbatim, `repaired:` named to
        // the user). A tagless or non-repairable emission ends the
        // loop exactly like `parse_emission`'s `Prose` — the
        // solo-tag path stays byte-for-byte.
        let mut at = 0usize;
        let mut seq = 0usize;
        let mut tlen = 0usize;
        let mut ctx = 0usize;
        'seq: loop {
            // G.20 — the repair scratch: one bounded canonicalization
            // stage per span; a repaired candidate borrows it only
            // inside this iteration, then rides the identical
            // budget/census/gate path a first-try call takes.
            let mut rbuf = [0u8; tc::TOOL_TAG_INNER_MAX];
            let call = match tc::parse_seq_repair(cur, at, &mut rbuf) {
                tc::SeqRepair::Done => break 'seq,
                tc::SeqRepair::Bad => {
                    if seq == 0 {
                        // Prose — no call in this emission at all.
                        break 'seq;
                    }
                    // A `[[tool:` opener the grammar refuses, found
                    // mid-sequence — the run stops with the typed
                    // refusal naming the 1-based position.
                    mark(mark_prefix, &["TOOL_MULTI stop=bad"]);
                    tlen = push_str(turn_buf, tlen, b"\n");
                    tlen = push_str(turn_buf, tlen, tc::TOOL_REFUSED_MULTI_BAD);
                    tlen = push_dec(turn_buf, tlen, (seq + 1) as u64);
                    break 'seq;
                }
                tc::SeqRepair::Call {
                    next,
                    call,
                    repaired,
                } => {
                    if let Some((rfrom, rto, rclosed)) = repaired {
                        // The ladder's candidate is never a silent
                        // rewrite — `repaired: <raw>→<member>` names
                        // the verb the span canonicalized to (plus a
                        // `]]` when the close was minted) before the
                        // call's own row lands; the COM1 mark
                        // records it grep-friendly.
                        mark(
                            mark_prefix,
                            &[
                                "TOOL_REPAIR ",
                                core::str::from_utf8(rfrom)
                                    .unwrap_or("?"),
                                "->",
                                rto,
                                if rclosed { "]]" } else { "" },
                            ],
                        );
                        sink(b"\nrepaired: ");
                        if rfrom == rto.as_bytes() {
                            // Fold/trim/minted-close only — the verb
                            // didn't change; name it once and let
                            // the `]]` tail mark the minted close.
                            sink(rto.as_bytes());
                        } else {
                            sink(rfrom);
                            sink("→".as_bytes());
                            sink(rto.as_bytes());
                        }
                        if rclosed {
                            sink(b"]]");
                        }
                    }
                    if seq >= tc::MULTI_MAX {
                        // The bounded run's named refusal — spliced
                        // into the turn so the model re-plans, never
                        // a silent drop.
                        mark(mark_prefix, &["TOOL_MULTI stop=too-many"]);
                        tlen = push_str(turn_buf, tlen, b"\n");
                        tlen = push_str(
                            turn_buf,
                            tlen,
                            tc::TOOL_REFUSED_MULTI_TOO_MANY,
                        );
                        break 'seq;
                    }
                    at = next;
                    seq += 1;
                    if seq >= 2 {
                        mark_n(mark_prefix, "TOOL_MULTI seq=", seq as u64);
                    }
                    call
                }
            };
            // The named bound: a parsed call arriving after
            // TOOL_BUDGET executions is refused by the budget —
            // typed, logged, and the loop ends (the session never
            // wedges). Mid-sequence the accumulated turn still
            // splices — the calls already run keep their results.
            if out.calls >= tc::TOOL_BUDGET {
                print("[");
                print(mark_prefix);
                print("] TOOL_BUDGET used=");
                print_dec(out.calls as u64);
                print(" bound=");
                print_dec(tc::TOOL_BUDGET as u64);
                print("\n");
                mark(mark_prefix, &["TOOL_BUDGET exhausted"]);
                out.exhausted = true;
                break 'seq;
            }
            out.calls += 1;
            // Canonicalize + mark before anything can overwrite `cur`.
            let clen = tc::canonical_call(&call, call_buf);
            mark(
                mark_prefix,
                &[
                    "TOOL_CALL call=\"",
                    core::str::from_utf8(&call_buf[..clen]).unwrap_or("?"),
                    "\"",
                ],
            );
        // Execute through the client's own doors — refused legs land
        // as `refused code=..`/`refused absent` result text. The
        // sink'd status line tells the user what the tool did.
        //
        // G.17 — the mutation family never reaches `exec`'s door
        // arms: `run` proposes through the client's confirm gate and
        // only an Approve re-enters the parser with the gate's own
        // `confirm:` tag; a `confirm:` parsed off a raw emission is
        // `refused confirm-required` — never a silent mutation path.
            // The run family's bound, verb, and gate verdicts all land
            // as typed refusals spliced verbatim like any other refused
            // call.
            let mut denied = false;
            let ex = match call {
                tc::ToolCall::Confirm { .. } => {
                    let n =
                        push_str(res_buf, 0, tc::TOOL_REFUSED_CONFIRM_REQUIRED);
                    ExecOut::RefusedReason("confirm-required", n)
                }
                tc::ToolCall::Run { line } => {
                    let verb = tc::run_verb(line);
                    if !tc::run_verb_ok(verb) {
                        // `run` carrying a verb outside the mutate
                        // family — `run kill`, `run uptime` — refuses
                        // the convention's typed name for a verb the
                        // caller's own set doesn't carry.
                        let n = push_str(res_buf, 0, tc::TOOL_REFUSED_UNSUPPORTED);
                        ExecOut::RefusedReason("tool-unsupported", n)
                    } else if !tc::run_line_ok(line) {
                        // Whole-line gate (F-LLM-1-11 +
                        // F-LLM-REV-1-1): a `;`/`&&`/`||` tail, a `|`
                        // stage, or a `$(...)` span inside `<line>`
                        // rides the confirm gate's own exec into the
                        // dispatch alphabet — every chain-split
                        // segment head must be in the union alphabet
                        // and every substitution inner head in the
                        // observation alphabet, else the line
                        // refuses typed BEFORE any `propose` (the
                        // gate never displays what it can't gate).
                        let n = push_str(res_buf, 0, tc::TOOL_REFUSED_RUN_VERB);
                        ExecOut::RefusedReason("run-verb", n)
                    } else if out.runs >= tc::TOOL_RUN_MAX {
                        mark_n(mark_prefix, "TOOL_RUN used=", out.runs as u64);
                        mark_n(
                            mark_prefix,
                            "TOOL_RUN bound=",
                            tc::TOOL_RUN_MAX as u64,
                        );
                        out.run_exhausted = true;
                        let n = push_str(res_buf, 0, tc::TOOL_REFUSED_RUN_BOUND);
                        ExecOut::RefusedReason("run-bound", n)
                    } else {
                        out.runs += 1;
                        mark(
                            mark_prefix,
                            &["TOOL_CONFIRM proposed=\"", line, "\""],
                        );
                        match gate.propose(line.as_bytes()) {
                            GateVerdict::Approve => {
                                mark(
                                    mark_prefix,
                                    &["TOOL_CONFIRM verdict=approve"],
                                );
                                // The confirm reply re-enters the
                                // toolcall parser: the gate's own
                                // `[[tool:confirm:<line>]]` is built
                                // client-side and fed back through
                                // parse_emission — it must land
                                // `Confirm` of the SAME line verbatim
                                // (TOOL_RUN_LINE_MAX keeps the re-wrap
                                // inside the tag window), else the
                                // reply refuses confirm-required.
                                let mut ctag = [0u8; 7
                                    + tc::TOOL_CONFIRM_PREFIX.len()
                                    + tc::TOOL_RUN_LINE_MAX
                                    + 2];
                                let mut cn = 0usize;
                                for part in [
                                    tc::TOOL_TAG_OPEN,
                                    tc::TOOL_CONFIRM_PREFIX.as_bytes(),
                                    line.as_bytes(),
                                    tc::TOOL_TAG_CLOSE,
                                ] {
                                    cn = push_str(&mut ctag, cn, part);
                                }
                                let (_, cparsed) = tc::parse_emission(&ctag[..cn]);
                                match cparsed {
                                    tc::ToolParse::Call(
                                        tc::ToolCall::Confirm { line: cl },
                                    ) if cl == line => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM reparse=call"],
                                        );
                                        gate.exec_line(line.as_bytes(), res_buf)
                                    }
                                    _ => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM reparse=failed"],
                                        );
                                        let n = push_str(
                                            res_buf,
                                            0,
                                            tc::TOOL_REFUSED_CONFIRM_REQUIRED,
                                        );
                                        ExecOut::RefusedReason(
                                            "confirm-required",
                                            n,
                                        )
                                    }
                                }
                            }
                            GateVerdict::Deny => {
                                mark(mark_prefix, &["TOOL_CONFIRM verdict=deny"]);
                                denied = true;
                                let n = push_str(
                                    res_buf,
                                    0,
                                    tc::TOOL_REFUSED_CONFIRM_DENIED,
                                );
                                ExecOut::RefusedReason("confirm-denied", n)
                            }
                            GateVerdict::NoPath => {
                                mark(
                                    mark_prefix,
                                    &["TOOL_CONFIRM verdict=no-path"],
                                );
                                let n = push_str(
                                    res_buf,
                                    0,
                                    tc::TOOL_REFUSED_CONFIRM_REQUIRED,
                                );
                                ExecOut::RefusedReason("confirm-required", n)
                            }
                        }
                    }
                }
                tc::ToolCall::Edit(spec) => {
                    // G.21 — the file-edit proposal rides the SAME
                    // gate `run` takes: the spec census refuses
                    // typed before any `propose` (op membership +
                    // per-op arity → `bad-op`, the line#'s digit
                    // shape → `bad-line` — neither spends a run
                    // slot), the admitted proposal counts against
                    // the shared TOOL_RUN_MAX mutation bound, and
                    // only an Approve re-enters the parser with the
                    // gate's own `confirm:edit|…` tag — the gate's
                    // `exec_edit` apply runs the staged-length
                    // bound, the ns write gate, and the file write
                    // behind the caller's own machinery.
                    if !tc::edit_op_ok(spec.op) || !tc::edit_arity_ok(&spec) {
                        let n = push_str(res_buf, 0, tc::TOOL_REFUSED_BAD_OP);
                        ExecOut::RefusedReason("bad-op", n)
                    } else if spec.op != "append"
                        && tc::edit_lineno(spec.arg).is_none()
                    {
                        let n = push_str(res_buf, 0, tc::TOOL_REFUSED_BAD_LINE);
                        ExecOut::RefusedReason("bad-line", n)
                    } else if out.runs >= tc::TOOL_RUN_MAX {
                        mark_n(mark_prefix, "TOOL_RUN used=", out.runs as u64);
                        mark_n(
                            mark_prefix,
                            "TOOL_RUN bound=",
                            tc::TOOL_RUN_MAX as u64,
                        );
                        out.run_exhausted = true;
                        let n = push_str(res_buf, 0, tc::TOOL_REFUSED_RUN_BOUND);
                        ExecOut::RefusedReason("run-bound", n)
                    } else {
                        out.runs += 1;
                        // The proposed text is the canonical spec
                        // verbatim — call_buf already carries the
                        // `edit|<path>|<op>|<arg>[|<text>]` shape
                        // the `confirm:` re-wrap re-parses by
                        // construction (TOOL_EDIT_ARG_MAX).
                        let eline = core::str::from_utf8(&call_buf[..clen])
                            .unwrap_or("");
                        mark(
                            mark_prefix,
                            &["TOOL_CONFIRM proposed=\"", eline, "\""],
                        );
                        match gate.propose(eline.as_bytes()) {
                            GateVerdict::Approve => {
                                mark(
                                    mark_prefix,
                                    &["TOOL_CONFIRM verdict=approve"],
                                );
                                let mut ctag = [0u8; 7
                                    + tc::TOOL_CONFIRM_PREFIX.len()
                                    + tc::TOOL_RUN_LINE_MAX
                                    + 2];
                                let mut cn = 0usize;
                                for part in [
                                    tc::TOOL_TAG_OPEN,
                                    tc::TOOL_CONFIRM_PREFIX.as_bytes(),
                                    eline.as_bytes(),
                                    tc::TOOL_TAG_CLOSE,
                                ] {
                                    cn = push_str(&mut ctag, cn, part);
                                }
                                let (_, cparsed) = tc::parse_emission(&ctag[..cn]);
                                match cparsed {
                                    tc::ToolParse::Call(
                                        tc::ToolCall::Confirm { line: cl },
                                    ) if cl == eline => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM reparse=call"],
                                        );
                                        gate.exec_edit(&spec, res_buf)
                                    }
                                    _ => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM reparse=failed"],
                                        );
                                        let n = push_str(
                                            res_buf,
                                            0,
                                            tc::TOOL_REFUSED_CONFIRM_REQUIRED,
                                        );
                                        ExecOut::RefusedReason(
                                            "confirm-required",
                                            n,
                                        )
                                    }
                                }
                            }
                            GateVerdict::Deny => {
                                mark(mark_prefix, &["TOOL_CONFIRM verdict=deny"]);
                                denied = true;
                                let n = push_str(
                                    res_buf,
                                    0,
                                    tc::TOOL_REFUSED_CONFIRM_DENIED,
                                );
                                ExecOut::RefusedReason("confirm-denied", n)
                            }
                            GateVerdict::NoPath => {
                                mark(
                                    mark_prefix,
                                    &["TOOL_CONFIRM verdict=no-path"],
                                );
                                let n = push_str(
                                    res_buf,
                                    0,
                                    tc::TOOL_REFUSED_CONFIRM_REQUIRED,
                                );
                                ExecOut::RefusedReason("confirm-required", n)
                            }
                        }
                    }
                }
                tc::ToolCall::Script { lines } => {
                    // G.22 — the script proposal's union census
                    // decides the gate class BEFORE row 1 ever
                    // dispatches (never a lazy mid-script gate):
                    // the free verdicts (over-cap payload bytes /
                    // decoded rows, a nested `[[tool:` statement,
                    // an interactive head) refuse typed at no run
                    // cost — the `bad-op`/`bad-line` layering —
                    // a read-only union runs `exec_script` ungated
                    // like the observation verbs, and a mutating
                    // union rides the SAME `propose`/`confirm:`
                    // path `run`/`edit` take, the admitted
                    // proposal counting against the shared
                    // TOOL_RUN_MAX mutation bound. The consent
                    // display is the canonical `script|<lines>`
                    // verbatim — the user consents to the actual
                    // script text, not a summary.
                    match tc::script_gate(lines) {
                        tc::ScriptGate::Bytes => {
                            let n = push_str(
                                res_buf,
                                0,
                                tc::TOOL_REFUSED_SCRIPT_BYTES,
                            );
                            ExecOut::RefusedReason("script: bytes", n)
                        }
                        tc::ScriptGate::Lines => {
                            let n = push_str(
                                res_buf,
                                0,
                                tc::TOOL_REFUSED_SCRIPT_LINES,
                            );
                            ExecOut::RefusedReason("script: lines", n)
                        }
                        tc::ScriptGate::NestedTool => {
                            let n = push_str(
                                res_buf,
                                0,
                                tc::TOOL_REFUSED_NESTED_TOOL,
                            );
                            ExecOut::RefusedReason("nested-tool", n)
                        }
                        tc::ScriptGate::Interactive => {
                            let n = push_str(
                                res_buf,
                                0,
                                tc::TOOL_REFUSED_INTERACTIVE,
                            );
                            ExecOut::RefusedReason("interactive", n)
                        }
                        // The ungated path — a read-only union
                        // rides no proposal at all (`ls`/`cat`'s
                        // posture verbatim), but dispatches under
                        // SCRIPT_RO — a-shell-r3cc-corr's
                        // dispatch-side enforcement leg.
                        tc::ScriptGate::ReadOnly => {
                            gate.exec_script_ro(lines.as_bytes(), res_buf)
                        }
                        tc::ScriptGate::Mutating => {
                            if out.runs >= tc::TOOL_RUN_MAX {
                                mark_n(
                                    mark_prefix,
                                    "TOOL_RUN used=",
                                    out.runs as u64,
                                );
                                mark_n(
                                    mark_prefix,
                                    "TOOL_RUN bound=",
                                    tc::TOOL_RUN_MAX as u64,
                                );
                                out.run_exhausted = true;
                                let n = push_str(
                                    res_buf,
                                    0,
                                    tc::TOOL_REFUSED_RUN_BOUND,
                                );
                                ExecOut::RefusedReason("run-bound", n)
                            } else {
                                out.runs += 1;
                                // The proposed text is the canonical
                                // `script|<lines>` verbatim — call_buf
                                // already carries the shape the
                                // `confirm:` re-wrap re-parses by
                                // construction (SCRIPT_BYTES_MAX).
                                let eline = core::str::from_utf8(
                                    &call_buf[..clen],
                                )
                                .unwrap_or("");
                                mark(
                                    mark_prefix,
                                    &["TOOL_CONFIRM proposed=\"", eline, "\""],
                                );
                                match gate.propose(eline.as_bytes()) {
                                    GateVerdict::Approve => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM verdict=approve"],
                                        );
                                        let mut ctag = [0u8; 7
                                            + tc::TOOL_CONFIRM_PREFIX.len()
                                            + tc::TOOL_RUN_LINE_MAX
                                            + 2];
                                        let mut cn = 0usize;
                                        for part in [
                                            tc::TOOL_TAG_OPEN,
                                            tc::TOOL_CONFIRM_PREFIX.as_bytes(),
                                            eline.as_bytes(),
                                            tc::TOOL_TAG_CLOSE,
                                        ] {
                                            cn = push_str(&mut ctag, cn, part);
                                        }
                                        let (_, cparsed) =
                                            tc::parse_emission(&ctag[..cn]);
                                        match cparsed {
                                            tc::ToolParse::Call(
                                                tc::ToolCall::Confirm {
                                                    line: cl,
                                                },
                                            ) if cl == eline => {
                                                mark(
                                                    mark_prefix,
                                                    &["TOOL_CONFIRM reparse=call"],
                                                );
                                                gate.exec_script(
                                                    lines.as_bytes(),
                                                    res_buf,
                                                )
                                            }
                                            _ => {
                                                mark(
                                                    mark_prefix,
                                                    &["TOOL_CONFIRM reparse=failed"],
                                                );
                                                let n = push_str(
                                                    res_buf,
                                                    0,
                                                    tc::TOOL_REFUSED_CONFIRM_REQUIRED,
                                                );
                                                ExecOut::RefusedReason(
                                                    "confirm-required",
                                                    n,
                                                )
                                            }
                                        }
                                    }
                                    GateVerdict::Deny => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM verdict=deny"],
                                        );
                                        denied = true;
                                        let n = push_str(
                                            res_buf,
                                            0,
                                            tc::TOOL_REFUSED_CONFIRM_DENIED,
                                        );
                                        ExecOut::RefusedReason(
                                            "confirm-denied",
                                            n,
                                        )
                                    }
                                    GateVerdict::NoPath => {
                                        mark(
                                            mark_prefix,
                                            &["TOOL_CONFIRM verdict=no-path"],
                                        );
                                        let n = push_str(
                                            res_buf,
                                            0,
                                            tc::TOOL_REFUSED_CONFIRM_REQUIRED,
                                        );
                                        ExecOut::RefusedReason(
                                            "confirm-required",
                                            n,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                // G.23 — `history` is a READ verb whose rows live in
                // the CLIENT's own command-history ring: the gate's
                // `exec_history` arm stages them (the observation
                // verbs' posture — ungated, never a proposal). The
                // `|`-rest arg census runs FIRST: `history_arg`
                // admits a digit count ≤ the ring cap; every other
                // arg — `-c`-shaped ring-clear bytes included —
                // refuses `history: bad arg` typed BEFORE the gate
                // is ever consulted (no keystroke, no minted
                // authority — the mutation stays shell-side).
                tc::ToolCall::History { arg } => match arg {
                    None => gate.exec_history(None, res_buf),
                    Some(a) => match tc::history_arg(a) {
                        Some(n) => gate.exec_history(Some(n), res_buf),
                        None => {
                            let n = push_str(
                                res_buf,
                                0,
                                tc::TOOL_REFUSED_HISTORY_ARG,
                            );
                            ExecOut::RefusedReason("history: bad arg", n)
                        }
                    },
                },
                // G.24 — `vars` is a READ verb whose rows live in
                // the CLIENT's own SHELL_VAR table: the gate's
                // `exec_vars` arm stages them (the observation
                // verbs' posture — ungated, never a proposal). The
                // `|`-rest arg census runs FIRST: `vars_arg`
                // admits a digit count ≤ the table cap or a
                // var-name alphabet member; every other arg —
                // the `-`-flag shapes included — refuses
                // `vars: bad arg` typed BEFORE the gate is ever
                // consulted (no keystroke, no minted authority —
                // the table's writes stay REPL-side).
                tc::ToolCall::Vars { arg } => match arg {
                    None => gate.exec_vars(None, res_buf),
                    Some(a) => match tc::vars_arg(a) {
                        Some(sel) => gate.exec_vars(Some(sel), res_buf),
                        None => {
                            let n = push_str(
                                res_buf,
                                0,
                                tc::TOOL_REFUSED_VARS_ARG,
                            );
                            ExecOut::RefusedReason("vars: bad arg", n)
                        }
                    },
                },
                _ => exec(&call, sid, res_buf),
            };
            let rlen = ex.len();
            match ex.refused() {
                None => mark_n(mark_prefix, "TOOL_EXEC bytes=", rlen as u64),
                Some(Refused::Absent) => mark(mark_prefix, &["TOOL_REFUSED absent"]),
                Some(Refused::Code(code)) => mark_n(mark_prefix, "TOOL_REFUSED code=", code),
                Some(Refused::Reason(r)) => mark(mark_prefix, &["TOOL_REFUSED ", r]),
            }
            mark_n(mark_prefix, "TOOL_RESULT bytes=", rlen as u64);
            if let Ok(s) = core::str::from_utf8(&res_buf[..rlen]) {
                print(s);
            } else {
                print("<nutf8>");
            }
            sink(b"\ntool ");
            sink(&call_buf[..clen]);
            sink(match ex.refused() {
                None => b" ok\n" as &[u8],
                Some(Refused::Absent) => b" refused absent\n",
                Some(_) => b" refused\n",
            });
            // Result threading (G.18): from the second call on, the
            // accumulated result bytes bound at `MULTI_CTX_MAX` — a
            // result that would push the running sum over stops the
            // run with the typed `multi: ctx bound` refusal. The
            // first call keeps `TOOL_RESULT_MAX` verbatim.
            if seq >= 2 && ctx + rlen > tc::MULTI_CTX_MAX {
                mark(mark_prefix, &["TOOL_MULTI stop=ctx"]);
                // The triggering call already ran — its
                // `\n<call>\n<result>` row lands as a bounded
                // PREFIX: the `\n<call>\n` framing verbatim plus
                // the result's first `MULTI_CTX_MAX - ctx` bytes,
                // so an `applied`/denied verdict at the row's head
                // reaches the model and the `ctx bound` stop row
                // discloses the cut. The prefix is one well-formed
                // row — a truncated result is a row, never mid-row
                // bytes leaking into the next turn — and appended
                // result bytes still bind at `MULTI_CTX_MAX`
                // (`ctx + keep <= MULTI_CTX_MAX` by construction).
                let keep = (tc::MULTI_CTX_MAX - ctx).min(rlen);
                tlen = push_str(turn_buf, tlen, b"\n");
                tlen = push_str(turn_buf, tlen, &call_buf[..clen]);
                tlen = push_str(turn_buf, tlen, b"\n");
                tlen = push_str(turn_buf, tlen, &res_buf[..keep]);
                tlen = push_str(turn_buf, tlen, b"\n");
                tlen = push_str(turn_buf, tlen, tc::TOOL_REFUSED_MULTI_CTX);
                break 'seq;
            }
            ctx += rlen;
            // The turn assembles `t\n<call>\n<result>` + one
            // `\n<call>\n<result>` row per later call — call 1 goes
            // through `build_tool_turn` so a solo tag splices
            // byte-for-byte what it always did.
            if seq == 1 {
                tlen = tc::build_tool_turn(
                    turn_buf,
                    &call_buf[..clen],
                    &res_buf[..rlen],
                );
            } else {
                tlen = push_str(turn_buf, tlen, b"\n");
                tlen = push_str(turn_buf, tlen, &call_buf[..clen]);
                tlen = push_str(turn_buf, tlen, b"\n");
                tlen = push_str(turn_buf, tlen, &res_buf[..rlen]);
            }
            if denied {
                // The gate's `n` stops the run — the denied call's
                // `refused confirm-denied` row stays verbatim and the
                // sequence's own row names the 1-based position.
                mark(mark_prefix, &["TOOL_MULTI stop=denied"]);
                tlen = push_str(turn_buf, tlen, b"\n");
                tlen = push_str(turn_buf, tlen, tc::TOOL_REFUSED_MULTI_DENIED);
                tlen = push_dec(turn_buf, tlen, seq as u64);
                break 'seq;
            }
            if out.run_exhausted {
                // The run family's typed bound ends the turn — the
                // accumulated rows splice below, `TOOL_RUN exhausted`
                // marks after, and the loop breaks the same way.
                break 'seq;
            }
        }
        if tlen == 0 {
            // Prose round (or a call that hit the budget before it
            // could run) — the loop ends exactly like
            // `parse_emission`'s `Prose` break did.
            break;
        }
        // Splice the assembled `t\n` turn as the next user turn — the
        // ordinary PROMPT path, opaque bytes on the wire; one turn
        // carries the whole sequence's calls + results.
        let t = assist_turn(ep, sid, &turn_buf[..tlen], emit_buf, sink);
        out.pulled += t.pulled;
        print("[");
        print(mark_prefix);
        print("] TOOL_SPLICED sid=");
        print_dec(sid as u64);
        print(" bytes=");
        print_dec(tlen as u64);
        print("\n");
        // Next round's parse input for the `Model`/`Once` cases is
        // the just-pulled emission (captured into emit_buf); `Every`
        // re-emits the script regardless.
        cur_len = t.captured;
        if out.run_exhausted {
            mark(mark_prefix, &["TOOL_RUN exhausted"]);
            break;
        }
        if out.exhausted {
            break;
        }
    }
    out
}
