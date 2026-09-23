//! `user/ask` — the Track U.7 demo suite's ASSIST client program
//! (A-U7-DEMOS), G9+G.11 revision: a spawned domain driving the
//! multi-turn conversation + persisted-history legs of the ASSIST
//! v2 wire, then the G.11 tool-call legs through the shared
//! `userland_rt::toolcall` client. The legs: HELLO (1..2 window,
//! RESUME — this principal's own persisted transcript continues the
//! conversation; the per-session namespace means a fresh tid's
//! RESUME is an honest no-history mint, malformed is a typed refusal
//! with no sid) → sid → two PROMPT turns on the same sid (turn 2's
//! answer rides turn 1's context — the domain's own serial splice
//! marker is the verbatim proof) → the scripted-emitter tool legs
//! (`[[tool:ls tmp:]]` machinery, `[[tool:cat nosuch]]` refusal-
//! into-transcript, a repeat emitter for the TOOL_BUDGET bound) →
//! the live-model leg (the staged model's real emission, verbatim)
//! → SAVE (the transcript lands on tmpfs under the session's own
//! `assist_history_<sid>` — the `t\n` tool turns persist inside it
//! like any other turn) → CLOSE (auto-persist) → `SYS_PROCESS_EXIT`
//! so the pm sweep reaps the band. The tool loop is client-executed
//! forever: the assistant domain stays claims-free, the wire gains
//! zero ops (the convention's doc-comment records why no v3 exists).
//!
//! A RESUME refusal (typed `malformed` on a hostile-file
//! transcript, `fault` on a backend failure) prints the named code
//! and exits early — the resume knob never mints a session over
//! unverified bytes.
//!
//! The session is honest about the wire's TCG truth the U4 ledger
//! names: a PROMPT leg can lapse the 400ms reply deadline while the
//! generate still runs on the door's thread — the door is
//! synchronous, so the pull arms once it returns. The settle-then-
//! drain recovery is the shell's committed workaround, ported
//! verbatim: a yield settle covers the generate, early NEXTs that
//! still land before the arm take the instant bad-state ERR and are
//! retried a bounded few times, and the drain is capped so a dead
//! pull can never spin the demo forever.
//!
//! No model is asserted: the image stages whatever `model_file` the
//! manifest carries — the demo reads the wire, not the weights.
//!
//! Budget: 24 PT_LOAD pages like every spawned program — `.get()`/
//! `.get_mut()` keep panic sites (and their `core::fmt` pull) out of
//! the link.

#![no_std]
#![no_main]

use core::panic::PanicInfo;

use libveridian::ddenv::DDENV_MAP_VADDR;
use libveridian::syscalls::{print, process_exit, thread_arg0, yield_now};
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, lookup_service, park, print_dec,
    print_hex, toolcall,
};
use veridian_shared::assist_contract as ac;
use veridian_shared::assist_toolcall as tc;
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    print("[ASK] PANIC\n");
    userland_rt::halt()
}

// `_start` + ENTRY_RDI capture — userland_rt's trampoline.
userland_rt::domain_entry!();

const REG: u64 = DOMAIN_SERVICE_REGISTRY_SLOT;

/// Turn 1 — establishes the fact turn 2 must read back. Inline-
/// shaped (≤ `ASSIST_CHUNK_BYTES`).
const ASK_T1: &[u8] = b"a robot named Beep lived in Veridian";
/// Turn 2 — answerable only from turn 1's context.
const ASK_T2: &[u8] = b"the robot's name was";
/// Turn 6 — the live-model leg: G13's best-shaped prompt, a one-
/// example few-shot teaching the tag grammar inline (`files?` → the
/// verbatim tag → `files?` re-asked). ≤ `ASSIST_CHUNK_BYTES` so the
/// wire path is the ordinary inline PROMPT verbatim; whatever the
/// model actually emits is logged (`TOOL_LIVE tag=` records
/// parsed/prose — a real emission that grounds is the milestone, a
/// chat-only model is the honest bound, never faked).
const ASK_T6: &[u8] = b"files? [[tool:ls tmp:]] files?";
/// The scripted emitter's canned tags — the test double the
/// machinery legs run on (emit is scripted; parse→exec→splice→pull
/// is the production path verbatim).
const SCRIPT_LS_TMP: &[u8] = b"[[tool:ls tmp:]]";

