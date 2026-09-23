# AUDIT-REPORT-SHELL-TRACK-1 — the fourth external audit (shell/userland client-executed surface)

**Engagement:** lane `audit-shell-1` — the external adversarial audit
cycle over the shell's client-executed verb surface (ls/cat/write/
append/rm/cp/mv/grep/stat/tail/ps/status/run/kill/mounts/ask/tool +
dispatch), the shared `userland_rt` pull machinery, the `toolcall` exec
surface that reuses it, and the provider-side session/pull machinery
they exercise, commissioned by the architect under the Phase-39.2
cycle's conventions (`docs/audits/AUDIT-REPORT-PHASE39-39.2.md`,
`AUDIT-REPORT-ASSIST-TRACK-1.md`, `AUDIT-REPORT-INIT-TRACK-1.md`
replicated: anchors re-derived, findings filed with file:line +
reproduction shape, zero fabricated severities, CONFORMANT never
claimed without evidence).

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`2893ab0a`. Branch `audit/shell-1`. All file:line cites are at
`2893ab0a`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_s_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** the wire adversary of the a-g1-corr corrective —
any provider or transport leg answering inside the reply alphabets
with sentinel-aliased payload words or lapsed replies (the TCG-pacing
orphan class, documented at U4/U13) — plus the operand adversary: a
command line that names >32-byte names, cross-namespace routes, or
sentinel-shaped content. Boundary: the providers' file tables, other
sessions' pull windows, the pm table's fidelity, the console's
honesty. Provider/disk file *content* is adversary-writable data — the
sentinel-alias repros lean on it where required (a file named `5`, a
53-byte file, a content word `0x35`); file *names* are operator input.
R-U-4's write scope and the U-corr2 session machinery are verified at
anchor, not assumed.

**Method:** read-only on source (the lane authors report + host pins +
ledger row + sidecar only). The whole client surface walked
end-to-end: every `cmd_*` verb and its error arms in
`shell/src/main.rs` (2302 lines), the shared pull machinery in
`userland_rt/src/lib.rs` (`call_words`/`call_deadline`,
`next_word`/`PullWord`/`d3_pull_word`/`spawn_pull_word`,
`pull_bounded`/`PullDrain`, `d3_pull_bounded`, `vfs_read_bulk`), the
tool exec surface in `userland_rt/src/toolcall.rs` (`ls_rows`,
`exec_cat`, `mem_census`, `exec_write`, `exec_ps`/`exec_status`,
`tool_loop`), the wire contract in `shared/src/d3_contract.rs`
(op alphabet + sentinel semantics + the A-31-BLK/A-U6-VFS/A-U12-BULK
amendments), the session machinery in `shared/src/d3_session.rs`
(`arm_pull`/`pull_next`/`lapse_pull` per session), the provider side
in `tmpfs/src/main.rs` (per-session `SESS_STAGE`, cursor-at-arm
semantics, generation-checked fds, the proven-dead sweep), the vfs
read-only refusal arm (`vfs_server/src/main.rs:818-820`), the spawn
contract (`shared/src/spawn_contract.rs`), the U-ledger rows
U6..U13, and the TCG sidecars (`u13-utils.cmd.txt` present;
`u14-*.cmd.txt` absent — in flight).

**Verdict: `findings-filed`** — 5 findings (3 minor silent-fidelity
class on the unconverted pull legs and the name-bound omissions; 2
notes), 0 critical, 0 major. The record moves to `audit: cycle
delivered — findings-filed (0c/0M/3m/2n)`.

---

## A. Surfaces table (anchors re-derived at `2893ab0a`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. Verb bounds completeness | `shell/src/main.rs` consts `COPY_MAX_BYTES=8192` :1184, `GREP_PAT_MAX=64` :1187, `GREP_ROW_MAX=16` :1191, `GREP_LINE_MAX=160` :1194, `LINE_CAP=128` :74, `VFS_READ_WINDOW=512` :82; `fs_copy` `want=min`/`n<want` :1329-1350; `cmd_grep` scan :1647-1697; `parse_pid` ≤20 checked :252-265; `pm_budget` `buf[42]` :529; the unbounded-pull legs `fs_ls` :689-717, `vfs_cat_body` :838-892, `cmd_tail` :1794-1802, `pm_ps` :497-511, `pm_pull_words` :463-477, `cmd_status` :408-419 | **findings-filed** (A-S1-1 unconverted fold legs; A-S1-2 grep's unbounded `vfs_read_bulk` consumption) — no leg exceeds a verb's own byte/row/line cap; the folds truncate, never over-deliver |
| 2. Typed-refusal totality | `u13_err` :1217-1230, `fs_err_show` :661-674, `fs_err_tag` :640-656, `pm_err_tag` :228-248; every `match`/early-return arm enumerated (§B.2); the silent arms are `fs_ls`/`vfs_cat_body`/`cmd_tail`/`pm_ps` folds + `cmd_status` `got<6` :420-422 + `pm_budget` non-ACK/short returns :523-534 | **findings-filed** (A-S1-1, A-S1-4) — every request-level refusal is typed; the pull-level folds and the two empty-output arms are silent |
| 3. R-U-4 write scope | `resolve_ns` :608-616 (tmp:/blk:/bare→vfs — a closed alphabet); bare-name gates on write :1035-1047, append :1099-1101, rm :1146-1148, cp :1381-1383, mv :1464-1466; provider RO arm `vfs_server/src/main.rs:818-820`; `exec_write` binds `"tmpfs"` verbatim `toolcall.rs:927`; flat 32-B name space (no path semantics) `tmpfs/src/main.rs` `name_from_words` | **CONFORMANT** — writes stay tmpfs-only by construction: bare names are refused client-side, explicit `blk:` earns the wire's typed `read-only`=8, `..`/absolute paths carry no traversal semantics on a flat name space, and no shell verb or tool arm can route a write off-provider. The A-S1-3 truncation stays in-namespace |
| 4. D3 window independence | `shared/src/d3_session.rs` `bind`/`find`/`arm_pull`/`pull_next`/`lapse_pull` :67-173 (per-session `pull_len`/`pull_off`, `owns_fd`); `tmpfs/src/main.rs` per-fd `TFd` cursor advance-at-arm + `lapse_pull` on non-NEXT + `SESS_STAGE[idx]` per session + `TFd.generation` m-U2-2 + sessions-full proven-dead sweep :222-243; `fs_close_fd` :1235 + every `fs_copy` exit arm :1289-1363 + `vfs_bye` on every verb arm | **CONFORMANT** — pull windows are per-session, fds per-session-owned and generation-checked; a foreign session's traffic cannot lapse or observe another's window; no fd leaks on any error arm (each early return closes what it opened). The cursor-advance-at-arm semantics are what make the client-side folds lose the un-pulled tail permanently — mechanism cited inside A-S1-1 |
| 5. Ledger claim fidelity | `TRACK-U-NATIVE-USERLAND.md` `## U-ledger` rows U6..U13 vs HEAD: ops alphabet `d3_contract.rs` (READ_BULK=0x4A top op, no 0x4B); pool geometry `spawn_pool.rs:98-113` (3760/4/3888); v2 alphabet `spawn_contract.rs:105-153` (KILL=0x79, BUDGET=0x7A, ROW_WORDS=6, KILLED=3); `pm_budget` `buf[42]` :529; `D3_BULK_MAX=4096` + `SESS_STAGE` resize; U13 bounds/refusals/TCG legs (§B.5); U-corr2 sweeps + fd generation | **CONFORMANT** — every "landed" claim resolves verbatim at HEAD; `check-abi-freeze.sh` byte-identical PASS; host suite 3068/0/19; u13 sidecar's `+1808 more`/`matched=1824 shown=16` honestly recorded as `detail_missing` (TCG-unreachable, pinned structurally) |
| 6. grep/copy arithmetic | `fs_copy` :1329-1367 (`want=min(4096,flen-copied)`, `n<want`→Err(io)+delete-dst, `buf[..want]` never the pad); `cmd_grep` :1664-1722 (`shown < GREP_ROW_MAX` delivers 16, `matched - shown` exact `+N more`, `ltrunc`→` +trunc`, last-line-without-newline counted once :1700); `grep_row` :1584-1590 | **findings-filed** (A-S1-2) — the caps themselves are exact, no off-by-one, marker parity holds; the arithmetic that fails is the pull's byte count (`n` can lie under a fold, and `n = got*8` counts the ≤7-B stage pad as file bytes scanned) |

