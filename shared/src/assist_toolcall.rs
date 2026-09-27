//! ASSIST-TOOL v1 — the client-executed tool-call convention
//! (Track G.11, "the assistant learns to act"; Track G.12 grows the
//! alphabet by exactly one bounded write arm — `assist_mem_<slug>`,
//! the assistant's persistent-memory namespace on the caller's own
//! tmpfs door; Track G.15 lands the second OBSERVATION wave —
//! `df`/`find`/`grep`/`wc`/`head`/`tail`/`stat`/`file`/`mem`, the
//! read-only senses so the assistant sees the whole system surface
//! the caller's doors already reach, not just enumerates it; Track
//! G.17 adds the sanctioned WRITE side — `run`/`confirm:` wrapper
//! tags carry the shell's row-verb mutations through the caller's
//! own dispatch behind the client's user-confirm gate; Track G.18
//! makes ONE emission carry a bounded SEQUENCE of `[[tool:..]]`
//! tags — a multi-step task completes in a single turn, each call
//! gated exactly like the solo path and every result threaded into
//! the one `t\n` turn the model reads next; Track G.19 closes the
//! persistent-memory recall loop — the `[memory]` inject block is
//! budget-evicted by design (a near-max turn pays history/memory
//! first), so `memsearch` lets the model pull an evicted
//! `assist_mem_*` memory back on demand: one bounded READ-only
//! sweep over the caller's own tmpfs namespace, matching file
//! names AND content lines — an observer like `ls`/`grep`, never
//! the mutate family, never behind the confirm gate).
//!
//! ── What this file is not ────────────────────────────────────────
//!
//! This is NOT a wire amendment: nothing here is an op the
//! `assistant` domain serves. The tool-call protocol is a text-level
//! convention between the model's emitted bytes and the calling
//! client — the one write arm included: `write` executes through the
//! CALLING client's own tmpfs door by D3 (CREATE+WRITE — the same
//! surface the shell `write` command uses), never through a new
//! kernel surface and never an ASSIST op. The claims-free domain
//! (R-AI-4 verbatim) never gains doors
//! and never sees tool semantics: a `[[tool:..]]` tag inside a PROMPT
//! is opaque text on the wire, and the generated answer is pulled and
//! parsed by the client alone. The domain's history/transcript
//! machinery records the spliced tool turns exactly like any other
//! turn — the per-session namespace (M-G2-1) is untouched.
//!
//! ── Wire choice: zero new ops (recorded per the ruling) ──────────
//!
//! The whole loop lives client-side: the model emits a tagged call as
//! ordinary generated text; the client parses it, executes the
//! tool through the vfs/registry/pm doors it already owns (the write
//! arm rides the caller's own tmpfs CREATE+WRITE), and splices the
//! result back as the NEXT turn's user text — a
//! `t\n`-prefixed record riding the ordinary PROMPT/PROMPT_CHUNK/
//! PROMPT_COMMIT path. The history store carries `(user, assistant)`
//! pairs of opaque bytes, so the tool turn needs no new record kind:
//! it persists inside the owning sid's `assist_history_<sid>`
//! transcript exactly like any other turn, and a v1 session — which
//! never records history — transports the splice the same way because
//! the wire only ever moves prompt bytes. A v3 bump for an explicit
//! tool-turn kind was considered and rejected: the u-role carries the
//! splice verbatim on every negotiated epoch, so no honest gap
//! exists. The ASSIST alphabet, the v2 freeze record, and the
//! domain's door surface are all unchanged.
//!
//! ── The grammar (closed alphabet) ────────────────────────────────
//!
//!   `[[tool:<verb> <arg>]]` — the whole tag is one bounded span
//!   (`TOOL_TAG_MAX`); `<verb>` is a single token; `<arg>` is a
//!   single token and exists only where the verb takes one. The
//!   `write` arm is the lone exception: its pipe-separated fields
//!   (`write|<name>|<text>`) let `<text>` carry spaces verbatim.
//!
//!   Permitted (the client could already do each — the alphabet
//!   never exceeds caller authority):
//!     `run`           `[[tool:run <verb> <args>]]` — the G.17
//!                     mutation PROPOSAL: `line` = the whole
//!                     `<verb> <args>` span (args may hold spaces —
//!                     `write`'s free text, `sed`'s expr+path). It
//!                     NEVER executes off the emission — the
//!                     client's confirm gate is the only leg that
//!                     reaches the caller's own dispatch.
//!     `confirm`       `[[tool:confirm:<verb> <args>]]` — the
//!                     gate's authenticated re-entry shape: the
//!                     client's `y` reply re-parses the tag the
//!                     gate built. Parsed off a raw emission it
//!                     refuses `confirm-required` — the wire never
//!                     authenticates a mutation.
//!     `edit`          `[[tool:edit|<path>|<op>|<args…>]]` — the
//!                     G.21 file-edit PROPOSAL: `tmp:`-namespaced
//!                     only (R-U-4 — tmpfs writes only, never
//!                     `blk:`); `op` ∈ `TOOL_EDIT_OPS` — `append
//!                     <text>` adds a trailing line, `insert <n>
//!                     <text>` puts a line AT position `n` (the
//!                     old line `n` shifts down; `n+1` is the
//!                     append position), `replace <n> <text>`
//!                     rewrites line `n`, `delete <n>` drops it —
//!                     the bounded one-shot op set U20's `edit`
//!                     ed-subset owns client-side. It NEVER
//!                     executes off the emission — the same
//!                     `confirm:`/`run` gate owns it: propose →
//!                     `y` → the gate's `confirm:edit|…` re-entry
//!                     → the caller's apply. The op census, arity,
//!                     and the line#'s digit shape refuse typed
//!                     BEFORE the gate (costing no run slot); the
//!                     line#'s bound against the file's REAL
//!                     staged length refuses `bad-line` at apply.
//!     `ls`            `[[tool:ls]]` / `[[tool:ls tmp:]]` /
//!                     `[[tool:ls blk:]]` — enumerate a provider's
//!                     root (bare = both providers).
//!     `cat`           `[[tool:cat <ns:name>]]` — read a file on the
//!                     routed namespace (`tmp:` → tmpfs, `blk:`/bare
//!                     → vfs).
//!     `lookup`        `[[tool:lookup <service>]]` — registry probe.
//!     `ps`            `[[tool:ps]]` — pm door LIST.
//!     `status`        `[[tool:status <pid>]]` — pm door STATUS row.
//!     `write`         `[[tool:write|<name>|<text>]]` — the G.12
//!                     memory arm: pipe-separated, `<name>` must be
//!                     `assist_mem_<slug>` (slug ∈ [a-z0-9_]{1,16},
//!                     `TOOL_WRITE_PREFIX`/`TOOL_WRITE_SLUG_MAX`),
//!                     `<text>` ≤ `TOOL_WRITE_TEXT_MAX` bytes, and
//!                     `assist_mem_*` files bound at `MEM_FILES_MAX`
//!                     (a re-write overwrites its own slot). Recall
//!                     needs no new verb: `cat`/`ls` already surface
//!                     the namespace. Every refused class splices
//!                     verbatim — `refused bad-name` (foreign file,
//!                     path, `..`, an `assist_history_*` transcript
//!                     name), `refused too-large`, `refused mem-bound`.
//!
//!   The G.15 observation wave (all read arms — the alphabet's one
//!   mutating surface stays `write`'s):
//!     `df`            `[[tool:df]]` / `[[tool:df tmp:]]` /
//!                     `[[tool:df blk:]]` — usage summary over each
//!                     selected provider's own LS pull (the `ls`
//!                     selector verbatim): tmpfs's declared geometry
//!                     `slots=F/8 bytes=B/65536`, vfs's
//!                     `files=F bytes=B capacity=ro-na` — the wire
//!                     carries no capacity op.
//!     `find`          `[[tool:find <substr>]]` /
//!                     `[[tool:find tmp:<substr>]]` /
//!                     `[[tool:find blk:<substr>]]` — literal
//!                     substring over dirent names; a leading
//!                     `tmp:`/`blk:` with a non-empty rest restricts
//!                     the provider, bare scans both. Rows print
//!                     `tmp:<name>`/`blk:<name>` — cat-routable as
//!                     written.
//!     `grep`          `[[tool:grep <pat>:<ns:name>]]` — literal
//!                     substring per line over a bounded window; the
//!                     FIRST `:` splits pattern from path (a bare
//!                     `pat` with no `:` is prose).
//!     `wc`            `[[tool:wc <ns:name>]]` — `<l> <w> <c>` over
//!                     the delivered window (`\n` count, whitespace-
//!                     run words — the shell's wc semantics).
//!     `head`          `[[tool:head <ns:name>]]` — first ≤10 lines
//!                     of the leading window.
//!     `tail`          `[[tool:tail <ns:name>]]` — last ≤10 lines
//!                     of the SEEK_END-armed trailing window.
//!     `stat`          `[[tool:stat <ns:name>]]` — D3_VFS_STAT's
//!                     two-word pull `<name> <len> <type>`.
//!     `file`          `[[tool:file <ns:name>]]` — ≤64B sample →
//!                     `empty` / `ASCII text` / `data`.
//!     `mem`           `[[tool:mem]]` — the `assist_mem_*` census:
//!                     `<name> <len>` rows over the caller's own
//!                     tmpfs namespace — a genuinely different path
//!                     than `ls tmp:` (only the memory namespace).
//!     `memsearch`     `[[tool:memsearch|<pattern>]]` — the G.19
//!                     recall arm: literal ASCII substring (case-
//!                     sensitive, ≤ `MEMSEARCH_PATTERN_MAX`, no glob
//!                     bytes — `*?[` are U.27's expansion surface)
//!                     over the SAME `assist_mem_*` files `write`
//!                     mints — names AND content lines. Rows are
//!                     `name` for a name hit, `name:<leading ≤
//!                     MEMSEARCH_LINE_MAX bytes of the hit line>`
//!                     for a content hit — WHERE to `cat`/`grep`,
//!                     never the file. Bounded at
//!                     `MEMSEARCH_RESULT_MAX`; `+? more` names an
//!                     unexamined tail, `no memory match` the empty
//!                     result — read-only, no confirm gate, and it
//!                     sits in the `run`/`$(` read-only census like
//!                     every observation verb (still never a mutate
//!                     head — `run memsearch …` stays
//!                     `refused tool-unsupported`).
//!     `search`        `[[tool:search|<scope>|<needle>]]` — the G.26
//!                     tmpfs-content recall arm (the gap between
//!                     `cat`'s one-file window and `memsearch`'s
//!                     `assist_mem_*`-only namespace): LITERAL ASCII
//!                     substring per line — the `grep`/`memsearch`
//!                     window-scan engine verbatim, never a second
//!                     matcher — over `tmp:<name>` (one file's
//!                     leading window) or bare `tmp:` (the bounded
//!                     dirent walk ≤ `SEARCH_MAX_FILES` — the
//!                     provider's own slot cap). Rows print
//!                     `tmp:<name>:<line>:<leading ≤ SEARCH_LINE_MAX
//!                     bytes>` — routable as written; the staged
//!                     listing binds at `SEARCH_MAX_MATCHES` rows
//!                     inside `SEARCH_RESULT_MAX` bytes, a
//!                     suppressed match counts `+N more`, an
//!                     unprobed tail (file bound / window cut /
//!                     unlanded row) is `+? more` can't-know, `no
//!                     match` is the explicit empty row. A needle
//!                     carrying `*?[` glob bytes, empty, over-long
//!                     or non-printable refuses `refused
//!                     bad-pattern`; a scope outside `tmp:` refuses
//!                     `refused ns` (the R-U-4 boundary). ReadOnly
//!                     + NoConfirm — ungated like `grep`, and a
//!                     tool-tag verb (no dispatchable builtin): it
//!                     joins `lookup`/`mem`/`edit`/`script`/`vars`
//!                     in both the `$(`-inner and depth-0 census
//!                     exclusions.
//!
//!   Forbidden by construction — the closed verb alphabet never
//!   parses: create / delete / spawn and every mutating verb
//!   TOP-LEVEL as a bare `[[tool:<verb>]]` call (rm / append /
//!   mkdir / rmdir / mv / cp / kill — they reach dispatch only as
//!   `run` proposals behind the confirm gate; `edit`'s proposal
//!   carries the `edit|` pipe shape, gated the same way — a
//!   space-formed `edit <arg>` stays prose) — the
//!   space-formed `write <arg>` shape, and the recorded wave-2
//!   drops: `uptime`/`sys` (the spawned callers' pm surface
//!   carries no tick/uptime counter and BUDGET stays fenced by
//!   M-U2-3 — no honest row exists to print) and `du` (subsumed
//!   by `df`'s provider totals and `stat`'s single-file row).
//!   Anything else not in `TOOL_VERBS` (or a `run`/`confirm`
//!   wrapper) is prose. The tool layer narrows, never widens,
//!   caller authority — the write arm uses only the CREATE+WRITE
//!   surface the caller's own tmpfs door already carries, and a
//!   confirmed `run` line rides the caller's own `dispatch` —
//!   the SAME `u14_write_gate` + `u14_parent_check` + routed
//!   `D3_VFS_*` arms a typed command takes (single mechanism,
//!   no parallel impl).
//!
//!   The `run` family's refusal classes — verbs outside the mutate
//!   set `TOOL_RUN_VERBS` (`refused tool-unsupported`), a `confirm:`
//!   tag or a `run` on a client with no user-confirm path
//!   (`refused confirm-required`), the user's `n` keystroke
//!   (`refused confirm-denied`), the per-turn proposal bound
//!   `TOOL_RUN_MAX` (`refused run-bound`), and the caller's own
//!   dispatch verdict (`refused dispatch` — the verb's typed
//!   refusal already printed verbatim on the console).
//!
//! ── The loop ─────────────────────────────────────────────────────
//!
//!   emission → `parse_emission` → Call: the prose before the tag is
//!   user-facing text; the tag is consumed (it was never prose).
//!   Prose: unrecognized verbs, unclosed/over-long tags, missing or
//!   extra args — all plain text, never an error path that wedges the
//!   session. Budget: each ask runs at most `TOOL_BUDGET` executed
//!   calls; a further parsed call earns the `TOOL_BUDGET exhausted`
//!   typed bound and the loop ends. A `run` call additionally counts
//!   against `TOOL_RUN_MAX` — its bound earns `refused run-bound` +
//!   `TOOL_RUN exhausted` and the loop ends the same way. A call whose door leg refuses
//!   returns its typed refusal INTO the transcript — the spliced
//!   result reads `refused code=<n>` (or `refused absent`), never a
//!   fabricated success. The spliced turn is
//!   `t\n<canonical call>\n<result-or-refusal>` — bounded by
//!   construction (`2 + TOOL_CALL_MAX + 1 + TOOL_RESULT_MAX` ≤ the
//!   1024B prompt stage), so the tool turn can never exceed the wire
//!   bound. G.18 — one emission may carry a bounded RUN of tags
//!   (`MULTI_MAX`); the client walks them in order, threading every
//!   result into a single spliced turn (`t\n<call>\n<result>\n<call>
//!   \n<result>…`, the solo shape verbatim for one tag) bounded by
//!   `MULTI_CTX_MAX` accumulated result bytes — a sequence stop
//!   (`too many` / `bad tool at N` / `denied at N` / `ctx bound`)
//!   splices its own named row as the turn's last, never a silent
//!   drop (`ctx bound` keeps the triggering call's row as a bounded
//!   prefix first, so its `applied`/deny verdict still lands).

use crate::assist_contract::ASSIST_MAX_PROMPT_BYTES;

// ── Tag geometry ──────────────────────────────────────────────────

/// The tag's opening delimiter — `[[tool:` opens a call span.
pub const TOOL_TAG_OPEN: &[u8] = b"[[tool:";
/// The closing delimiter — `]]` ends the span.
pub const TOOL_TAG_CLOSE: &[u8] = b"]]";
/// The `]]`-search-window bound, measured from the inner start (one
/// byte past `[[tool:`): `find_tag` looks for the close inside
/// `text[inner_start..inner_start + TOOL_TAG_MAX]`, so `]]` must
/// START within this many bytes — an absent or distant close is
/// prose. The well-formed inner span therefore binds at
/// `TOOL_TAG_INNER_MAX` (94), and the maximal whole tag
/// (open..close inclusive) is `7 + 94 + 2 = 103` — TOOL_TAG_MAX is
/// the window, not the whole-tag length (m-G3-2).
pub const TOOL_TAG_MAX: usize = 96;
/// The inner-span bound the window semantics derive: `]]` at offset
/// `inner_start + TOOL_TAG_INNER_MAX` is the last start the
/// `windows(2)` search still reaches, so arg bytes past this never
/// parse — the gate refuses them typed rather than admitting a dead
/// input band (m-G3-2).
pub const TOOL_TAG_INNER_MAX: usize = TOOL_TAG_MAX - TOOL_TAG_CLOSE.len();

/// Per-ask executed-call bound — the ruling's named budget (2..=4).
pub const TOOL_BUDGET: u32 = 4;
/// Tool-result text bound — sized so the whole `t\n` turn fits the
/// prompt stage: `2 + TOOL_CALL_MAX + 1 + TOOL_RESULT_MAX` ≤
/// `ASSIST_MAX_PROMPT_BYTES` (995 ≤ 1024 — pinned by a conformance
/// leg, never a runtime clamp).
pub const TOOL_RESULT_MAX: usize = 896;
/// Canonical call-echo bound inside the `t\n` turn — equals
/// TOOL_TAG_MAX: the canonical form is never longer than the raw tag.
pub const TOOL_CALL_MAX: usize = TOOL_TAG_MAX;
/// The tool-turn role prefix — the u-record's first line, the same
/// `u\na\n` splice alphabet the engine's SPM path renders.
pub const TOOL_TURN_PREFIX: &[u8] = b"t\n";
/// Row bound on enumerated results (ls dirents, pm rows) — the
/// result byte bound binds first on realistic rows.
pub const TOOL_ROW_MAX: u32 = 16;
/// The closed verb alphabet — every permitted verb, in grammar
/// order. The G.15 wave appends the nine observation verbs,
/// G.19's `memsearch` joins them as the sixteenth, G.21's
/// `edit` is the seventeenth — the census's one GATED-mutation
/// member (the `run`/`confirm:` wrappers still carry the row-verb
/// mutations; `edit` parses as a `[[tool:edit|…]]` proposal and
/// rides the SAME confirm gate — never dispatched ungated) — and
/// G.22's `script` is the eighteenth: the bounded multi-line
/// shell program (`script|<lines>`) whose UNION mutation census
/// decides whether it rides the same gate (any statement in the
/// mutate/`>`/pm/`source` classes → gated) or runs ungated like
/// the read-only verbs. Neither gated member is a one-shot
/// dispatch arm — `run_line_gate`/`run_subst_verb_ok` exclude
/// both by name (the `lookup`/`mem` class). G.23's `history` is
/// the nineteenth: the session's own command-history recall — a
/// READ verb (the U28 ring's `N line` rows staged as tool output
/// through the client's own `exec_history` arm), never a mutation
/// (`history -c`-shaped args refuse `history: bad arg` typed).
/// G.24's `vars` is the twentieth: the session's own SHELL_VAR
/// table read (the U19 `NAME=VAL` rows staged through the client's
/// own `exec_vars` arm — whole-table/`|N`-bounded/`|NAME`-filtered
/// reads), never a mutation (`set`/`export`/`unset`/`NAME=VAL`
/// writes stay REPL-side; every arg outside the three shapes
/// refuses `vars: bad arg` typed). G.25's `sysinfo` is the
/// twenty-first: the read-only system-information pull — a
/// fixed-layout census block whose rows ride legs the caller
/// already owns (the RO telemetry page `create_new_vspace` maps
/// into EVERY domain's vspace — volatile reads, no syscall; the
/// pm LIST census — a spawned caller's open op (M-U2-3 fences
/// only RUN/KILL/BUDGET); the vfs/tmpfs LS drains; the registry
/// lookup census; the loop's own sid + the ASSIST session cap
/// const), so the verb needs NO client-side state — ungated on
/// every client, never a mutation (the verb takes NO args — every
/// `|`-rest refuses `sysinfo: bad arg` typed; the metrics no
/// existing leg exposes — free PMM frames, the live ASSIST
/// session census — print `na` rows, never invented).
/// refuses `vars: bad arg` typed). G.26's `search` is the
/// twenty-second: the tmpfs-content recall arm — literal substring
/// per line over `tmp:` files (the `grep`/`memsearch` window-scan
/// engine verbatim), a READ verb `exec` runs ungated like `grep`,
/// and a tool-tag verb with no dispatchable builtin (the
/// `lookup`/`mem`/`edit`/`script`/`vars` exclusion class in both
/// the `$(`-inner and depth-0 censuses). G.27's `diff` is the
/// twenty-third: the verify arm closing the `search`/`edit` loop —
/// a read-only line-diff of two `tmp:` files (`-`/`+`/`=` rows,
/// `no diff` the proven-equal empty read), same READ-verb posture
/// and the same exclusion class.
pub const TOOL_VERBS: [&str; 23] = [
    "ls", "cat", "lookup", "ps", "status", "write", "df", "find", "grep",
    "wc", "head", "tail", "stat", "file", "mem", "memsearch", "edit",
    "script", "history", "vars", "sysinfo", "search", "diff"
];
/// Refusal text prefix on a failed call — typed, never fabricated.
pub const TOOL_REFUSED_PREFIX: &[u8] = b"refused code=";
/// The absent-provider refusal text — a lookup miss is not a wire ERR.
pub const TOOL_REFUSED_ABSENT: &[u8] = b"refused absent";

