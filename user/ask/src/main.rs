//! `user/ask` — the Track U.7 demo suite's ASSIST client program
//! (A-U7-DEMOS), G9+G.11+G.14 revision: a spawned domain driving the
//! multi-turn conversation + persisted-history legs of the ASSIST
//! v2 wire, then the G.11 tool-call legs through the shared
//! `userland_rt::toolcall` client — every turn's PROMPT bytes
//! composing `preamble + [memory] + history + turn` inside the
//! shared `assist_turn` (the G.14 inject — `assist_mem_*` contents
//! ride the ordinary prompt bytes, bounded by MEM_INJECT_*). The legs: HELLO (1..2 window,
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
//! G.17's mutation legs run the `NoConfirm` gate — this spawned
//! program owns no console door, so every `run`/`confirm:` call
//! refuses `confirm-required` typed: the honest no-path answer a
//! console-less client gives a mutation it can never authenticate
//! (the `confirm:` tag parsed off an emission is a forge — refused
//! the same). The `toolrep run` leg proves `TOOL_RUN_MAX` binds
//! without a single keystroke.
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
use libveridian::syscalls::{print, process_exit, thread_arg0};
use userland_rt::{
    call_words, corroborate_ddenv_zero, entry_rdi, lookup_service, print_dec,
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

// ── G.15 scripted legs — the second observation wave, every verb
// end-to-end on the canned emitter (emit is scripted; parse → exec →
// splice → pull is the production path verbatim). Each reads the
// `assist_mem_notes` file t7 wrote (or the providers' roots).
/// `df` — both providers' usage rows (`files=… capacity=ro-na` +
/// `slots=F/8 bytes=B/65536`).
const SCRIPT_DF: &[u8] = b"[[tool:df]]";
/// `find mem` — literal substring over both providers' dirents;
/// `tmp:assist_mem_notes` is the hit row.
const SCRIPT_FIND_MEM: &[u8] = b"[[tool:find mem]]";
/// `mem` — the `assist_mem_*` census: the memory namespace only.
const SCRIPT_MEM_CENSUS: &[u8] = b"[[tool:mem]]";
/// `stat` — D3_VFS_STAT's two-word row on the mem file.
const SCRIPT_STAT_MEM: &[u8] = b"[[tool:stat tmp:assist_mem_notes]]";
/// `file` — the ≤64B sample classifies the mem file `ASCII text`.
const SCRIPT_FILE_MEM: &[u8] = b"[[tool:file tmp:assist_mem_notes]]";
/// `wc` — `<l> <w> <c>` over the window (`0 3 14` for the note).
const SCRIPT_WC_MEM: &[u8] = b"[[tool:wc tmp:assist_mem_notes]]";
/// `head` — the leading window's first ≤10 lines (the note's one).
const SCRIPT_HEAD_MEM: &[u8] = b"[[tool:head tmp:assist_mem_notes]]";
/// `tail` — the trailing window's last ≤10 lines (the note's one).
const SCRIPT_TAIL_MEM: &[u8] = b"[[tool:tail tmp:assist_mem_notes]]";
/// `grep pie:` — the matching line verbatim.
const SCRIPT_GREP_MEM: &[u8] = b"[[tool:grep pie:tmp:assist_mem_notes]]";

// ── G.17 scripted legs — the mutation wrappers on the always-closed
// gate: no console door exists here, so every `run`/`confirm:`
// call refuses `confirm-required` typed (the honest no-path arm),
// an emission-carried `confirm:` tag is the forge leg, and `run
// kill` names the `tool-unsupported` class (outside the mutate
// family AND outside the read alphabet).
/// `run write` — a real mutate proposal on a console-less client:
/// refused `confirm-required`, nothing ever touches tmpfs.
const SCRIPT_RUN_WRITE: &[u8] = b"[[tool:run write tmp:askrun hello]]";
/// `confirm:` forged in an emission — refused `confirm-required`
/// (the wire never authenticates a mutation).
const SCRIPT_CONFIRM_FORGE: &[u8] = b"[[tool:confirm:rm tmp:askrun]]";
/// `run kill` — a verb outside the mutate family AND outside the
/// read alphabet: refused `tool-unsupported` typed.
const SCRIPT_RUN_KILL: &[u8] = b"[[tool:run kill 3]]";
/// `run touch` on `toolrep` — the repeat emitter re-proposes every
/// round until `TOOL_RUN_MAX` binds: `refused run-bound` +
/// `TOOL_RUN exhausted` with zero keystrokes.
const SCRIPT_RUN_TOUCH: &[u8] = b"[[tool:run touch tmp:askpad]]";
/// G.18 sequence leg — three observation tags in ONE emission run
/// back-to-back through `NoConfirm` verbatim: `mem` + `df` +
/// `grep` each splice their result into the same spliced turn.
const SCRIPT_SEQ_OBS: &[u8] =
    b"[[tool:mem]] [[tool:df]] [[tool:grep pie:tmp:assist_mem_notes]]";
/// G.18 gate leg — a `run` row inside a sequence on `NoConfirm`
/// takes its `confirm-required` refusal AS THE CALL'S RESULT and
/// the sequence continues past it: the observation verbs on either
/// side still execute (the row refusal is never a silent drop).
const SCRIPT_SEQ_MIXED: &[u8] =
    b"[[tool:mem]] [[tool:run write tmp:askrun hi]] [[tool:df]]";

// ── G.19 scripted legs — the `memsearch` recall arm, end-to-end
// on the canned emitter (emit is scripted; parse → exec → splice →
// pull is the production path verbatim). Each searches ask's own
// tmpfs `assist_mem_*` namespace — the note t7 wrote is the planted
// memory; a second file lands at t30 for the can't-know tail.
/// `memsearch|pie` — a content-line hit: `assist_mem_notes:beep
/// likes pie` (the row names WHERE to `cat`, verbatim).
const SCRIPT_MEMSEARCH_HIT: &[u8] = b"[[tool:memsearch|pie]]";
/// `memsearch|notes` — a NAME hit: `assist_mem_notes` alone (the
/// dirent name is itself a substring target).
const SCRIPT_MEMSEARCH_NAME: &[u8] = b"[[tool:memsearch|notes]]";
/// `memsearch|` — the empty pattern: `refused bad-pattern` typed
/// (the exec layer owns the verdict, never prose).
const SCRIPT_MEMSEARCH_EMPTY: &[u8] = b"[[tool:memsearch|]]";
/// `memsearch|p*e` — a glob byte: `refused bad-pattern` typed
/// (`*?[` are U.27's expansion surface, never substring bytes).
const SCRIPT_MEMSEARCH_GLOB: &[u8] = b"[[tool:memsearch|p*e]]";
/// `memsearch|xyzzy` — the honest empty row: `no memory match`.
const SCRIPT_MEMSEARCH_NONE: &[u8] = b"[[tool:memsearch|xyzzy]]";
/// `write|assist_mem_x|…` — plants the second namespace file: 14
/// short lines all matching `a` so the recall tail can exceed
/// `MEMSEARCH_RESULT_MAX` (the write arm's own bound allows it).
const SCRIPT_MEM_FILL: &[u8] =
    b"[[tool:write|assist_mem_x|a\na\na\na\na\na\na\na\na\na\na\na\na\na]]";
/// `memsearch|a` — the overbound leg: name hits on both files plus
/// x's fourteen `a` lines outgrow 192B — the `+? more` can't-know
/// tail lands with the dropped rows reclaimed first.
const SCRIPT_MEMSEARCH_MORE: &[u8] = b"[[tool:memsearch|a]]";
/// The seq leg — `memsearch` inside a multi-emission run admits
/// like every read verb: `memsearch` + `mem` execute back-to-back
/// and ride ONE spliced turn.
const SCRIPT_SEQ_MEMSEARCH: &[u8] =
    b"[[tool:memsearch|pie]] [[tool:mem]]";
/// `run memsearch|…` — the recall arm can never HEAD a `run` line
/// (not a mutate verb): `refused tool-unsupported` typed.
const SCRIPT_RUN_MEMSEARCH: &[u8] = b"[[tool:run memsearch|pie]]";
/// `run touch … ; memsearch x` — the chain census admits the
/// read-only `memsearch` segment (a refused verb would splice
/// `run: verb not allowed` before any `propose`); the line still
/// reaches the gate → `refused confirm-required` on NoConfirm.
const SCRIPT_CHAIN_MEMSEARCH: &[u8] =
    b"[[tool:run touch tmp:askpad ; memsearch x]]";
/// `run touch … $(memsearch x)` — the `$(` inner census admits
/// `memsearch` with the rest of the observation class (a refused
/// inner would splice `run: verb not allowed`); the line still
/// reaches the gate → `refused confirm-required` on NoConfirm.
const SCRIPT_SUBST_MEMSEARCH: &[u8] =
    b"[[tool:run touch tmp:askpad $(memsearch x)]]";
// ── G.20 repair legs — the bounded canonicalizer on the canned
// emitter: a malformed `[[tool:`-ish span gets ONE ladder (trim,
// case-fold, distance-1 snap, `]]` end-rebalance) upstream of the
// same parse/census/gate; the emission is scripted, everything
// past it is the production path verbatim.
/// `[[tool:LS tmp:]]` — the case-fold arm: `repaired: LS→ls`
/// prints, then the ls row lands as a clean emit's does.
const SCRIPT_REPAIR_FOLD: &[u8] = b"[[tool:LS tmp:]]";
/// `[[tool:memseach|pie]]` — the distance-1 snap arm: the dropped
/// `r` repairs to `memsearch` and the recall row executes verbatim.
const SCRIPT_REPAIR_SNAP: &[u8] = b"[[tool:memseach|pie]]";
/// `[[tool:rum touch tmp:askpad]]` — the gate-order probe: `rum`
/// snaps to `run`, the candidate mints a REAL run call, and the
/// confirm gate owns it — `refused confirm-required` on NoConfirm.
const SCRIPT_REPAIR_RUN: &[u8] = b"[[tool:rum touch tmp:askpad]]";
/// `[[tool:zx tmp:x]]` — the distance-2 refusal: `zx` sits ≥2
/// edits from every member, so the ladder refuses and the bad-span
/// posture stands (prose — `emitted=0`, no `tool` row).
const SCRIPT_REPAIR_DIST2: &[u8] = b"[[tool:zx tmp:x]]";
/// `[[tool:xs]]` — the tie veto: `xs` is one edit from BOTH `ls`
/// and `ps`, so NO repair — the ladder never picks arbitrarily.
const SCRIPT_REPAIR_TIE: &[u8] = b"[[tool:xs]]";
/// `[[tool:cat tmp:assist_mem_notes` — the unclosed envelope end:
/// no `]]` in the window and the tail ends the text, so the
/// rebalance mints the close and cat executes verbatim.
const SCRIPT_REPAIR_OPEN: &[u8] = b"[[tool:cat tmp:assist_mem_notes";
/// Seq-internal repair — `memseach` drifts INSIDE a multi-call run:
/// `mem` executes clean, the snap lands mid-seq, and both calls
/// ride one spliced turn (the per-span ladder in the G.18 walk).
const SCRIPT_REPAIR_SEQ: &[u8] = b"[[tool:mem]] [[tool:memseach|pie]]";

// ── G.21's `edit` arm — the gated mutation proposal on NoConfirm ──
/// t43 — `edit` parses and reaches the SAME confirm gate `run`
/// rides: the canonical `edit|tmp:…|append|…` spec proposes →
/// NoConfirm's no-path verdict → `refused confirm-required` (the
/// proposal NEVER executes off the emission).
const SCRIPT_EDIT_APPEND: &[u8] = b"[[tool:edit|tmp:askpad|append|hello]]";
/// t44 — `edot` is distance-1 from `edit`: the snap mints the same
/// gated proposal — `repaired: edot→edit` then the gate owns it →
/// `refused confirm-required` (repair mints zero authority).
const SCRIPT_EDIT_SNAP: &[u8] = b"[[tool:edot|tmp:askpad|append|hi]]";
/// t45 — `run` carrying `edit`: the REPL arm stays OUT of the
/// mutate family → `refused tool-unsupported` (the `run kill`
/// class — a head token the dispatch can't run).
const SCRIPT_EDIT_RUN: &[u8] = b"[[tool:run edit tmp:askpad]]";
/// t46 — the forged `confirm:edit|…` re-entry shape refuses
/// `confirm-required` — the wire never authenticates a mutation.
const SCRIPT_EDIT_FORGE: &[u8] = b"[[tool:confirm:edit|tmp:askpad|append|hi]]";
/// t47 — `edit` as a `run` pipe stage: the dispatchability
/// exclusion (a REPL arm, never a one-shot stage) → `refused run:
/// verb not allowed`. The head rides `touch` (a RUN_VERBS
/// member) so the stage check is what fires — a non-mutate head
/// would refuse `tool-unsupported` first.
const SCRIPT_EDIT_CHAIN: &[u8] =
    b"[[tool:run touch tmp:assist_mem_notes | edit]]";
/// t48 — `edit` mid-sequence: `mem` executes, the gated proposal
/// no-paths into `refused confirm-required` as the run's row, and
/// `df` executes after it — the seq walk treats the refusal like
/// any typed row (not a stop).
const SCRIPT_EDIT_SEQ: &[u8] =
    b"[[tool:mem]] [[tool:edit|tmp:askpad|append|hi]] [[tool:df]]";

// ── G.22's `script` arm — the multi-line compose on NoConfirm ──
/// t49 — a read-only script union (`ls tmp:` only) still reaches
/// the gate's `exec_script` arm — on NoConfirm the console-less
/// client refuses `refused confirm-required` typed (the verb
/// exists, the path just can't run here).
const SCRIPT_SCRIPT_RO: &[u8] = b"[[tool:script|ls tmp:]]";
/// t50 — a mutating union (`rm` ∈ TOOL_RUN_VERBS) rides the SAME
/// `propose`/`confirm:` path `run`/`edit` take — NoConfirm's
/// no-path verdict → `refused confirm-required`, the proposal
/// NEVER executes off the emission.
const SCRIPT_SCRIPT_GATE: &[u8] = b"[[tool:script|rm tmp:askpad]]";
/// t51 — a statement carrying an unquoted `[[tool:` is a nested
/// tool call — the flat-alphabet refusal `refused script:
/// nested-tool` lands typed, no run slot spent (the wire composes
/// verbs, never tool-calls).
const SCRIPT_SCRIPT_NESTED: &[u8] = b"[[tool:script|echo [[tool:x]]]]";
/// t52 — `edit` inside a script: the U20 REPL ban verbatim —
/// `refused script: interactive` typed at the census (an ed-REPL
/// can never answer its own prompt mid-script).
const SCRIPT_SCRIPT_INTERACTIVE: &[u8] = b"[[tool:script|edit tmp:x]]";
/// t53 — the decoded-line bound: nine newline-separated rows past
/// `SCRIPT_LINES_MAX` → `refused script: lines` (typed, never a
/// silent skip).
const SCRIPT_SCRIPT_LINES: &[u8] =
    b"[[tool:script|a\nb\nc\nd\ne\nf\ng\nh\ni]]";
/// t54 — `scropt` is distance-1 from `script`: the snap mints the
/// same call — `repaired: scropt→script` then the read-only
/// union's `exec_script` arm no-paths → `refused confirm-required`
/// (repair mints zero authority).
const SCRIPT_SCRIPT_SNAP: &[u8] = b"[[tool:scropt|ls tmp:]]";
/// t55 — `script` mid-sequence: `mem` executes, the gated union
/// (`rm`) no-paths into `refused confirm-required` as the run's
/// row, and `df` executes after it — the seq walk treats the
/// refusal like any typed row (not a stop).
const SCRIPT_SCRIPT_SEQ: &[u8] =
    b"[[tool:mem]] [[tool:script|rm tmp:x]] [[tool:df]]";
/// t56 — the forged `confirm:script|…` re-entry → the top-level
/// Confirm arm's verbatim `refused confirm-required` (a forged
/// consent can never mint a proposal — the G17 forge posture
/// carried to the script verb).
const SCRIPT_SCRIPT_FORGE: &[u8] = b"[[tool:confirm:script|rm tmp:x]]";

// ── G.23's `history` arm — the session's own command-history ring
// as a READ verb on the gate's exec arm: ask owns no ring (the U28
// statics are the shell's own state), so the console-less verdict
// is `confirm-required` like `exec_script`'s arm — the verb exists,
// the path just can't run here.
/// t57 — `history` bare: the whole live ring would stage as
/// `N line` rows — on ask there is no ring to read →
/// `refused confirm-required` (the honest no-path arm, same class
/// as `exec_script`'s console-less verdict).
const SCRIPT_HISTORY: &[u8] = b"[[tool:history]]";
/// t58 — `history|2`: the bounded tail slice — the same arm, the
/// same console-less verdict (`refused confirm-required`; the `|N`
/// grammar parses and only the arg census's value shape gates it).
const SCRIPT_HISTORY_TAIL: &[u8] = b"[[tool:history|2]]";
/// t59 — `history|-c`: the ring-clear byte is a mutation the tool
/// alphabet never mints — the arg census refuses
/// `refused history: bad arg` typed BEFORE any gate consult (the
/// `-c` never reaches `propose` — zero authority minted, never
/// silent).
const SCRIPT_HISTORY_CLEAR: &[u8] = b"[[tool:history|-c]]";
/// t60 — `histry` is distance-1 from `history` (one `o` dropped):
/// the snap mints the same call — `repaired: histry→history` then
/// the console-less verdict (`refused confirm-required`; repair
/// mints zero authority, the G.20 posture verbatim).
const SCRIPT_HISTORY_SNAP: &[u8] = b"[[tool:histry]]";
/// t61 — `histroy` is an adjacent TRANSPOSITION — distance-2 under
/// the ladder's ins/del/sub bound, so NO repair mints: the span
/// stays prose (`emitted=0`, no `tool` row) — the honest bound on
/// the snap alphabet's own reach.
const SCRIPT_HISTORY_DIST2: &[u8] = b"[[tool:histroy]]";

// ── G.24's `vars` arm — the session's own SHELL_VAR table as a
// READ verb on the gate's exec arm: ask owns no table (the U19
// statics are the shell's own state), so the console-less verdict
// is `confirm-required` like `exec_history`'s arm — the verb
// exists, the path just can't run here.
/// t62 — `vars` bare: the whole live table would stage as
/// `NAME=VAL` rows — on ask there is no table to read →
/// `refused confirm-required` (the honest no-path arm, same class
/// as `exec_history`'s console-less verdict).
const SCRIPT_VARS: &[u8] = b"[[tool:vars]]";
/// t63 — `vars|3`: the bounded FIRST-n slice — the same arm, the
/// same console-less verdict (`refused confirm-required`; the `|N`
/// grammar parses and only the arg census's value shape gates it).
const SCRIPT_VARS_TAIL: &[u8] = b"[[tool:vars|3]]";
/// t64 — `vars|X`: the name filter — the single var's row would
/// stage (or the typed empty read on a miss) — the same arm, the
/// same console-less verdict.
const SCRIPT_VARS_NAME: &[u8] = b"[[tool:vars|X]]";
/// t65 — `vars|-z`: the `-`-flag shape is outside the bare/`<n>`/
/// `<name>` forms — the arg census refuses `refused vars: bad arg`
/// typed BEFORE any gate consult (zero authority minted, never
/// silent — the table's writes stay REPL-side).
const SCRIPT_VARS_BAD: &[u8] = b"[[tool:vars|-z]]";
/// t66 — `var` is distance-1 from `vars` (one `s` dropped): the
/// snap mints the same call — `repaired: var→vars` then the
/// console-less verdict (`refused confirm-required`; repair mints
/// zero authority, the G.20 posture verbatim).
const SCRIPT_VARS_SNAP: &[u8] = b"[[tool:var]]";
/// t67 — `vras` is an adjacent TRANSPOSITION — distance-2 under
/// the ladder's ins/del/sub bound, so NO repair mints: the span
/// stays prose (`emitted=0`, no `tool` row) — the honest bound on
/// the snap alphabet's own reach (the work order's `vras`-repaired
/// leg was the same loose read the G.23 order made of `histroy`).
const SCRIPT_VARS_DIST2: &[u8] = b"[[tool:vras]]";

// ── G.25's `sysinfo` arm — the census block on NoConfirm ────────
// `sysinfo` is door-side end to end (the RO telemetry page, the pm
// LIST census, the tmpfs/blk LS drains, the registry probes, the
// loop's own sid), so a console-less client EXECUTES it verbatim
// — unlike `vars`/`history` (client-state reads that no-path
// `confirm-required` here).
/// t68 — `sysinfo` bare: the fixed-layout block stages — `sysinfo
/// v1`, `ticks=`/`cpus=`, `ctx=`/`sys=`/`pf=`, `assist sid=`
/// (the live sid — ask minted one), `procs live=`/`exit=`/`kill=`,
/// `tmpfs slots=`/`bytes=`, `blk files=`/`bytes=`, `svc reg=`,
/// the `na` bound row, and the `sysinfo_rows=8` census trailer.
const SCRIPT_SYSINFO: &[u8] = b"[[tool:sysinfo]]";
/// t69 — `sysinfo|x`: the `|` shape parses so the arg census can
/// refuse it — `sysinfo` takes no args, so every rest refuses
/// `sysinfo: bad arg` typed BEFORE any gate consult (the census
/// owns the value; the grammar only owns the shape).
const SCRIPT_SYSINFO_BAD: &[u8] = b"[[tool:sysinfo|x]]";
/// t70 — `sysinf` is distance-1 from `sysinfo` (one `o` dropped):
/// the snap mints the same call — `repaired: sysinf→sysinfo` then
/// the same ungated exec (repair mints zero authority).
const SCRIPT_SYSINFO_SNAP: &[u8] = b"[[tool:sysinf]]";
/// t71 — `sysinof` is an adjacent TRANSPOSITION — distance-2 under
/// the ladder's ins/del/sub bound, so NO repair mints: the span
/// stays prose (`emitted=0`, no `tool` row) — the snap alphabet's
/// own honest bound.
const SCRIPT_SYSINFO_DIST2: &[u8] = b"[[tool:sysinof]]";
/// t72 — `run touch tmp:askpad $(sysinfo)`: `sysinfo` is a
/// tool-tag verb, never a dispatchable builtin — the `$(` inner
/// census at depth-1 refuses it (`run_subst_verb_ok`'s exclusion
/// class) → `refused run: verb not allowed` typed BEFORE any
/// `propose` (the line's own bound, not a gate consult — it
/// lands the same on NoConfirm).
const SCRIPT_SUBST_SYSINFO: &[u8] =
    b"[[tool:run touch tmp:askpad $(sysinfo)]]";

// ── G.26's `search` arm — the tmpfs-content recall verb, a DOOR
// verb like `grep`/`memsearch` (never a gate arm): on ask it
// EXECUTES against ask's own tmpfs — the planted `assist_mem_notes`
// file (t7's write: `beep likes pie`) is the hit fixture, the
// `assist_mem_x` lines ride along in the walk.
/// t73 — `search|tmp:assist_mem_notes|pie`: the single-file leg —
/// the one hit row `tmp:assist_mem_notes:1:beep likes pie`
/// (file:line:text, each row ≤ `SEARCH_LINE_MAX` wide).
const SCRIPT_SEARCH_FILE: &[u8] = b"[[tool:search|tmp:assist_mem_notes|pie]]";
/// t74 — `search|tmp:|pie`: the bounded dirent walk — every tmpfs
/// file's window scanned (≤ `SEARCH_MAX_FILES` = the provider's
/// own slot cap); the notes hit lands inside it.
const SCRIPT_SEARCH_WALK: &[u8] = b"[[tool:search|tmp:|pie]]";
/// t75 — `search|tmp:assist_mem_notes|likes pie`: the needle
/// carries a space verbatim — the pipe grammar's whole point (a
/// one-token arg could never hold it).
const SCRIPT_SEARCH_SPACE: &[u8] = b"[[tool:search|tmp:assist_mem_notes|likes pie]]";
/// t76 — `search|tmp:assist_mem_notes|xyzzy`: the honest empty
/// read — `no match` rows nothing, never a refusal.
const SCRIPT_SEARCH_MISS: &[u8] = b"[[tool:search|tmp:assist_mem_notes|xyzzy]]";
/// t77 — `search|blk:x|pie`: the scope census's R-U-4 boundary —
/// a scope outside `tmp:` refuses `refused ns` typed (the `edit`
/// refusal verbatim; a non-tmpfs scope is never probed).
const SCRIPT_SEARCH_NS: &[u8] = b"[[tool:search|blk:x|pie]]";
/// t78 — `search|tmp:assist_mem_notes|p*e`: the `*?[` glob bytes
/// are U.27's expansion surface, never substring bytes — the
/// memsearch gate verbatim refuses `refused bad-pattern` typed
/// (regex/glob is unsupported by the shared engine — the lane's
/// documented bound).
const SCRIPT_SEARCH_GLOB: &[u8] = b"[[tool:search|tmp:assist_mem_notes|p*e]]";
/// t79 — `seach` is distance-1 from `search` (one `r` dropped):
/// the snap mints the same call — `repaired: seach→search` then
/// the same ungated exec (repair mints zero authority, the G.20
/// posture verbatim).
const SCRIPT_SEARCH_SNAP: &[u8] = b"[[tool:seach|tmp:|pie]]";
/// t80 — `serach` is an adjacent TRANSPOSITION — distance-2 under
/// the ladder's ins/del/sub bound, so NO repair mints: the span
/// stays prose (`emitted=0`, no `tool` row) — the honest bound on
/// the snap alphabet's own reach.
const SCRIPT_SEARCH_DIST2: &[u8] = b"[[tool:serach|tmp:|pie]]";
/// t81 — the multi-call seq leg: `search|tmp:|pie` + `mem` in one
/// emission — the G.18 run threads both results into ONE `t\n`
/// turn (`TOOL_MULTI seq=2` marks the stepper).
const SCRIPT_SEARCH_SEQ: &[u8] = b"[[tool:search|tmp:|pie]] [[tool:mem]]";
/// t82 — `run touch tmp:askpad ; search tmp: pie`: a `search`
/// segment at depth-0 refuses `refused run: verb not allowed` —
/// the dispatchability exclusion (a tool-tag verb, never a
/// builtin); the refusal types BEFORE any gate consult.
const SCRIPT_SEARCH_CHAIN: &[u8] = b"[[tool:run touch tmp:askpad ; search tmp: pie]]";
/// t83 — `run touch tmp:askpad $(search tmp: pie)`: a `search`
/// inner head inside `$(…)` refuses the same — the substitution
/// census's own exclusion (`run: verb not allowed` typed before
/// `propose` is ever consulted).
const SCRIPT_SEARCH_SUBST: &[u8] = b"[[tool:run touch tmp:askpad $(search tmp: pie)]]";

// ── G.27's `diff` arm — the verify legs on NoConfirm — a DOOR
// verb: `exec` runs REAL tmpfs window reads even console-less.
// The `assist_mem_notes` file (t7's write: `beep likes pie`, one
// line) vs `assist_mem_x` (t30's write: fourteen `a` lines) is
// the hit fixture — a stalemate drain emits `- beep likes pie`
// then the fourteen `+ a` rows.
/// t84 — `diff|tmp:assist_mem_notes|tmp:assist_mem_x`: the hit
/// leg — one `- <line>` then the fourteen `+ a` rows (the
/// bounded-resync drain, every row ≤ `SEARCH_LINE_MAX` wide).
const SCRIPT_DIFF_FILE: &[u8] =
    b"[[tool:diff|tmp:assist_mem_notes|tmp:assist_mem_x]]";
/// t85 — `diff|tmp:assist_mem_x|tmp:assist_mem_x`: the proven-equal
/// leg — `no diff` is the explicit empty read, never a refusal
/// (the `no match` idiom's member for this arm).
const SCRIPT_DIFF_EQUAL: &[u8] =
    b"[[tool:diff|tmp:assist_mem_x|tmp:assist_mem_x]]";
/// t86 — `diff|tmp:assist_mem_notes|tmp:assist_mem_absent`: the
/// missing-file leg — the b-side window's OPEN refusal splices the
/// search miss convention verbatim (`refused absent` typed).
const SCRIPT_DIFF_MISS: &[u8] =
    b"[[tool:diff|tmp:assist_mem_notes|tmp:assist_mem_absent]]";
/// t87 — `diff|blk:x|tmp:assist_mem_x`: the scope census's R-U-4
/// boundary — a scope outside `tmp:` refuses `refused ns` typed
/// BEFORE any probe (the `edit` refusal verbatim).
const SCRIPT_DIFF_NS: &[u8] = b"[[tool:diff|blk:x|tmp:assist_mem_x]]";
/// t88 — `diff|tmp:|tmp:assist_mem_x`: an empty scope name types
/// `refused bad-scope` — `tmp:` carrying no name names no file
/// (the scope census's own verdict, before any door resolves).
const SCRIPT_DIFF_SCOPE: &[u8] = b"[[tool:diff|tmp:|tmp:assist_mem_x]]";
/// t89 — `diif` is distance-1 from `diff` (a doubled `i`): the
/// snap mints the same call — `repaired: diif→diff` then the same
/// ungated exec (repair mints zero authority). (`dif`/`dff` are
/// dist-1 too but TIE with `df` — the ladder's veto, so `diif`
/// carries the snap leg.)
const SCRIPT_DIFF_SNAP: &[u8] =
    b"[[tool:diif|tmp:assist_mem_x|tmp:assist_mem_x]]";
/// t90 — `dfif` is an adjacent TRANSPOSITION — distance-2 under
/// the ladder's ins/del/sub bound, so NO repair mints: the span
/// stays prose (`emitted=0`, no `tool` row) — the honest bound.
const SCRIPT_DIFF_DIST2: &[u8] = b"[[tool:dfif|tmp:assist_mem_x|tmp:assist_mem_x]]";
/// t91 — `run touch tmp:askpad ; diff tmp:assist_mem_x
/// tmp:assist_mem_x`: a `diff` segment at depth-0 refuses
/// `refused run: verb not allowed` — the dispatchability
/// exclusion (a tool-tag verb, never a builtin — the shell's
/// `cmd_diff` arm is console-coupled); the refusal types BEFORE
/// any gate consult.
const SCRIPT_DIFF_CHAIN: &[u8] =
    b"[[tool:run touch tmp:askpad ; diff tmp:assist_mem_x tmp:assist_mem_x]]";
/// t92 — `run touch tmp:askpad $(diff tmp:assist_mem_x
/// tmp:assist_mem_x)`: a `diff` inner head inside `$(…)` refuses
/// the same — the substitution census's own exclusion (`run: verb
/// not allowed` typed before `propose` is ever consulted).
const SCRIPT_DIFF_SUBST: &[u8] =
    b"[[tool:run touch tmp:askpad $(diff tmp:assist_mem_x tmp:assist_mem_x)]]";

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

/// One turn through the shared prompt+pull half — the composed
/// PROMPT bytes (the G.14 `preamble + [memory] + history + turn`
/// composition inside `assist_turn`, riding the inline or
/// CHUNK+COMMIT path by their own length now) — prints the
/// generated bytes verbatim AND captures them into `emit`, then
/// the G.11 tool loop scans the emission for a `[[tool:..]]` tag:
/// a parsed call executes read-only through this program's own
/// doors and splices `t\n<call>\n<result>` back as the next turn on
/// the same sid (prose is a no-op). Returns total bytes pulled
/// (prompt + grounded turns); `u64::MAX` when the prompt leg was
/// refused.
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
    let mut utf8 = Utf8Sink::new();
    let mut sink_fn = |b: &[u8]| utf8.write(b);
    let mut sink: &mut dyn FnMut(&[u8]) = &mut sink_fn;
    let t = toolcall::assist_turn(ep, sid, text, emit, &mut sink);
    utf8.flush();
    if t.refused != 0 {
        print("[ASK] ");
        print(tag);
        print(" prompt-refused code=");
        print_dec(t.refused as u64);
        print("\n");
        return u64::MAX;
    }
    // The lapse verdict prints on return now — the settle+drain
    // itself is assist_turn's (the same committed workaround).
    if t.lapsed {
        print("[ASK] ");
        print(tag);
        print(" prompt-lapsed\n");
    }
    // U-5: a mid-drain lapse (BAD_SID or the stale-window bound) is
    // typed once — never confused with a clean DONE, and the same
    // sid is never retried against the twin inside the epoch horizon
    // (2^24 mints per slot — the bounded-wrap bound).
    if t.drain_lapsed {
        print("[ASK] ");
        print(tag);
        print(" session-lapsed sid=");
        print_dec(sid as u64);
        print("\n");
    }
    print("\n[ASK] ");
    print(tag);
    print(" emitted=");
    print_dec(t.staged);
    print(" bytes=");
    print_dec(t.pulled);
    print("\n");
    // The emission — pulled verbatim, tags and all — drives the
    // client-executed tool loop; a chat-only model just sinks prose.
    let mut utf8 = Utf8Sink::new();
    let mut sink_fn = |b: &[u8]| utf8.write(b);
    let mut sink: &mut dyn FnMut(&[u8]) = &mut sink_fn;
    let mut gate = toolcall::NoConfirm;
    let out = toolcall::tool_loop(
        ep,
        sid,
        t.captured,
        &toolcall::Emit::Model,
        "ASK",
        emit,
        res,
        callb,
        turn,
        &mut sink,
        &mut gate,
    );
    utf8.flush();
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
    t.pulled + out.pulled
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
    let mut gate = toolcall::NoConfirm;
    let out = toolcall::tool_loop(
        ep, sid, 0, &mode, "ASK", emit, res, callb, turn, &mut sink,
        &mut gate,
    );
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
        print("\n[ASK] exit\n");
        process_exit();
    }
    if !corroborate_ddenv_zero(rdi) {
        print("[ASK] FAIL reason=ddenv-not-claims-free\n[ASK] exit\n");
        process_exit();
    }
    print("[ASK] domain-arm corroborated\n");

    let ep = lookup_service(REG, "assistant", 256);
    if ep == u64::MAX {
        // corr-e2e-vfs (F-E2E-VFS-4): a parked FAIL wedge -- the
        // scripted `wait pid=` the same way fetch's did -- exit
        // so the chain proceeds; the reason still logs honestly.
        print("[ASK] FAIL reason=assistant-absent\n[ASK] exit\n");
        process_exit();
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
    // F-INIT-1-7: the provider-supplied sid narrows through u32 at
    // every wire call — bound it ONCE at the mint edge with the
    // typed refusal instead of 48 silent `as` truncations.
    let sid32: u32 = match u32::try_from(sid) {
        Ok(s) => s,
        Err(_) => {
            print("[ASK] sid-overflow\n");
            print("[ASK] exit\n");
            process_exit();
        }
    };

    // Const-provenance buffers (n-G3-1) — the tool convention's
    // named bounds, never literals that drift when the consts move.
    let mut emit = [0u8; ac::ASSIST_MAX_OUT_BYTES as usize];
    let mut res = [0u8; tc::TOOL_RESULT_MAX];
    let mut callb = [0u8; tc::TOOL_CALL_MAX];
    let mut turn = [0u8; ac::ASSIST_MAX_PROMPT_BYTES as usize];

    // Turn 1 plants the fact; turn 2 reads it back — the domain's
    // SPLICE marker carries both into turn 2's decode verbatim.
    let n1 = ask_turn(ep, sid32, ASK_T1, "t1", &mut emit, &mut res, &mut callb, &mut turn);
    let n2 = ask_turn(ep, sid32, ASK_T2, "t2", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.11 legs ─────────────────────────────────────────────────
    // t8 machinery: the scripted emitter drives `ls tmp:` end-to-end
    // (emit tag → client executes → result spliced → answer pulls).
    let n3 = tool_leg(ep, sid32, SCRIPT_LS_TMP, false, "t3", &mut emit, &mut res, &mut callb, &mut turn);
    // t9 refusal-into-transcript: a real failing call splices
    // `refused code=5`, never fabricated success.
    let n4 = tool_leg(ep, sid32, SCRIPT_CAT_MISS, false, "t4", &mut emit, &mut res, &mut callb, &mut turn);
    // t10 the named bound: the repeat emitter consumes TOOL_BUDGET
    // and the next parsed call is refused by it — typed, logged.
    let n5 = tool_leg(ep, sid32, SCRIPT_LS_TMP, true, "t5", &mut emit, &mut res, &mut callb, &mut turn);
    // t11 the live-model leg — a real emission grounding is the
    // milestone; TOOL_LIVE records the honest verdict.
    let n6 = ask_turn(ep, sid32, ASK_T6, "t6", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.12 legs — the memory write arm on ask's own tmpfs door ──
    // t12: `write|assist_mem_notes|…` — CREATE+WRITE through ask's
    // tmpfs door; `ok <n>` splices verbatim into the t-record.
    let n7 = tool_leg(ep, sid32, SCRIPT_MEM_WRITE,false,"t7", &mut emit, &mut res, &mut callb, &mut turn);
    // t13: `ls tmp:` surfaces the new dirent — recall needs no new
    // verb; the existing read arms cover the namespace.
    let n8 = tool_leg(ep, sid32, SCRIPT_LS_TMP,false,"t8", &mut emit, &mut res, &mut callb, &mut turn);
    // t14: `cat tmp:assist_mem_notes` reads the bytes back verbatim —
    // the same-session recall leg (a later turn of this sid).
    let n9 = tool_leg(ep, sid32, SCRIPT_MEM_CAT,false,"t9", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.15 legs — the read-only wave on ask's own doors, every
    // verb end-to-end (tag → exec → TOOL_RESULT → splice → pull) ──
    // t15 `df` — both providers' capacity/usage rows.
    let n10 = tool_leg(ep, sid32, SCRIPT_DF,false,"t10", &mut emit, &mut res, &mut callb, &mut turn);
    // t16 `find mem` — the substring enumeration names the mem file.
    let n11 = tool_leg(ep, sid32, SCRIPT_FIND_MEM,false,"t11", &mut emit, &mut res, &mut callb, &mut turn);
    // t17 `mem` — the `assist_mem_*` census (the memory namespace
    // only — the genuinely different path the verb adds).
    let n12 = tool_leg(ep, sid32, SCRIPT_MEM_CENSUS,false,"t12", &mut emit, &mut res, &mut callb, &mut turn);
    // t18 `stat` — the mem file's (len, type) metadata row.
    let n13 = tool_leg(ep, sid32, SCRIPT_STAT_MEM,false,"t13", &mut emit, &mut res, &mut callb, &mut turn);
    // t19 `file` — the ≤64B sample classifies it `ASCII text`.
    let n14 = tool_leg(ep, sid32, SCRIPT_FILE_MEM,false,"t14", &mut emit, &mut res, &mut callb, &mut turn);
    // t20 `wc` — the note's `<l> <w> <c>` (`0 3 14` — lines count
    // `\n` verbatim, the shell's own wc semantics).
    let n15 = tool_leg(ep, sid32, SCRIPT_WC_MEM,false,"t15", &mut emit, &mut res, &mut callb, &mut turn);
    // t21 `head` — the leading window's first lines: the note's one.
    let n16 = tool_leg(ep, sid32, SCRIPT_HEAD_MEM,false,"t16", &mut emit, &mut res, &mut callb, &mut turn);
    // t22 `tail` — the trailing window's last lines: the note's one.
    let n17 = tool_leg(ep, sid32, SCRIPT_TAIL_MEM,false,"t17", &mut emit, &mut res, &mut callb, &mut turn);
    // t23 `grep pie:` — the matching line verbatim.
    let n18 = tool_leg(ep, sid32, SCRIPT_GREP_MEM,false,"t18", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.17 legs — the mutation wrappers on the always-closed
    // gate: this spawned program has no console door, so nothing
    // mutating can ever be authenticated here — the honest no-path
    // proof (the shell carries the interactive leg's `y`/`n`).
    // t24 `run write` — a real proposal refused `confirm-required`.
    let n19 = tool_leg(ep, sid32, SCRIPT_RUN_WRITE,false,"t19", &mut emit, &mut res, &mut callb, &mut turn);
    // t25 `confirm:` forged in the emission — refused
    // `confirm-required` (the tag shape is never authenticated off
    // the wire).
    let n20 = tool_leg(ep, sid32, SCRIPT_CONFIRM_FORGE,false,"t20", &mut emit, &mut res, &mut callb, &mut turn);
    // t26 `run kill` — outside the mutate family AND outside the
    // read alphabet — refused `tool-unsupported`.
    let n21 = tool_leg(ep, sid32, SCRIPT_RUN_KILL,false,"t21", &mut emit, &mut res, &mut callb, &mut turn);
    // t27 `toolrep run touch` — TOOL_RUN_MAX's typed bound: two
    // `confirm-required` refusals then `refused run-bound` +
    // `TOOL_RUN exhausted` — no keystroke needed to prove the
    // bound closes.
    let n22 = tool_leg(ep, sid32, SCRIPT_RUN_TOUCH,true,"t22", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.18 legs — bounded multi-emission runs on NoConfirm ──
    // t28: three observation tags in ONE emission — mem + df +
    // grep execute back-to-back; each result threads into the
    // turn's ctx verbatim and the three ride ONE spliced turn.
    let n23 = tool_leg(ep, sid32, SCRIPT_SEQ_OBS,false,"t23", &mut emit, &mut res, &mut callb, &mut turn);
    // t29: a `run` row mid-sequence on NoConfirm — the row takes
    // `refused confirm-required` as its result and the seq runs
    // on: mem executes before, df after — refusing is a row
    // result, never a silent drop and never an unauthorized run.
    let n24 = tool_leg(ep, sid32, SCRIPT_SEQ_MIXED,false,"t24", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.19 legs — `memsearch` on-demand recall over the same
    // tmpfs `assist_mem_*` namespace t12 wrote: an observer arm,
    // never gated (ask has no console door and none is needed).
    // t30 content hit — `pie` matches the note's one line:
    // `assist_mem_notes:beep likes pie` splices verbatim.
    let n25 = tool_leg(ep, sid32, SCRIPT_MEMSEARCH_HIT,false,"t25", &mut emit, &mut res, &mut callb, &mut turn);
    // t31 name hit — `notes` matches the dirent itself:
    // `assist_mem_notes` alone is the row.
    let n26 = tool_leg(ep, sid32, SCRIPT_MEMSEARCH_NAME,false,"t26", &mut emit, &mut res, &mut callb, &mut turn);
    // t32 empty pattern — `refused bad-pattern` typed.
    let n27 = tool_leg(ep, sid32, SCRIPT_MEMSEARCH_EMPTY,false,"t27", &mut emit, &mut res, &mut callb, &mut turn);
    // t33 glob byte — `p*e` refuses `bad-pattern` (the glob
    // alphabet is U.27's, never substring bytes).
    let n28 = tool_leg(ep, sid32, SCRIPT_MEMSEARCH_GLOB,false,"t28", &mut emit, &mut res, &mut callb, &mut turn);
    // t34 no match — `no memory match`, the explicit empty row.
    let n29 = tool_leg(ep, sid32, SCRIPT_MEMSEARCH_NONE,false,"t29", &mut emit, &mut res, &mut callb, &mut turn);
    // t35 plant — `assist_mem_x` fills with 14 `a` lines so the
    // next leg's hits outgrow MEMSEARCH_RESULT_MAX.
    let n30 = tool_leg(ep, sid32, SCRIPT_MEM_FILL,false,"t30", &mut emit, &mut res, &mut callb, &mut turn);
    // t36 can't-know tail — the name+line hits outgrow the result
    // bound; whole rows land then `+? more` names the rest.
    let n31 = tool_leg(ep, sid32, SCRIPT_MEMSEARCH_MORE,false,"t31", &mut emit, &mut res, &mut callb, &mut turn);
    // t37 seq admission — `memsearch` + `mem` in ONE emission walk
    // the G.18 seq like any read verb, both rows on one turn.
    let n32 = tool_leg(ep, sid32, SCRIPT_SEQ_MEMSEARCH,false,"t32", &mut emit, &mut res, &mut callb, &mut turn);
    // t38 never a mutate head — `run memsearch|pie` refuses
    // `tool-unsupported` (the mutate family is the only run head).
    let n33 = tool_leg(ep, sid32, SCRIPT_RUN_MEMSEARCH,false,"t33", &mut emit, &mut res, &mut callb, &mut turn);
    // t39 chain admission — `run touch … ; memsearch x` reaches
    // the gate (the union census admitted the read-only segment)
    // → `refused confirm-required`, never `run: verb not allowed`.
    let n34 = tool_leg(ep, sid32, SCRIPT_CHAIN_MEMSEARCH,false,"t34", &mut emit, &mut res, &mut callb, &mut turn);
    // t40 subst admission — `run touch … $(memsearch x)` reaches
    // the gate (the `$(` inner census admitted the read verb)
    // → `refused confirm-required`, never `run: verb not allowed`.
    let n35 = tool_leg(ep, sid32, SCRIPT_SUBST_MEMSEARCH,false,"t35", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.20 repair legs — one bounded ladder upstream of the
    // same parse/census/gate; `repaired:` names every rewrite.
    // t41 — case-fold: `LS` repairs to `ls`; the row executes.
    let n36 = tool_leg(ep, sid32, SCRIPT_REPAIR_FOLD,false,"t36", &mut emit, &mut res, &mut callb, &mut turn);
    // t42 — distance-1 snap: `memseach`→`memsearch` runs verbatim.
    let n37 = tool_leg(ep, sid32, SCRIPT_REPAIR_SNAP,false,"t37", &mut emit, &mut res, &mut callb, &mut turn);
    // t43 — the gate-order probe: `rum` snaps to `run`, then the
    // SAME confirm gate a first-try run takes owns the candidate
    // → `refused confirm-required`; repair mints zero authority.
    let n38 = tool_leg(ep, sid32, SCRIPT_REPAIR_RUN,false,"t38", &mut emit, &mut res, &mut callb, &mut turn);
    // t44 — distance-2 refusal: `zx` reaches no member → the
    // bad-span posture stands (prose; this leg emits nothing).
    let n39 = tool_leg(ep, sid32, SCRIPT_REPAIR_DIST2,false,"t39", &mut emit, &mut res, &mut callb, &mut turn);
    // t45 — the tie veto: `xs` is one edit from BOTH `ls` and `ps`
    // → NO repair, never an arbitrary pick (prose; emits nothing).
    let n40 = tool_leg(ep, sid32, SCRIPT_REPAIR_TIE,false,"t40", &mut emit, &mut res, &mut callb, &mut turn);
    // t46 — the end-rebalance: the unclosed envelope mints `]]`
    // at end-of-text; cat executes (`repaired: cat]]`).
    let n41 = tool_leg(ep, sid32, SCRIPT_REPAIR_OPEN,false,"t41", &mut emit, &mut res, &mut callb, &mut turn);
    // t47 — seq-internal: `memseach` drifts INSIDE a multi-call
    // run — `mem` executes clean, the snap lands mid-walk, one
    // spliced turn threads both.
    let n42 = tool_leg(ep, sid32, SCRIPT_REPAIR_SEQ,false,"t42", &mut emit, &mut res, &mut callb, &mut turn);
    // t48 — `edit` reaches the SAME gate `run` rides: parsed,
    // proposed, NoConfirm's no-path → `refused confirm-required`.
    let n43 = tool_leg(ep, sid32, SCRIPT_EDIT_APPEND,false,"t43", &mut emit, &mut res, &mut callb, &mut turn);
    // t49 — `edot` snaps to `edit` — `repaired: edot→edit` then
    // the gate's own verdict (`confirm-required`).
    let n44 = tool_leg(ep, sid32, SCRIPT_EDIT_SNAP,false,"t44", &mut emit, &mut res, &mut callb, &mut turn);
    // t50 — `run edit …` — the REPL arm stays out of the mutate
    // family → `refused tool-unsupported`.
    let n45 = tool_leg(ep, sid32, SCRIPT_EDIT_RUN,false,"t45", &mut emit, &mut res, &mut callb, &mut turn);
    // t51 — the forged `confirm:edit|…` → `confirm-required`.
    let n46 = tool_leg(ep, sid32, SCRIPT_EDIT_FORGE,false,"t46", &mut emit, &mut res, &mut callb, &mut turn);
    // t52 — `edit` as a `run` pipe stage → `run: verb not
    // allowed` (the dispatchability exclusion).
    let n47 = tool_leg(ep, sid32, SCRIPT_EDIT_CHAIN,false,"t47", &mut emit, &mut res, &mut callb, &mut turn);
    // t53 — `edit` mid-seq: `mem` executes, the proposal no-paths
    // into `confirm-required` as the run's row, `df` executes.
    let n48 = tool_leg(ep, sid32, SCRIPT_EDIT_SEQ,false,"t48", &mut emit, &mut res, &mut callb, &mut turn);

    // t54 — read-only script union → `exec_script` → NoConfirm's
    // console-less `confirm-required` verdict (the typed arm).
    let n49 = tool_leg(ep, sid32, SCRIPT_SCRIPT_RO,false,"t49", &mut emit, &mut res, &mut callb, &mut turn);
    // t55 — mutating union → `propose` → no-path → confirm-required.
    let n50 = tool_leg(ep, sid32, SCRIPT_SCRIPT_GATE,false,"t50", &mut emit, &mut res, &mut callb, &mut turn);
    // t56 — `[[tool:` inside a statement → `script: nested-tool`.
    let n51 = tool_leg(ep, sid32, SCRIPT_SCRIPT_NESTED,false,"t51", &mut emit, &mut res, &mut callb, &mut turn);
    // t57 — `edit` head → `script: interactive` (the U20 ban).
    let n52 = tool_leg(ep, sid32, SCRIPT_SCRIPT_INTERACTIVE,false,"t52", &mut emit, &mut res, &mut callb, &mut turn);
    // t58 — nine decoded rows → `script: lines` (typed refusal).
    let n53 = tool_leg(ep, sid32, SCRIPT_SCRIPT_LINES,false,"t53", &mut emit, &mut res, &mut callb, &mut turn);
    // t59 — `scropt`→`script` snap → repaired note + confirm-required.
    let n54 = tool_leg(ep, sid32, SCRIPT_SCRIPT_SNAP,false,"t54", &mut emit, &mut res, &mut callb, &mut turn);
    // t60 — gated script mid-seq: `mem` runs, the `rm` union
    // no-paths, `df` runs — a typed row, never a stop.
    let n55 = tool_leg(ep, sid32, SCRIPT_SCRIPT_SEQ,false,"t55", &mut emit, &mut res, &mut callb, &mut turn);
    // t61 — forged `confirm:script|` → `refused confirm-required`
    // (the forged-consent leg — never a proposal minted).
    let n56 = tool_leg(ep, sid32, SCRIPT_SCRIPT_FORGE,false,"t56", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.23 `history` legs — the ring recall verb on NoConfirm:
    // a console-less client owns no ring the read arm can stage,
    // so the gate's `exec_history` no-paths `confirm-required` like
    // `exec_script` (the verb exists; the path can't run here).
    // t62 — `history` bare → exec_history(None) → confirm-required.
    let n57 = tool_leg(ep, sid32, SCRIPT_HISTORY,false,"t57", &mut emit, &mut res, &mut callb, &mut turn);
    // t63 — `history|2` → exec_history(Some(2)) → confirm-required.
    let n58 = tool_leg(ep, sid32, SCRIPT_HISTORY_TAIL,false,"t58", &mut emit, &mut res, &mut callb, &mut turn);
    // t64 — `history|-c` → `refused history: bad arg` typed at the
    // arg census BEFORE any gate consult — the `-c` byte mints
    // zero authority (never a proposal).
    let n59 = tool_leg(ep, sid32, SCRIPT_HISTORY_CLEAR,false,"t59", &mut emit, &mut res, &mut callb, &mut turn);
    // t65 — `histry` snaps dist-1 → repaired + the same
    // confirm-required verdict (repair mints zero authority).
    let n60 = tool_leg(ep, sid32, SCRIPT_HISTORY_SNAP,false,"t60", &mut emit, &mut res, &mut callb, &mut turn);
    // t66 — `histroy` is a transposition → distance-2 → NO repair:
    // the span stays prose (emits nothing — the snap alphabet's
    // own honest bound).
    let n61 = tool_leg(ep, sid32, SCRIPT_HISTORY_DIST2,false,"t61", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.24 `vars` legs — the var-table read verb on NoConfirm:
    // a console-less client owns no table the read arm can stage,
    // so the gate's `exec_vars` no-paths `confirm-required` like
    // `exec_history` (the verb exists; the path can't run here).
    // t67 — `vars` bare → exec_vars(None) → confirm-required.
    let n62 = tool_leg(ep, sid32, SCRIPT_VARS,false,"t62", &mut emit, &mut res, &mut callb, &mut turn);
    // t68 — `vars|3` → exec_vars(Some(Count(3))) → confirm-required.
    let n63 = tool_leg(ep, sid32, SCRIPT_VARS_TAIL,false,"t63", &mut emit, &mut res, &mut callb, &mut turn);
    // t69 — `vars|X` → exec_vars(Some(Name(X))) → confirm-required.
    let n64 = tool_leg(ep, sid32, SCRIPT_VARS_NAME,false,"t64", &mut emit, &mut res, &mut callb, &mut turn);
    // t70 — `vars|-z` → `refused vars: bad arg` typed at the arg
    // census BEFORE any gate consult — the `-`-flag shape mints
    // zero authority (never a proposal).
    let n65 = tool_leg(ep, sid32, SCRIPT_VARS_BAD,false,"t65", &mut emit, &mut res, &mut callb, &mut turn);
    // t71 — `var` snaps dist-1 → repaired + the same
    // confirm-required verdict (repair mints zero authority).
    let n66 = tool_leg(ep, sid32, SCRIPT_VARS_SNAP,false,"t66", &mut emit, &mut res, &mut callb, &mut turn);
    // t72 — `vras` is a transposition → distance-2 → NO repair:
    // the span stays prose (emits nothing — the snap alphabet's
    // own honest bound).
    let n67 = tool_leg(ep, sid32, SCRIPT_VARS_DIST2,false,"t67", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.25 `sysinfo` legs — the census block on NoConfirm:
    // door-side end to end, so a console-less client EXECUTES it
    // verbatim (unlike `vars`/`history` which no-path
    // `confirm-required` here — sysinfo owns no client state).
    // t73 — `sysinfo` bare → the fixed-layout block: `sysinfo v1`,
    // the telemetry rows, `assist sid=` (the live sid), `procs`,
    // `tmpfs`/`blk`, `svc reg=`, the `na` bound row, and the
    // `sysinfo_rows=8` trailer — printed raw inside the result.
    let n68 = tool_leg(ep, sid32, SCRIPT_SYSINFO,false,"t68", &mut emit, &mut res, &mut callb, &mut turn);

    // t74 — `sysinfo|x` → `refused sysinfo: bad arg` typed at the
    // arg census BEFORE any gate consult (the verb takes no args).
    let n69 = tool_leg(ep, sid32, SCRIPT_SYSINFO_BAD,false,"t69", &mut emit, &mut res, &mut callb, &mut turn);

    // t75 — `sysinf` snaps dist-1 → repaired + the same ungated
    // exec (repair mints zero authority).
    let n70 = tool_leg(ep, sid32, SCRIPT_SYSINFO_SNAP,false,"t70", &mut emit, &mut res, &mut callb, &mut turn);

    // t76 — `sysinof` is a transposition → distance-2 → NO repair:
    // the span stays prose (emits nothing — the snap alphabet's
    // own honest bound).
    let n71 = tool_leg(ep, sid32, SCRIPT_SYSINFO_DIST2,false,"t71", &mut emit, &mut res, &mut callb, &mut turn);

    // t77 — `run touch tmp:askpad $(sysinfo)` → the `$(` inner
    // census at depth-1 refuses the tool-tag verb → `refused run:
    // verb not allowed` typed before any `propose` (the depth
    // gate covers `sysinfo` by construction — pinned).
    let n72 = tool_leg(ep, sid32, SCRIPT_SUBST_SYSINFO,false,"t72", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.26 `search` legs — the tmpfs-content recall is a DOOR
    // verb (ReadOnly + NoConfirm posture): on ask it EXECUTES the
    // real scan over ask's own tmpfs — `assist_mem_notes` (t12's
    // `beep likes pie`) is the hit fixture, `assist_mem_x` rides
    // the walk's census. Ungated — NO `TOOL_CONFIRM` marker ever.
    // t73 — `search|tmp:assist_mem_notes|pie` → the one hit row
    // `tmp:assist_mem_notes:1:beep likes pie`.
    let n73 = tool_leg(ep, sid32, SCRIPT_SEARCH_FILE,false,"t73", &mut emit, &mut res, &mut callb, &mut turn);

    // t74 — `search|tmp:|pie` → the bounded dirent walk stages the
    // notes hit inside the whole-tmpfs scan.
    let n74 = tool_leg(ep, sid32, SCRIPT_SEARCH_WALK,false,"t74", &mut emit, &mut res, &mut callb, &mut turn);

    // t75 — `search|tmp:assist_mem_notes|likes pie` → the needle's
    // space rides the pipe shape verbatim.
    let n75 = tool_leg(ep, sid32, SCRIPT_SEARCH_SPACE,false,"t75", &mut emit, &mut res, &mut callb, &mut turn);

    // t76 — the miss leg: `no match` is the explicit empty row —
    // a miss rows nothing, never a refusal.
    let n76 = tool_leg(ep, sid32, SCRIPT_SEARCH_MISS,false,"t76", &mut emit, &mut res, &mut callb, &mut turn);

    // t77 — `search|blk:x|pie` → `refused ns` typed at the scope
    // census — a scope outside `tmp:` is never probed.
    let n77 = tool_leg(ep, sid32, SCRIPT_SEARCH_NS,false,"t77", &mut emit, &mut res, &mut callb, &mut turn);

    // t78 — `p*e` carries a glob byte → `refused bad-pattern` typed
    // at the pattern census (the memsearch gate verbatim).
    let n78 = tool_leg(ep, sid32, SCRIPT_SEARCH_GLOB,false,"t78", &mut emit, &mut res, &mut callb, &mut turn);

    // t79 — `seach` snaps dist-1 → `repaired: seach→search` then
    // the same ungated exec (repair mints zero authority).
    let n79 = tool_leg(ep, sid32, SCRIPT_SEARCH_SNAP,false,"t79", &mut emit, &mut res, &mut callb, &mut turn);

    // t80 — `serach` is a transposition → distance-2 → NO repair:
    // the span stays prose (emits nothing — the honest bound).
    let n80 = tool_leg(ep, sid32, SCRIPT_SEARCH_DIST2,false,"t80", &mut emit, &mut res, &mut callb, &mut turn);

    // t81 — the seq leg: `search|tmp:|pie` + `mem` in ONE emission —
    // the G.18 run threads both results into one spliced turn.
    let n81 = tool_leg(ep, sid32, SCRIPT_SEARCH_SEQ,false,"t81", &mut emit, &mut res, &mut callb, &mut turn);

    // t82 — `run touch tmp:askpad ; search tmp: pie` → a `search`
    // segment at depth-0 types `refused run: verb not allowed`
    // BEFORE any gate consult (the dispatchability exclusion).
    let n82 = tool_leg(ep, sid32, SCRIPT_SEARCH_CHAIN,false,"t82", &mut emit, &mut res, &mut callb, &mut turn);

    // t83 — `run touch tmp:askpad $(search tmp: pie)` → a `search`
    // inner head inside `$(…)` types the same refusal — the
    // substitution census's own exclusion.
    let n83 = tool_leg(ep, sid32, SCRIPT_SEARCH_SUBST,false,"t83", &mut emit, &mut res, &mut callb, &mut turn);

    // ── G.27's `diff` legs — the verify arm on NoConfirm: a DOOR
    // verb (two read_window pulls, never a proposal — NO
    // `TOOL_CONFIRM` marker ever). `assist_mem_notes` (one line:
    // `beep likes pie`) vs `assist_mem_x` (fourteen `a` lines) is
    // the hit fixture.
    // t84 — `diff|tmp:assist_mem_notes|tmp:assist_mem_x` → the
    // stalemate-drain rows: `- beep likes pie` then fourteen `+ a`.
    let n84 = tool_leg(ep, sid32, SCRIPT_DIFF_FILE,false,"t84", &mut emit, &mut res, &mut callb, &mut turn);

    // t85 — `diff|tmp:assist_mem_x|tmp:assist_mem_x` → `no diff`
    // (the proven-equal empty read, never a refusal).
    let n85 = tool_leg(ep, sid32, SCRIPT_DIFF_EQUAL,false,"t85", &mut emit, &mut res, &mut callb, &mut turn);

    // t86 — `diff|…|tmp:assist_mem_absent` → the b-side OPEN
    // refusal splices `refused code=<n>` (the search miss
    // convention verbatim).
    let n86 = tool_leg(ep, sid32, SCRIPT_DIFF_MISS,false,"t86", &mut emit, &mut res, &mut callb, &mut turn);

    // t87 — `diff|blk:x|…` → `refused ns` typed at the scope
    // census — a non-tmpfs scope is never probed.
    let n87 = tool_leg(ep, sid32, SCRIPT_DIFF_NS,false,"t87", &mut emit, &mut res, &mut callb, &mut turn);

    // t88 — `diff|tmp:|…` → `refused bad-scope` typed — `tmp:`
    // carrying no name names no file.
    let n88 = tool_leg(ep, sid32, SCRIPT_DIFF_SCOPE,false,"t88", &mut emit, &mut res, &mut callb, &mut turn);

    // t89 — `diif` snaps dist-1 → `repaired: diif→diff` then the
    // same ungated exec (`no diff` on the equal leg — repair mints
    // zero authority).
    let n89 = tool_leg(ep, sid32, SCRIPT_DIFF_SNAP,false,"t89", &mut emit, &mut res, &mut callb, &mut turn);

    // t90 — `dfif` is a transposition → distance-2 → NO repair:
    // the span stays prose (emits nothing — the honest bound).
    let n90 = tool_leg(ep, sid32, SCRIPT_DIFF_DIST2,false,"t90", &mut emit, &mut res, &mut callb, &mut turn);

    // t91 — `run touch tmp:askpad ; diff tmp:assist_mem_x
    // tmp:assist_mem_x` → a `diff` segment at depth-0 types
    // `refused run: verb not allowed` BEFORE any gate consult (the
    // dispatchability exclusion — a tool-tag verb, never a shell
    // stage).
    let n91 = tool_leg(ep, sid32, SCRIPT_DIFF_CHAIN,false,"t91", &mut emit, &mut res, &mut callb, &mut turn);

    // t92 — `run touch tmp:askpad $(diff tmp:assist_mem_x
    // tmp:assist_mem_x)` → a `diff` inner head inside `$(…)` types
    // the same refusal — the substitution census's own exclusion.
    let n92 = tool_leg(ep, sid32, SCRIPT_DIFF_SUBST,false,"t92", &mut emit, &mut res, &mut callb, &mut turn);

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
    if [
        n1, n2, n3, n4, n5, n6, n7, n8, n9, n10, n11, n12, n13, n14, n15, n16,
        n17, n18, n19, n20, n21, n22, n23, n24, n25, n26, n27, n28, n29, n30,
        n31, n32, n33, n34, n35, n36, n37, n38, n39, n40, n41, n42, n43, n44,
        n45, n46, n47, n48, n49, n50, n51, n52, n53, n54, n55, n56, n57,
        n58, n59, n60, n61, n62, n63, n64, n65, n66, n67, n68, n69,
        n70, n71, n72, n73, n74, n75, n76, n77, n78, n79, n80, n81,
        n82, n83, n84, n85, n86, n87, n88, n89, n90, n91, n92,
    ]
    .contains(&u64::MAX)
    {
        print("[ASK] emitted=refused\n");
    } else {
        print("[ASK] emitted=");
        print_dec(
            n1 + n2 + n3 + n4 + n5 + n6 + n7 + n8 + n9 + n10 + n11 + n12 + n13
                + n14 + n15 + n16 + n17 + n18 + n19 + n20 + n21 + n22 + n23 + n24
                + n25 + n26 + n27 + n28 + n29 + n30 + n31 + n32 + n33 + n34 + n35
                + n36 + n37 + n38 + n39 + n40 + n41 + n42 + n43 + n44 + n45 + n46
                + n47 + n48 + n49 + n50 + n51 + n52 + n53 + n54 + n55 + n56 + n57
                + n58 + n59 + n60 + n61 + n62 + n63 + n64 + n65 + n66 + n67
                + n68 + n69 + n70 + n71 + n72 + n73 + n74 + n75 + n76 + n77
                + n78 + n79 + n80 + n81 + n82 + n83 + n84 + n85
                + n86 + n87 + n88 + n89 + n90 + n91 + n92,
        );
        print("\n");
    }

    print("[ASK] exit\n");
    process_exit()
}