## B. Surface dispositions

### B.1 — Verb bounds completeness: **findings-filed** (A-S1-1, A-S1-2)

Walked every verb's byte/row/line accounting and every pull leg's
terminator classification.

- **Byte/row/line caps hold as designed:** `cp`/`mv` bound the copy at
  `flen > COPY_MAX_BYTES → file-too-large` *before* dst is touched
  (:1293-1298), bound each window `want=min(D3_BULK_MAX, flen-copied)`
  and each write to exactly `want` — the staged pull's ≤7-B pad never
  lands (:1324-1330, :1351); `write`/`append` are input-bounded by
  `LINE_CAP=128` lines and `D3_VFS_WRITE_BYTES=40` ops; `grep` refuses
  `pat.len() > GREP_PAT_MAX=64` before a door opens (:1602-1604),
  prints at most `GREP_ROW_MAX=16` rows then one `+N more` marker,
  stages `GREP_LINE_MAX=160` per matched line then ` +trunc`;
  `stat`/`tail`/`ls` are one-word/one-window/multi-row bounded;
  `ps`/`status`/`pm_budget` bound rows by the provider's own declared
  count (`total = count * SPAWN_ROW_WORDS`, `buf[42]` for 30 words);
  `run`/`kill`/`status` bound the pid operand at ≤20 digits with
  checked arithmetic (:252-265).
- **No leg can *exceed* its bound via chunked pulls** — every
  chunk-bounded consumer caps the request size or the consumed rows;
  the wire's own stage bound is `D3_BULK_MAX=4096`.
- **The residual class is the pull *fold*, not an over-delivery:**
  the shell's hand-rolled pull loops never adopted the corrected
  `pull_bounded`/`spawn_pull_word` machinery the crate they link
  already carries (`userland_rt/src/lib.rs:486-554`) — every fold
  silently *truncates* (or, on two arms, misclassifies: typed-ERR as
  content; `u64::MAX-1` as row data). Filed as **A-S1-1**; the
  `cmd_grep` consumption of `vfs_read_bulk`'s deliberately-folded
  short-Ok without `fs_copy`'s `n < want` companion is **A-S1-2**.
- **U14's in-flight verbs** (`mkdir`/`touch`/`head`/`wc`/`rmdir` per
  the lane prompt) are absent at `2893ab0a` — audited against what
  exists; their `head`/`wc` shapes will ride this same machinery and
  inherit A-S1-1/A-S1-2's contract unless they adopt `pull_bounded`.

### B.2 — Typed-refusal totality: **findings-filed** (A-S1-1, A-S1-4)

Enumerated every `match`/early-return arm on the dispatch surface
(:2122-2178) and classified its output:

- **Request-level arms all emit:** every usage error prints a usage
  line; every provider absence prints `<svc> not registered`; every
  v2 ERR prints `cmd: err <tag>` through `u13_err`/`fs_err_show` with
  the COM1 marker carrying the raw code in lockstep (:661-674,
  :1217-1230); pm ERRs print `cmd: <err-tag>` via `pm_err_tag`
  (:228-248); `ask`/`tool` bind failures print `assistant not
  registered`/`HELLO refused (ERR N)`; unknown verbs print `unknown
  command:`; non-utf8 input prints `non-utf8 input dropped`;
  `quit` prints the epoch-release line. The U13 refusal lattice is
  verbatim on the wire (cp no-such-file/exists, mv moved/
  copied-but-not-moved, grep no-match/pat-bound/err-not-found, the
  bare-name gates, `read-only` on `blk:`).
- **The silent arms are the folds** — the file-level enumeration:
  `fs_ls`'s mid-row fold drops the containing dirent silently
  (:691-693); `vfs_cat_body`'s folds end the window and resume at an
  advanced cursor (:863-874); `cmd_tail`'s fold ends the window
  silently (:1797-1798); `pm_ps`'s fold truncates the table
  (:502-504); `cmd_status` on a short pull prints *nothing*
  (:420-422); `pm_budget` on non-ACK or a short pull `return`s with
  no marker (:523-534). Filed across A-S1-1 + A-S1-4.