// ── The `run`/`confirm` mutation arms (G.17) ────────────────────

/// The mutate family reachable through `[[tool:run <verb> <args>]]`
/// — each names a shell `cmd_*` verb verbatim and the confirmed line
/// rides the client's OWN dispatch (`u14_write_gate` +
/// `u14_parent_check` + the routed `D3_VFS_*` ops a typed command
/// takes — single mechanism, no parallel impl). `edit` is OUT (a
/// REPL, not a one-shot verb). U35's `tee` joins the family — it
/// writes the staged capture to a file, the mutation class wherever
/// the write class sits (`run` lines pipe into it; `[[tool:script]]`
/// rows gate on it). U38's `sed` leaves the family — the stream
/// editor is read-side now (stdout rows, no write-back), so it
/// rides the ReadOnly classification like `grep`/`diff`.
pub const TOOL_RUN_VERBS: [&str; 9] = [
    "write", "append", "rm", "cp", "mv", "mkdir", "touch", "rmdir",
    "tee",
];
/// Run proposals per turn — tighter than TOOL_BUDGET: every mutation
/// already carries its own confirm keystroke; the count caps the
/// proposals a scripted emitter re-emitting run tags could stack
/// into one turn. The bound is typed — `TOOL_RUN used=`/`bound=`
/// marks + the spliced `refused run-bound` + `TOOL_RUN exhausted`.
pub const TOOL_RUN_MAX: u32 = 2;
/// `run`'s inner prefix — `run <verb> <args>` carries a whole shell
/// line verbatim (the single-token rule can't describe `write`'s
/// free text or `sed`'s expr+path; the line borrows the emission).
pub const TOOL_RUN_PREFIX: &str = "run ";
/// `confirm:`'s inner prefix — `confirm:<line>` is the gate's
/// authenticated re-entry shape; inside a raw emission it refuses
/// `confirm-required` (never a silent mutation path).
pub const TOOL_CONFIRM_PREFIX: &str = "confirm:";
/// The run-line bound: `confirm:` + `line` must always fit the tag
/// window so the gate's re-entry re-parses by construction —
/// `TOOL_TAG_INNER_MAX - TOOL_CONFIRM_PREFIX.len()` (86). `run`'s
/// own inner bound is `TOOL_TAG_INNER_MAX - TOOL_RUN_PREFIX.len()`
/// (90); the last 4 bytes stay unreachable rather than admitting a
/// line whose confirm re-wrap could never parse.
pub const TOOL_RUN_LINE_MAX: usize =
    TOOL_TAG_INNER_MAX - TOOL_CONFIRM_PREFIX.len();
/// The run family's named refusal classes — spliced verbatim into
/// the t-record. `tool-unsupported`: a `run` verb outside the mutate
/// family (and outside the read alphabet — `run kill`, `run uptime`)
/// — the existing path's name for a verb the convention refuses.
pub const TOOL_REFUSED_UNSUPPORTED: &[u8] = b"refused tool-unsupported";
/// `confirm-required`: a `confirm:` tag in a raw emission (the wire
/// never authenticates) or a `run` on a client with no user-confirm
/// path — the assistant must print the proposed command for the
/// user to run instead.
pub const TOOL_REFUSED_CONFIRM_REQUIRED: &[u8] = b"refused confirm-required";
/// `confirm-denied`: the user's literal `n` (any non-`y` answer).
pub const TOOL_REFUSED_CONFIRM_DENIED: &[u8] = b"refused confirm-denied";
/// `run-bound`: the `TOOL_RUN_MAX` per-turn proposal bound.
pub const TOOL_REFUSED_RUN_BOUND: &[u8] = b"refused run-bound";
/// `dispatch`: the confirmed line ran the caller's own dispatch and
/// the verb refused typed (its `<verb>: <class>` line already
/// printed on the console) — or the line carried an exit-family
/// segment, which the gate never honors mid-tool.
pub const TOOL_REFUSED_DISPATCH: &[u8] = b"refused dispatch";
/// `run: verb not allowed`: a `;`/`&&`/`||` chain segment or `|`
/// stage whose head token is outside TOOL_RUN_VERBS ∪ TOOL_VERBS —
/// the whole-line gate that keeps the confirmed line inside the
/// alphabet `propose` displays (F-LLM-1-11).
pub const TOOL_REFUSED_RUN_VERB: &[u8] = b"refused run: verb not allowed";
/// The chain-grammar bounds the whole-line gate mirrors from the
/// caller's `dispatch_line`: ≤`TOOL_RUN_CHAIN_MAX` `;`/`&&`/`||`
/// segments and ≤`TOOL_RUN_STAGES_MAX` `|` stages per segment
/// (the run payload is a command list, never a script — control
/// keywords fail the verb census like any unlisted head).
pub const TOOL_RUN_CHAIN_MAX: usize = 8;
/// `|` stages inside one `;`/`&&`/`||` segment — the U21
/// `PIPE_SEGS_MAX` bound's value verbatim.
pub const TOOL_RUN_STAGES_MAX: usize = 8;

// ── The `edit` arm (G.21) ─────────────────────────────────────────

/// `edit`'s inner prefix — `edit|<path>|<op>|<args…>`: the pipe
/// shape `write|`/`memsearch|` pioneered, so op fields carry the
/// grammar's own separator semantics (a `|` inside a field makes
/// the span malformed — the separator is uniform across ops).
pub const TOOL_EDIT_PREFIX: &str = "edit|";
/// The edit spec's args bound — the WHOLE spec `edit|<rest>` is
/// what the gate's `confirm:` re-wrap carries, so `rest` binds at
/// `TOOL_RUN_LINE_MAX - TOOL_EDIT_PREFIX.len()` (81) and
/// `confirm:edit|<rest>` re-parses inside the tag window by
/// construction (the run-line bound's shape verbatim).
pub const TOOL_EDIT_ARG_MAX: usize =
    TOOL_RUN_LINE_MAX - TOOL_EDIT_PREFIX.len();
/// The edit op alphabet — the bounded one-shot line ops U20's
/// client-side `edit` (ed-subset) already owns: `append <text>`
/// appends a line at end (`arg` IS the text), `insert <n> <text>`
/// places a line at position `n` (old `n` shifts down), `replace
/// <n> <text>` rewrites line `n`, `delete <n>` drops it. Op
/// membership + per-op arity refuse typed at the pre-gate census;
/// the line#'s digit shape refuses `bad-line` there; the real
/// staged-length bound is the apply's own verdict (n-G3-2).
pub const TOOL_EDIT_OPS: [&str; 4] =
    ["append", "insert", "replace", "delete"];
/// The edit arm's named refusal classes — spliced verbatim into
/// the t-record: `bad-op` covers an op outside `TOOL_EDIT_OPS` and
/// the per-op field-count mismatch (a spec-level verdict — no run
/// slot spent, exactly like `tool-unsupported` on `run`); `ns`
/// names a spec path outside `tmp:` (R-U-4 — tmpfs writes only,
/// never `blk:`); `bad-line` is the line# verdict — non-digit,
/// `0`, or past the staged length.
pub const TOOL_REFUSED_BAD_OP: &[u8] = b"refused bad-op";
/// `bad-line` — the line# field's own verdict: not ASCII-decimal,
/// `0`, or past the file's real staged length (the exec arm owns
/// the real-length bound — the staging's line count).
pub const TOOL_REFUSED_BAD_LINE: &[u8] = b"refused bad-line";
/// `ns` — the spec's path outside `tmp:`: the R-U-4 boundary the
/// confirm gate's own exec enforces before any door resolve.
pub const TOOL_REFUSED_NS: &[u8] = b"refused ns";

// ── The `script` arm (G.22) ─────────────────────────────────────
//
// `script|<lines>` composes the caller's whole shell vocabulary
// into ONE call: a bounded multi-line shell program — `;`/`&&`/`||`
// chains, `NAME=VAL` assigns and `$`-reads, `|` stages,
// `if`/`for`/`while` constructs, `$(cmd)` captures, globs — where
// `<lines>` is real-newline-separated ROWS (each row a complete
// dispatch line — `;`-separated statements inside a row are the
// chain grammar the shared `dispatch_line` leg already owns, so a
// `for f in x; do y; done` construct works verbatim). Each row
// dispatches through the SAME leg `u26_run_file`/`cmd_*` take —
// never a second executor (the G.17 lesson: a parallel dispatch
// duplicates every bound).
//
// The gate discipline is the union rule: the script's mutation
// surface is the UNION of its statements — the census consult
// (`script_gate`) runs BEFORE row 1 dispatches (never lazily
// mid-script). Any statement in the mutate classes — a
// TOOL_RUN_VERBS head, a `>`/`>>` redirect, a `run`/`kill` pm
// mutation, or `source`/`.` (a sourced file's statements are
// beyond the consent display — the whole script gates) — puts
// the WHOLE call on the `ShellConfirmGate` `y/n` path; the
// consent shows the FULL script text (the `confirm:` re-wrap
// shape `run`/`edit` carry, verbatim by construction). Purely
// read-only scripts run ungated like the read-only verbs.

/// `script`'s inner prefix — `script|<lines>`: the pipe shape
/// `write|`/`memsearch|`/`edit|` pioneered, so the payload
/// carries spaces, `;` chains, and real newlines verbatim (a
/// one-token arg could never say `x=3; echo $x`).
pub const TOOL_SCRIPT_PREFIX: &str = "script|";
/// The payload byte bound — `confirm:script|<lines>` must
/// re-parse inside the tag window by construction, so `rest`
/// binds at `TOOL_RUN_LINE_MAX - TOOL_SCRIPT_PREFIX.len()` (79):
/// `8 + 7 + 79 = 94 = TOOL_TAG_INNER_MAX` exactly — the
/// `TOOL_EDIT_ARG_MAX` derivation verbatim. The census owns the
/// verdict (`refused script: bytes` typed BEFORE any gate
/// consult or dispatch — the gate never displays what it can't
/// re-wrap, and a payload past the bound refuses rather than
/// silently truncating — the a-shell-corr LINE_CAP class).
pub const SCRIPT_BYTES_MAX: usize =
    TOOL_RUN_LINE_MAX - TOOL_SCRIPT_PREFIX.len();
/// The decoded line bound — non-empty newline-separated rows a
/// script may carry (the `rc: line cap` class's member for the
/// wire-sized payload: `a\nb\n…` rows past it refuse
/// `refused script: lines` typed at the census, never a silent
/// skip). Per-statement bounds inside a row are the dispatch
/// legs' own — a `;`-chain's `CHAIN_MAX` and a pipe's
/// `PIPE_SEGS_MAX` refuse inline at exec.
pub const SCRIPT_LINES_MAX: usize = 8;
/// The script arm's named refusal classes — spliced verbatim
/// into the t-record, each a census verdict BEFORE the gate
/// (no run slot spent — the `bad-op`/`bad-line` layering):
/// `script: lines` / `script: bytes` are the decoded-shape
/// bounds; `script: nested-tool` names a statement carrying an
/// unquoted `[[tool:` — the wire alphabet is flat (the script
/// composes verbs, never tool-calls); `script: interactive` is
/// the U20 ban verbatim — `edit`/`ed`/`ask`/`tool`/`toolrep`/
/// `toolseq` heads are REPL-mode or nested tool turns that can
/// never answer their own prompt inside a script.
pub const TOOL_REFUSED_SCRIPT_LINES: &[u8] = b"refused script: lines";
pub const TOOL_REFUSED_SCRIPT_BYTES: &[u8] = b"refused script: bytes";
pub const TOOL_REFUSED_NESTED_TOOL: &[u8] = b"refused script: nested-tool";
pub const TOOL_REFUSED_INTERACTIVE: &[u8] = b"refused script: interactive";
/// The captured-output marker — the U25 output-cap shape's
/// member for the script capture: output over the staged bound
/// lands this row inline at the reply's tail (never silent).
pub const TOOL_SCRIPT_OUTPUT_CAP: &[u8] = b"script: output cap";

// ── The `history` recall arm (G.23) ─────────────────────────────
//
// `history[|<n>]` reads the client's own command-history ring —
// the U28 ring `cmd_history` prints `N line` rows for — staged as
// the tool's result output. A bare tag stages the WHOLE live
// ring (`u28_oldest()..=HISTORY_TOTAL` — absolute entry numbers,
// eviction-surviving); `|<n>` stages the LAST n entries bounded
// ≤ `TOOL_HISTORY_MAX` (the shell's `HISTORY_MAX` verbatim — a
// request for entries the ring could never hold refuses typed,
// never silently clamps). The arm is a READ — it rides the same
// ungated dispatch path the observation verbs take — but the
// ring is CLIENT-side state the shared layer can't name, so the
// exec goes through `ConfirmGate::exec_history` like `exec_script`
// (a console-less client owns no ring → `confirm-required`, the
// same honest no-path verdict). The `-c`-shaped ring-clear is a
// mutation the tool alphabet never mints: every arg outside the
// bare/`<n>` forms — a non-digit, `0`, over-cap count, a `-c` —
// refuses `history: bad arg` typed at the arg census BEFORE any
// gate consult or dispatch, never silent and never a proposal.

/// `history`'s inner prefix — `history|<n>`: the pipe shape its
/// sibling arms carry, so the tail count's digit grammar stays
/// the arg census's own verdict below the parse (a `history`
/// space-arg is malformed like every bare-arg verb's).
pub const TOOL_HISTORY_PREFIX: &str = "history|";
/// The `|<n>` bound — the shell's `HISTORY_MAX` verbatim (the
/// ring cap the request can never exceed).
pub const TOOL_HISTORY_MAX: u64 = 32;
/// The arm's named refusal — an arg outside the bare/`<n>` forms:
/// empty, non-digit, `0`, or past the ring cap; the `-c`-shaped
/// mutation byte lands here too (ring-clearing stays shell-side,
/// never a tool arm).
pub const TOOL_REFUSED_HISTORY_ARG: &[u8] = b"refused history: bad arg";

/// `history|<n>`'s arg census — ASCII-decimal in
/// `1..=TOOL_HISTORY_MAX` → `Some(n)`; anything else → `None`
/// (the `history: bad arg` verdict). `parse_u64`'s digit grammar
/// verbatim — the census owns every arg verdict BELOW the parse
/// (n-G3-2 layering: the grammar carries the shape, the census
/// the value).
pub fn history_arg(arg: &str) -> Option<u64> {
    match parse_u64(arg) {
        Some(n) if n >= 1 && n <= TOOL_HISTORY_MAX => Some(n),
        _ => None,
    }
}

// ── The `vars` recall arm (G.24) ──────────────────────────────────
//
// `vars` reads the session's OWN SHELL_VAR table — the U19
// machinery's live `NAME=VAL` rows (`export`/`set`/`env`/`unset`,
// `$NAME`/`${NAME}`/`$?`/`$$` state). A READ arm like `history`'s:
// the table is CLIENT-side state the shared door layer can't name,
// so exec rides `ConfirmGate::exec_vars` — a console-less client
// owns no table the verb could read → `confirm-required`, the same
// honest no-path verdict. The writers (`set`/`export`/`unset`/
// `NAME=VAL`, `history -c`'s sibling mutations) never mint through
// the tool alphabet: every arg outside the bare/`<n>`/`<name>`
// forms refuses `vars: bad arg` typed at the arg census BEFORE any
// gate consult or dispatch, never silent and never a proposal.

/// `vars`'s inner prefix — `vars|<sel>`: the pipe shape its
/// sibling arms carry, so the selection's grammar stays the arg
/// census's own verdict below the parse (a `vars` space-arg is
/// malformed like every bare-arg verb's).
pub const TOOL_VARS_PREFIX: &str = "vars|";
/// The `|<n>` bound — the shell's `SHELL_VARS_MAX` verbatim (the
/// table cap the request can never exceed).
pub const TOOL_VARS_MAX: u64 = 16;
/// The `|<name>` bound — `SHELL_VAR_NAME_MAX` verbatim (a name the
/// table could never store is a bad arg, not an empty read).
pub const TOOL_VARS_NAME_MAX: usize = 24;
/// The arm's named refusal — an arg outside the bare/`<n>`/`<name>`
/// forms: empty, `0`, over-cap, non-name, or a name past the
/// table's own bound; the `-`-flag shapes land here too (the
/// var-table's writes stay shell-side, never a tool arm).
pub const TOOL_REFUSED_VARS_ARG: &[u8] = b"refused vars: bad arg";

/// The `vars|…` selection the arg census admits — `|<n>` bounds
/// the FIRST n live entries (insertion order, the dense prefix
/// `u19_list` walks) and `|<name>` filters to the single var by
/// name (a miss stages the typed empty read — zero rows, never a
/// refusal).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VarsSel<'a> {
    /// `|<n>` — the first n live `NAME=VAL` rows.
    Count(u64),
    /// `|<name>` — the single var by name.
    Name(&'a str),
}

/// `vars|<sel>`'s arg census — ASCII-decimal in
/// `1..=TOOL_VARS_MAX` → `Count(n)`; the u19 name grammar verbatim
/// (`[A-Za-z_][A-Za-z0-9_]*`, ≤ `TOOL_VARS_NAME_MAX`) → `Name`;
/// anything else → `None` (the `vars: bad arg` verdict). Digit
/// forms judge first (a `<name>` can never start a digit — the
/// grammars are disjoint by construction), then the name alphabet
/// — the census owns every arg verdict BELOW the parse (n-G3-2
/// layering: the grammar carries the shape, the census the value).
pub fn vars_arg(arg: &str) -> Option<VarsSel<'_>> {
    if let Some(n) = parse_u64(arg) {
        return if n >= 1 && n <= TOOL_VARS_MAX {
            Some(VarsSel::Count(n))
        } else {
            None
        };
    }
    let b = arg.as_bytes();
    if !b.is_empty()
        && arg.len() <= TOOL_VARS_NAME_MAX
        && (b[0].is_ascii_alphabetic() || b[0] == b'_')
        && b[1..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_')
    {
        Some(VarsSel::Name(arg))
    } else {
        None
    }
}

// ── The `sysinfo` census arm (G.25) ───────────────────────────────
//
// `sysinfo` stages a fixed-layout system-information block the
// model can consume mid-turn: every row rides an EXISTING leg the
// caller already owns — the RO telemetry page `create_new_vspace`
// installs in every domain's vspace (ticks/context-switches/
// syscalls/page-faults/online-CPUs — volatile reads, no syscall,
// no door), the pm LIST census (the spawned callers' open op —
// M-U2-3 fences only RUN/KILL/BUDGET), the vfs/tmpfs LS drains
// (the coarse memory watermark — file/byte counts over the arena
// caps), the registry lookup census (which well-known service
// names resolve), and the loop's own sid plus the ASSIST session
// cap const. The verb takes NO args — a `|`-rest parses (the
// sibling arms' shape) so the arg census can refuse it typed
// (`sysinfo: bad arg`); the space form stays prose like every
// bare-arg verb's. Metrics the work order names but no existing
// leg exposes — free PMM frames (R-U-6: the untyped watermark has
// no init-readable surface), the live ASSIST session census (no
// stats op on the frozen wire) — land on the `na` row: the honest
// bound named, never invented. A door that can't bind prints its
// row `=na` rather than dropping it — fixed layout means fixed.

/// `sysinfo`'s inner prefix — `sysinfo|<rest>`: the pipe shape
/// parses like its siblings so every `Some` rest can refuse the
/// same typed verdict at the census below the parse (n-G3-2).
pub const TOOL_SYSINFO_PREFIX: &str = "sysinfo|";
/// The arm's named refusal — `sysinfo` takes no args, so every
/// `|`-rest at all (`sysinfo|x`, `sysinfo|`) refuses identically.
pub const TOOL_REFUSED_SYSINFO_ARG: &[u8] = b"refused sysinfo: bad arg";
/// The fixed data-row census — the block's row count is a layout
/// constant printed verbatim as the `sysinfo_rows=` trailer (the
/// `sysinfo v1` header and the trailer itself carry no data —
/// they sit outside the count).
pub const TOOL_SYSINFO_ROWS: u64 = 8;
/// One row's byte bound — the longest renderable row (the
/// telemetry counter triple at full u64 width) fits inside; the
/// whole block sits far under `TOOL_RESULT_MAX`.
pub const TOOL_SYSINFO_LINE_MAX: usize = 80;
/// The RO telemetry page's user VA — the kernel's
/// `TELEMETRY_USER_VA` (`crate::loader`) verbatim; the
/// PRESENT|USER|NO_EXECUTE mapping lands in every domain's vspace
/// at `create_new_vspace`, so a spawned caller reads the literal
/// VA like init's own telemetry legs do.
pub const TOOL_SYSINFO_TELEM_VA: u64 = 0x7FFF_FF00_0000;
/// The well-known service names the `svc` row probes through the
/// registry — the fixed probe list (the row reports how many of
/// the six resolve live).
pub const TOOL_SYSINFO_SVC: [&str; 6] =
    ["pm", "tmpfs", "vfs", "blk", "console", "assistant"];