/// G.12 write arm — the scripted tag drives CREATE+WRITE on ask's
/// own tmpfs door (the caller's authority, never the domain's); the
/// note's text names the turn-1 fact the session planted.
const SCRIPT_MEM_WRITE: &[u8] = b"[[tool:write|assist_mem_notes|beep likes pie]]";
const SCRIPT_MEM_CAT: &[u8] = b"[[tool:cat tmp:assist_mem_notes]]";
/// The refusal leg's tag — `nosuch` names no file on the routed
/// provider (bare → vfs), so the call executes to `refused code=5`
/// spliced into the transcript.
const SCRIPT_CAT_MISS: &[u8] = b"[[tool:cat nosuch]]";
/// Token budget per generate — the shell's `ask` bound.
const ASK_MAX_NEW: u64 = 32;
/// Yield spins covering a TCG-paced generate after a lapsed PROMPT —
/// the pull arms only when the synchronous door leg returns.
const ASK_SETTLE_SPINS: u32 = 65536;
/// Bound on ERR/lapsed NEXT legs inside one pull drain.
const ASK_STALE_MAX: u32 = 64;

fn is_err_word(w: u64) -> bool {
    w & 0xffff_ffff == ac::ASSIST_OP_ERR || w == u64::MAX || w == u64::MAX - 1
}

/// Pack `bytes` (≤40) into the w[3..8] inline payload — `get`-guarded
/// packing keeps bounds-check panic sites out of the link.
fn pack_prompt(w: &mut [u64; 8], bytes: &[u8]) {
    let mut j = 0usize;
    while j < 5 {
        let mut word = 0u64;
        let mut k = 0usize;
        while k < 8 {
            if let Some(&b) = bytes.get(j * 8 + k) {
                word |= (b as u64) << (k * 8);
            }
            k += 1;
        }
        if let Some(slot) = w.get_mut(3 + j) {
            *slot = word;
        }
        j += 1;
    }
}


/// The user-facing sink — a `<nutf8>` marks each non-UTF-8 decode
/// unit, but a multibyte sequence split across the pull's 8-byte
/// word boundary is reassembled first: pending tail bytes join the
/// next chunk so the printed text is the wire's bytes — the
/// doc's "the parse and the user see the same bytes" claim holds
/// here, not just on the shell's raw con_write sink (m-G3-4).
struct Utf8Sink {
    pending: [u8; 4],
    plen: usize,
}

impl Utf8Sink {
    const fn new() -> Self {
        Self { pending: [0; 4], plen: 0 }
    }

    fn write(&mut self, mut v: &[u8]) {
        // Close out a held partial sequence first: feed it enough of
        // this chunk to finish (a UTF-8 sequence is ≤4 bytes).
        while self.plen > 0 {
            if v.is_empty() {
                return;
            }
            let take = (4 - self.plen).min(v.len());
            self.pending[self.plen..self.plen + take].copy_from_slice(&v[..take]);
            self.plen += take;
            v = &v[take..];
            match core::str::from_utf8(&self.pending[..self.plen]) {
                Ok(s) => {
                    print(s);
                    self.plen = 0;
                }
                Err(e) => {
                    let good = e.valid_up_to();
                    if good > 0 {
                        print(core::str::from_utf8(&self.pending[..good]).unwrap_or(""));
                    }
                    match e.error_len() {
                        // The dead bytes are one decode unit — one
                        // marker — and the residue may be a fresh
                        // sequence start, so it re-holds.
                        Some(l) => {
                            print("<nutf8>");
                            let rest = self.plen - (good + l);
                            self.pending.copy_within(good + l..self.plen, 0);
                            self.plen = rest;
                        }
                        // Still incomplete — re-hold the tail and
                        // let the next chunk decide it.
                        None => {
                            let tail = self.plen - good;
                            self.pending.copy_within(good..self.plen, 0);
                            self.plen = tail;
                        }
                    }
                }
            }
        }
        // The rest of the chunk decodes in order — each non-UTF-8
        // unit is one marker; a trailing incomplete tail holds for
        // the next word (≤3 bytes — a sequence is ≤4).
        while !v.is_empty() {
            match core::str::from_utf8(v) {
                Ok(s) => {
                    print(s);
                    return;
                }
                Err(e) => {
                    let good = e.valid_up_to();
                    if good > 0 {
                        print(core::str::from_utf8(&v[..good]).unwrap_or(""));
                    }
                    match e.error_len() {
                        Some(l) => {
                            print("<nutf8>");
                            v = &v[good + l..];
                        }
                        None => {
                            let tail = &v[good..];
                            self.pending[..tail.len()].copy_from_slice(tail);
                            self.plen = tail.len();
                            return;
                        }
                    }
                }
            }
        }
    }