- **Classification fidelity:** `fs_stat` (the pre-U13 twin at
  :789-806) squashes any non-CHUNK reply to `Err(D3_OP_ERR)` — `stat`
  prints `err err` on a missing file where `fs_stat_typed` exists;
  `vfs_cat_body`'s request-level ERR arm `break`s with no code print
  though the docstring claims the refusal lands in the marker stream.
  Filed as A-S1-5 (note).

### B.3 — R-U-4 write scope: **CONFORMANT**

- `resolve_ns` (:608-616) is a closed alphabet — `tmp:`→tmpfs,
  `blk:`→vfs, bare→vfs — no verb can name an unregistered or
  un-routable namespace; there is no assist/registry namespace door in
  the shell's vocabulary.
- The write-path verbs demand the explicit `tmp:` prefix: `write`,
  `append`, `rm`, `cp`-dst, `mv`-dst all refuse bare names client-side
  (`svc == "vfs" && !name.starts_with("blk:")` — the gate's shape is
  identical on all five); an explicit `blk:` operand reaches the vfs
  provider and earns the wire's typed `read-only` ERR (code=8) at
  `vfs_server/src/main.rs:818-820` — the R-U-4 evidence on the wire.
- **No traversal surface exists:** the name space is flat — provider
  `name_from_words`/`file_index` treat the ≤32-B operand verbatim as a
  key, never as a path; `..`, `/`, and absolute-looking operands name
  a flat entry, never an ancestor. `mv` cross-namespace is a
  copy+delete (the honest `copied-but-not-moved <reason>` verdict);
  `cp` into a non-tmpfs dst ends at the provider's typed refusal.
- The tool layer's single write arm `exec_write` binds `"tmpfs"`
  verbatim (`toolcall.rs:927`), gated by `mem_name_ok` +
  `TOOL_WRITE_TEXT_MAX` + the `mem_census`/`MEM_FILES_MAX` hold
  (:841-908) — never a wider authority.
- The A-S1-3 name-truncation gap is in-namespace: the truncated name
  still resolves through `resolve_ns`'s closed alphabet to the same
  provider — it can alias a different *file*, never a different
  *authority*.

### B.4 — D3 window independence: **CONFORMANT**

- Sessions are per-tid (`D3SessionTable::bind`/`find`,
  `d3_session.rs:67-99`); the pull state lives *on the session*
  (`pull_len`/`pull_off`, `arm_pull`/`pull_next`/`lapse_pull`
  :144-173), the staged bytes live in a per-session `SESS_STAGE[idx]`
  — a foreign session's ops cannot lapse, observe, or interleave this
  session's window. `pull_next` serves `stage[off..off+8]` and
  advances `pull_off += 8`; exhaustion or lapse serves only DONE.
- fds are per-session-owned (`owns_fd`, `d3_session.rs:109-114`) and
  generation-checked on tmpfs (`TFd.generation` must match
  `TFile.generation` — the m-U2-2 DELETE→CREATE anti-alias);
  `serve_op` lapses the pull on any non-NEXT op (`tmpfs` :346-348) so
  no stale window outlives an op boundary.
- The sessions-full sweep reaps only proven-dead tids (liveness probe
  at `tmpfs` :222-243; same shape on `vfs_server`) — parked-but-alive
  is a legitimate lease per the contract ruling.
- **fd lifecycle on error arms is complete:** `fs_copy` closes `sfd`
  on every early return (:1289, :1304, :1311, :1319) and closes both
  fds on the exit arm (:1362-1363); every `cmd_*` verb calls
  `vfs_bye(ep, fd)` + `cnode_revoke(ep)` on every arm; the tool
  layer's `vfs_release`/`pm_release` do the same. No fd or door leaks.
- The *reason the client-side folds matter* is the provider's
  cursor-advance-at-arm: `D3_VFS_READ`/`READ_BULK` copies
  `arena[cursor..cursor+n]` into the session stage **and advances the
  fd cursor at arm time** — an un-pulled window tail is a genuine,
  permanent hole on that fd, never a resend. That mechanism (correct
  on the provider side — the contract's `lapse` rule) is what turns
  every A-S1-1 fold into silent data loss rather than a retry.

### B.5 — Ledger claim fidelity: **CONFORMANT**

Every U-ledger "landed" claim re-verified verbatim at `2893ab0a`:

- **U6:** additive v2 band 0x44..0x49 (LS/STAT/SEEK/CREATE/WRITE/
  DELETE) over the byte-stable v1 band 0x40..0x43 — all consts present
  (`d3_contract.rs`); blk's write ops refuse `read-only` on the wire.
- **U8:** `SPAWN_OP_KILL=0x79`, `SPAWN_OP_BUDGET=0x7A`,
  `SPAWN_VERSION=2` (MIN=1/MAX=2 negotiate), `SPAWN_ROW_WORDS=6`,
  `SPAWN_BUDGET_ROW_WORDS=6`, `SPAWN_STATE_KILLED=3`, contiguous ERR
  alphabet — all verbatim.
- **U.11:** `SPAWN_POOL_BASE=3760`, `MAX_SPAWNED_PROGRAMS=4`,
  `SPAWN_POOL_LIMIT=3888` (=3760+4·32, ≥208-slot headroom to 4096);
  `pm_budget`'s pull buffer is `buf[0u64; 42]` — the 24→42 relocate
  held.
- **U.12:** `D3_VFS_READ_BULK=0x4A` (the vfs band's top op — no 0x4B
  minted), `D3_BULK_MAX=4096`, `SESS_STAGE` per-session bulk stage,
  `vfs_read_bulk` drains NEXT→DONE with the typed code surfaced.
- **U13:** `COPY_MAX_BYTES=8192 = TMPFS_FILE_CAP` (=64KiB/8, verbatim);
  `GREP_PAT_MAX=64`/`GREP_ROW_MAX=16`/`GREP_LINE_MAX=160`; the whole
  refusal lattice's strings present verbatim (`cp: no-such-file`,
  `cp: exists`, `mv: moved`, `mv: copied-but-not-moved read-only`,
  `grep: no-match`, `grep: pattern exceeds the 64-byte bound`, `grep:
  err not-found`, `bare names are read-path`, `name exceeds the
  32-byte wire bound`); `fs_stat_typed` exists beside lossy `fs_stat`;
  `con_write_utf8`/`grep_row`/`u13_err` all at anchor; the u13 TCG
  sidecar records every claimed chain `present_in_order` + all 9
  order-pairs + the honestly-missing `+1808 more`/`matched=1824`
  (TCG-unreachable, pin-verified); `check-abi-freeze.sh` byte-identical
  PASS at HEAD.