// ── The `search` recall arm (G.26) ──────────────────────────────
//
// `search|<scope>|<needle>` — read-only text search over tmpfs
// FILES' CONTENT (the gap between `cat`'s one-file window and
// `memsearch`'s `assist_mem_*`-only namespace): `tmp:<name>` scans
// the one file's leading TOOL_WIN_MAX window; bare `tmp:` walks the
// provider's own dirent census bounded at `SEARCH_MAX_FILES`. Rows
// print `tmp:<name>:<line>:<leading ≤SEARCH_LINE_MAX bytes>` — the
// grep row shape with the routable `tmp:` name; suppressed matches
// count `+N more`, an unprobed tail is `+? more` can't-know, `no
// match` is the explicit empty row. The match is literal substring
// only — the `grep`/`memsearch` `windows(pat.len()).any(..)`
// substrate verbatim (a `*?[` glob byte refuses `refused
// bad-pattern` like memsearch, never a regex); the layer split
// stays n-G3-2's: grammar owns the two-field shape, exec owns
// every verdict on the values.
/// `search`'s inner prefix — `search|<scope>|<needle>` rides the
/// pipe shape `write|`/`memsearch|`/`vars|` carry so the needle
/// holds spaces verbatim (a one-token arg could never say
/// `likes pie`). The FIRST `|` splits scope from needle.
pub const TOOL_SEARCH_PREFIX: &str = "search|";
/// The needle bound — the `memsearch` pattern cap verbatim (`48`,
/// derived not duplicated): `search|` + `tmp:` + a maximal 32B
/// name + `|` + 48 stays inside `TOOL_TAG_INNER_MAX` by
/// construction. The exec layer owns every verdict on the value
/// (empty / over-long / glob byte / non-printable — n-G3-2).
pub const SEARCH_PATTERN_MAX: usize = MEMSEARCH_PATTERN_MAX;
/// The file bound on the `tmp:` walk — tmpfs's own dirent cap
/// verbatim (the `slots=F/8` geometry `df` prints): the namespace
/// can never deliver more, so the bound is the provider's own.
pub const SEARCH_MAX_FILES: usize = 8;
/// The match bound — staged `tmp:<name>:<line>:<text>` rows cap at
/// the row bound the listing arms already carry (`TOOL_ROW_MAX`
/// verbatim — the `starts` reclaim table's own width); a suppressed
/// match counts `+N more`.
pub const SEARCH_MAX_MATCHES: u32 = TOOL_ROW_MAX;
/// The rendered line-prefix bound per hit — a matching line renders
/// its leading ≤48 bytes (`MEMSEARCH_LINE_MAX` verbatim): the row
/// names WHERE to `cat`/`grep`, never carries the file.
pub const SEARCH_LINE_MAX: usize = MEMSEARCH_LINE_MAX;
/// The result-text bound on the hit listing — four maximal rows
/// (`tmp:` + ≤32B name + `:` + ≤4-digit line + `:` + ≤
/// `SEARCH_LINE_MAX` + `\n` ≈ 87B each) plus the bound markers fit
/// inside it, and it stays under `TOOL_RESULT_MAX` so the splice's
/// own bound is the looser surface.
pub const SEARCH_RESULT_MAX: usize = 384;
/// The explicit empty-result row — `no match`, never silence (the
/// `no-match`/`no memory match` idiom's member for this arm).
pub const TOOL_SEARCH_NONE: &[u8] = b"no match\n";

// ── The `diff` verify arm (G.27) ────────────────────────────────
//
// `diff|<a-scope>|<b-scope>` — a read-only line-diff of two tmpfs
// files: the `search`/`edit` loop's close — the model writes or
// edits a file, then diffs it against the expected side mid-turn.
// Rows print `- <line>` / `+ <line>` for one-side-only lines and
// `= <line>` for matched context, bounded under the recall arm's
// own budgets (`SEARCH_RESULT_MAX` bytes, `TOOL_ROW_MAX` rows,
// `SEARCH_LINE_MAX` per rendered line); `+N more` counts the
// suppressed tail and `+? more` names a genuinely unprobed one —
// each side stages only its leading `TOOL_WIN_MAX` window, so a
// file outgrowing the window diffs on the probed head and marks
// the rest can't-know. `no diff` is the explicit proven-equal
// empty read (the `no match` idiom's member here), never a
// refusal; a missing file is the search miss convention verbatim
// (`refused absent` / `refused code=<n>` — the door's own codes).
// The matcher is the shell `cmd_diff`'s bounded greedy resync
// verbatim — equal-line advance, else the smallest
// `(di+dj) ≤ 2*DIFF_SYNC_MAX` equal-rows pair resyncs, stalemate
// drains both remainders as the closing hunk. The shell's arm is
// console-coupled (SORT_LINES/SORT_LENS statics + the u17 epoch
// arms), so no shared callable fn exists — the SAME bounded
// semantics are re-implemented inside the exec, never a divergent
// second algorithm (this doc names which). `tmp:<name>` is the
// only scope shape — the `edit` R-U-4 boundary verbatim: a scope
// outside `tmp:` refuses `refused ns` and an empty scope field
// (or `tmp:` carrying no name) refuses `refused bad-scope` — both
// typed at the scope census BEFORE any probe (n-G3-2 layering:
// grammar owns the two-field shape, exec owns every value
// verdict).
/// `diff`'s inner prefix — `diff|<a-scope>|<b-scope>` rides the
/// pipe shape `write|`/`search|` carry: the FIRST `|` splits the
/// a-side from the b-side verbatim. A missing second `|` or an
/// empty operand-list is prose (the grammar's own shape); empty
/// scope FIELDS parse to the call so the scope census can type
/// `refused bad-scope` — the exec layer owns the value verdict.
pub const TOOL_DIFF_PREFIX: &str = "diff|";
/// The staged-line bound per side — `cmd_diff`'s `DIFF_MAX_LINES`
/// verbatim (the window's line table can't exceed it; a side past
/// it marks its unexamined tail can't-know).
pub const DIFF_LINES_MAX: usize = 256;
/// The resync bound — `cmd_diff`'s `DIFF_SYNC_MAX` verbatim: the
/// smallest `(di+dj) ≤ 2*`16 equal-rows pair resyncs a mismatch,
/// else both remainders drain as the closing hunk.
pub const DIFF_SYNC_MAX: usize = 16;
/// The proven-equal row — the explicit empty read, never a refusal
/// (the `no match`/`no memory match` idiom's member for this arm).
/// Emitted only when both windows staged whole AND zero hunks — a
/// can't-know tail never mints the equal claim.
pub const TOOL_DIFF_NONE: &[u8] = b"no diff\n";
/// The scope census's empty-scope refusal — `diff||…`, `diff|…|`,
/// and `tmp:` carrying no name are scopes that name no file
/// (typed at exec BEFORE any door resolves — n-G3-2).
pub const TOOL_REFUSED_BAD_SCOPE: &[u8] = b"refused bad-scope";

// ── The multi-call sequence (G.18) ────────────────────────────────

/// Calls a single emission may carry — the bounded RUN of
/// `[[tool:..]]` tags the client walks in order (sequential-only:
/// parallel or batched tool calls are out of scope, not serialized
/// pretending to be parallel — the documented bound). Each tag
/// parses through the same grammar verbatim and mutating calls pass
/// the same gate; a tag past this bound stops the run with the
/// typed `multi: too many` refusal — surfaced to the model so it
/// re-plans, never a silent drop.
pub const MULTI_MAX: usize = 4;
/// Accumulated result bytes inside one turn's spliced context —
/// the threading bound. A solo call's own result keeps
/// `TOOL_RESULT_MAX` verbatim; from the SECOND call on, the running
/// sum of result bytes must stay under `MULTI_CTX_MAX` — over, the
/// run stops with the typed `multi: ctx bound` refusal (the
/// truncation is a refusal, never silent — the triggering call's
/// row still lands as a bounded prefix first, g18-r1-corr). The
/// worst assembled turn binds AT the 1024B stage exactly (zero
/// slack — the honest accounting counts call 1's exempt result:
/// `t\n` + `MULTI_MAX`·(`TOOL_CALL_MAX` + `\n`) + joins +
/// `TOOL_RESULT_MAX + MULTI_CTX_MAX` + the longest refusal row
/// = 1830 ≥ 1024, min = the stage) — pinned by a conformance leg,
/// never a runtime clamp.
pub const MULTI_CTX_MAX: usize = 512;
/// The sequence's named refusal rows — each splices as the run's
/// LAST row (the call it names never executes). `too many`: a tag
/// found past `MULTI_MAX`.
pub const TOOL_REFUSED_MULTI_TOO_MANY: &[u8] = b"refused multi: too many";
/// `bad tool at `: a `[[tool:` opener mid-sequence that the grammar
/// refuses (unclosed inside the tag window, or an inner that never
/// parses) — the row's digit names the 1-based position where the
/// run stopped.
pub const TOOL_REFUSED_MULTI_BAD: &[u8] = b"refused multi: bad tool at ";
/// `denied at `: the confirm gate's `n` answer stopped the run —
/// the denied call's own `refused confirm-denied` row stays
/// verbatim, and this row names the 1-based position the sequence
/// ended on.
pub const TOOL_REFUSED_MULTI_DENIED: &[u8] = b"refused multi: denied at ";
/// `ctx bound`: appending the next result would push the running
/// result-byte sum over `MULTI_CTX_MAX`. The triggering call's row
/// still lands — as a bounded `\n<call>\n<result[..keep]>` prefix
/// up to the budget left, so an `applied`/denied verdict reaches
/// the model and the truncation is self-describing via this stop
/// row (g18-r1-corr).
pub const TOOL_REFUSED_MULTI_CTX: &[u8] = b"refused multi: ctx bound";

// ── The write arm's named bounds (G.12) ───────────────────────────

/// The write arm's namespace — the literal name prefix the verb may
/// ever touch (the "assist memory" class on the caller's tmpfs).
pub const TOOL_WRITE_PREFIX: &str = "assist_mem_";
/// Slug grammar bound — `assist_mem_<slug>`, slug ∈ [a-z0-9_]{1,16}.
pub const TOOL_WRITE_SLUG_MAX: usize = 16;
/// Per-call text bound — declared under `TOOL_RESULT_MAX` so even a
/// maximal write's result can never crowd the stage. The wire's own
/// tag window (`TOOL_TAG_INNER_MAX`) binds far earlier in practice —
/// the exec check is simply the layer that owns the bound (n-G3-2).
pub const TOOL_WRITE_TEXT_MAX: usize = 768;
/// The dedicated namespace bound: `assist_mem_*` files count ≤ 2 of
/// tmpfs's 8 — transcripts take ≤ 4, memory ≤ 2, and ≥ 2 slots stay
/// headroom for everything else (the M-G3-1 invariant generalized:
/// the assistant never starves tmpfs). A re-write of an existing
/// `assist_mem_<slug>` overwrites its own slot — never a new file.
pub const MEM_FILES_MAX: u64 = 2;
/// The write arm's named refusal classes — spliced verbatim into the
/// t-record: a foreign/path/`..`/transcript name, an over-bound text,
/// and the namespace bound itself.
pub const TOOL_REFUSED_BAD_NAME: &[u8] = b"refused bad-name";
pub const TOOL_REFUSED_TOO_LARGE: &[u8] = b"refused too-large";
pub const TOOL_REFUSED_MEM_BOUND: &[u8] = b"refused mem-bound";

// ── The `memsearch` recall arm (G.19) ─────────────────────────────
/// `memsearch`'s inner prefix — `memsearch|<pattern>`: the
/// pipe-separated shape `write|` pioneered, so the pattern may
/// carry spaces verbatim (a one-token arg could never say
/// `likes pie`).
pub const TOOL_MEMSEARCH_PREFIX: &str = "memsearch|";
/// The pattern bound — the literal substring binds ≤48B, well
/// inside the tag window (`memsearch|` + 48 ≤ TOOL_TAG_INNER_MAX
/// by construction). The exec layer owns every verdict on the
/// value — empty, over-long, glob byte, non-printable (n-G3-2).
pub const MEMSEARCH_PATTERN_MAX: usize = 48;
/// The result-text bound on the hit listing — two maximal hit
/// rows (`<name>` ≤ 32B + `:` + ≤`MEMSEARCH_LINE_MAX` + `\n` = 82B
/// each) plus the can't-know tail fit inside it, and it stays
/// under `TOOL_RESULT_MAX` so the splice's own bound is the
/// looser surface.
pub const MEMSEARCH_RESULT_MAX: usize = 192;
/// The rendered line-prefix bound per content hit — a matching
/// line renders its leading ≤48B; the row names WHERE to
/// `cat`/`grep`, never carries the file.
pub const MEMSEARCH_LINE_MAX: usize = 48;
/// The glob alphabet — `*?[` are U.27's own expansion surface,
/// never literal-substring bytes; a pattern carrying one refuses
/// `TOOL_REFUSED_BAD_PATTERN` typed.
pub const MEMSEARCH_GLOB_BYTES: &[u8] = b"*?[";
/// The arm's named refusal — an empty, over-long, glob-carrying,
/// or non-printable-ASCII pattern.
pub const TOOL_REFUSED_BAD_PATTERN: &[u8] = b"refused bad-pattern";
/// The explicit empty-result row — never silence (the `no-match`/
/// `no-mem` idiom's own member for this arm).
pub const TOOL_MEMSEARCH_NONE: &[u8] = b"no memory match\n";

// ── Parsed call ───────────────────────────────────────────────────

/// Provider selection for `ls` — bare lists both namespaces.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NsSel {
    Both,
    Tmpfs,
    Vfs,
}