    /// Flush a held tail that never completed — one marker for the
    /// undecodable remnant, never silent.
    fn flush(&mut self) {
        if self.plen > 0 {
            print("<nutf8>");
            self.plen = 0;
        }
    }
}

/// One turn: inline PROMPT (≤40B) then the NEXT drain with the
/// lapsed-arm recovery — prints the generated bytes verbatim AND
/// captures them into `emit`, then the G.11 tool loop scans the
/// emission for a `[[tool:..]]` tag: a parsed call executes read-
/// only through this program's own doors and splices `t\n<call>\n`
/// `<result>` back as the next turn on the same sid (prose is a
/// no-op). Returns total bytes pulled (prompt + grounded turns);
/// `u64::MAX` when the prompt leg was refused.
fn ask_turn(
    ep: u64,
    sid: u32,
    text: &[u8],
    tag: &str,
    emit: &mut [u8],
    res: &mut [u8],
    callb: &mut [u8],
    turn: &mut [u8],
) -> u64 {
    let mut w = [0u64; 8];
    w[0] = ac::ASSIST_OP_PROMPT;
    w[1] = sid as u64;
    w[2] = text.len() as u64 | (ASK_MAX_NEW << 32);
    pack_prompt(&mut w, text);
    let reply = call_words(ep, &w);
    let (class, staged) = ac::assist_reply_split(reply);
    let armed = class == ac::ASSIST_OP_TOKEN;
    let mut staged_len = staged as u64;
    let mut lapsed = false;
    if !armed {
        if reply == u64::MAX || reply == u64::MAX - 1 {
            lapsed = true;
            print("[ASK] ");
            print(tag);
            print(" prompt-lapsed\n");
        } else {
            print("[ASK] ");
            print(tag);
            print(" prompt-refused code=");
            print_dec(staged_len);
            print("\n");
            return u64::MAX;
        }
    }
    // NEXT pull — raw staged words until DONE. On a lapsed prompt the
    // door finishes generate first: the yield settle covers it, and
    // early NEXTs still pre-arm land the instant bad-state ERR that
    // consumes nothing (bounded retries, same as the shell).
    let mut got = 0u64;
    let mut captured = 0usize;
    if armed || lapsed {
        if lapsed {
            for _ in 0..ASK_SETTLE_SPINS {
                yield_now();
            }
        }
        let mut utf8 = Utf8Sink::new();
        // DONE-tail rule (contract :102-105): inside the armed
        // length a staged word equal to DONE/ERR is data — the pull
        // bounds by TOKEN's len and only the terminal reply
        // classifies. A lapsed prompt declared no length — its
        // recovery drain stays sentinel-bound (bounded retries,
        // same as the shell).
        let bound: u64 = if armed { staged as u64 } else { u64::MAX };
        let mut stale = 0u32;
        loop {
            let w = call_words(
                ep,
                &[ac::ASSIST_OP_NEXT, sid as u64, 0, 0, 0, 0, 0, 0],
            );
            if got >= bound {
                // Past the armed length this reply is the terminal
                // one — DONE normally; the pull is drained either
                // way.
                break;
            }
            if !armed {
                if w == ac::ASSIST_OP_DONE {
                    break;
                }
                if is_err_word(w) {
                    stale += 1;
                    if stale > ASK_STALE_MAX {
                        print("[ASK] ");
                        print(tag);
                        print(" pull-stale\n");
                        break;
                    }
                    yield_now();
                    continue;
                }
            }
            let b = w.to_le_bytes();
            utf8.write(&b);
            for byte in b {
                if let Some(slot) = emit.get_mut(captured) {
                    *slot = byte;
                    captured += 1;
                }
            }
            got += 8;
            stale = 0;
        }
        utf8.flush();
    }
    // A lapsed prompt that never armed reports the door-side length
    // as unknown — the pulled bytes are still the wire's truth.
    if lapsed {
        staged_len = got;
    }
    print("\n[ASK] ");
    print(tag);
    print(" emitted=");
    print_dec(staged_len);
    print(" bytes=");
    print_dec(got);
    print("\n");
    // The emission — pulled verbatim, tags and all — drives the
    // client-executed tool loop; a chat-only model just sinks prose.
    let mut utf8 = Utf8Sink::new();
    let mut sink_fn = |b: &[u8]| utf8.write(b);
    let mut sink: &mut dyn FnMut(&[u8]) = &mut sink_fn;
    let out = toolcall::tool_loop(
        ep,
        sid,
        captured,
        &toolcall::Emit::Model,
        "ASK",
        emit,
        res,
        callb,
        turn,
        &mut sink,
    );
    utf8.flush();
    got += out.pulled;
    // The live-model verdict: whether the model's own emission
    // carried a call the loop could execute. `prose` is the honest
    // bound for a chat-only model — recorded, never faked.
    print("[ASK] ");
    print(tag);
    print(" TOOL_LIVE tag=");
    print(if out.calls > 0 { "parsed" } else { "prose" });
    print(" calls=");
    print_dec(out.calls as u64);
    print("\n");
    got
}