- **U-corr2:** the proven-dead sweep (pm HELLO-collision + both
  providers' sessions-full admission), the generation-checked tmpfs
  fd, and the tid-class `forbidden` gate all at anchor.

### B.6 — grep/copy arithmetic: **findings-filed** (A-S1-2)

- **No off-by-one:** `shown < GREP_ROW_MAX` delivers exactly 16 rows;
  the remainder prints `+(matched-shown) more` — the count is exact
  (:1718-1721). `GREP_LINE_MAX` truncation marks ` +trunc` — the same
  `+`-marker family as `+N more`/`+? more` (:1584-1590). A last line
  with no trailing newline is counted once (:1700-1706). `fs_copy`'s
  `want=min(4096, flen-copied)` writes exactly `want` — never the
  wire's ≤7-B tail pad (:1330, :1351).
- **The arithmetic that can lie is the pull's byte count:**
  `vfs_read_bulk` returns `Ok(got*8)` on the fold classes (Ambiguous/
  Lapsed) — `cmd_grep` consumes `n` without `fs_copy`'s `n < want`
  bound, so a folded window's hole is never detected; and `n = got*8`
  counts the last window's ≤7-B stage pad as file bytes — the pad is
  scanned as content (a pad byte can add a `\n` or pattern byte to the
  tail-state arithmetic). Both filed under A-S1-2; the second arm is
  narrow (single-window NUL-residue pads can't fabricate an ASCII
  match; multi-window residue carries the file's own bytes).
- `cat`'s `approx-bytes=`/`bulk_reads=`/`chunked_equiv=` markers are
  honest arithmetic — word-granular, `+511)/512` for the equiv count
  (:882-885) — the pad is documented, never hidden.

## Findings

#### A-S1-1 — the shell's hand-rolled pull legs never adopted the corrected `pull_bounded`/`spawn_pull_word` machinery: sentinel-aliased data words and lapsed NEXT replies fold silently mid-window across `ls`/`cat`/`tail`/`ps`/`status`/`budget` (minor — fail-open/data-integrity, the m-G3-1/A-G1-1 class on the unconverted consumers)

- **surface:** `shell/src/main.rs` — `fs_ls` :689-717 (fold at
  :691-693); `vfs_cat_body` :838-892 (fold at :863-866); `cmd_tail`
  :1794-1802; `pm_ps` :497-511; `pm_pull_words` :463-477;
  `cmd_status` :408-419; `pm_budget` :520-534. The corrective
  machinery the shell links but never calls for these legs:
  `userland_rt/src/lib.rs` `pull_bounded` :486-535,
  `d3_pull_word`/`spawn_pull_word` :446-481, `d3_pull_bounded` :541;
  already adopted by `fs_copy`/`cmd_grep` via `vfs_read_bulk` :568-593
  and end-to-end by the tool layer (`toolcall.rs` `ls_rows`
  :412-475, `exec_cat`, `exec_ps`/`exec_status`, `mem_census`).
- **stream:** the NEXT-pull data plane — staged payload words
  interleaved with the wire's terminator alphabet on every listing,
  content, and table leg the shell prints.
- **reach:** every pull is hand-rolled sentinel tests
  (`w == D3_OP_DONE || fs_is_err(w)`; `wc == DONE || wc == ERR`;
  `w == u64::MAX`) — two distinct defect arms inside one class:
  (a) **sentinel-aliased payload:** `fs_ls` applies the fold to
  *every* pulled word including dirent payload — a file named `5`
  (word0 = 0x35 = `D3_OP_DONE`) or `7` (0x37 = `D3_OP_ERR` low-32), a
  `byte_len` of 53/55, or a `u64::MAX/MAX-1` lapse folds the listing
  mid-row — the containing row is dropped and every later row never
  prints. On the pm side `spawn_reply_split`'s low-32 class means a
  proc row word = 0x77/0x78 — a program named `w`/`x`, or pid 119/120,
  folds `ps`/`status` at that row. `vfs_cat_body`'s fold
  (`w == D3_OP_DONE || w == D3_OP_ERR || w == u64::MAX ||
  w == u64::MAX - 1`) folds sentinel-shaped *content* words the same
  way, and because the provider advanced the fd cursor at arm time
  (§B.4), the outer `loop` re-arms `READ_BULK` and resumes *after* the
  lost tail — a real, silent hole in the delivered content.
  (b) **misclassification arms:** `vfs_cat_body`'s `w == D3_OP_ERR`
  catches only the *bare* 0x37 — a **typed** ERR
  (`D3_OP_ERR | code<<32`) is `!= 0x37`, lands as a data word, and
  `con_write`s 8 raw bytes into the user's console (the refusal reads
  as content, then DONE ends it); every pm loop tests `w == u64::MAX`
  but not `u64::MAX - 1` — `CALL_TIMEOUT` (MAX-1) survives the fold
  into `spawn_reply_split` (low-32 = 0xFFFFFFFE ≠ DONE/ERR) and is
  stored as a row word, printing `pid 18446744073709551614 ? ...` as
  a live proc row. `cmd_status`'s `got < SPAWN_ROW_WORDS` drops the
  partial row and prints nothing; `pm_budget` on non-ACK or a short
  pull `return`s silently — the footer just vanishes.
- **bound analysis:** bounded read-path fidelity — the folds truncate
  or mislabel authoritative output (a listing/table/content stream
  presented as complete); no authority moves, no write path, no
  OOB read/write, the sessions' own windows never bleed across
  (§B.4). Deterministic in-tree arms: `ls` on a 53-byte file or a
  file named `5`; `ps` once pid 119/120 exist or a program named `w`.
- **severity + trigger sketch:** **minor** — the same class
  m-G3-1/A-G1-1 filed on the corrected legs; the shell legs are the
  unconverted remainder the a-g1-corr corrective never reached.
  Trigger is TCG-observable where the fold is data-driven (write a
  53-byte file, `ls` — it vanishes), TCG-pacing for the lapse arms
  (the U13 1.18-MB drain already lapses mid-scan on this box —
  request-level that time; the NEXT-pull variant is the same class
  through the uninstrumented fold). Observability: partially
  static-only (the name/pid arms are deterministic host-side
  arithmetic; the lapse arms need TCG timing).
- **owner suggestion:** convert the six legs to the machinery the
  crate already carries — `d3_pull_bounded`/`spawn_pull_word` with
  the per-leg boundary rule the tool layer settled (armed-length
  known → sentinel-inside = `refused wire-ambiguity`; armed-length
  unknown → boundary `Ambiguous` = `+? more`, mid-row = proven
  collision refused). `vfs_cat_body` should also classify
  `fs_is_err(w)` (typed ERR) instead of `w == D3_OP_ERR` (bare), and
  the pm legs should fold `MAX-1` identically.
  Audit lane does not fix.

#### A-S1-2 — `cmd_grep` consumes `vfs_read_bulk`'s folded short-`Ok` with no `n < want` bound: a mid-window lapse or sentinel-alias lands a silent hole in the scan, and `n = got*8` counts the ≤7-B stage pad as file bytes (minor — wrong-verdict class on the fold's residual)

- **surface:** `shell/src/main.rs` `cmd_grep` :1647-1697 — the
  `userland_rt::vfs_read_bulk(ep, fd, D3_BULK_MAX, &mut buf)` call at
  :1648-1653, the `n == 0 → break` EOF test at :1660-1661, and the
  `buf[..n]` scan at :1663; the contract it consumes at
  `userland_rt/src/lib.rs:576-592` (`PullDrain::Ambiguous{got,..}|
  Lapsed{got} => Ok((got*8).min(buf.len()))` — "the honest byte
  count", caller must bound `n`); the sibling that does it right —
  `fs_copy`'s `n < want → Err(io) + fs_delete(dst)` :1341-1349.
- **stream:** grep's verdict channel — `no-match`/`matched`/`+N more`
  is presented as the file's true answer.
- **reach:** a TCG-pacing lapse or sentinel-aliased content word
  mid-window returns `Ok(got*8)`: `got==0` → `n==0` → the loop breaks
  as clean EOF on a file with bytes remaining → `grep: no-match` on
  a file that *does* match, or an undercounted `+N more`;
  `0<got<want` → the partial window is scanned, the next `READ_BULK`
  re-arms at the already-advanced cursor → the un-pulled tail is
  never scanned. `fs_copy` carries the companion `n < want` check
  because it STAT'd the length first; `cmd_grep` never STATs, so it
  cannot distinguish the folded window from the file's true last
  window — the count arithmetic is then wrong *silently*, and the
  `Ok(got*8)` pad arithmetic adds ≤7 stale stage bytes to `n` on the
  file's last window (scanned as content; NUL-residue on single-
  window files, the file's own earlier-window bytes on multi-window).
- **bound analysis:** bounded to the verdict's correctness — no
  authority moves; the rows printed are real matches, the lie is in
  the *absence* (missed matches, a wrong `no-match`, an undercounted
  `+N more`, a phantom pad-byte line/match).
- **severity + trigger sketch:** **minor** — same fold class as
  A-S1-1 but on the *corrected* consumer's contract: `vfs_read_bulk`
  documents the caller-must-bound-`n` rule (:576-583 names the `cp`
  STAT-then-`n<want` convention) and grep is the consumer that
  doesn't. Trigger: the TCG pacing lapse that already fires on the
  model.gguf drain (recorded `refused` + `grep: err code=4294967295`
  when it hit the request leg; the NEXT-pull variant through this arm
  is silent), or sentinel-shaped binary content (`model.gguf`-class
  data — a word `0x35`/`0x37`-aliased mid-window).
- **owner suggestion:** apply the cp contract — STAT the file first
  so `want=min(D3_BULK_MAX, flen-scanned)` makes `n < want` a real
  anomaly (refuse `io` like fs_copy), or land an armed-length leg
  (`d3_pull_bounded` with `usize::MAX` like `mem_census`) and refuse
  the ambiguity with the `+? more`-class marker the tool layer
  settled. Either way the pad arm fixes itself — `n` stays the
  file's true bytes. Audit lane does not fix.

#### A-S1-3 — `rm`/`append`/`stat`/`tail`/`run` carry no `VFS_NAME_CAP` gate: `ServiceName::from_str` truncates a >32-B operand verbatim, so a destructive op silently resolves a *different* file than the one typed (minor — silent wrong-object mutation, bounded to in-namespace prefix collisions)

- **surface:** `shell/src/main.rs` — the gated verbs' shared check
  `path.len() > VFS_NAME_CAP || path.is_empty()` present on `cmd_ls`
  :944, `cmd_cat` :997, `cmd_write` (same arm), `cmd_cp` :1385-1391,
  `cmd_mv` :1468-1474, `cmd_grep` :1607-1610; **absent** on `cmd_rm`
  :1140-1168, `cmd_append` :1088-1137, `cmd_stat` :1730-1758,
  `cmd_tail` :1762-1810; `cmd_run` :318-354 truncates the program
  name the same way (its operand isn't ns-prefixed, so the gate shape
  differs, but the truncation arm is identical); the truncating
  callee `libveridian/src/ipc.rs` `ServiceName::from_str` (:13 —
  verbatim ≤32-B copy, no charset/length verdict back).
- **stream:** the operand→provider name resolution — the console line
  prints the operand verbatim (`rm <33-B operand>`) while the wire
  carries its 32-B truncation.
- **reach:** `rm tmp:<33+B>` → `fs_delete` on the truncated name → a
  colliding ≤32-B-named file is **deleted** silently (the console
  shows the operand the user typed, never the name resolved);
  `append` **writes** to it; `stat`/`tail` **read** it; `run`
  resolves the truncated `user-<truncated>.elf` member (spawns the
  wrong program if the stem collides, else typed `no-such-program`).
- **bound analysis:** bounded to prefix-collision inside the flat
  name space on the routed provider — `resolve_ns`'s closed alphabet
  holds (R-U-4 itself is intact: the truncated name still lands on
  the same provider, never off-namespace); the lie is object
  identity, not authority. rm/append are the mutating arms;
  stat/tail read wrong-object content; run spawns a different member.
- **severity + trigger sketch:** **minor** — a destructive verb
  resolving a different object than typed, silently, where the six
  gated verbs already prove the intended bound. Trigger is
  deterministic host-side arithmetic: `write tmp:<32 a's> x`, then
  `rm tmp:<32 a's>Z` (33 chars) deletes the 32-a file and prints the
  33-char operand. No sentinel or lapse needed.
- **owner suggestion:** hoist the shared gate — the `path.len() >
  VFS_NAME_CAP || path.is_empty() → "<verb>: name exceeds the 32-byte
  wire bound"` arm exists verbatim on six verbs; run it on every
  operand that names a provider object (and bound `run`'s operand at
  the member-name bound). Audit lane does not fix.

#### A-S1-4 — empty-output arms: `cmd_status` on a short pull and `pm_budget` on non-ACK/short pull print nothing at all — silent arms on verbs whose contract is "every error arm emits" (note — observability gap)

- **surface:** `shell/src/main.rs` — `cmd_status` :408-422
  (`got == SPAWN_ROW_WORDS` gates the only print; a partial row drops
  silently, no marker); `pm_budget` :520-534 (`class != ACK →
  return;`, `got < SPAWN_BUDGET_ROW_WORDS → return;` — the budget
  footer vanishes from `ps` with no marker).
- **stream:** the console's status/budget channel — silent is
  indistinguishable from "no such pid"/"no budget data" on these two.
- **reach:** a folded or lapsed pull (the A-S1-1 arms) or any short
  reply lands here — the verb exits clean with empty output.
- **bound analysis:** none — no data plane moves; the gap is the
  missing marker.
- **severity + trigger sketch:** **note** — typed-refusal totality is
  a contract the rest of the surface keeps (`pm: door absent`,
  `status: <err-tag>`, `con_read ERR=` once per streak are all
  printed); these two arms print zero bytes. Folded into the same
  corrective as A-S1-1 when the legs convert.
- **owner suggestion:** a one-word marker on the failure arms
  (`status: pull lapsed`/`budget: <err-tag>`) matching the surface's
  own idiom. Audit lane does not fix.

#### A-S1-5 — marker fidelity: `cmd_stat` rides the lossy `fs_stat` (squashes the typed code → `stat: err err` even on `not-found`) while `fs_stat_typed` exists, and `vfs_cat_body`'s docstring claims a COM1 marker the code never prints (note — documented-vs-actual)

- **surface:** `shell/src/main.rs` — `fs_stat` :789-806 (any
  non-CHUNK first reply → `Err(D3_OP_ERR)`, discarding the typed
  code — "the U13 record's own `fs_stat_typed` twin was written
  because `fs_stat` discards the first word's typed code" — `stat`
  still uses the lossy one at :1742); `vfs_cat_body` :823-836's
  docstring claims "the wire refusal is never silent — it lands in
  the COM1 marker stream even when `cat` itself just stops" while the
  request-level `r != D3_OP_CHUNK` arm :852-860 `break`s with no code
  print (the trailing `bulk_reads=`/`chunked_equiv=` marker records
  counts, not the refusal class).
- **stream:** the user-visible error tag + the COM1 audit marker —
  both exist, both are mislabeled or absent for the arm they describe.
- **reach:** `stat tmp:missing` prints `stat: err err` (code 0 → the
  `_` tag) where `grep`/`cp` on the same file print `not-found`;
  `cat` on a mid-read ERR prints the byte-count marker with no
  refusal class.
- **bound analysis:** none — fidelity only.
- **severity + trigger sketch:** **note** — the refusal is still
  *an* `err` (typed family, wrong tag) and the marker exists (wrong
  content) — the same classification the assist cycle filed as notes.
  Deterministic TCG/host trigger: `stat` a missing name.
- **owner suggestion:** point `cmd_stat` at `fs_stat_typed` (the
  exists-vs-other distinction is already its contract) and either
  print the ERR code on `vfs_cat_body`'s non-CHUNK arm or correct
  the docstring to name the actual marker. Audit lane does not fix.

## C. Coverage matrix (leg × bound class — the client-executed surface)

| leg | pull classification | name bound | byte/row cap | typed refusal | fd/epoch lifecycle |
|---|---|---|---|---|---|
| `fs_ls` (:680-717) | **✗** A-S1-1 raw fold on payload words | ✓ `VFS_NAME_CAP` on `ls <name>` | ✓ provider-row bound | ✓ `fs_err_show` on the request arm | ✓ `vfs_bye`+`cnode_revoke` all arms |
| `vfs_cat_body` (:838-892) | **✗** A-S1-1 fold + typed-ERR-as-data + lapse-hole | n/a (fd) | — wire-bound stream | **n** A-S1-5 request-ERR arm silent | ✓ caller closes |
| `cmd_tail` pull (:1794-1802) | **✗** A-S1-1 fold | **✗** A-S1-3 | ✓ `VFS_READ_WINDOW` one window | ✓ `fs_err_show` | ✓ `vfs_bye` all arms |
| `fs_stat` / `fs_stat_typed` (:789-806,:1243-1264) | ✓ 2-word drain + disarm | — callee | ✓ fixed 16-B stage | **n** A-S1-5 lossy squash | ✓ (session scope) |
| `fs_copy` (:1271-1368) | ✓ bounded via `vfs_read_bulk` + `n<want` | ✓ dual-operand gate | ✓ `COPY_MAX_BYTES`+`want` | ✓ every arm incl. partial-dst delete | ✓ `fs_close_fd` both fds all arms |
| `cmd_cp`/`cmd_mv` (:1374-1554) | (via `fs_copy`) | ✓ | ✓ | ✓ lattice verbatim + `copied-but-not-moved` | ✓ dual-epoch held + released |
| `cmd_grep` (:1597-1727) | **✗** A-S1-2 folded `Ok` un-bounded + pad scan | ✓ `VFS_NAME_CAP`+`GREP_PAT_MAX` | ✓ `GREP_ROW_MAX`+`GREP_LINE_MAX`+`+N`/`+trunc` | ✓ `u13_err` incl. post-scan `read_err` | ✓ `vfs_bye` all arms |
| `pm_ps`/`pm_pull_words`/`cmd_status`/`pm_budget` (:408-534) | **✗** A-S1-1 fold + MAX-1 slip | — | ✓ provider-declared rows/`buf[42]` | **✗** A-S1-4 silent empty arms | ✓ `pm_close` all arms |
| `cmd_write`/`cmd_append`/`cmd_rm` (:1035-1168) | — request ops | ✓ write only; **✗** A-S1-3 on append/rm | ✓ `LINE_CAP`+`D3_VFS_WRITE_BYTES` | ✓ `fs_err_show` | ✓ `vfs_bye` all arms |
| `cmd_stat` (:1730-1758) | (via `fs_stat`) | **✗** A-S1-3 | ✓ | **n** A-S1-5 `err err` squash | ✓ |
| `cmd_run`/`cmd_kill`/`cmd_status` reqs (:318-424) | — request ops | **✗** A-S1-3 on `run` name | ✓ `parse_pid` ≤20 checked | ✓ `pm_err_tag` closed alphabet | ✓ `pm_close` all arms |
| `cmd_ls`/`cmd_mounts`/`cmd_ps` (`:897-987,:2063-2120`) | (via `fs_ls`) | ✓ | — probe arms | ✓ honest `absent`/`not registered` | ✓ revoke on every probe |
| `toolcall` legs (`ls_rows`/`exec_cat`/`mem_census`/`exec_write`/`exec_ps`/`exec_status`) | ✓ `pull_bounded`/`PullDrain` boundary rule all arms | ✓ `mem_name_ok`/`TOOL_*` bounds | ✓ `TOOL_ROW_MAX`/`TOOL_RESULT_MAX`/`TOOL_WRITE_TEXT_MAX` | ✓ `refused wire-ambiguity` code=0 + typed codes | ✓ `vfs_release`/`pm_release` all arms |
| `d3_session`+tmpfs pull/fd machinery | ✓ per-session `pull_len`/`pull_off`, lapse-on-non-NEXT | ✓ 32-B verbatim names | ✓ `D3_VFS_SESS_STAGE`/`BULK_MAX` stage | ✓ typed ERR every op arm | ✓ `owns_fd`+generation+proven-dead sweep |

## D. Reproduction notes

Re-run at `2893ab0a`, neutral cwd, `RUST_MIN_STACK=16777216`:

- host suite `kernel/tests/r01a-host`: **see sidecar for the at-HEAD
  count + this lane's pins** — gate is ≥3000 + new pins, 0 failures.
- `tools/check-abi-freeze.sh`: **PASS, exit 0** (byte-identical
  manifest — no wire change landed).
- Source reads only — no kernel/userland code changed; the branch
  adds docs + pins + ledger row + sidecar.
- A-S1-1's deterministic arms reproduce by wire arithmetic alone:
  `write tmp:<53-byte file>` then `ls tmp:` drops that row (its
  `byte_len` word `0x35` folds as `D3_OP_DONE`); a file named `5`
  folds at its name word; `ps` folds on pid `0x77`/`0x78` or a
  program named `w`/`x`; `run`-class NEXT timeouts print
  `pid 18446744073709551614`. A-S1-3's is pure name arithmetic:
  `write tmp:<32 a's> x` then `rm tmp:<32 a's>Z` deletes the
  32-a file. No TCG run needed to derive either — the pins fix the
  arithmetic host-side; TCG legs would only name the timing.
- The u13 TCG sidecar (`u13-utils.cmd.txt`) is the honest evidence:
  every claimed leg `detail_found`, `+1808 more`/`matched=1824
  shown=16` honestly `detail_missing` (the TCG-unreachable drain),
  `iter1_exit_status=124` the designed timeout. `u14-*.cmd.txt`
  absent — in flight, per the lane prompt.

## E. Findings summary

| id | surface | file:line | severity | observability |
|----|---------|-----------|----------|---------------|
| A-S1-1 | hand-rolled pull legs — `fs_ls`/`vfs_cat_body`/`cmd_tail`/`pm_ps`/`pm_pull_words`/`cmd_status`/`pm_budget` | `shell/src/main.rs:691-693`,`:863-874`,`:1794-1802`,`:497-511`,`:463-477`,`:408-422`,`:520-534`; corrective machinery un-reached at `userland_rt/src/lib.rs:446-554`; cursor-at-arm mechanism `tmpfs/src/main.rs`+`shared/src/d3_session.rs:144-173` | **minor** — sentinel-alias/lapse folds silently truncate authoritative output; typed-ERR-as-data and `MAX-1`-as-row-data misclass arms | partially deterministic (`ls` on 53-B file / name `5`; `ps` on pid 119/120 or name `w`/`x`); lapse arms TCG-pacing |
| A-S1-2 | `cmd_grep` consumes folded `Ok` unbounded + pad scan | `shell/src/main.rs:1648-1697`; `userland_rt/src/lib.rs:576-592`; sibling `fs_copy` `n<want` `:1341-1349` | **minor** — wrong `no-match`/undercount verdict on a folded window; ≤7-B pad scanned as content | TCG-pacing (lapse) or binary sentinel-shaped content |
| A-S1-3 | missing `VFS_NAME_CAP` on `rm`/`append`/`stat`/`tail`/`run` | `shell/src/main.rs:1140-1168`,`:1088-1137`,`:1730-1810`,`:318-354`; truncating `ServiceName::from_str` `libveridian/src/ipc.rs:13` | **minor** — >32-B operand silently resolves a different in-namespace object (delete/write/read/spawn) | deterministic host-side arithmetic |
| A-S1-4 | silent empty-output arms | `shell/src/main.rs:420-422`,`:523-534` | **note** — `status`/`budget` print zero bytes on short/non-ACK pulls | TCG-pacing or fold-driven |
| A-S1-5 | marker fidelity — lossy `fs_stat`, cat docstring overclaim | `shell/src/main.rs:789-806`,`:1742`,`:823-836`,`:852-860` | **note** — `stat: err err` on `not-found`; `cat` ERR arm carries no class to the marker stream | deterministic (`stat` a missing name) |

Counts: 0 critical / 0 major / 3 minor / 2 notes.

## F. Context register (documented, sanctioned, bounded — not findings)

- **`vfs_read_bulk`'s folded short-`Ok`:** the Ambiguous/Lapsed→
  `Ok(got*8)` fold is the recorded contract — "the honest byte
  count" — with the caller-must-bound-`n` rule named verbatim at
  `lib.rs:576-583` and honored by `fs_copy`. The un-bounded consumer
  is the filed gap (A-S1-2), not the fold itself.
- **Cursor-advance-at-arm:** the provider stages `cursor..cursor+n`
  and advances the fd cursor at arm time (`tmpfs` READ/READ_BULK
  arms; `lapse_pull` on non-NEXT per the contract's lapse rule) —
  correct provider posture; it is the *client-side* fold that turns
  an un-pulled tail into a silent hole, so the mechanism is cited
  inside A-S1-1 rather than filed.
- **`approx-bytes=`/`bulk_reads=`/`chunked_equiv=`:** word-granular
  honest arithmetic — the 8-B tail pad is documented on the wire and
  printed as approximate; `cat` writes raw undecoded bytes while
  `con_write_utf8`/`grep` carry the `<nutf8>` class — the recorded
  posture.
- **`pm_ps` → registry-probe fallback:** `ps` on an absent pm door
  prints the probe table ("domains by registry probe") — the
  documented honest degradation, not a silent arm.
- **The tool layer's `+? more`/`refused wire-ambiguity`:** the
  can't-know boundary arms (`exec_cat` unarmed pull, `mem_census`
  boundary-DONE) are the recorded ambiguity class — the correction's
  settled shape, consistent.
- **`CONSOLE_VERSION` `payload != 0` HELLO gate:** the epoch-grant
  flag is the reply's payload — read as bound, not minted authority.

## G. Gaps (named honestly)

- **No TCG leg exercises the fold arms' deterministic repros** — the
  pins fix the arithmetic host-side (a 53-byte file's `byte_len`
  word is `0x35`; `ServiceName::from_str` truncates at 32) but the
  scripted U13 session never lands a `5`-named or 53-byte file under
  `ls`, a `w`/`x` program or pid 119/120 under `ps`, or a >32-B
  operand under `rm`/`append`. Host-shape reproducers carry the
  proof (r_s_audit1).
- **The NEXT-pull lapse variant is proved by mechanism, not
  observed** — the recorded TCG lapse (`u13-utils`: `refused` +
  `grep: err code=4294967295`, exit 124) fired on the *request* leg;
  a NEXT-pull lapse under the same pacing is the same deadline class
  through the uninstrumented fold, but no recorded log shows it.
- **`head`/`wc`/`mkdir`/`touch`/`rmdir` (U14) are in flight** — the
  lane audited what exists at `2893ab0a`; their pull/fold shapes land
  under a re-audit when the U14 diff lands (the `n < want`/STAT
  contract applies to them as it does to `grep`).
- **Parallel lanes:** `a-i1-corr` (init/kernel/registry — disjoint
  files) and `G13` (`user/ask/` — disjoint) are in flight — read,
  never edited; deltas against those files land under a re-audit.
- **`assitant`/`user/*` program surfaces** (the `user/ask`,
  `user/fetch` clients) share `userland_rt`'s machinery but aren't
  the commissioned surface — covered only where the shell/tool
  layer's anchors touch the same helpers.

## H. Recommendations (corrective lane shapes)

- **A-S1-1 → a pull-conversion corrective:** convert the six
  hand-rolled legs to `d3_pull_bounded`/`spawn_pull_word` — the
  per-leg rule already settled on the tool layer (armed-length
  known → sentinel-inside is `refused wire-ambiguity`; unknown →
  boundary `Ambiguous` = `+? more`, mid-row sentinel = proven
  collision refused). While inside: `vfs_cat_body` classifies with
  `fs_is_err(w)` (typed ERR included), and the pm legs fold
  `u64::MAX - 1` alongside `u64::MAX`.
- **A-S1-2 → land the grep bound:** STAT the file (`fs_stat_typed`)
  so `want = min(D3_BULK_MAX, flen - scanned)` turns a folded window
  into a typed `io` refusal — the `fs_copy` contract verbatim — or
  pull the window via `d3_pull_bounded(usize::MAX)` like
  `mem_census` and emit the ambiguity marker.
- **A-S1-3 → hoist the name gate:** run the shared `path.len() >
  VFS_NAME_CAP || path.is_empty()` check on every operand that names
  a provider object (rm/append/stat/tail today; `run` gets the
  member-name bound). One helper, six callers.
- **A-S1-4 → print the missing markers** inside the same corrective
  — the surface's own `…: <err-tag>` idiom.
- **A-S1-5 → point `cmd_stat` at `fs_stat_typed` and fix the
  docstring** (or add the code print the docstring promises).
- **Process:** the fold class now spans three audits (m-G3-1 →
  A-G1-1 → A-S1-1) — the conversion lane should sweep every
  hand-rolled `== D3_OP_DONE`/sentinel test across client crates,
  not just this list.

## I. Verdict

**`findings-filed` — `0c/0M/3m/2n`.** The shell's commissioned
surface is honest at the request level: every op refusal is a typed
tag with a code-lockstep COM1 marker, the write scope is tmpfs-only
by construction (closed namespace alphabet + bare-name gate +
provider RO refusal + flat no-traversal names), pull windows are
per-session with generation-checked fds and complete close/revoke
lifecycle, every U-ledger claim resolves verbatim at `2893ab0a`, and
the grep/copy caps are exact. The findings are the pull legs the
a-g1-corr machinery never reached — sentinel-alias and lapse folds
that silently truncate listings, content, and process tables
(A-S1-1); the one corrected-machinery consumer that skipped its
bound contract (A-S1-2); the name-bound omissions that silently
resolve a different in-namespace object on two mutating verbs
(A-S1-3); and two fidelity notes (silent empty-output arms; the
lossy `fs_stat`/`cat` docstring). HOLD discharges:
`audit: cycle delivered — findings-filed`.