/// A parsed tool call — args borrow the emission text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToolCall<'a> {
    /// `[[tool:ls[ tmp:|blk:]]]` — D3_VFS_LS on the selected provider(s).
    Ls(NsSel),
    /// `[[tool:cat <ns:name>]]` — D3_VFS_OPEN + read pull.
    Cat(&'a str),
    /// `[[tool:lookup <name>]]` — registry OP_LOOKUP probe.
    Lookup(&'a str),
    /// `[[tool:ps]]` — SPAWN_OP_LIST pull.
    Ps,
    /// `[[tool:status <pid>]]` — SPAWN_OP_STATUS on one pid.
    Status(u64),
    /// `[[tool:write|<name>|<text>]]` — the one write arm (G.12):
    /// D3_VFS_CREATE + D3_VFS_WRITE on the caller's own tmpfs door,
    /// bounded to `assist_mem_<slug>` by `mem_name_ok`. Both fields
    /// borrow the emission verbatim; every refused class is typed
    /// text the splice carries, never fabricated success.
    Write { name: &'a str, text: &'a str },
    /// `[[tool:df[ tmp:|blk:]]]` — usage summary per provider's own
    /// LS drain (G.15 read arm).
    Df(NsSel),
    /// `[[tool:find [ns:]<substr>]]` — literal substring over dirent
    /// names; `tmp:`/`blk:` restrict like `ls`'s selector.
    Find { sel: NsSel, pat: &'a str },
    /// `[[tool:grep <pat>:<ns:name>]]` — literal substring per line
    /// over the leading read window.
    Grep { pat: &'a str, path: &'a str },
    /// `[[tool:wc <ns:name>]]` — `<lines> <words> <bytes>`.
    Wc(&'a str),
    /// `[[tool:head <ns:name>]]` — first ≤10 lines of the leading
    /// window.
    Head(&'a str),
    /// `[[tool:tail <ns:name>]]` — last ≤10 lines of the trailing
    /// window.
    Tail(&'a str),
    /// `[[tool:stat <ns:name>]]` — D3_VFS_STAT's (len,type) row.
    Stat(&'a str),
    /// `[[tool:file <ns:name>]]` — ≤64B sample → empty|ASCII|data.
    File(&'a str),
    /// `[[tool:mem]]` — the `assist_mem_*` census (name+len rows).
    Mem,
    /// `[[tool:memsearch|<pattern>]]` — the G.19 recall arm:
    /// literal ASCII substring over the `assist_mem_*` tmpfs
    /// namespace — file names AND content lines (the [memory]
    /// block's budget-evicted rows pull back on demand). Read-only
    /// — the exec layer runs it ungated like `ls`/`grep`; every
    /// pattern bound refuses `refused bad-pattern` typed.
    MemSearch { pat: &'a str },
    /// `[[tool:run <verb> <args>]]` — the G.17 mutation proposal:
    /// `line` borrows the whole `verb args` span verbatim. It NEVER
    /// executes off the emission — the client's confirm gate is the
    /// only leg that reaches the caller's dispatch.
    Run { line: &'a str },
    /// `[[tool:confirm:<verb> <args>]]` — the gate's authenticated
    /// re-entry shape. Parsed off a raw emission it refuses
    /// `confirm-required` — the parser knows the shape but the wire
    /// never authenticates it.
    Confirm { line: &'a str },
    /// `[[tool:edit|<path>|<op>|<args…>]]` — the G.21 file-edit
    /// proposal: a `tmp:`-namespaced one-shot line edit, fields
    /// parsed into `EditSpec`. It NEVER executes off the emission
    /// — the same `ConfirmGate` `run` rides owns the apply.
    Edit(EditSpec<'a>),
    /// `[[tool:script|<lines>]]` — the G.22 script-compose arm:
    /// `lines` borrows the whole payload verbatim — a bounded
    /// multi-line shell program (real-newline rows whose `;`/`&&`/
    /// `||`/`|`/`$(…)`/construct interiors ride the shared
    /// `dispatch_line` leg's own grammar). It NEVER executes off
    /// the emission — the union census (`script_gate`) decides
    /// BEFORE row 1 whether the whole call rides the
    /// `ConfirmGate` `y/n` path (any mutating statement) or runs
    /// ungated (a read-only union).
    Script { lines: &'a str },
    /// `[[tool:history[|<n>]]]` — the G.23 recall arm: the
    /// client's own command-history ring staged as `N line` rows
    /// (`u28`'s own output shape — absolute entry numbers, the
    /// oldest evicted). `arg` is the `|`-rest verbatim: `None`
    /// stages the whole live ring, `Some(<n>)` the LAST n entries
    /// bounded ≤ `TOOL_HISTORY_MAX`; every other arg refuses
    /// `history: bad arg` typed at the census below the parse —
    /// the `-c`-shaped ring-clear is a mutation the tool alphabet
    /// never mints. A READ verb — `ConfirmGate::exec_history`
    /// runs it ungated like the observation arms (the ring is
    /// client-side state the shared layer can't name).
    History { arg: Option<&'a str> },
    /// `[[tool:vars[|<sel>]]]` — the G.24 session-state arm: the
    /// client's own SHELL_VAR table staged as `NAME=VAL` rows
    /// (`u19_list`'s own output shape — insertion order, the dense
    /// prefix). `arg` is the `|`-rest verbatim: `None` stages the
    /// whole live table, `Some(<n>)` the FIRST n entries bounded
    /// ≤ `TOOL_VARS_MAX`, `Some(<name>)` the single var by name;
    /// every other arg refuses `vars: bad arg` typed at the census
    /// below the parse — the table's writers stay REPL-side, the
    /// tool alphabet never mints them. A READ verb —
    /// `ConfirmGate::exec_vars` runs it ungated like `exec_history`
    /// (the var table is client-side state the shared layer can't
    /// name).
    Vars { arg: Option<&'a str> },
    /// `[[tool:sysinfo]]` — the G.25 census arm: the fixed-layout
    /// system-information block staged from legs the caller already
    /// owns (the RO telemetry page, the pm LIST census, the
    /// vfs/tmpfs LS drains, the registry lookup census, the loop's
    /// own sid) — NO client-side state, so the shared exec path
    /// runs it on every client ungated. `arg` is the `|`-rest
    /// verbatim: `None` is the only live form (the verb takes no
    /// args); every `Some` refuses `sysinfo: bad arg` typed at the
    /// census below the parse. A READ verb — never behind
    /// `ShellConfirmGate`.
    SysInfo { arg: Option<&'a str> },
    /// `[[tool:search|<scope>|<needle>]]` — the G.26 tmpfs-content
    /// recall arm: literal substring per line over `tmp:<name>` or
    /// the bounded `tmp:` dirent walk (the `grep`/`memsearch`
    /// window engine verbatim — never a second matcher). `scope`
    /// borrows the first `|` field verbatim, `pat` the rest
    /// (spaces carried); a READ verb — `exec` runs it ungated
    /// like `grep`, and every scope/pattern verdict lands there
    /// typed (`refused ns` / `refused bad-pattern`).
    Search { scope: &'a str, pat: &'a str },
    /// `[[tool:diff|<a-scope>|<b-scope>]]` — the G.27 verify arm:
    /// a read-only line-diff of two `tmp:` files (the `search`/
    /// `edit` loop's close). `a`/`b` borrow the two `|` fields
    /// verbatim — empty fields parse to the call so the scope
    /// census types `refused bad-scope` (n-G3-2 — grammar owns
    /// shape, exec owns values). A READ verb — `exec` runs it
    /// ungated like `search`, every scope verdict typed there
    /// (`refused ns` / `refused bad-scope` before any probe).
    Diff { a: &'a str, b: &'a str },
}

/// The `edit` op's parsed spec — every field borrows the emission
/// verbatim. `path` is the `tmp:`-namespaced name (the exec's `ns`
/// refusal owns any non-tmpfs reach — R-U-4); `op` ∈
/// `TOOL_EDIT_OPS`; `arg` is the op's first field (`append`'s
/// text, the line# for the rest); `text` is the line text only
/// `insert`/`replace` carry (the spec's 4th field).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EditSpec<'a> {
    /// The `tmp:`-prefixed tmpfs name the apply stages.
    pub path: &'a str,
    /// The op token — `append`/`insert`/`replace`/`delete`.
    pub op: &'a str,
    /// Field 3 — `append`'s text, or the 1-based line number.
    pub arg: &'a str,
    /// Field 4 — `insert`/`replace`'s line text (`None` for
    /// `append`/`delete`, which take exactly three fields).
    pub text: Option<&'a str>,
}

/// The parse verdict — a call, or plain prose (no tag, malformed,
/// or a verb outside the closed alphabet — all inert text).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToolParse<'a> {
    Call(ToolCall<'a>),
    Prose,
}

/// One ASCII-decimal u64 (pid-shaped) — empty/non-numeric → None.
fn parse_u64(arg: &str) -> Option<u64> {
    if arg.is_empty() || arg.len() > 20 {
        return None;
    }
    let mut v = 0u64;
    for &b in arg.as_bytes() {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    Some(v)
}

/// Split `verb` / first-space-separated `arg`; a second space in the
/// arg makes the tag malformed (single-token rule).
fn split_verb_arg(inner: &str) -> Option<(&str, Option<&str>)> {
    match inner.find(' ') {
        None => Some((inner, None)),
        Some(i) => {
            let (v, rest) = inner.split_at(i);
            let arg = &rest[1..];
            if arg.is_empty() || arg.contains(' ') {
                return None;
            }
            Some((v, Some(arg)))
        }
    }
}

/// Locate the first `[[tool: .. ]]` span: `Some((open, past_close))`,
/// `None` when the text carries no tag — or none closed inside the
/// bound (the unclosed span is prose, first-tag-wins).
fn find_tag(text: &[u8]) -> Option<(usize, usize)> {
    let open = text
        .windows(TOOL_TAG_OPEN.len())
        .position(|w| w == TOOL_TAG_OPEN)?;
    let inner_start = open + TOOL_TAG_OPEN.len();
    // `]]` must land inside TOOL_TAG_MAX of the open — an absent or
    // distant close is prose.
    let window_end = (inner_start + TOOL_TAG_MAX).min(text.len());
    let close = text[inner_start..window_end]
        .windows(TOOL_TAG_CLOSE.len())
        .position(|w| w == TOOL_TAG_CLOSE)?;
    Some((open, inner_start + close + TOOL_TAG_CLOSE.len()))
}

/// Parse one inner span into the closed call alphabet.
fn parse_inner(inner: &[u8]) -> ToolParse<'_> {
    let Ok(inner) = core::str::from_utf8(inner) else {
        return ToolParse::Prose;
    };
    // The write arm parses before the single-token rule: its
    // pipe-separated fields let `<text>` carry spaces verbatim. The
    // grammar owns only the shape (`write|<name>|<text>` — a missing
    // separator or empty name is prose); the name grammar, byte and
    // file-count bounds refuse typed at exec (n-G3-2 — each bound
    // refuses at the layer that owns it).
    // The G.17 arms parse before the single-token rule like
    // `write|`: `run`'s rest is a whole shell line (spaces live
    // inside `write`'s text and `sed`'s expr+path) and `confirm:`'s
    // rest is the same line back — the gate's authenticated
    // re-entry shape. `run`'s line binds at `TOOL_RUN_LINE_MAX` so
    // its `confirm:` re-wrap always fits the tag window. Neither
    // arm executes off the emission — the gate is the only leg
    // that reaches the caller's dispatch (n-G3-2 stays: the grammar
    // owns the shape, exec owns the verdicts).
    if let Some(rest) = inner.strip_prefix(TOOL_RUN_PREFIX) {
        return if rest.is_empty() || rest.len() > TOOL_RUN_LINE_MAX {
            ToolParse::Prose
        } else {
            ToolParse::Call(ToolCall::Run { line: rest })
        };
    }
    if let Some(rest) = inner.strip_prefix(TOOL_CONFIRM_PREFIX) {
        return if rest.is_empty() {
            ToolParse::Prose
        } else {
            ToolParse::Call(ToolCall::Confirm { line: rest })
        };
    }
    if let Some(rest) = inner.strip_prefix("write|") {
        return match rest.split_once('|') {
            Some((name, text)) if !name.is_empty() => {
                ToolParse::Call(ToolCall::Write { name, text })
            }
            _ => ToolParse::Prose,
        };
    }
    // The G.19 recall arm parses before the single-token rule like
    // `write|`: `memsearch|<pattern>`'s pipe shape lets the pattern
    // carry spaces verbatim, and every pattern bound (empty,
    // over-long, glob byte, non-printable) refuses typed at exec —
    // the grammar owns only the shape (n-G3-2, same layering).
    if let Some(rest) = inner.strip_prefix(TOOL_MEMSEARCH_PREFIX) {
        return ToolParse::Call(ToolCall::MemSearch { pat: rest });
    }
    // The G.21 edit arm parses before the single-token rule like
    // `write|`/`memsearch|`: `edit|<path>|<op>|<args…>` is exactly
    // three or four `|`-separated fields — `path`, `op`, `arg`,
    // and `insert`/`replace`'s `text` (a 5th field or an empty
    // path/op is malformed — prose, not a call). The whole spec
    // binds at `TOOL_EDIT_ARG_MAX` so `confirm:edit|…` re-parses
    // by construction. Op membership, arity, and every line#/ns
    // verdict refuse typed at the census + exec layers — the
    // grammar owns only the shape (n-G3-2); the proposal NEVER
    // executes off the emission.
    if let Some(rest) = inner.strip_prefix(TOOL_EDIT_PREFIX) {
        if rest.is_empty() || rest.len() > TOOL_EDIT_ARG_MAX {
            return ToolParse::Prose;
        }
        let mut fields = rest.split('|');
        let (Some(path), Some(op), Some(arg)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return ToolParse::Prose;
        };
        let text = fields.next();
        if fields.next().is_some() || path.is_empty() || op.is_empty() {
            return ToolParse::Prose;
        }
        return ToolParse::Call(ToolCall::Edit(EditSpec {
            path,
            op,
            arg,
            text,
        }));
    }
    // The G.22 script arm parses before the single-token rule like
    // its siblings: `script|<lines>` carries the WHOLE payload
    // verbatim — `;`/`&&`/`||` chains, `|` stages, real newlines,
    // `$(…)` interiors and quoted text the token grammar could
    // never describe. The grammar owns only the non-empty shape —
    // `SCRIPT_BYTES_MAX`'s re-wrap bound, `SCRIPT_LINES_MAX`, the
    // union-mutation census, and the nested-tool/interactive
    // classes are the census's typed verdicts BELOW the parse
    // (`refused script: bytes`/`lines`/`nested-tool`/`interactive`
    // — an over-cap payload parses and refuses typed rather than
    // vanishing as prose; the grammar's own byte bound is the tag
    // window by construction: `script|` + a maximal inner can
    // never leave `]]` inside it). The payload NEVER executes off
    // the emission — `script_gate` decides the gate class.
    if let Some(rest) = inner.strip_prefix(TOOL_SCRIPT_PREFIX) {
        if rest.is_empty() {
            return ToolParse::Prose;
        }
        return ToolParse::Call(ToolCall::Script { lines: rest });
    }
    // The G.23 recall arm parses before the single-token rule like
    // `memsearch|`: `history|<n>`'s pipe shape carries the tail
    // count verbatim — the `|` is the arm's only arg form (the
    // space form is malformed, the bare-arg verb's class). Every
    // arg verdict — non-digit, `0`, over-cap, the `-c`-shaped
    // mutation byte — refuses `history: bad arg` typed at the arg
    // census BELOW the parse (n-G3-2: the grammar owns the shape,
    // the census the value — an empty rest parses and refuses
    // typed rather than vanishing as prose).
    if let Some(rest) = inner.strip_prefix(TOOL_HISTORY_PREFIX) {
        return ToolParse::Call(ToolCall::History { arg: Some(rest) });
    }
    // The G.24 arm parses before the single-token rule like
    // `history|`: `vars|<sel>`'s pipe shape carries the selection
    // verbatim — the `|` is the arm's only arg form (the space
    // form is malformed, the bare-arg verb's class). Every arg
    // verdict — non-digit-non-name, `0`, over-cap, the `-`-flag
    // shapes — refuses `vars: bad arg` typed at the arg census
    // BELOW the parse (n-G3-2: the grammar owns the shape, the
    // census the value — an empty rest parses and refuses typed
    // rather than vanishing as prose).
    if let Some(rest) = inner.strip_prefix(TOOL_VARS_PREFIX) {
        return ToolParse::Call(ToolCall::Vars { arg: Some(rest) });
    }
    // The G.25 arm parses before the single-token rule like
    // `vars|`: `sysinfo` takes NO args, so the `|` shape carries
    // the rest verbatim only to refuse it — every `Some` is a
    // `sysinfo: bad arg` typed at the census BELOW the parse
    // (n-G3-2: the grammar owns the shape, the census the value —
    // an empty rest parses and refuses typed rather than vanishing
    // as prose). The space form stays malformed like every
    // bare-arg verb's.
    if let Some(rest) = inner.strip_prefix(TOOL_SYSINFO_PREFIX) {
        return ToolParse::Call(ToolCall::SysInfo { arg: Some(rest) });
    }
    // The G.26 arm parses before the single-token rule like
    // `memsearch|`: `search|<scope>|<needle>`'s pipe shape lets the
    // needle carry spaces verbatim — the FIRST `|` splits scope
    // from needle; a missing separator or an empty scope is prose
    // (the grammar's own shape), while every value verdict
    // (`refused ns`, `refused bad-pattern`) lands at exec — the
    // grammar owns only the shape (n-G3-2, same layering).
    if let Some(rest) = inner.strip_prefix(TOOL_SEARCH_PREFIX) {
        return match rest.split_once('|') {
            Some((scope, pat)) if !scope.is_empty() => {
                ToolParse::Call(ToolCall::Search { scope, pat })
            }
            _ => ToolParse::Prose,
        };
    }
    // The G.27 arm parses before the single-token rule the same
    // way: `diff|<a-scope>|<b-scope>` — the FIRST `|` splits a
    // from b; a missing separator is prose (the grammar's own
    // shape), while empty scope FIELDS stay in the call so the
    // exec's scope census types `refused bad-scope` (n-G3-2).
    if let Some(rest) = inner.strip_prefix(TOOL_DIFF_PREFIX) {
        return match rest.split_once('|') {
            Some((a, b)) => ToolParse::Call(ToolCall::Diff { a, b }),
            _ => ToolParse::Prose,
        };
    }
    let Some((verb, arg)) = split_verb_arg(inner) else {
        return ToolParse::Prose;
    };
    match verb {
        "ls" => match arg {
            None => ToolParse::Call(ToolCall::Ls(NsSel::Both)),
            Some("tmp:") | Some("tmpfs") | Some("tmp") => {
                ToolParse::Call(ToolCall::Ls(NsSel::Tmpfs))
            }
            Some("blk:") | Some("blk") | Some("vfs") => {
                ToolParse::Call(ToolCall::Ls(NsSel::Vfs))
            }
            _ => ToolParse::Prose,
        },
        "cat" => match arg {
            Some(path) if !path.is_empty() => ToolParse::Call(ToolCall::Cat(path)),
            _ => ToolParse::Prose,
        },
        "lookup" => match arg {
            // Bound layering (n-G3-2, recorded): parse-level bounds
            // reject shapes the GRAMMAR itself owns — arg count, the
            // numeric pid shape — and the registry name's own
            // ServiceName capacity: a `lookup` arg >32 could never
            // bind a service name, so it is prose, not a call.
            // `cat`'s arg is a namespace-prefixed path whose length
            // rule belongs to the ROUTED provider, so it parses and
            // refuses typed at exec (`refused code=1` spliced
            // verbatim) — each bound refuses at the layer that owns
            // it.
            Some(name) if !name.is_empty() && name.len() <= 32 => {
                ToolParse::Call(ToolCall::Lookup(name))
            }
            _ => ToolParse::Prose,
        },
        "ps" => match arg {
            None => ToolParse::Call(ToolCall::Ps),
            _ => ToolParse::Prose,
        },
        "status" => match arg.and_then(parse_u64) {
            Some(pid) => ToolParse::Call(ToolCall::Status(pid)),
            _ => ToolParse::Prose,
        },
        // ── The G.15 observation wave — read arms only. Each arg
        // grammar pins at the layer that owns it: `df`'s selector is
        // `ls`'s verbatim; `find`'s leading `tmp:`/`blk:` restricts
        // like the selector (the non-empty-rest rule); `grep` splits
        // pattern from path on the FIRST `:`; the file verbs take
        // `cat`'s `<ns:name>` shape; `mem` takes none.
        "df" => match arg {
            None => ToolParse::Call(ToolCall::Df(NsSel::Both)),
            Some("tmp:") | Some("tmpfs") | Some("tmp") => {
                ToolParse::Call(ToolCall::Df(NsSel::Tmpfs))
            }
            Some("blk:") | Some("blk") | Some("vfs") => {
                ToolParse::Call(ToolCall::Df(NsSel::Vfs))
            }
            _ => ToolParse::Prose,
        },
        "find" => match arg {
            Some(pat) if !pat.is_empty() => {
                let (sel, pat) = find_ns(pat);
                ToolParse::Call(ToolCall::Find { sel, pat })
            }
            _ => ToolParse::Prose,
        },
        "grep" => match arg.and_then(|a| a.split_once(':')) {
            Some((pat, path)) if !pat.is_empty() && !path.is_empty() => {
                ToolParse::Call(ToolCall::Grep { pat, path })
            }
            _ => ToolParse::Prose,
        },
        "wc" => match arg {
            Some(path) if !path.is_empty() => ToolParse::Call(ToolCall::Wc(path)),
            _ => ToolParse::Prose,
        },
        "head" => match arg {
            Some(path) if !path.is_empty() => ToolParse::Call(ToolCall::Head(path)),
            _ => ToolParse::Prose,
        },
        "tail" => match arg {
            Some(path) if !path.is_empty() => ToolParse::Call(ToolCall::Tail(path)),
            _ => ToolParse::Prose,
        },
        "stat" => match arg {
            Some(path) if !path.is_empty() => ToolParse::Call(ToolCall::Stat(path)),
            _ => ToolParse::Prose,
        },
        "file" => match arg {
            Some(path) if !path.is_empty() => ToolParse::Call(ToolCall::File(path)),
            _ => ToolParse::Prose,
        },
        "mem" => match arg {
            None => ToolParse::Call(ToolCall::Mem),
            _ => ToolParse::Prose,
        },
        // The G.23 arm's bare form — `history` with no arg stages
        // the whole live ring; the `|`-rest arm above carries the
        // bounded tail, and the space form is malformed like every
        // bare-arg verb's (a `history 3` is prose, never a call).
        "history" => match arg {
            None => ToolParse::Call(ToolCall::History { arg: None }),
            _ => ToolParse::Prose,
        },
        // The G.24 arm's bare form — `vars` with no arg stages
        // the whole live table; the `|`-rest arm above carries
        // the bounded/filtered selection, and the space form is
        // malformed like every bare-arg verb's (a `vars 3` is
        // prose, never a call).
        "vars" => match arg {
            None => ToolParse::Call(ToolCall::Vars { arg: None }),
            _ => ToolParse::Prose,
        },
        // The G.25 arm's bare form — `sysinfo` takes no args: the
        // `|`-rest arm above parses so the arg census can refuse
        // it typed, and the space form is malformed like every
        // bare-arg verb's (a `sysinfo x` is prose, never a call).
        "sysinfo" => match arg {
            None => ToolParse::Call(ToolCall::SysInfo { arg: None }),
            _ => ToolParse::Prose,
        },
        _ => ToolParse::Prose,
    }
}

/// `find`'s provider selector — a leading `tmp:`/`blk:` with a
/// non-empty rest restricts the enumeration (the `ls` selector's
/// convention); everything else is a bare pattern over both
/// providers. `find tmp:` alone is the pattern `tmp:`.
fn find_ns(arg: &str) -> (NsSel, &str) {
    if let Some(rest) = arg.strip_prefix("tmp:") {
        if !rest.is_empty() {
            return (NsSel::Tmpfs, rest);
        }
    }
    if let Some(rest) = arg.strip_prefix("blk:") {
        if !rest.is_empty() {
            return (NsSel::Vfs, rest);
        }
    }
    (NsSel::Both, arg)
}

/// Scan an emission for its first tag and parse it. Returns
/// `(prose_len, ToolParse)`: on `Call`, bytes before `prose_len` are
/// user-facing text and the tag span is consumed by the call (trailing
/// bytes past `]]` are consumed with it — a well-formed call ends the
/// turn). On `Prose` the whole emission is user text — the first tag,
/// even a hostile or malformed one, wins the slot.
pub fn parse_emission(text: &[u8]) -> (usize, ToolParse<'_>) {
    let Some((open, close)) = find_tag(text) else {
        return (text.len(), ToolParse::Prose);
    };
    match parse_inner(&text[open + TOOL_TAG_OPEN.len()..close - TOOL_TAG_CLOSE.len()]) {
        call @ ToolParse::Call(_) => (open, call),
        ToolParse::Prose => (text.len(), ToolParse::Prose),
    }
}

// ── The sequence walk (G.18) ─────────────────────────────────────

/// One step of the in-emission tag walk — what `parse_seq_at` found
/// at or past `from`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeqStep<'a> {
    /// A well-formed call: `next` is one byte past its `]]` — the
    /// position the following step scans from.
    Call { next: usize, call: ToolCall<'a> },
    /// A `[[tool:` opener that never made a call — absent or
    /// over-window close, or an inner the grammar refuses (the
    /// `Prose` parse, named so the run can refuse it typed).
    Bad,
    /// No `[[tool:` opener remains at or past `from` — the run is
    /// complete; trailing text is prose the turn already streamed.
    Done,
}

/// Scan `text` for the next `[[tool:..]]` tag at or past `from` —
/// the same grammar verbatim: the FIRST opener at/after `from`
/// wins, bytes between tags are prose, and the whole bounded span
/// is consumed (G.18 — `parse_seq_at(text, 0)` on its `Call` arm is
/// `parse_emission`'s `Call` verbatim, `Bad`/`Done` standing in for
/// its `Prose`, so a solo-tag emission takes the identical path it
/// always did).
pub fn parse_seq_at(text: &[u8], from: usize) -> SeqStep<'_> {
    let rest = &text[from.min(text.len())..];
    let Some((open, close)) = find_tag(rest) else {
        // No well-formed tag — but a `[[tool:` opener that never
        // closed inside the window is still a malformed EMISSION
        // mid-sequence, not trailing prose.
        return if rest
            .windows(TOOL_TAG_OPEN.len())
            .any(|w| w == TOOL_TAG_OPEN)
        {
            SeqStep::Bad
        } else {
            SeqStep::Done
        };
    };
    let inner = &rest[open + TOOL_TAG_OPEN.len()..close - TOOL_TAG_CLOSE.len()];
    match parse_inner(inner) {
        ToolParse::Call(call) => SeqStep::Call {
            next: from.min(text.len()) + close,
            call,
        },
        ToolParse::Prose => SeqStep::Bad,
    }
}

// ── The bounded self-repair (G.20) ─────────────────────────────────
//
// A small real instruct model drifts on the wire: `[[tool:LS]]`,
// `[[tool: ls ]]`, `[[tool:rum rm tmp:x]]`, `[[tool:cat x` — spans
// that match the `[[tool:`-ish envelope but fail the grammar. The
// ladder below is a CLIENT-SIDE canonicalizer upstream of the same
// parse: at most ONE attempt per span, every step fail-closed to
// the raw span's own posture, and a repaired candidate rides the
// identical census + gate path a first-try span takes — zero new
// authority (the wire grammar is untouched; `parse_inner` stays
// the verdict on both the raw inner and the candidate).

/// The verb-snap alphabet a drifted head may land on — the
/// twenty-one verbs verbatim PLUS the `run`/`confirm` arm heads:
/// a `rum→run` repair mints a REAL `run` call the confirm gate
/// still owns (`refused confirm-required` / `denied` / `applied`
/// all ride the existing gate path), a `confirm` repair mints
/// only the forge posture — refused `confirm-required`, never an
/// armed mutation — and a drifted `edot`/`edir` mints the `edit`
/// PROPOSAL the same gate owns (repair mints zero authority — a
/// snapped edit still meets `proposed=`/keystroke). G.26's
/// `search` joins the verb half (a `seach` snap mints the same
/// ungated read — the transposed `serach` stays distance-2, the
/// snap ladder's honest bound). G.27's `diff` joins the verb half
/// the same way: `diif` snaps dist-1 (`dif`/`dff` are dist-1 too
/// but TIE with `df` — the ladder vetoes, never picks), and the
/// transposed `dfif`/`idff`/`fdif` stay distance-2 — the honest
/// bound, never repaired.
pub const TOOL_REPAIR_SNAP: [&str; 25] = [
    "ls", "cat", "lookup", "ps", "status", "write", "df", "find",
    "grep", "wc", "head", "tail", "stat", "file", "mem", "memsearch",
    "edit", "script", "history", "vars", "sysinfo", "search",
    "diff", "run", "confirm",
];

/// One step of the repair-aware sequence walk — `SeqStep`'s three
/// postures verbatim, with `Call` carrying the repair note when the
/// ladder fired.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeqRepair<'a> {
    /// A well-formed call: `next` is one byte past the envelope's
    /// close (the `]]`, or the end of text a lone unclosed envelope
    /// rebalanced). `repaired` is `Some((raw_head, member,
    /// close_minted))` when the ladder fired — the `repaired:
    /// raw→member` note's bytes plus whether the close was minted —
    /// and `None` on a clean first-try parse (repair never touches
    /// a span the grammar already accepts).
    Call {
        next: usize,
        call: ToolCall<'a>,
        repaired: Option<(&'a [u8], &'static str, bool)>,
    },
    /// A `[[tool:`-ish envelope the grammar AND the ladder both
    /// refused — `SeqStep::Bad`'s posture verbatim (an unclosed
    /// strict `[[tool:` opener lands here too, exactly as the raw
    /// walk's `any(TOOL_TAG_OPEN)` names it).
    Bad,
    /// No `[[tool:`-ish envelope remains at or past `from` —
    /// `SeqStep::Done`'s posture verbatim.
    Done,
}

/// The `-ish` envelope scan — `[[tool:` verbatim, or the drifted
/// shape `[[` + ws* + `tool` + ws* + `:` (`tool` case-folded) the
/// small model emits. Returns `(open, inner_start, strict)` for the
/// FIRST envelope at or past `0` — strict and drifted compete
/// positionally (first-envelope-wins, same as the raw walk's
/// first-tag-wins on strict openers).
fn repair_scan(rest: &[u8]) -> Option<(usize, usize, bool)> {
    let mut i = 0usize;
    while i + 2 <= rest.len() {
        if rest[i] == b'[' && rest[i + 1] == b'[' {
            if rest[i..].starts_with(TOOL_TAG_OPEN) {
                return Some((i, i + TOOL_TAG_OPEN.len(), true));
            }
            let mut j = i + 2;
            while j < rest.len() && (rest[j] == b' ' || rest[j] == b'\t') {
                j += 1;
            }
            if j + 4 <= rest.len() && rest[j..j + 4].eq_ignore_ascii_case(b"tool") {
                j += 4;
                while j < rest.len() && (rest[j] == b' ' || rest[j] == b'\t') {
                    j += 1;
                }
                if j < rest.len() && rest[j] == b':' {
                    return Some((i, j + 1, false));
                }
            }
        }
        i += 1;
    }
    None
}

/// Levenshtein distance ≤1 — ins/del/sub only (a bounded probe, not
/// a fuzzy match; transpositions count as their two edits).
fn within_one_edit(a: &[u8], b: &[u8]) -> bool {
    match a.len().abs_diff(b.len()) {
        0 => {
            let mut diffs = 0usize;
            for i in 0..a.len() {
                if a[i] != b[i] {
                    diffs += 1;
                }
            }
            diffs <= 1
        }
        1 => {
            let (s, l) = if a.len() < b.len() { (a, b) } else { (b, a) };
            let (mut i, mut j, mut skips) = (0usize, 0usize, 0usize);
            while i < s.len() && j < l.len() {
                if s[i] == l[j] {
                    i += 1;
                    j += 1;
                } else {
                    skips += 1;
                    if skips > 1 {
                        return false;
                    }
                    j += 1;
                }
            }
            skips + (l.len() - j) <= 1
        }
        _ => false,
    }
}

/// The distance-1 snap — exactly ONE alphabet member within a
/// single edit admits; a tie (≥2 members) or no member refuses —
/// never an arbitrary pick minting authority.
fn repair_snap_verb(head: &[u8]) -> Option<&'static str> {
    let mut hit: Option<&'static str> = None;
    for m in TOOL_REPAIR_SNAP {
        if within_one_edit(head, m.as_bytes()) {
            if hit.is_some() {
                return None;
            }
            hit = Some(m);
        }
    }
    hit
}

/// One bounded canonicalization of a failed span's inner — the
/// whole ladder: edge-whitespace trim, verb-head case-fold, the
/// distance-1 snap to TOOL_REPAIR_SNAP membership, the verbatim
/// tail stage into `stage` (a loop-local buffer — the caller
/// commits it to the `'a` scratch only when the candidate's own
/// `parse_inner` verdict is already known). Returns `(clen, raw
/// head, member)`; fail-closed at every step — a step that can't
/// land a member-verb span leaves the caller at the raw span's
/// posture.
fn repair_candidate<'t>(
    raw: &'t [u8],
    stage: &mut [u8],
) -> Option<(usize, &'t [u8], &'static str)> {
    // An envelope nested inside the inner makes the shape ambiguous
    // — the ladder only ever owns ONE envelope's bytes.
    if raw
        .windows(2)
        .any(|w| w == TOOL_TAG_CLOSE || w == b"[[")
    {
        return None;
    }
    // (1) edge trim — the model's drifted whitespace inside the
    // envelope ends.
    let mut inner = raw;
    while let Some((&b, rest)) = inner.split_first() {
        if b == b' ' || b == b'\t' {
            inner = rest;
        } else {
            break;
        }
    }
    while let Some((&b, rest)) = inner.split_last() {
        if b == b' ' || b == b'\t' {
            inner = rest;
        } else {
            break;
        }
    }
    if inner.is_empty() || inner.len() > TOOL_TAG_INNER_MAX {
        return None;
    }
    // (2) the verb head — the leading ASCII-alpha run — case-folded.
    let hlen = inner
        .iter()
        .position(|b| !b.is_ascii_alphabetic())
        .unwrap_or(inner.len());
    if hlen == 0 || hlen > 16 {
        // No head to canonicalize, or a head that can never sit in
        // the alphabet at one edit (longest member is 9).
        return None;
    }
    let head_raw = &inner[..hlen];
    let mut head = [0u8; 16];
    for (i, &b) in head_raw.iter().enumerate() {
        head[i] = b.to_ascii_lowercase();
    }
    // (3) membership else the bounded snap — a tie vetoes the whole
    // repair.
    let member: &'static str = match TOOL_REPAIR_SNAP
        .iter()
        .find(|m| m.as_bytes() == &head[..hlen])
    {
        Some(m) => m,
        None => repair_snap_verb(&head[..hlen])?,
    };
    // The candidate is `member` + the tail VERBATIM — bytes past the
    // head (`$(` spans, quoted regions, arg text) stay untouched;
    // the gate's own census owns their verdict, repair never
    // reaches in.
    let tail = &inner[hlen..];
    let clen = member.len() + tail.len();
    if clen > stage.len() || clen > TOOL_TAG_INNER_MAX {
        return None;
    }
    stage[..member.len()].copy_from_slice(member.as_bytes());
    stage[member.len()..clen].copy_from_slice(tail);
    Some((clen, head_raw, member))
}

/// The G.20 repair-aware stepper — `parse_seq_at`'s walk verbatim
/// on every span the grammar accepts; on an envelope-shaped failure
/// it runs ONE bounded ladder (trim → case-fold → distance-1 snap
/// → `]]`/`]` end-rebalance) and re-parses the candidate through
/// the SAME `parse_inner`; on refusal the raw span's own posture
/// stands. `scratch` stages the candidate inner (the returned call
/// borrows it — `TOOL_TAG_INNER_MAX` bytes is the whole budget).
///
/// The one repair attempt is the whole bound: the candidate parses
/// or it doesn't — there is no cascade onto the candidate's own
/// output, and a `run`/`confirm` candidate still meets the gate
/// downstream.
pub fn parse_seq_repair<'a>(
    text: &'a [u8],
    from: usize,
    scratch: &'a mut [u8],
) -> SeqRepair<'a> {
    let rest = &text[from.min(text.len())..];
    let mut scan_from = 0usize;
    // The ladder stages on a fn-local buffer — `scratch` is
    // written exactly once, AFTER this walk, on the return path
    // (a `&'a mut`'s pointee can't carry an `'a` borrow across a
    // loop that writes it — the commit must be the last touch).
    let mut stage = [0u8; TOOL_TAG_INNER_MAX];
    // The walk's outcome is the loop's value — every return inside
    // still names the strict posture verbatim, `continue` rescans
    // past a drifted `[[`, and only a landed candidate `break`s
    // its staged bytes through.
    let (clen, past, rfrom, rto, minted): (usize, usize, &[u8], &'static str, bool) = loop {
        let Some((open, inner_start, strict)) =
            repair_scan(&rest[scan_from..])
                .map(|(o, s, st)| (scan_from + o, scan_from + s, st))
        else {
            return SeqRepair::Done;
        };
        // Close the envelope the window-bound way `find_tag` does —
        // the FIRST `]]` inside TOOL_TAG_MAX of the inner start —
        // else the rebalance arm claims the bounded end-of-text
        // tail (a single trailing `]` mints the missing half).
        let window_end = (inner_start + TOOL_TAG_MAX).min(rest.len());
        let (raw_inner, past, minted) = match rest[inner_start..window_end]
            .windows(TOOL_TAG_CLOSE.len())
            .position(|w| w == TOOL_TAG_CLOSE)
        {
            Some(cr) => (
                &rest[inner_start..inner_start + cr],
                inner_start + cr + TOOL_TAG_CLOSE.len(),
                false,
            ),
            None => {
                let tail = &rest[inner_start..];
                if tail.len() > TOOL_TAG_INNER_MAX + 1 {
                    // An over-bound tail was never a tag — the raw
                    // posture stands (a strict `[[tool:` anywhere is
                    // `any(TOOL_TAG_OPEN)` → `Bad` verbatim).
                    if strict {
                        return SeqRepair::Bad;
                    }
                    scan_from = open + 1;
                    continue;
                }
                let tail = if tail.last() == Some(&b']') {
                    &tail[..tail.len() - 1]
                } else {
                    tail
                };
                (tail, rest.len(), true)
            }
        };
        if strict && !minted {
            // The clean first-try parse — a span the grammar accepts
            // never sees the ladder (zero drift on the well-formed
            // path).
            if let ToolParse::Call(call) = parse_inner(raw_inner) {
                return SeqRepair::Call {
                    next: from.min(text.len()) + past,
                    call,
                    repaired: None,
                };
            }
        }
        // The ladder proves the candidate on the fn-local stage —
        // a landing breaks the walk with the staged bytes intact.
        let cand = repair_candidate(raw_inner, &mut stage);
        if let Some((clen, rfrom, rto)) = cand {
            if let ToolParse::Call(_) = parse_inner(&stage[..clen]) {
                break (clen, past, rfrom, rto, minted);
            }
        }
        if !strict {
            // A drifted-only envelope that refused the ladder was
            // prose-invisible to the strict walk — the scan
            // continues past its `[[`, never a `Bad` the raw walk
            // wouldn't make.
            scan_from = open + 1;
            continue;
        }
        // The ladder refused — the raw span's own posture stands
        // verbatim: a strict `[[tool:` opener is `Bad` whether the
        // envelope closed or never did (`find_tag`'s `None` + the
        // `any(TOOL_TAG_OPEN)` probe name it identically).
        return SeqRepair::Bad;
    };
    // The ladder landed — commit the staged candidate to the
    // caller's scratch and take `parse_inner`'s verdict on the
    // committed bytes (the stage-parse already proved `Call`; a
    // byte-identical re-parse can't disagree — `Bad` stays the
    // fail-closed posture regardless).
    scratch[..clen].copy_from_slice(&stage[..clen]);
    match parse_inner(&scratch[..clen]) {
        ToolParse::Call(call) => SeqRepair::Call {
            next: from.min(text.len()) + past,
            call,
            repaired: Some((rfrom, rto, minted)),
        },
        ToolParse::Prose => SeqRepair::Bad,
    }
}

/// Write the canonical call echo (`ls tmp:`, `cat nosuch`, `ps`,
/// `status 3`, `lookup vfs`) into `buf`; returns bytes written. The
/// canonical form is what the spliced turn carries — normalized, so
/// transcripts record `ls tmp:` even if the model emitted `ls tmpfs`.
pub fn canonical_call(call: &ToolCall, buf: &mut [u8]) -> usize {
    let mut n = 0usize;
    let mut push = |s: &[u8]| {
        let room = buf.len().saturating_sub(n);
        let take = room.min(s.len());
        buf[n..n + take].copy_from_slice(&s[..take]);
        n += take;
    };
    match call {
        ToolCall::Ls(NsSel::Both) => push(b"ls"),
        ToolCall::Ls(NsSel::Tmpfs) => push(b"ls tmp:"),
        ToolCall::Ls(NsSel::Vfs) => push(b"ls blk:"),
        ToolCall::Cat(path) => {
            push(b"cat ");
            push(path.as_bytes());
        }
        ToolCall::Lookup(name) => {
            push(b"lookup ");
            push(name.as_bytes());
        }
        ToolCall::Ps => push(b"ps"),
        ToolCall::Status(pid) => {
            push(b"status ");
            let start = n.min(buf.len());
            n += push_dec_at(&mut buf[start..], *pid);
        }
        ToolCall::Write { name, text } => {
            push(b"write|");
            push(name.as_bytes());
            push(b"|");
            push(text.as_bytes());
        }
        ToolCall::Df(NsSel::Both) => push(b"df"),
        ToolCall::Df(NsSel::Tmpfs) => push(b"df tmp:"),
        ToolCall::Df(NsSel::Vfs) => push(b"df blk:"),
        ToolCall::Find { sel, pat } => {
            push(b"find ");
            match sel {
                NsSel::Both => {}
                NsSel::Tmpfs => push(b"tmp:"),
                NsSel::Vfs => push(b"blk:"),
            }
            push(pat.as_bytes());
        }
        ToolCall::Grep { pat, path } => {
            push(b"grep ");
            push(pat.as_bytes());
            push(b":");
            push(path.as_bytes());
        }
        ToolCall::Wc(path) => {
            push(b"wc ");
            push(path.as_bytes());
        }
        ToolCall::Head(path) => {
            push(b"head ");
            push(path.as_bytes());
        }
        ToolCall::Tail(path) => {
            push(b"tail ");
            push(path.as_bytes());
        }
        ToolCall::Stat(path) => {
            push(b"stat ");
            push(path.as_bytes());
        }
        ToolCall::MemSearch { pat } => {
            push(b"memsearch|");
            push(pat.as_bytes());
        }
        ToolCall::File(path) => {
            push(b"file ");
            push(path.as_bytes());
        }
        ToolCall::Mem => push(b"mem"),
        ToolCall::Run { line } => {
            push(b"run ");
            push(line.as_bytes());
        }
        ToolCall::Confirm { line } => {
            push(b"confirm:");
            push(line.as_bytes());
        }
        // The G.21 arm's canonical echo is the spec verbatim —
        // `edit|<path>|<op>|<arg>` plus `|<text>` for the
        // two-field ops; the spliced `t\n` turn and the gate's
        // `confirm:` re-wrap carry this normalized form.
        ToolCall::Edit(spec) => {
            push(b"edit|");
            push(spec.path.as_bytes());
            push(b"|");
            push(spec.op.as_bytes());
            push(b"|");
            push(spec.arg.as_bytes());
            if let Some(t) = spec.text {
                push(b"|");
                push(t.as_bytes());
            }
        }
        // The G.22 arm's canonical echo is the payload verbatim —
        // `script|<lines>`; the consent display and the
        // `confirm:script|…` re-wrap carry this normalized form
        // (the user consents to the actual script, not a summary).
        ToolCall::Script { lines } => {
            push(b"script|");
            push(lines.as_bytes());
        }
        // The G.23 arm's canonical echo is the verb verbatim plus
        // the `|`-rest when present — the spliced `t\n` turn
        // carries `history` or `history|<arg>` exactly as emitted
        // (a bad-arg row records the arg the client saw, verbatim).
        ToolCall::History { arg } => {
            push(b"history");
            if let Some(a) = arg {
                push(b"|");
                push(a.as_bytes());
            }
        }
        // The G.24 arm's canonical echo is the verb verbatim plus
        // the `|`-rest when present — the spliced `t\n` turn
        // carries `vars` or `vars|<arg>` exactly as emitted
        // (a bad-arg row records the arg the client saw, verbatim).
        ToolCall::Vars { arg } => {
            push(b"vars");
            if let Some(a) = arg {
                push(b"|");
                push(a.as_bytes());
            }
        }
        // The G.25 arm's canonical echo is the verb verbatim plus
        // the `|`-rest when present — the spliced `t\n` turn
        // carries `sysinfo` or `sysinfo|<arg>` exactly as emitted
        // (a bad-arg row records the arg the client saw, verbatim).
        ToolCall::SysInfo { arg } => {
            push(b"sysinfo");
            if let Some(a) = arg {
                push(b"|");
                push(a.as_bytes());
            }
        }
        // The G.26 arm's canonical echo is `search|<scope>|<needle>`
        // verbatim — the spliced `t\n` turn carries the two-field
        // spec exactly as emitted (the needle's spaces ride along).
        ToolCall::Search { scope, pat } => {
            push(b"search|");
            push(scope.as_bytes());
            push(b"|");
            push(pat.as_bytes());
        }
        // The G.27 arm's canonical echo is `diff|<a>|<b>` verbatim
        // — the two scope fields exactly as emitted.
        ToolCall::Diff { a, b } => {
            push(b"diff|");
            push(a.as_bytes());
            push(b"|");
            push(b.as_bytes());
        }
    }
    n
}

/// Decimal-append one u64 at the buffer front — the print_dec shape,
/// slice-get guarded so the digit loop carries no panic site.
fn push_dec_at(buf: &mut [u8], v: u64) -> usize {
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
    let take = buf.len().min(d.len());
    buf[..take].copy_from_slice(&d[..take]);
    take
}

/// Build the spliced tool turn: `t\n<call>\n<result>` — the u-record
/// the client commits as the next PROMPT. `call`/`result` are
/// convention-bounded (TOOL_CALL_MAX / TOOL_RESULT_MAX) so the write
/// can never overrun the prompt stage; the copy is still `buf`-bound
/// for defense in depth. Returns bytes written.
pub fn build_tool_turn(buf: &mut [u8], call: &[u8], result: &[u8]) -> usize {
    let mut n = 0usize;
    for part in [TOOL_TURN_PREFIX, call, b"\n", result] {
        let room = buf.len().saturating_sub(n);
        let take = room.min(part.len());
        buf[n..n + take].copy_from_slice(&part[..take]);
        n += take;
    }
    n
}

/// The typed refusal text a failed call splices as its result —
/// `refused code=<n>` (the provider's wire ERR verbatim) or
/// `refused absent` (the door never resolved). Never fabricated
/// success.
pub fn push_refusal_code(buf: &mut [u8], code: u64) -> usize {
    let mut n = 0usize;
    let room = buf.len().min(TOOL_REFUSED_PREFIX.len());
    buf[..room].copy_from_slice(&TOOL_REFUSED_PREFIX[..room]);
    n += room;
    let start = n.min(buf.len());
    n += push_dec_at(&mut buf[start..], code);
    n
}

/// `refused absent` — the provider lookup missed.
pub fn push_refusal_absent(buf: &mut [u8]) -> usize {
    let take = buf.len().min(TOOL_REFUSED_ABSENT.len());
    buf[..take].copy_from_slice(&TOOL_REFUSED_ABSENT[..take]);
    take
}

/// `refused <reason>` — the write arm's named bound classes
/// (`TOOL_REFUSED_*` consts carry the full text; this composes the
/// `refused ` prefix + a caller-chosen reason for shape parity).
pub fn push_refusal_reason(buf: &mut [u8], reason: &[u8]) -> usize {
    let mut n = 0usize;
    for part in [b"refused " as &[u8], reason] {
        let room = buf.len().saturating_sub(n);
        let take = room.min(part.len());
        buf[n..n + take].copy_from_slice(&part[..take]);
        n += take;
    }
    n
}

/// A run line's verb token — the text up to its first space (or the
/// whole line). Family membership is an exec-layer verdict, not a
/// grammar one (n-G3-2): `run kill` parses to `Call(Run)` and
/// refuses `tool-unsupported` typed rather than vanishing as prose.
pub fn run_verb(line: &str) -> &str {
    match line.find(' ') {
        Some(i) => &line[..i],
        None => line,
    }
}

/// Mutate-family membership — the nine row-verb mutations the
/// caller's own `cmd_*` arms carry (the `run`/`confirm:` wrappers'
/// whole verb set).
pub fn run_verb_ok(verb: &str) -> bool {
    TOOL_RUN_VERBS.contains(&verb)
}

/// `[A-Za-z_][A-Za-z0-9_]*` — the shell's `u19_name_shape` verbatim.
/// a-shell-r3-corr: pub — `u19_name_shape`/`u19_assign_shape` delegate
/// here, so classification and dispatch share the one shape.
pub fn run_name_shape(name: &[u8]) -> bool {
    !name.is_empty()
        && (name[0].is_ascii_alphabetic() || name[0] == b'_')
        && name[1..]
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'_')
}

/// `NAME=VAL` command-shape probe — the shell's `u19_assign_shape`
/// verbatim: an `=` past a name-shaped head. a-shell-r3-corr: pub —
/// the shell's `u19_assign_shape` delegates here, so the assign-skip
/// the dispatch leg runs and the one the census runs are the same
/// predicate, never two copies that can drift.
pub fn run_assign_shape(head: &[u8]) -> bool {
    match head.iter().position(|&b| b == b'=') {
        Some(eq) => eq != 0 && run_name_shape(&head[..eq]),
        None => false,
    }
}

/// A stage's first non-assign word and the rest of the stage after
/// it — `(verb, rest)` — the leading-`NAME=VAL` skip `dispatch`'s
/// own loop runs (a-shell-r3-corr: ONE head-resolution helper shared
/// by classification and dispatch — `script_stage_class`'s `xargs`
/// arm re-heads on this, so an inner `NAME=VAL` prefix can never
/// hide the real verb from the census again; R-SHELL-R3-REV-1-1).
pub fn stage_verb_rest(stage: &[u8]) -> (&[u8], &[u8]) {
    let mut rest = stage;
    loop {
        let head_end =
            rest.iter().position(|&b| b == b' ').unwrap_or(rest.len());
        if !run_assign_shape(&rest[..head_end]) {
            return (&rest[..head_end], &rest[head_end..]);
        }
        match rest[head_end..].iter().position(|&b| b != b' ') {
            Some(p) => rest = &rest[head_end + p..],
            None => return (b"", b""),
        }
    }
}

/// A stage's verb token — the shell's `u21_stage_verb` verbatim:
/// leading `NAME=VAL` words skip, the first non-assign word is the
/// verb, `b""` when the stage is assign-only.
fn run_stage_verb<'a>(stage: &'a [u8]) -> &'a [u8] {
    stage_verb_rest(stage).0
}

/// Membership in the union alphabet — mutate verbs ∪ the
/// TOOL_VERBS census a confirmed line may run (`edit` is a
/// member but the dispatchability exclusion below refuses it —
/// a REPL arm, never a one-shot stage).
fn run_verb_union(verb: &[u8]) -> bool {
    TOOL_RUN_VERBS
        .iter()
        .chain(TOOL_VERBS.iter())
        .any(|v| v.as_bytes() == verb)
}

/// The pipe-role census — `dispatch_line`'s U21 produce/consume
/// membership verbatim (the verbs that carry output into a `|`
/// and the ones that read it). Applied when a segment holds more
/// than one stage: stage 0 must produce, the last stage must
/// consume, middles must do both — the same membership dispatch's
/// own `pipe: err unsupported` consults (F-LLM-R1-REV-3: the gap
/// is closed at BOTH depths — `touch tmp:x | cat` and
/// `$(wc | echo)` alike refuse at census rather than dying typed
/// inside the confirmed dispatch). U29's dump/scan verbs ride the
/// consume seat too — dispatch's own `U21_CONSUME` admits them, so
/// `run od tmp:x | grep aa` pre-admits at the gate.
const RUN_PIPE_CONSUME: [&[u8]; 12] = [
    b"grep", b"sort", b"uniq", b"head", b"tail", b"wc", b"tr", b"cut",
    b"od", b"hexdump", b"xxd", b"strings",
];
const RUN_PIPE_PRODUCE_ONLY: [&[u8]; 23] = [
    b"cat", b"ls", b"echo", b"true", b"false", b":", b"basename",
    b"dirname", b"env", b"mounts", b"ps", b"domains", b"help", b"?",
    b"file", b"stat", b"df", b"du", b"find", b"diff", b"cmp", b"hello",
    b"history",
];

fn run_pipe_produces(verb: &[u8]) -> bool {
    RUN_PIPE_CONSUME
        .iter()
        .chain(RUN_PIPE_PRODUCE_ONLY.iter())
        .any(|&v| v == verb)
}

fn run_pipe_consumes(verb: &[u8]) -> bool {
    RUN_PIPE_CONSUME.iter().any(|&v| v == verb)
}

/// The substitution-span close scan — `dispatch_line`'s
/// `u25_subst_close` verbatim: `(`/`)` balanced, quote-suppressed,
/// a `$(` inside the span is `TooDeep` (the grammar's own
/// one-level bound), a scan that exhausts the line is `Unclosed`.
enum RunSubst {
    Closed(usize),
    TooDeep,
    Unclosed,
}

fn run_subst_close(line: &[u8], open: usize) -> RunSubst {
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
            return RunSubst::TooDeep;
        }
        if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return RunSubst::Closed(j);
            }
        }
        j += 1;
    }
    RunSubst::Unclosed
}

/// The substitution inner census: a `$(...)` head must be an
/// observation/production verb the caller's `dispatch` actually
/// carries — the consent shows the inner text verbatim but can
/// never show its EFFECT, so no mutation rides inside a span (the
/// outer union's mutate family and `write` refuse at this level).
/// `lookup`/`mem` are tool-tag verbs that carry no dispatch arm
/// (`unknown command` inside the capture), so name-membership
/// alone was a loose admit — the census now consults the same
/// dispatchability membership the depth-0 stages take
/// (F-LLM-R1-REV-3). `echo` is the production verb the outer
/// union lacks — the alphabet is TOOL_VERBS minus
/// `write`/`lookup`/`mem`, plus `echo`. G.21: `edit` joins the
/// exclusion class — a REPL inside a substitution capture could
/// never answer its own prompt (the span's effect is invisible
/// to the consent display; refuse it like the read-only
/// non-dispatchables). G.23: `history` rides the alphabet for
/// its READ shape — `$(history -c)` is the sole arg-shaped
/// mutation the depth census still refuses (the ring-clear a
/// span's consent display can't answer for). R-G22-R2-REV-1-3:
/// the depth census's stage arm now also refuses an
/// `echo`/`history` tail carrying a `$`-sourced form — the
/// expansion-carried `>`/`>>` a byte census can't see. G.24:
/// `vars` joins the exclusion class — like `lookup`/`mem`/`edit`/
/// `script` it carries no dispatch arm (`unknown command` inside
/// a capture — the var-table read is a tool-tag verb, never a
/// shell builtin). G.26: `search` joins the same class — the
/// tmpfs-content recall is a tool-tag verb with no dispatch arm
/// either. a-wave5-corr / n-WAVE5-2: `memsearch` closes the
/// class — the sole TOOL_VERBS member without a shell arm the
/// exclusion lists were missing (a chain/`$(`-headed `memsearch`
/// staged clean then dispatched `unknown command`).
fn run_subst_verb_ok(verb: &[u8]) -> bool {
    (verb == b"echo"
        || (verb != b"write" && TOOL_VERBS.iter().any(|v| v.as_bytes() == verb)))
        && verb != b"lookup"
        && verb != b"mem"
        && verb != b"edit"
        && verb != b"script"
        && verb != b"vars"
        && verb != b"sysinfo" // G.25: the census block stages as a `t\n` result, never a REPL word
        && verb != b"search"
        // a-wave5-corr / n-WAVE5-2: `memsearch` closes the class —
        // a TOOL_VERBS member since G.19 with no dispatch arm.
        && verb != b"memsearch"
        // G.27 — `diff` is a tool-tag verb too (its shell arm is
        // console-coupled, never a `$(` inner) — the same
        // exclusion class `search`/`vars` carry.
        && verb != b"diff"
}

/// Whole-line run-verb gate (F-LLM-1-11): the confirmed `<line>`
/// rides the caller's own `dispatch_line`, which splits on
/// `;`/`&&`/`||` into chain segments and bare `|` into pipe stages
/// — a tail segment reaches the full dispatch alphabet. This gate
/// replays the scan: quote-aware (`'`/`"` carry bytes verbatim,
/// never connectors), `#` comment iff segment-start or space-led,
/// `0x02`/`0x01` normalizing sentinels for segment/stage bounds,
/// and — U25 parity — `$(` copies to its matching `)` verbatim
/// (the same close-scan shape dispatch uses, quote-suppressed and
/// paren-balanced, quoted `$(` classified identically since the
/// delimiters strip before expansion), then the INNER line is
/// censused recursively at exactly one level of depth against
/// `run_subst_verb_ok` — `$(rm …)`/`$(source …)`/`$(tool run …)`
/// refuse, unclosed or nested spans refuse typed. EVERY segment
/// head — and every `|` stage head inside it — must then be ∈
/// TOOL_RUN_VERBS ∪ TOOL_VERBS (assign-only stages and control
/// keywords refuse like any unlisted head: the payload is a
/// command list, never a script). `false` → the typed
/// `run: verb not allowed` refusal before any `propose`.
///
/// Named bound (F-LLM-R1-REV-2, deliberate): the gate censuses
/// the line AS WRITTEN while dispatch re-censuses post-expansion
/// — a `$(` inside a leading assign-word or in head position
/// moves the post-expansion head out of the census's view, so
/// `x=$(echo 1) cat tmp:f` and `$(echo cat) tmp:f` refuse though
/// the grammar would run them. The divergence is refuse-side
/// only — never the admit direction — and is the safe direction
/// for a gate whose display must bound what exec can do.
pub fn run_line_ok(line: &str) -> bool {
    run_line_gate(line.as_bytes(), 0)
}

/// The scan itself, depth-tagged: `depth == 0` is the consented
/// line's own census (the union alphabet); `depth == 1` is a
/// `$(...)` inner line (the observation alphabet, and a `$(` here
/// is the grammar's own too-deep refusal). Inside a span the FULL
/// connector alphabet is censused — `>`/`>>` and `NAME=VAL`
/// heads refuse (F-LLM-R1-REV-1) — and every stage verb must be
/// dispatchable, with pipe stages satisfying the same U21
/// produce/consume census as depth 0 (F-LLM-R1-REV-3).
fn run_line_gate(line: &[u8], depth: usize) -> bool {
    // The normalized scan: 0x02 ends a chain segment, 0x01 a pipe
    // stage (unreachable printable input — the U21 convention).
    let mut nbuf = [0u8; TOOL_RUN_LINE_MAX];
    let mut nlen = 0usize;
    let mut seg_i = 0usize;
    let mut pipes = 0usize;
    let mut seg_bytes = 0usize;
    let mut last_b = 0u8;
    let mut quote = 0u8;
    let mut i = 0usize;
    while i < line.len() {
        let b = line[i];
        // F-LLM-R1-REV-1: inside a span the FULL connector
        // alphabet is censused — `>`/`>>` ride the admitted
        // `echo` verb's own redirect arm through `u14_write_gate`
        // (cmd_echo's `arg.find('>')` runs after the quote
        // delimiters strip, so a QUOTED `>` still redirects):
        // mutation never hides inside `$(...)`. Depth 0 keeps `>`
        // uncensused — the union alphabet's only write arms are
        // the named mutate heads, checked at stage census.
        if depth != 0 && b == b'>' {
            return false;
        }
        if quote != 0 {
            if b == quote {
                quote = 0;
            } else if b == b'$' && line.get(i + 1) == Some(&b'(') {
                // A quoted `$(` still substitutes — the delimiter
                // strips before expansion, so the span classifies
                // exactly as it does unquoted.
                match run_subst_arm(line, i, depth, &mut nbuf, &mut nlen, &mut seg_bytes, &mut last_b) {
                    Some(close) => {
                        i = close + 1;
                        continue;
                    }
                    None => return false,
                }
            } else if nlen < nbuf.len() {
                nbuf[nlen] = b;
                nlen += 1;
                seg_bytes += 1;
                last_b = b;
            }
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = b;
            i += 1;
            continue;
        }
        if b == b'#' && (seg_bytes == 0 || last_b == b' ') {
            break;
        }
        // U25 parity: `$(` opens a substitution span — dispatch
        // copies it verbatim and re-enters the FULL inner grammar
        // at expansion, so the gate does the same at exactly one
        // level: the span copies `$(`…`)` verbatim (its `;`/`|`/
        // `&&` interiors are the INNER line's connectors, never
        // this scan's) and the inner line is censused against the
        // observation alphabet. Unclosed/nested spans refuse —
        // dispatch's own typed refusal classes.
        if b == b'$' && line.get(i + 1) == Some(&b'(') {
            match run_subst_arm(line, i, depth, &mut nbuf, &mut nlen, &mut seg_bytes, &mut last_b) {
                Some(close) => {
                    i = close + 1;
                    continue;
                }
                None => return false,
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
            i += if wide.is_some() { 2 } else { 1 };
            seg_i += 1;
            if seg_i >= TOOL_RUN_CHAIN_MAX {
                return false;
            }
            if nlen < nbuf.len() {
                nbuf[nlen] = 0x02;
                nlen += 1;
            }
            seg_bytes = 0;
            last_b = 0x02;
            pipes = 0;
            continue;
        }
        if b == b'|' {
            if pipes >= TOOL_RUN_STAGES_MAX - 1 {
                return false;
            }
            pipes += 1;
            if nlen < nbuf.len() {
                nbuf[nlen] = 0x01;
                nlen += 1;
                seg_bytes += 1;
                last_b = 0x01;
            }
            i += 1;
            continue;
        }
        if nlen < nbuf.len() {
            nbuf[nlen] = b;
            nlen += 1;
            seg_bytes += 1;
            last_b = b;
        }
        i += 1;
    }
    // The census: every segment head, every `|` stage head inside
    // it — membership in the union alphabet or the line refuses.
    for seg in nbuf[..nlen].split(|&b| b == 0x02) {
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
        let mut stage_verbs = [b"".as_slice(); TOOL_RUN_STAGES_MAX];
        let mut nstages = 0usize;
        for stage in seg.split(|&b| b == 0x01) {
            let mut x = 0usize;
            let mut y = stage.len();
            while x < y && stage[x] == b' ' {
                x += 1;
            }
            while y > x && stage[y - 1] == b' ' {
                y -= 1;
            }
            if x == y {
                return false;
            }
            let stage = &stage[x..y];
            // F-LLM-R1-REV-1: inside a span a leading `NAME=VAL`
            // word assigns through u19's persistent SHELL_VAR_*
            // table — the inner census consults the same
            // mutation-class membership dispatch does, so assigns
            // refuse inside `$(` too (a span is an expression:
            // `$(X=1)` produces nothing). Post-verb `X=1` words
            // are the verb's args, not assigns — head only.
            if depth != 0 {
                let head_end =
                    stage.iter().position(|&b| b == b' ').unwrap_or(stage.len());
                if run_assign_shape(&stage[..head_end]) {
                    return false;
                }
                // G.23 — `history` sits in the observation alphabet
                // for its READ shape (the U28 ring is produce-side),
                // but `-c` clears the ring and `> tmp:x` writes it:
                // mutations riding inside a span whose effect the
                // consent display can never show. The
                // `script_stage_class` rule verbatim — refuse-side
                // only, the sanctioned direction. R-G22-R2-REV-1-2
                // (g22-r3-corr): the tail trims EXACTLY like
                // dispatch's `arg.unwrap_or("").trim()` — every
                // Unicode-whitespace shape of `-c` shares the class
                // the verb will dispatch as (the space-only strip
                // let `$(history -c\t)` slip the census into a `-c`
                // exec).
                let tail = &stage[head_end..];
                if &stage[..head_end] == b"history"
                    && (core::str::from_utf8(tail).unwrap_or("").trim()
                        == "-c"
                        || tail.contains(&b'>'))
                {
                    return false;
                }
                // R-G22-R2-REV-1-3 (g22-r3-corr): the `>`-mint tail
                // arm's run-side sibling — inside `$( )`, an
                // `echo`/`history` stage whose tail carries a
                // SOURCED expansion (`$NAME`/`${NAME}`/`$(` — the
                // `tail_dollar_sourced` alphabet the script side
                // established) refuses: the byte census can never
                // see the `>`/`>>` an expansion splices into the
                // verb's post-strip arg scan (`ls $(echo $x)`
                // minted a `u14_write_gate` write inside a
                // consented line while `ls $(echo 'a>b')` refused).
                if (&stage[..head_end] == b"echo"
                    || &stage[..head_end] == b"history")
                    && tail_dollar_sourced(tail)
                {
                    return false;
                }
            }
            let verb = run_stage_verb(stage);
            // Depth selects the alphabet: the consented line
            // takes the union; a `$(...)` inner takes the
            // observation/production set only.
            let ok = if depth == 0 {
                run_verb_union(verb)
            } else {
                run_subst_verb_ok(verb)
            };
            if verb.is_empty() || !ok {
                return false;
            }
            // F-LLM-R1-REV-3: the census consults the same
            // dispatchability membership dispatch's own arm
            // table implements — `lookup`/`mem` are tool-tag
            // verbs carrying no dispatch arm (`unknown command`
            // inside the confirmed exec), so name-membership
            // alone was a loose admit. Same code path at both
            // depths (the inner alphabet already excludes them).
            if depth == 0
                && (verb == b"lookup"
                    || verb == b"mem"
                    || verb == b"edit"
                    || verb == b"script"
                    || verb == b"vars"
                    || verb == b"sysinfo"
                    || verb == b"search"
                    // a-wave5-corr / n-WAVE5-2: `memsearch` closes
                    // the class — tool-tag verb, no shell arm.
                    || verb == b"memsearch"
                    // G.27 — `diff` is a tool-tag verb like
                    // `search` (the shell's `cmd_diff` arm is
                    // console-coupled — never a dispatchable
                    // run stage).
                    || verb == b"diff")
            {
                return false;
            }
            stage_verbs[nstages] = verb;
            nstages += 1;
        }
        // F-LLM-R1-REV-3: the U21 pipe-role census — dispatch's
        // own produce-first/consume-last membership, applied at
        // BOTH depths when a segment holds a `|` chain: stage 0
        // produces, the last consumes, middles do both.
        if nstages > 1
            && (!run_pipe_produces(stage_verbs[0])
                || !run_pipe_consumes(stage_verbs[nstages - 1])
                || !stage_verbs[1..nstages - 1].iter().all(|&v| run_pipe_consumes(v)))
        {
            return false;
        }
    }
    true
}

/// The shared `$(` arm — the verbatim span copy plus the
/// one-level inner census. Returns the span's close index on
/// admission; `None` on any refusal (a `$(` past the grammar's
/// one level, an unclosed or nested span, or an inner head
/// outside the observation alphabet).
fn run_subst_arm(
    line: &[u8],
    open: usize,
    depth: usize,
    nbuf: &mut [u8; TOOL_RUN_LINE_MAX],
    nlen: &mut usize,
    seg_bytes: &mut usize,
    last_b: &mut u8,
) -> Option<usize> {
    if depth != 0 {
        return None;
    }
    let close = match run_subst_close(line, open) {
        RunSubst::Closed(c) => c,
        _ => return None,
    };
    for &c in &line[open..=close] {
        if *nlen < nbuf.len() {
            nbuf[*nlen] = c;
            *nlen += 1;
            *seg_bytes += 1;
            *last_b = c;
        }
    }
    if !run_line_gate(&line[open + 2..close], depth + 1) {
        return None;
    }
    Some(close)
}

// ── The `script` arm's union census (G.22) ────────────────────────
//
// `script|<lines>` is a bounded multi-line shell PROGRAM — every
// newline-separated row dispatches through the shared
// `u26_dispatch_row` → `dispatch_line` leg, so a row's `;`/`&&`/`||`
// chains, `|` stages, `$(cmd)` captures and `if`/`for`/`while`
// constructs mean exactly what the REPL's own line grammar says.
// The gate question is the UNION: if ANY statement — a chain
// segment, a `|` stage head, a construct-delimiter trailing
// command, or a `$(` inner — is in a mutation class, the WHOLE
// script rides `propose`/`confirm:` before row 1 dispatches (never
// a lazy mid-script gate). The census below replays
// `run_line_gate`'s normalized scan verbatim and classifies every
// statement; the alphabet membership is gone — the script carries
// the caller's FULL shell vocabulary, and an unlisted head is a
// read-only class whose dispatch-side `unknown command` lands
// inline.

/// One statement's gate class — the census's granularity: every
/// `;`/`&&`/`||` segment and every `|` stage inside it, every
/// construct-delimiter trailing command, and every `$(` inner
/// across every row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptClass {
    /// Read-only surface — observation verbs, assigns/`$` reads,
    /// echo, tests, control-flow shells: the statement mutates
    /// nothing the dispatch legs could reach.
    ReadOnly,
    /// Mutation surface — a TOOL_RUN_VERBS head, a `>`/`>>`
    /// redirect anywhere in the statement (the echo/history `>`
    /// arm reads the post-quote text — a QUOTED `>` still
    /// redirects, so the scan never hides one inside delimiters),
    /// a `run`/`kill` pm mutation, `source`/`.` (a sourced file's
    /// statements are beyond the consent display — the whole
    /// script gates), or a `$(` span the census can't close
    /// (unclosed or past the grammar's one level — dispatch's own
    /// the substitution unclosed/too-deep refusal lands inline after the
    /// consent; the census's rule is over-gate, never under-gate).
    Mutating,
    /// An interactive/REPL-mode head — `edit`/`ed` (the U20 ban
    /// verbatim), `ask`/`tool`/`toolrep`/`toolseq` (a nested tool
    /// turn can never answer its own prompt inside a script).
    /// Typed refusal `refused script: interactive`, no run slot.
    Interactive,
    /// The statement carries an unquoted `[[tool:` — a nested
    /// tool call; the wire alphabet is flat (the script composes
    /// verbs, never tool-calls). Typed refusal
    /// `refused script: nested-tool`, no run slot.
    NestedTool,
}

/// The whole-script verdict — `script_gate`'s answer:
/// the union of every statement's class, or a script-level bound
/// refusal (`Lines`/`Bytes` — typed, never silent truncation).
/// `NestedTool`/`Interactive`/`Lines`/`Bytes` refuse typed BEFORE
/// any gate consult — free verdicts, no run slot spent (the
/// `bad-op`/`bad-line` layering). `Mutating` puts the whole call
/// on the `y/n` path; `ReadOnly` runs ungated like the read-only
/// verbs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScriptGate {
    /// Every statement read-only — the whole call dispatches
    /// ungated (the ls/cat/grep/wc/find/echo/var-read classes).
    ReadOnly,
    /// At least one statement mutates — the whole call rides the
    /// `ShellConfirmGate` `y/n` path BEFORE row 1 dispatches.
    Mutating,
    /// A statement carried an unquoted `[[tool:` — nested-tool.
    NestedTool,
    /// A statement headed an interactive/REPL-mode verb —
    /// interactive.
    Interactive,
    /// More than `SCRIPT_LINES_MAX` non-empty rows — lines.
    Lines,
    /// More than `SCRIPT_BYTES_MAX` payload bytes — bytes.
    Bytes,
}