/// One scripted-emitter leg — the canned `[[tool:..]]` tag flows the
/// identical parse→exec→splice→pull path a model emission would;
/// only the emit step is scripted (the machinery-leg test double).
/// `repeat` re-emits the tag every round until TOOL_BUDGET binds.
/// Returns bytes pulled (the grounded answers).
fn tool_leg(
    ep: u64,
    sid: u32,
    script: &'static [u8],
    repeat: bool,
    tag: &str,
    emit: &mut [u8],
    res: &mut [u8],
    callb: &mut [u8],
    turn: &mut [u8],
) -> u64 {
    print("[ASK] ");
    print(tag);
    print(" TOOL_EMIT scripted tag=\"");
    if let Ok(s) = core::str::from_utf8(script) {
        print(s);
    }
    print("\"\n");
    let mut utf8 = Utf8Sink::new();
    let mut sink_fn = |b: &[u8]| utf8.write(b);
    let mut sink: &mut dyn FnMut(&[u8]) = &mut sink_fn;
    let mode = if repeat {
        toolcall::Emit::Every(script)
    } else {
        toolcall::Emit::Once(script)
    };
    let out = toolcall::tool_loop(ep, sid, 0, &mode, "ASK", emit, res, callb, turn, &mut sink);
    utf8.flush();
    print("\n[ASK] ");
    print(tag);
    print(" emitted=");
    print_dec(out.pulled);
    print("\n");
    out.pulled
}

/// HELLO with the 1..2 window + explicit flags — returns the sid
/// (`u64::MAX` when refused; the refusal's code prints at the call
/// site under `tag`).
fn hello(ep: u64, flags: u64) -> u64 {
    let mut w = [0u64; 8];
    w[0] = ac::ASSIST_OP_HELLO;
    w[1] = (ac::ASSIST_VERSION_MIN as u64) | ((ac::ASSIST_VERSION_MAX as u64) << 32);
    w[3] = flags;
    let reply = call_words(ep, &w);
    let (class, sid) = ac::assist_reply_split(reply);
    if class != ac::ASSIST_OP_SESSION {
        return u64::MAX;
    }
    sid as u64
}