/// The census itself: `lines` is the whole `script|` payload
/// verbatim. Rows split on `\n`/`\r` (a `\r\n` pair terminates
/// once — `u26_run_file`'s own row convention); empty rows aren't
/// statements (a blank line can't dispatch) and don't count toward
/// `SCRIPT_LINES_MAX`. The first non-read-only class names the
/// verdict — scan order is statement order, matching how dispatch
/// stops on its own first refusal.
pub fn script_gate(lines: &str) -> ScriptGate {
    if lines.len() > SCRIPT_BYTES_MAX {
        return ScriptGate::Bytes;
    }
    let bytes = lines.as_bytes();
    let mut rows = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
            i += 1;
        }
        let row = &bytes[start..i];
        if i < bytes.len() {
            // `\r\n` is ONE terminator, `\r` alone and `\n` alone
            // each terminate — u26_run_file's row scan verbatim.
            if bytes[i] == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            i += 1;
        }
        if row.iter().all(|&b| b == b' ' || b == b'\t') {
            continue;
        }
        rows += 1;
        if rows > SCRIPT_LINES_MAX {
            return ScriptGate::Lines;
        }
        match script_row_class(row, 0) {
            ScriptClass::ReadOnly => {}
            ScriptClass::NestedTool => return ScriptGate::NestedTool,
            ScriptClass::Interactive => return ScriptGate::Interactive,
            ScriptClass::Mutating => return ScriptGate::Mutating,
        }
    }
    ScriptGate::ReadOnly
}

/// One row's union class — `run_line_gate`'s normalized scan
/// verbatim (0x02 ends a chain segment, 0x01 a pipe stage, quote-
/// aware, `#` comment iff segment-start or space-led, `$(` copies
/// to its matching `)` verbatim and the INNER text re-censuses at
/// depth 1), classifying each statement rather than checking
/// alphabet membership. `>` and unquoted `[[tool:` are scan-level
/// detections; the stage census classifies verb heads with the
/// construct-delimiter rest stripped (`if`/`while`'s rest is the
/// condition command; `then`/`do`/`else`'s rest is the list's
/// first command; `fi`/`done`/`in` are bare; `for`'s `name in
/// words` rest is metadata — its `$(`s were censused at scan).
fn script_row_class(row: &[u8], depth: usize) -> ScriptClass {
    let mut nbuf = [0u8; TOOL_RUN_LINE_MAX];
    let mut nlen = 0usize;
    let mut seg_bytes = 0usize;
    let mut last_b = 0u8;
    let mut quote = 0u8;
    let mut i = 0usize;
    while i < row.len() {
        let b = row[i];
        if quote != 0 {
            if b == quote {
                quote = 0;
            } else if b == b'$' && row.get(i + 1) == Some(&b'(') {
                // A quoted `$(` still substitutes — delimiters
                // strip before expansion, so the inner text
                // re-censuses exactly like an unquoted span. The
                // span itself lands in nbuf as a `$(` marker:
                // `u19_expand` expands quoted `$(`s too, so the
                // dispatched text is derived — `script_stage_class`
                // over-gates any head the marker sits in, and a
                // echo/history tail tells the SPAN's `(` from a
                // literal trailing `$`/`$$` (R-G22-R1-REV-1-3).
                match script_subst_arm(row, i, depth) {
                    ScriptArm::Ok(close) => {
                        if nlen < nbuf.len() {
                            nbuf[nlen] = b'$';
                            nlen += 1;
                            seg_bytes += 1;
                            last_b = b'$';
                        }
                        if nlen < nbuf.len() {
                            nbuf[nlen] = b'(';
                            nlen += 1;
                            seg_bytes += 1;
                            last_b = b'(';
                        }
                        i = close + 1;
                        continue;
                    }
                    ScriptArm::Bad => return ScriptClass::Mutating,
                    ScriptArm::Hit(class) => return class,
                }
            } else if nlen < nbuf.len() {
                // Quoted `>` still redirects through echo's own
                // post-strip arg scan — a mutation byte never hides
                // inside delimiters.
                if b == b'>' {
                    return ScriptClass::Mutating;
                }
                nbuf[nlen] = b;
                nlen += 1;
                seg_bytes += 1;
                last_b = b;
            }
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = b;
            i += 1;
            continue;
        }
        if b == b'#' && (seg_bytes == 0 || last_b == b' ') {
            break;
        }
        // The flat-alphabet rule: an unquoted `[[tool:` inside a
        // statement is a nested tool call — typed refusal, never
        // dispatched (the wire alphabet composes verbs, not calls).
        if b == b'[' && row[i..].starts_with(b"[[tool:") {
            return ScriptClass::NestedTool;
        }
        if b == b'>' {
            return ScriptClass::Mutating;
        }
        if b == b'$' && row.get(i + 1) == Some(&b'(') {
            match script_subst_arm(row, i, depth) {
                ScriptArm::Ok(close) => {
                    // Same derived-text marker as the quoted arm
                    // — `$(echo rm) tmp:v`'s head is `$(`, never
                    // `tmp:v`; the `(` byte is the tail's span
                    // signal (R-G22-R1-REV-1-3).
                    if nlen < nbuf.len() {
                        nbuf[nlen] = b'$';
                        nlen += 1;
                        seg_bytes += 1;
                        last_b = b'$';
                    }
                    if nlen < nbuf.len() {
                        nbuf[nlen] = b'(';
                        nlen += 1;
                        seg_bytes += 1;
                        last_b = b'(';
                    }
                    i = close + 1;
                    continue;
                }
                ScriptArm::Bad => return ScriptClass::Mutating,
                ScriptArm::Hit(class) => return class,
            }
        }
        let wide = if b == b'&' && row.get(i + 1) == Some(&b'&') {
            Some(1u8)
        } else if b == b'|' && row.get(i + 1) == Some(&b'|') {
            Some(2u8)
        } else {
            None
        };
        if b == b';' || wide.is_some() {
            i += if wide.is_some() { 2 } else { 1 };
            if nlen < nbuf.len() {
                nbuf[nlen] = 0x02;
                nlen += 1;
            }
            seg_bytes = 0;
            last_b = 0x02;
            continue;
        }
        // `|` splits stages — and a raw 0x01 byte mints one too
        // (dispatch_line's own scan copies it verbatim into the
        // segment where the stage split finds it — the census sees
        // the same split or mutation would hide mid-statement).
        if b == b'|' || b == 0x01 {
            if nlen < nbuf.len() {
                nbuf[nlen] = 0x01;
                nlen += 1;
                seg_bytes += 1;
                last_b = 0x01;
            }
            i += 1;
            continue;
        }
        if nlen < nbuf.len() {
            nbuf[nlen] = b;
            nlen += 1;
            seg_bytes += 1;
            last_b = b;
        }
        i += 1;
    }
    for seg in nbuf[..nlen].split(|&b| b == 0x02) {
        for (si, stage) in seg.split(|&b| b == 0x01).enumerate() {
            let mut s = 0usize;
            let mut e = stage.len();
            while s < e && stage[s] == b' ' {
                s += 1;
            }
            while e > s && stage[e - 1] == b' ' {
                e -= 1;
            }
            let stage = &stage[s..e];
            if stage.is_empty() {
                continue;
            }
            // Construct delimiters re-classify their rest: `if`/
            // `while`'s rest is the condition command, `then`/`do`/
            // `else`'s rest is the list's first command — a
            // mutation verb can sit behind the keyword and the
            // union must see it. `for`'s rest is `name in words`
            // (metadata — the scan already censused its `$(`s);
            // `fi`/`done`/`in` carry no rest.
            let mut rest = stage;
            let class = loop {
                // `run_stage_verb`'s own skip: leading `NAME=VAL`
                // words are assigns, the first non-assign word is
                // the head.
                let head_end = rest
                    .iter()
                    .position(|&b| b == b' ')
                    .unwrap_or(rest.len());
                if run_assign_shape(&rest[..head_end]) {
                    // a-shell-r3c-corr: a skipped `NAME=VAL` carrying
                    // `$` expands derived bytes INTO the word stream
                    // dispatch re-splits — `x=$(echo a rm tmp:v)`
                    // mints the `rm` verb post-census — so the word
                    // fails closed BEFORE either exit consults the
                    // rest (R-SHELL-R3C-REV-1-1a).
                    if rest[..head_end].contains(&b'$') {
                        break ScriptClass::Mutating;
                    }
                    match rest[head_end..]
                        .iter()
                        .position(|&b| b != b' ')
                    {
                        Some(p) => {
                            rest = &rest[head_end + p..];
                            continue;
                        }
                        // An assign-only stage mutates nothing the
                        // dispatch legs can reach — var-table only.
                        None => break ScriptClass::ReadOnly,
                    }
                }
                let head = &rest[..head_end];
                if head == b"if" || head == b"while" || head == b"then"
                    || head == b"do" || head == b"else"
                {
                    match rest[head_end..]
                        .iter()
                        .position(|&b| b != b' ')
                    {
                        Some(p) => {
                            rest = &rest[head_end + p..];
                            continue;
                        }
                        None => break ScriptClass::ReadOnly,
                    }
                }
                // `case`'s own grammar consumes WORD and `in`
                // BEFORE any arm `)`-hunt — `u30_parse_case`'s
                // order verbatim: WORD is ONE space-delimited
                // token, so a `)` inside it (`a)b`) is WORD
                // bytes, never an arm boundary. Hunting `)` across
                // WORD split inside it and never visited the real
                // arm text (R-SHELL-R3CC-REV-1-1: `case a)b in *)
                // rm …` classed ReadOnly while dispatch ran the
                // arm list). `in` in the NEXT stage arrives as a
                // `head == b"in"` leg below — the `;`-split
                // carrier.
                if head == b"case" {
                    // WORD — the next space-delimited token.
                    let Some(wlead) = rest[head_end..]
                        .iter()
                        .position(|&b| b != b' ')
                    else {
                        // Bare `case` — dispatch's own
                        // malformed-construct refusal.
                        break ScriptClass::ReadOnly;
                    };
                    let wend = rest[head_end + wlead..]
                        .iter()
                        .position(|&b| b == b' ')
                        .map(|p| head_end + wlead + p)
                        .unwrap_or(rest.len());
                    // A `$` in WORD expands match text the consent
                    // display never saw — the head-`$` rule's own
                    // posture (a-shell-r3c-corr's ordering class).
                    if rest[head_end + wlead..wend].contains(&b'$') {
                        break ScriptClass::Mutating;
                    }
                    // `in` — the next space-delimited token after
                    // WORD. Absent, the construct is malformed and
                    // dispatch's own `case` parse refuses it.
                    let Some(ilead) =
                        rest[wend..].iter().position(|&b| b != b' ')
                    else {
                        break ScriptClass::ReadOnly;
                    };
                    let iend = rest[wend + ilead..]
                        .iter()
                        .position(|&b| b == b' ')
                        .map(|p| wend + ilead + p)
                        .unwrap_or(rest.len());
                    if &rest[wend + ilead..iend] != b"in" {
                        if rest.contains(&b'$') {
                            break ScriptClass::Mutating;
                        }
                        break ScriptClass::ReadOnly;
                    }
                    // Re-head on the arm text — the same
                    // space-skip the other skip legs run, so the
                    // next iteration's head is the pattern word
                    // (or the list's first verb), never "".
                    match rest[iend..]
                        .iter()
                        .position(|&b| b != b' ')
                    {
                        Some(q) => {
                            rest = &rest[iend + q..];
                            continue;
                        }
                        // `case WORD in` exhausted — the arms ride
                        // the next stage(s); nothing mutating here.
                        None => break ScriptClass::ReadOnly,
                    }
                }
                // `in`/`)`-headed stages carry pattern metadata
                // whose arms' `)`-joined lists dispatch as
                // commands — the list's first word re-enters the
                // head class like `do`'s rest. A `)` inside the
                // head token (`a) rm`) ends the pattern word the
                // same way. No `)` in the rest is bare-word
                // metadata — `in` keywords, pattern words, `;;`
                // boundaries — all class ReadOnly.
                if head == b"in" || head.contains(&b')') {
                    // a-shell-r3c-corr: `)`-arm metadata the skip
                    // walks past rides the same post-expansion
                    // re-split — a `$` in the head or the skipped
                    // pattern span mints `)` boundaries and arm
                    // bodies the census never saw
                    // (R-SHELL-R3C-REV-1-1's ordering class).
                    if head.contains(&b'$') {
                        break ScriptClass::Mutating;
                    }
                    match rest.iter().position(|&b| b == b')') {
                        Some(p) => {
                            if rest[..p].contains(&b'$') {
                                break ScriptClass::Mutating;
                            }
                            match rest[p + 1..]
                                .iter()
                                .position(|&b| b != b' ')
                            {
                                Some(q) => {
                                    rest = &rest[p + 1 + q..];
                                    continue;
                                }
                                None => break ScriptClass::ReadOnly,
                            }
                        }
                        None => {
                            if rest.contains(&b'$') {
                                break ScriptClass::Mutating;
                            }
                            break ScriptClass::ReadOnly;
                        }
                    }
                }
                break script_stage_class(head, &rest[head_end..], si > 0);
            };
            if class != ScriptClass::ReadOnly {
                return class;
            }
        }
    }
    ScriptClass::ReadOnly
}