#[unsafe(no_mangle)]
pub extern "C" fn rust_entry() -> ! {
    print("[ASK] alive\n");
    let rdi = entry_rdi();
    let arg0 = thread_arg0();
    if rdi != DDENV_MAP_VADDR || arg0 != DDENV_MAP_VADDR {
        print("[ASK] ASK_RDI_MISMATCH rdi=");
        print_hex(rdi);
        print(" arg0=");
        print_hex(arg0);
        print("\n");
        park();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[ASK] FAIL reason=ddenv-not-claims-free\n");
        park();
    }
    print("[ASK] domain-arm corroborated\n");

    let ep = lookup_service(REG, "assistant", 256);
    if ep == u64::MAX {
        print("[ASK] FAIL reason=assistant-absent\n");
        park();
    }

    // HELLO: window 1..2 + RESUME — the persisted transcript
    // continues the conversation; absent is an empty mint (the
    // domain's `XSCR_RESUME none` marker), malformed is a typed
    // refusal — no session mints over unverified bytes.
    let sid = hello(ep, ac::ASSIST_FLAG_RESUME);
    if sid == u64::MAX {
        print("[ASK] resume-refused\n");
        print("[ASK] exit\n");
        process_exit();
    }
    print("[ASK] sid=");
    print_dec(sid);
    print("\n");

    // Const-provenance buffers (n-G3-1) — the tool convention's
    // named bounds, never literals that drift when the consts move.
    let mut emit = [0u8; ac::ASSIST_MAX_OUT_BYTES as usize];
    let mut res = [0u8; tc::TOOL_RESULT_MAX];
    let mut callb = [0u8; tc::TOOL_CALL_MAX];
    let mut turn = [0u8; ac::ASSIST_MAX_PROMPT_BYTES as usize];

    // Turn 1 plants the fact; turn 2 reads it back — the domain's
    // SPLICE marker carries both into turn 2's decode verbatim.
    let n1 = ask_turn(ep, sid as u32, ASK_T1, "t1", &mut emit, &mut res, &mut callb, &mut turn);
    let n2 = ask_turn(ep, sid as u32, ASK_T2, "t2", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.11 legs ─────────────────────────────────────────────────
    // t3 machinery: the scripted emitter drives `ls tmp:` end-to-end
    // (emit tag → client executes → result spliced → answer pulls).
    let n3 = tool_leg(ep, sid as u32, SCRIPT_LS_TMP, false, "t3", &mut emit, &mut res, &mut callb, &mut turn);
    // t4 refusal-into-transcript: a real failing call splices
    // `refused code=5`, never fabricated success.
    let n4 = tool_leg(ep, sid as u32, SCRIPT_CAT_MISS, false, "t4", &mut emit, &mut res, &mut callb, &mut turn);
    // t5 the named bound: the repeat emitter consumes TOOL_BUDGET
    // and the next parsed call is refused by it — typed, logged.
    let n5 = tool_leg(ep, sid as u32, SCRIPT_LS_TMP, true, "t5", &mut emit, &mut res, &mut callb, &mut turn);
    // t6 the live-model leg — a real emission grounding is the
    // milestone; TOOL_LIVE records the honest verdict.
    let n6 = ask_turn(ep, sid as u32, ASK_T6, "t6", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.12 legs — the memory write arm on ask's own tmpfs door ──
    // t7: `write|assist_mem_notes|…` — CREATE+WRITE through ask's
    // tmpfs door; `ok <n>` splices verbatim into the t-record.
    let n7 = tool_leg(ep, sid as u32, SCRIPT_MEM_WRITE, false, "t7", &mut emit, &mut res, &mut callb, &mut turn);
    // t8: `ls tmp:` surfaces the new dirent — recall needs no new
    // verb; the existing read arms cover the namespace.
    let n8 = tool_leg(ep, sid as u32, SCRIPT_LS_TMP, false, "t8", &mut emit, &mut res, &mut callb, &mut turn);
    // t9: `cat tmp:assist_mem_notes` reads the bytes back verbatim —
    // the same-session recall leg (a later turn of this sid).
    let n9 = tool_leg(ep, sid as u32, SCRIPT_MEM_CAT, false, "t9", &mut emit, &mut res, &mut callb, &mut turn);

    // SAVE — the transcript lands on tmpfs through the domain's own
    // write path; a typed refusal prints its code, never a crash.
    let reply = call_words(ep, &[ac::ASSIST_OP_SAVE, sid, 0, 0, 0, 0, 0, 0]);
    let (class, saved) = ac::assist_reply_split(reply);
    if class == ac::ASSIST_OP_ACK {
        print("[ASK] save bytes=");
        print_dec(saved as u64);
        print("\n");
    } else {
        print("[ASK] save-refused code=");
        print_dec(saved as u64);
        print("\n");
    }
    // CLOSE persists a nonempty transcript on its own (the domain's
    // XSCR_AUTO_SAVE marker).
    let _ = call_words(ep, &[ac::ASSIST_OP_CLOSE, sid, 0, 0, 0, 0, 0, 0]);
    print("[ASK] closed\n");

    // The run's aggregate emission — the marker U7's evidence counts
    // once per `run ask` session. A refused turn reports `u64::MAX`;
    // summing it wraps, so the aggregate names the refusal honestly
    // instead of printing a wrapped count.
    if [n1, n2, n3, n4, n5, n6, n7, n8, n9].contains(&u64::MAX) {
        print("[ASK] emitted=refused\n");
    } else {
        print("[ASK] emitted=");
        print_dec(n1 + n2 + n3 + n4 + n5 + n6 + n7 + n8 + n9);
        print("\n");
    }

    print("[ASK] exit\n");
    process_exit()
}