/// A stage's class on head + arg tail — `script_head_class`'s
/// table plus the post-expansion channels dispatch reaches
/// (R-G22-REV-1-1/-2). `u19_expand` runs FIRST inside
/// `u23_run_segment` and expands `$x`/`${x}`/`$(…)`/`$$`/`$?`
/// inside delimiters too, so:
///
/// * a `$` anywhere in the head means the dispatched verb is
///   DERIVED text the as-written class never saw — `x=rm; $x
///   tmp:v` and `$(echo rm) tmp:v` mint `rm` at dispatch;
/// * `echo`/`history` run their own post-strip `>` arg scans on
///   the EXPANDED tail — a SOURCED expansion (`$NAME`/`${NAME}`/
///   `$(…)`, the forms whose expansion can carry `>`/`>>`) can
///   mint a redirect into `u14_write_gate` (`echo $(cat tmp:f)`,
///   `echo $(history)`). `$$`/`$?`/`$-`/trailing-`$` splice
///   verbatim bytes, never sourced output (R-G22-R1-REV-1-3).
///   `$<digit>`/`$@`/`$*`/`$#` are NOT fixed splices — they read
///   the innermost live `source` frame's caller-controlled args
///   (`u32_pos`/`u32_pos_joined`/`u32_pos_count`, armed by
///   `u32_pos_install` inside `u26_run_file`). They ride ReadOnly
///   today by REACHABILITY, not by splice shape: `u32_frame()`
///   is `None` unless `SOURCE_DEPTH > 0`, and the only
///   frame-armer (`source`/`.` — and any mint verb that could
///   re-enter it, like `eval`) is Mutating at every census, so
///   no ReadOnly-classed row can arm a frame. The invariant to
///   keep: a positional-bearing tail can never dispatch under a
///   live frame on an ungated path (R-G22-R2-REV-1-4);
/// * `history -c` clears the session's audit ring — a mutation
///   class of its own (R-G22-REV-1-2), not the var-table
///   sanction's session-state writes;
/// * `trap`'s set/reset arms write the trap table — and a set
///   action is OPAQUE CODE beyond the consent display (the
///   `source` precedent verbatim), so any `trap` tail that isn't
///   the bare list (`trap`, `trap -p`) gates Mutating.
///
/// a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the install surface
/// is Mutating outright — `unset`/`let`/`read`/`getopts`/`shift`
/// ride `script_head_class`'s Mutating set (var-table writes and
/// the frame rotation are effects the consent display must name),
/// and `set`/`export` split on the tail: bare lists the table
/// (read-side), any operand installs through `u19_assign`. Bare
/// `NAME=VAL` stages still census ReadOnly — the var-table
/// sanction's own posture — and refuse at dispatch under
/// SCRIPT_RO (the assign gate, where the expanded bytes exist).
/// G.24: `vars` heads read the same table — a session-state READ
/// like `env`'s list (no `-c` analog exists; the table's only
/// writers stay REPL-side), so the arm rides the ReadOnly
/// default with `env`/`mem` (the dispatch-side `unknown command`
/// verdict lands inline — it is not a shell builtin).
/// `consume` marks the stage's pipe seat — true when a producer
/// stage precedes it in the same `|` chain. a-shell-r3-corr: a
/// consume-seated `xargs` composes its argv partly from staged
/// bytes the consent display never saw — fail closed (Mutating)
/// regardless of the inner verb (R-SHELL-R3-REV-1-1b).
fn script_stage_class(head: &[u8], tail: &[u8], consume: bool) -> ScriptClass {
    if head.contains(&b'$') {
        return ScriptClass::Mutating;
    }
    let class = script_head_class(head);
    if class != ScriptClass::ReadOnly {
        return class;
    }
    if (head == b"echo" || head == b"history") && tail_dollar_sourced(tail) {
        return ScriptClass::Mutating;
    }
    // U35: `xargs` mutates iff its inner verb does — the stage's
    // class is the inner head's own `script_stage_class` verdict
    // (the same census dispatch the composed line rides at run
    // time — never a second judge). The inner head consumes one
    // word of tail, so recursion is bounded by the tail's own
    // length. `xargs` with no inner verb stays ReadOnly (the
    // usage refusal dispatches inline).
    // a-shell-r3-corr: the inner head resolves through
    // `stage_verb_rest` — the ONE leading-assign skip dispatch
    // shares (a leading `NAME=VAL` can no longer hide the real
    // verb, R-SHELL-R3-REV-1-1a) — and a consume-seated `xargs`
    // (`cat tmp:f | xargs …`) reads staged bytes the consent
    // display never saw into the composed argv — `history`,
    // `trap`, `X=1` arms and `echo`'s `>`-scan all mint under
    // them — so it fails closed Mutating (R-SHELL-R3-REV-1-1b).
    if head == b"xargs" {
        if consume {
            return ScriptClass::Mutating;
        }
        let arg = tail
            .iter()
            .position(|&b| b != b' ')
            .map(|p| &tail[p..])
            .unwrap_or(b"");
        let (inner_head, inner_rest) = stage_verb_rest(arg);
        // A `$`-bearing skipped assign expands derived bytes INTO the
        // word stream dispatch re-splits — boundaries shift after the
        // census ran, so the union fails closed (the head-`$` rule's
        // own posture). a-shell-r3c-corr: hoisted above the
        // empty-head return — an assign-only arg carrying `$` mints
        // the same derived bytes (`xargs X=$v`, R-SHELL-R3C-REV-1-1b);
        // `stage_verb_rest`'s `(b"", b"")` makes the skipped span
        // the whole arg.
        if arg[..arg.len() - inner_head.len() - inner_rest.len()]
            .contains(&b'$')
        {
            return ScriptClass::Mutating;
        }
        if inner_head.is_empty() {
            return ScriptClass::ReadOnly;
        }
        return script_stage_class(inner_head, inner_rest, consume);
    }
    if head == b"history" {
        // Trim EXACTLY like dispatch's `arg.unwrap_or("").trim()`
        // — every Unicode-whitespace shape of `-c` shares the
        // class the verb will dispatch as (R-G22-R1-REV-1-2;
        // the exec's bad-byte arm still refuses the byte, the
        // classes now agree outright).
        if core::str::from_utf8(tail).unwrap_or("").trim() == "-c" {
            return ScriptClass::Mutating;
        }
    }
    if head == b"trap" {
        // U36: the bare list (`trap`, `trap -p`) is read-side;
        // every set/reset arm writes the trap table AND arms
        // opaque code — `source`'s Mutating precedent verbatim.
        let t = core::str::from_utf8(tail).unwrap_or("").trim();
        if !t.is_empty() && t != "-p" {
            return ScriptClass::Mutating;
        }
    }
    if head == b"set" || head == b"export" {
        // a-shell-r3cc-corr: bare `set`/`export` LIST the var
        // table (read-side); any operand is an install —
        // `cmd_set`'s `split_once('=')` → `u19_assign` — so the
        // tail's emptiness IS the class (the `history`/`-p`
        // trim convention).
        if !core::str::from_utf8(tail).unwrap_or("").trim().is_empty()
        {
            return ScriptClass::Mutating;
        }
    }
    ScriptClass::ReadOnly
}

/// Whether a `echo`/`history` tail carries a SOURCED expansion
/// — `$NAME`/`${NAME}` read caller-controlled var bytes and
/// `$(` splices captured output, so either can carry `>`/`>>`
/// into the verb's post-strip arg scan. `$$`, `$?`, `$-`, and a
/// trailing `$` expand to fixed literals under `u19_expand`;
/// `$<digit>`/`$@`/`$*`/`$#` read the innermost live `source`
/// frame — caller-controlled bytes, not literals — but stay
/// read-only by reachability: a frame arms only inside
/// `u26_run_file` (`u32_pos_install`), reachable solely through
/// Mutating heads (`source`/`.`, and mint verbs like `eval`),
/// so no ReadOnly-classed row ever sees a live frame
/// (R-G22-R2-REV-1-4).
fn tail_dollar_sourced(tail: &[u8]) -> bool {
    let mut i = 0usize;
    while i + 1 < tail.len() {
        if tail[i] == b'$' {
            let n = tail[i + 1];
            if n.is_ascii_alphabetic() || n == b'_' || n == b'{' || n == b'(' {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// A stage head's mutation class — the union alphabet's mutate
/// side plus the script-specific classes. `run`/`kill` are pm
/// mutations (spawn/kill are system state — the caller's gated
/// doors); `source`/`.` run an opaque file — its statements are
/// beyond the consent display, so the whole script gates on the
/// honest bound; `eval` is a mint verb — `cmd_eval` joins its
/// args and re-enters `dispatch_line` uncensused, so the joined
/// text can mint ANY verb (`rm`, `source`, a `;`-chain, an
/// echo-tail `>` splice) behind a head the consent display reads
/// as `eval` — the same structural reason `source` sits in this
/// class (R-G22-R2-REV-1-1); U40's `split`/`mktemp` mint tmpfs
/// files (the write class wherever it sits, like `write`/`tee`)
/// and `time` re-dispatches its arg tail through `dispatch_line`
/// uncensused (the `eval` precedent verbatim); the `edit`/`ed`/`ask`/`tool`/
/// `toolrep`/`toolseq` heads are interactive (the U20 REPL ban
/// verbatim — refuse at parse, never gate or run); `quit`/`exit`
/// class Mutating since shellverbs-r1-corr (F-SV1-3) — they cannot
/// run under SCRIPT_RO (`SCRIPT_RO_VERBS` has no seat for a
/// terminate verb), so consenting them read-only was the same
/// consent-then-refuse wart as the unlisted stream verbs.
pub fn script_head_class(head: &[u8]) -> ScriptClass {
    if TOOL_RUN_VERBS.iter().any(|v| v.as_bytes() == head)
        || head == b"run"
        || head == b"kill"
        || head == b"source"
        || head == b"."
        || head == b"eval"
        || head == b"split"
        || head == b"mktemp"
        || head == b"time"
        // a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the install
        // surface the consent display can't cover — `unset`
        // removes a table row, `let`/`read`/`getopts` write the
        // var table through `u19_assign`, `shift` rotates the
        // innermost `source` frame. Each is an effect the
        // read-only union must name.
        || head == b"unset"
        || head == b"let"
        || head == b"read"
        || head == b"getopts"
        || head == b"shift"
    {
        return ScriptClass::Mutating;
    }
    if head == b"edit"
        || head == b"ed"
        || head == b"ask"
        || head == b"tool"
        || head == b"toolrep"
        || head == b"toolseq"
    {
        return ScriptClass::Interactive;
    }
    // shellverbs-r1-corr (F-SV1-3): ReadOnly is DERIVED from the
    // one table the RO dispatch gate enforces — no longer the
    // unlisted-head default. A head consents read-only iff it is
    // an `SCRIPT_RO_VERBS` member; every unlisted head — sed, the
    // u39/u40 read-side streams, tool-tag verbs (sysinfo/search/
    // memsearch/vars/mem/lookup/script — no shell dispatch arm
    // exists for them), construct carriers that reach a stage
    // (`for`/`elif`/`fi`/`done`/`esac`; `if`/`while`/`then`/`do`/
    // `else`/`case`/`in`/`)` re-head in `script_row_class` before
    // here and `done`-family strays refused at dispatch under RO),
    // `quit`/`exit`, and unknown words — consents Mutating and
    // executes under the confirm posture instead of passing the
    // consent display read-only and refusing `script: read-only`
    // mid-script. Consent is now exactly what the gate can honor.
    // `script_ro_stage_ok` and the dispatch gate are unchanged —
    // dispatch stays the security boundary at identical strength.
    if SCRIPT_RO_VERBS.iter().any(|v| v.as_bytes() == head) {
        ScriptClass::ReadOnly
    } else {
        ScriptClass::Mutating
    }
}

/// a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the read-only
/// dispatch alphabet — the heads a `SCRIPT_RO`-consented script
/// may still run. An UNLISTED head refuses by default (a verb
/// that lands in `dispatch`'s table without a classification
/// here can never silently inherit the read-only posture).
/// `history`/`trap`/`xargs`/`set`/`export` carry tail-dependent
/// classes — membership is head-level; the tail's verdict is
/// `script_stage_class`'s, the same census the consent display
/// consults. Mutating heads (`TOOL_RUN_VERBS`, `run`/`kill`/
/// `source`/`.`/`eval`, `unset`/`let`/`read`/`getopts`/`shift`),
/// the interactive family (`edit`/`ed`/`ask`/`tool`/`toolrep`/
/// `toolseq`), the control keywords (`if`/`then`/`else`/`fi`/
/// `for`/`while`/`do`/`done`/`in`/`case`/`esac` — dispatch only
/// ever sees them stray), and `quit`/`exit` (`refused dispatch`'s
/// own keep=false) are absent by construction.
pub const SCRIPT_RO_VERBS: [&str; 46] = [
    "help", "?", "echo", "hello",
    "ls", "cat", "stat", "tail", "head", "wc", "sort", "uniq", "du",
    "find", "df", "diff", "cmp", "cut", "tr", "file", "grep",
    "true", ":", "false", "basename", "dirname",
    "expr", "env", "set", "export",
    "test", "[", "break", "continue",
    "od", "hexdump", "xxd", "strings", "printf",
    "status", "ps", "domains", "mounts",
    "history", "trap", "xargs",
];

/// a-shell-r3cc-corr (R-SHELL-R3CC-REV-1-1): the dispatch-side
/// verdict under a ReadOnly consent — a stage runs iff (1) its
/// head is in `SCRIPT_RO_VERBS` (unlisted heads fail closed),
/// (2) NO `>` byte survives in the tail — a post-expansion `>`
/// still reaches `echo`/`history`'s own redirect arms, so the
/// census's raw-`>` rule rides a dispatch twin — and (3) the
/// shared stage census `script_stage_class` answers ReadOnly on
/// the EXPANDED head+tail (minted heads, minted `-c`/`>`/`$`
/// tails and `xargs`-composed verbs all re-classify here).
/// `consume` is dispatch's own pipe-seat flag
/// (`PIPE_IN_ACTIVE` ≡ the census's `si > 0`).
pub fn script_ro_stage_ok(head: &[u8], tail: &[u8], consume: bool) -> bool {
    SCRIPT_RO_VERBS.iter().any(|v| v.as_bytes() == head)
        && !tail.contains(&b'>')
        && script_stage_class(head, tail, consume) == ScriptClass::ReadOnly
}

/// One `$(` arm's verdict inside the row scan — the span closed
/// and its inner re-censused (`Ok(close)`), the span was
/// unclosable/nested (`Bad` → the caller over-gates Mutating), or
/// the inner census returned a class the caller propagates
/// (`Hit`).
enum ScriptArm {
    Ok(usize),
    Bad,
    Hit(ScriptClass),
}

/// The shared `$(` arm — `run_subst_arm`'s shape verbatim: the
/// span copies verbatim (its `;`/`|`/`>` interiors are the INNER
/// text's bytes, never this scan's) and the inner text re-censuses
/// at exactly one level of depth. A `$(` past the grammar's one
/// level or a span that never closes is `Bad` — dispatch's own
/// the substitution refusal lands inline after the consent, so the census
/// over-gates the whole script Mutating rather than trusting an
/// uncensused hole.
fn script_subst_arm(row: &[u8], open: usize, depth: usize) -> ScriptArm {
    if depth != 0 {
        return ScriptArm::Bad;
    }
    let close = match run_subst_close(row, open) {
        RunSubst::Closed(c) => c,
        _ => return ScriptArm::Bad,
    };
    match script_row_class(&row[open + 2..close], depth + 1) {
        ScriptClass::ReadOnly => ScriptArm::Ok(close),
        c => ScriptArm::Hit(c),
    }
}

// ── The `edit` arm's spec census (G.21) ───────────────────────────
//
// The pre-gate checks mirror `run_verb_ok`/`run_line_ok` in shape
// and layer: a spec that fails them refuses typed BEFORE any
// `propose` and costs no run slot — the grammar owns the shape,
// the census owns the spec-level verdicts, and the exec owns the
// bounds only the staged file can answer (the line#'s real-length
// check inside the confirmed apply).

/// Op membership — `TOOL_EDIT_OPS` verbatim. An unknown op is
/// `refused bad-op` (a spec-level verdict, the `tool-unsupported`
/// analogue for the edit arm).
pub fn edit_op_ok(op: &str) -> bool {
    TOOL_EDIT_OPS.contains(&op)
}

/// Per-op arity — `append`/`delete` take exactly the three-field
/// spec (`arg` is the text / the line#), `insert`/`replace` carry
/// the fourth `text` field. A mismatched count is `refused bad-op`
/// at the same layer as op membership.
pub fn edit_arity_ok(spec: &EditSpec<'_>) -> bool {
    match spec.op {
        "append" | "delete" => spec.text.is_none(),
        "insert" | "replace" => spec.text.is_some(),
        _ => false,
    }
}

/// The line# field's own shape — a non-empty ASCII-decimal run
/// that parses to ≥1 (the ed convention: lines are 1-based; `0`
/// is never a line). `Some(v)` carries the parsed number — the
/// apply's bound check against the staged length is the exec arm's
/// own verdict.
pub fn edit_lineno(arg: &str) -> Option<u64> {
    let v = parse_u64(arg)?;
    if v == 0 {
        return None;
    }
    Some(v)
}

/// The spec-level verdicts composed — op membership, per-op arity,
/// and the line#'s digit shape (`append`'s `arg` is text, not a
/// line# — its field skips the number check). Everything the
/// census can refuse before the gate refuses here at no run cost.
pub fn edit_spec_ok(spec: &EditSpec<'_>) -> bool {
    edit_op_ok(spec.op)
        && edit_arity_ok(spec)
        && (spec.op == "append" || edit_lineno(spec.arg).is_some())
}

/// The write arm's name grammar: `assist_mem_<slug>` with
/// slug ∈ [a-z0-9_]{1,16} — anything else (a foreign file, an
/// absolute path, `..`, an `assist_history_*` transcript name, an
/// over-long or uppercase slug) fails and the call refuses typed at
/// exec — never executed.
pub fn mem_name_ok(name: &str) -> bool {
    let Some(slug) = name.strip_prefix(TOOL_WRITE_PREFIX) else {
        return false;
    };
    !slug.is_empty()
        && slug.len() <= TOOL_WRITE_SLUG_MAX
        && slug
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Route a `tmp:`/`blk:`/bare name to (provider, path) — the shell's
/// `resolve_ns` convention verbatim, shared by the tool `cat` arg.
pub fn resolve_ns(name: &str) -> (&'static str, &str) {
    if let Some(rest) = name.strip_prefix("tmp:") {
        ("tmpfs", rest)
    } else if let Some(rest) = name.strip_prefix("blk:") {
        ("vfs", rest)
    } else {
        ("vfs", name)
    }
}

/// The spliced-turn bound relation — the arithmetic the leg pins:
/// `t\n` + a maximal canonical call + `\n` + a maximal result must
/// never exceed the wire prompt stage.
pub const fn tool_turn_within_prompt() -> bool {
    TOOL_TURN_PREFIX.len() + TOOL_CALL_MAX + 1 + TOOL_RESULT_MAX
        <= ASSIST_MAX_PROMPT_BYTES as usize
}

/// The multi-turn bound relation (G.18; restated g18-r1-corr —
/// F-G18-REV-1-1): the TRUE accounting. The ctx accumulator covers
/// calls 2..N only — call 1's result rides the `TOOL_RESULT_MAX`
/// exempt leg (`build_tool_turn` saturates at the buffer, never the
/// ctx bound), so composed result bytes bound at
/// `TOOL_RESULT_MAX + MULTI_CTX_MAX`, and the claimed worst is
/// `min(composed, stage)` — never the looser `MULTI_CTX_MAX`-only
/// floor:
///
/// `t\n` + `MULTI_MAX`·(`TOOL_CALL_MAX` + `\n`) + `(MULTI_MAX - 1)`
/// joins + `TOOL_RESULT_MAX + MULTI_CTX_MAX` result bytes + the
/// longest named stop row (`bad tool at ` + digit) = 1830 ≥ 1024 —
/// the assembled turn binds AT `ASSIST_MAX_PROMPT_BYTES` exactly.
/// Zero slack is a real upper bound, not a floor: `turn_buf` IS the
/// stage (sized `ASSIST_MAX_PROMPT_BYTES` at every call site) and
/// every append saturates at `buf.len()`, so `worst <= 1024` holds
/// by construction.
pub const fn multi_turn_within_prompt() -> bool {
    // The composed worst (every byte class counted, the exempt
    // first result's share included) reaches the stage — the
    // assembled turn binds AT the stage exactly, and under-counting
    // the arithmetic trips the leg, not the stage.
    TOOL_TURN_PREFIX.len()
        + MULTI_MAX * (TOOL_CALL_MAX + 1)
        + TOOL_RESULT_MAX
        + MULTI_CTX_MAX
        + (MULTI_MAX - 1)
        + TOOL_REFUSED_MULTI_BAD.len()
        + 2
        >= ASSIST_MAX_PROMPT_BYTES as usize
}

// ── The `[memory]` inject block's bounds (G.14) ──────────────────
/// Per-file text cap inside the `[memory]` block — the pull's armed
/// window is `min(file_len, MEM_INJECT_FILE_MAX)`; a longer file's
/// slice ends on `MEM_INJECT_TRUNC`, never mid-word guessing.
pub const MEM_INJECT_FILE_MAX: usize = 192;
/// Whole-block byte bound — open + every rendered line + close. A
/// file whose line can't fit the bound contributes nothing: drops
/// are whole lines, oldest-first in census order — never half-slugs.
pub const MEM_INJECT_TOTAL_MAX: usize = 384;
/// Block framing, verbatim in the composed bytes.
pub const MEM_BLOCK_OPEN: &[u8] = b"[memory]\n";
pub const MEM_BLOCK_CLOSE: &[u8] = b"[/memory]\n";
/// Truncation mark appended to a slice whose file outgrew
/// `MEM_INJECT_FILE_MAX` (the `+? more` convention — can't-know
/// remainder like the unarmed-window case).
pub const MEM_INJECT_TRUNC: &[u8] = b"+? more";

/// Byte-slice append at cursor `n` — bounded by remaining room,
/// no panic site on a spent buffer.
fn push_slice(buf: &mut [u8], n: usize, s: &[u8]) -> usize {
    let take = buf.len().saturating_sub(n).min(s.len());
    buf[n..n + take].copy_from_slice(&s[..take]);
    n + take
}

/// One inject line, rendered census-order: `<slug>: <text>` plus the
/// trunc mark when armed — no trailing newline (the composer joins
/// lines). Returns the end cursor (bounded by `buf`).
pub fn push_mem_line(
    buf: &mut [u8],
    at: usize,
    slug: &[u8],
    text: &[u8],
    truncated: bool,
) -> usize {
    let mut n = at;
    n = push_slice(buf, n, slug);
    n = push_slice(buf, n, b": ");
    n = push_slice(buf, n, text);
    if truncated {
        n = push_slice(buf, n, MEM_INJECT_TRUNC);
    }
    n
}

/// A rendered `[memory]` block's byte length for `mems[first..]`
/// (open + lines + one newline each + close; 0 when empty).
fn mem_block_bytes(mems: &[&[u8]], first: usize) -> usize {
    if first >= mems.len() {
        return 0;
    }
    let mut b = MEM_BLOCK_OPEN.len() + MEM_BLOCK_CLOSE.len();
    for line in mems[first..].iter() {
        b += line.len() + 1;
    }
    b
}

/// Outcome of [`compose_prompt`].
pub struct ComposeOut {
    /// Composed prompt bytes in `out`.
    pub len: usize,
    /// The rendered `[memory]` block bytes inside (0 = no block).
    pub block_len: usize,
    /// Memory lines dropped oldest-first (total-cap + prompt-bound).
    pub mem_dropped: u32,
    /// `history` leading records dropped to pay the bound.
    pub hist_dropped: u32,
}

/// Compose one turn's PROMPT bytes — `preamble + [memory] + history
/// + turn`, the ordering verbatim. `mems` are the rendered inject
/// lines in census order (oldest-first). The block itself is bounded
/// by `MEM_INJECT_TOTAL_MAX` (whole-line drops from the front); the
/// composition by `out.len()` — on overflow `history` pays first,
/// dropping leading `\n`-terminated records (the domain's
/// whole-record eviction convention mirrored), then memory lines
/// drop oldest-first and `mem_dropped` records it. `turn` and
/// `preamble` are never trimmed — an over-sized one emits buf-bound.
pub fn compose_prompt(
    out: &mut [u8],
    preamble: &[u8],
    history: &[u8],
    turn: &[u8],
    mems: &[&[u8]],
) -> ComposeOut {
    let mut first = 0usize;
    let mut mem_dropped = 0u32;
    // The block's own bound: whole lines leave from the front.
    let mut blk = mem_block_bytes(mems, first);
    while blk > MEM_INJECT_TOTAL_MAX {
        first += 1;
        mem_dropped += 1;
        blk = mem_block_bytes(mems, first);
    }
    // The prompt bound: `history` pays first, whole `\n`-records.
    let mut hist = history;
    let mut hist_dropped = 0u32;
    while preamble.len() + blk + hist.len() + turn.len() > out.len()
        && !hist.is_empty()
    {
        let rec = match hist.iter().position(|&b| b == b'\n') {
            Some(i) => i + 1,
            None => hist.len(),
        };
        hist = &hist[rec..];
        hist_dropped += 1;
    }
    // History can't pay further — memory drops, oldest-first.
    while preamble.len() + blk + hist.len() + turn.len() > out.len()
        && blk > 0
    {
        first += 1;
        mem_dropped += 1;
        blk = mem_block_bytes(mems, first);
    }
    let mut n = 0usize;
    n = push_slice(out, n, preamble);
    if blk > 0 {
        n = push_slice(out, n, MEM_BLOCK_OPEN);
        for line in mems[first..].iter() {
            n = push_slice(out, n, line);
            n = push_slice(out, n, b"\n");
        }
        n = push_slice(out, n, MEM_BLOCK_CLOSE);
    }
    n = push_slice(out, n, hist);
    n = push_slice(out, n, turn);
    // `preamble`/`turn` are never trimmed by the loops above — but a
    // buf-bound still clamps them inside `push_slice`. When the
    // composed tail is a clamped fragment, stamp the `+? more` mark
    // over the last bytes so the reader sees the prompt is
    // incomplete — the same can't-know convention as the inject
    // arms (F-LLM-1-6(g)).
    if n < preamble.len() + blk + hist.len() + turn.len() && n >= MEM_INJECT_TRUNC.len() {
        out[n - MEM_INJECT_TRUNC.len()..n].copy_from_slice(MEM_INJECT_TRUNC);
    }
    ComposeOut {
        len: n,
        block_len: blk,
        mem_dropped,
        hist_dropped,
    }
}
