# AUDIT-REPORT-ASSIST-TRACK-1 — the second external audit (ASSIST wire + toolcall surface)

**Engagement:** lane `audit-assist-1` — the external adversarial audit cycle
over the ASSIST wire + the G.11 client-executed tool-call surface, commissioned
by the architect under the Phase-39.2 cycle's conventions
(`docs/audits/AUDIT-BRIEF-PHASE39-39.2.md`,
`docs/audits/AUDIT-REPORT-PHASE39-39.2.md` replicated: anchors re-derived,
findings filed with file:line + reproduction shape, zero fabricated severities,
CONFORMANT never claimed without evidence).

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`8486d4a8` ("merge contrib/1"). Branch `audit/g-assist-1`. All file:line cites
are at `8486d4a8`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_g_audit1.rs`) re-derives each load-bearing
anchor at whatever HEAD it runs on.

**Adversary:** R-LDD-4 verbatim where it applies — the ASSIST wire's reachable
adversary is (a) any domain that can resolve the registered `assistant` door
(published-service input: arbitrary wire words, arbitrary timing), and (b)
adversary-authored byte content that reaches the surface — prompt bytes
(arbitrary, content-ungated, recorded into transcripts verbatim), generated
emissions parsed for `[[tool:..]]` tags, and files on the no-ACL `tmpfs`
provider. Boundary: other domains' memory, undelegated caps, the kernel.
`model.gguf` is image-author content (vfs is read-only, blk-hosted) — not a
wire adversary, so defects gated on its contents are static-only.

**Method:** read-only on source (the lane authors report + host pins + ledger
row + sidecar only). Every op's decode → bound → reply path walked in
`assistant::dispatch` (:1453-1708); every transcript parse site's failure arm
enumerated; the pull loops compared against the armed-window server semantics
in `shared/src/d3_session.rs` (:143-171) and the typed-ERR encoding
(`shared/src/d3_contract.rs` `d3_vfs_err`); every tool verb's door path walked
to its provider arms in `vfs_server`/`tmpfs`/pm. Pre-G12 shape pinned for
`userland_rt/src/toolcall.rs` (lane G12 extends it in flight — deltas are
flagged `pending-G12`, never filed).

**Verdict: `findings-filed`** — 4 findings (1 minor fail-open/data-integrity
class on the D3 pull legs, 3 notes), 0 critical, 0 major. The record moves to
`audit: cycle delivered — findings-filed (0c/0M/1m/3n)`.

---

## A. Surfaces table (anchors re-derived at `8486d4a8`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. `shared/src/assist_contract.rs` (633 ln) | wire geometry :253-297; request ops :307-347; reply alphabet :349-361; v1/v2 alphabets :365-390; closed ERR space :394-424; codec helpers :430-518; in-file conformance tests :542-633 | **CONFORMANT** |
| 2. `assistant/src/main.rs` (3196 ln) | `Session` :455-483; `LAST_SID`/`last_sid`/`record_last_sid` :211-239; `xscr_name` :243; `HIST_RING`/`hist_ring_push`/`xscr_tag` :288-360; `hist_reclaim` :371-405; `tmpfs_ep` :989; `tmpfs_write_file` :1012; `persist_transcript` :1072; `load_transcript` :1138; `turn_record_len` :832; `evict_oldest_turn` :853; `append_turn` :885; `render_splice` :919; `generate_v2` :1289; `dispatch` :1453-1708; `stage_weights` :1872-2074; `mbx_call`/`mbx_turn` :1712/:2101; door loop :3141-3179 | **findings-filed** (A-G1-1, A-G1-2, A-G1-3) |
| 3. `userland_rt/src/toolcall.rs` (839 ln) — **pre-G12 pin** | `assist_turn` :176-321; `vfs_bind`/`vfs_release` :351-374; `exec_cat` :441; `exec_ls`/`ls_rows` :505/:386; `exec_lookup` :537; `pm_bind`/`exec_ps`/`exec_status` :553/:613/:659; `exec` closed match :695-703; `tool_loop` :737-839; + `userland_rt/src/lib.rs` `vfs_read_bulk` :434-466 | **CONFORMANT — pending-G12** |
| 4. `tmpfs/src/main.rs` (623 ln) | arena bounds :74-81; `fd_alloc`/`fd_get` generation gate :306-343; `serve_op` :345-623 (WRITE cursor bounds :478-514, DELETE :599, LS bound :531-555, SEEK clamp :576-598); no-ACL posture whole-file | **CONFORMANT** (bounds as claimed; no-ACL is the recorded bound) |
| 5. callers — `shell/src/main.rs` + `user/ask/src/main.rs` | shell `ask_bind`/`cmd_ask`/`cmd_tool` :1268/:1345/:1407 (buffer sizing :1357-1360, :1434-1437); `user/ask` `ask_turn` :229-367, `tool_leg` :374-408, buffers :467-470 | **CONFORMANT** |

## B. Surface dispositions

### B.1 — `shared/src/assist_contract.rs`: **CONFORMANT**

Walked: every declared bound, the op/reply alphabets, the ERR taxonomy, and
the codec helpers' arithmetic.

- **Op decode geometry:** `ASSIST_REQUEST_WORDS=8` (:254), payload window
  `w[3..8]` = 40 B (:259-262), stage 1024 (:269), output 2048 (:273),
  `max_new` 256 (:275), sessions 4 (:266), transcript 8192 (:297). The v1
  request band is 8 ops (:365), v2 appends `SAVE` alone past the reply band
  (:380 — the "never inside v1's band" rule), reply ops are never legal
  requests (:383). In-file tests assert band/disjointness, closed ERR space,
  VB1 negotiation, closed flags, geometry (:542-633).
- **`t`-record opacity:** the contract records the G.11 choice verbatim —
  the `t\n` splice is "opaque prompt bytes" riding PROMPT/CHUNK/COMMIT
  (:244-245, doc head). Verified at code level: zero occurrences of
  `toolcall`, `assist_toolcall`, `[[tool`, or a `t\n` record parse anywhere
  under `assistant/src/` — the domain never scans turn content. The
  transcript walk is length-delimited (`[u16 ulen][u16 alen]` records,
  `turn_record_len` :832-847 — subtraction-safe, never content-scanned), so
  a malformed `t` payload cannot desync any consumer: it is recorded and
  replayed as opaque bytes end-to-end. **CONFORMANT** — the "truly opaque"
  claim holds by construction, not convention.
- **DONE-tail rule** (:97-105): staged words inside an armed pull are data
  even when equal to DONE/ERR — readers bound by `TOKEN`'s declared len.
  Verified implemented at all three ASSIST drains (m-G3-1's fix):
  `toolcall::assist_turn` `bound = out.staged` `pulled >= bound → break`
  (:277-289), `user/ask::ask_turn` (:283-295), `assistant::mbx_turn`
  (:2124-2134). Sentinel survives only on the lapsed-prompt recovery leg —
  the committed workaround, bounded by `ASK_STALE_MAX=64` — documented.
- **ASCR epoch semantics + witness model:** the `assist_history_<sid>`
  namespace, `LAST_SID` owner-keyed lineage, the 4-file retention ring, and
  the `xscr_tag` provenance witness are all as the contract documents;
  RESUME re-derives the tag over read-back bytes (:1276). The witness's
  recorded residual ("a public 64-bit mix with no key — a forger who can
  craft a collision still defeats it; it is a provenance witness, not a
  MAC") is assessed at code level in finding **A-G1-4** — consequence
  bounded, context-register class.
- **Transcript schema v1/v2 + XSCR parse:** every parse site in
  `load_transcript` (:1138-1283) refuses typed, never panics —
  `tmpfs-absent`→`fault` (:1139-1142), no lineage→`none` (:1144-1149),
  `open`→`fault` / not-found→`none` (:1155-1171), io→`fault` (:1185-1193,
  :1205-1208), over-bound→`oversize` (:1210-1216 accumulated, :1230-1235),
  header shape (magic/fmt/reserved)→`malformed` (:1240-1248),
  `pair_len > HIST_MAX` or `XSCR_HDR + pair_len > len`→`malformed`
  (:1250-1256), record walk via `turn_record_len` `None`→`malformed`
  (:1260-1266), witness mismatch→`malformed` + `cause=forgery` marker
  (:1276-1281). Load completes before the mint (:1494-1511) — a refused
  transcript mints no session (no half-open state carrying unverified
  bytes).

### B.2 — `assistant/src/main.rs`: **FINDINGS-FILED**

Walked: `dispatch` (:1453-1708) end-to-end — HELLO gates, sid/owner gates,
every op arm; the history store; the persist/load pair; the staging pull;
the mailbox evidence legs (:1712-1860, :2150-3100); `provider_server`
(:3141-3179).

- **HELLO** (:1457-1493): empty window→`malformed`, window∩server→
  `unsupported-version`, `w[3]` masked against the closed
  `ASSIST_FLAGS_KNOWN=1` then refused nonzero on a v1-negotiated epoch,
  `w[4..8]` reserved-zero→`malformed`, `w[1]` mid-u16 reserved rule
  (:1484). Idempotent re-HELLO for a bound tid returns its live sid (no
  second mint). RESUME refusal precedes the mint. Conformant.
- **sid/owner gates** (:1570-1597): `assist_op_known` else `unknown-op`;
  `w[1]` high-32 reserved→`malformed`; unresolving sid→`bad-sid` (CLOSE
  stays idempotent-ACK — sanctioned); foreign owner→`busy`. Non-NEXT op
  lapses the armed pull (A-31-BLK rule, :1595). One consequence of the
  two-stage check is filed as **A-G1-3** (sid liveness oracle) — bounded.
- **PROMPT** (:1599-1615): `byte_len ∈ 1..=40`, `max_new ∈ 1..=256` typed;
  stage = payload bytes; `s.staged = byte_len`; generate. Conformant.
- **PROMPT_CHUNK** (:1617-1631): `off > PROMPT_MAX - 40`→`oversize` — the
  bound compares `off` against the last legal start, never `off + 40` —
  the wrap-safe shape the audit asks for verbatim; `s.staged` is a
  high-water (`max(off+40)`), overlapping splices legal per contract.
  Conformant. The high-water rule means a COMMIT can include never-written
  interior bytes (stale prior-turn content, same-owner visibility only) —
  the sanctioned staged-byte-fidelity rule → context register.
- **PROMPT_COMMIT** (:1633-1649): `total ∈ 1..=1024` typed, `max_new`
  typed, **`total > s.staged`→`malformed`** — the G-corr-1 high-water
  bound stands; no sibling found (the stage is append-only per epoch,
  RESET is the only re-zero). Conformant.
- **NEXT** (:1651-1664): `!armed`→`bad-state`; cursor ≥ len → disarm +
  DONE; `min(8, out_len - out_off)` tail copy into a **zeroed** word —
  the contract's "tail padding is 0" (:40) holds verbatim. Conformant.
- **ABORT/RESET/SAVE/CLOSE** (:1665-1703): ABORT clears the stage only
  (`out_len=0`, pull disarmed); RESET clears stage+KV+history and remints
  the engine; SAVE is v2-gated (`unsupported-version` on a v1 epoch) →
  `persist_transcript`; CLOSE is idempotent + auto-persists a nonempty v2
  transcript (best-effort, marker-only on failure — sanctioned).
- **History store:** `turn_record_len` subtraction-safe at every step
  (:832-847); `append_turn` evicts whole turns only until the bounded
  store fits, else `HIST_DROP` — an over-bound single turn is dropped with
  a named marker, never a mid-token truncate (:885-911);
  `evict_oldest_turn` drops a corrupt head rather than looping on it
  (:853-878); `render_splice` bound-checks every copy with
  `need > out.len() - w → None` and the caller evicts `render`-named until
  it fits or refuses `context-full` (:919-982, :1297-1332).
- **`hist_reclaim` authority** (:371-405): DELETEs exactly
  `xscr_name(ring[0].0)` — the ring is written only by `hist_ring_push`
  inside `persist_transcript`'s Ok arm with the session-minted `s.sid`
  (:1102-1105), so the reclaim target is always an `assist_history_<sid>`
  the domain itself persisted — **own-namespace by construction, proved**
  (no boundary finding). `ep` is the lazy-bound tmpfs epoch (:989-1005);
  the `sid` parameter only selects the re-persist early-OK leg — it cannot
  name a foreign file. `hist_ring_push` ordering is reclaim-before-write,
  push only on Ok — the ring never claims a file the write didn't commit
  (:1094-1117). Gapped lineage (`ring[0]` already gone — foreign DELETE
  under the no-ACL bound) refuses `cause=lineage-gap` and drops the dead
  entry so the next save heals (:390-398). Conformant.
- **`WGT_*` fail-arm sweep** (`stage_weights` :1872-2074): grant-probe →
  return (:1879-1891); vfs-absent → SKIP (:1921); vfs-hello → SKIP
  (:1931); **vfs-open check is dead — see A-G1-2**; READ retry-exhaustion
  or lapse → CLOSE fd + OP_CLOSE + `vfs-read` FAIL (:1980-1993); pull-leg
  failure → CLOSE + `vfs-pull` (:2000-2005); over-grant → CLOSE +
  `over-budget` REFUSED (:2006-2011); post-loop epoch release (:2022-2026);
  `gguf-parse` fail lands after the epoch is already released (:2072).
  Every arm releases what it holds — the seventh-arm hunt lands on the
  dead classification check, not a leak. The pull loop's sentinel
  termination is filed as **A-G1-1**.
- **Door loop** (:3141-3179): m-U-1 deposit hygiene at loop top —
  `out[12]` deposited caps revoked ≤3 before dispatch; `w` assembled from
  `w0`+`out[5..12]` — the mailbox phase-A session dispatches the same
  `dispatch()` — one decoder for both transports (no divergence surface).
- **Evidence legs** (:2150-3100): the T0-T21 mailbox legs are in-domain
  self-test over canned inputs — they mint, refuse, re-mint on the same
  decoder the door serves. No adversary reach (pre-registration, no wire
  input); indexed copies on those legs read constants/statics only.
  Conformant, static-only.

### B.3 — `userland_rt/src/toolcall.rs` (pre-G12 at `8486d4a8`): **CONFORMANT — pending-G12**

- **`find_tag` bounds** (:187-199): the `[[tool:` scan is `windows`-
  positional over the whole emission; the `]]` window is
  `[inner_start, inner_start + 96)` clamped to `text.len()` — first-tag-
  wins, an unclosed/distant close is prose. No wrap-capable arithmetic.
- **`parse_inner` verb gate** (:202-250): closed five-verb match —
  `ls`/`cat`/`lookup`/`ps`/`status`; every other token is `Prose` (inert
  text, never an error path). `split_verb_arg` enforces the single-token
  arg rule — a second space → `None` → prose (:170-182). **A tag cannot
  smuggle a second verb**: `find_tag` takes the first `]]`, so a `[[tool:`
  inside an arg is inert bytes; a second tag after `]]` is consumed as
  trailing bytes (`parse_emission` :258-266) and never reaches the exec
  path on a later round (the next round parses the next pull, not the
  residue). `|`/newline injection in an arg is data only: `status` args
  are digits-only (`parse_u64` checked arithmetic, :154-166); `lookup`
  args ≤32 become a registry probe name; `cat` args route through
  `resolve_ns` then length-gate ≤32 at exec (`exec_cat` :444-447 →
  `refused code=1`) — the bound-layering comment (:225-234) records why
  `cat` refuses at exec while `lookup` refuses at parse. No injection
  vector reaches a second op.
- **Budgets:** `TOOL_BUDGET=4` enforced in `tool_loop` before exec
  (:775-786 — typed `TOOL_BUDGET exhausted`, loop ends, never wedges);
  `TOOL_ROW_MAX=16` suppression counted into `more` (`ls_rows` :411-432,
  `exec_ps` :644-651); `TOOL_RESULT_MAX=896` is the caller's `res` buffer —
  every write path is `push_str`/`push_dec`-bounded or `get_mut`-bounded;
  `emit_more_rows`/`emit_more_bytes` land the `+N more` marker inside the
  budget by dropping whole rows/tail bytes (:114-152). See context
  register for the <24 B buffer corner (unreachable in-tree).
- **Splice formation** (`build_tool_turn` :327-336): `t\n` + canonical
  call + `\n` + result, `buf`-bounded; the convention bound is
  compile-time — `tool_turn_within_prompt()` (:374-377) proves
  `2 + TOOL_CALL_MAX + 1 + TOOL_RESULT_MAX = 995 ≤ 1024`, and both
  callers size `turn` to `ASSIST_MAX_PROMPT_BYTES` (shell :1360, ask
  :470), so the committed PROMPT path never exceeds the stage — a longer
  `result` would be truncated by `buf` first, and `emit_more_*` keeps the
  marker inside the result window so the truncation is self-describing.
  `canonical_call` is bounded by `TOOL_CALL_MAX` (`≤` the raw tag — a
  `ls tmpfs`/`ls vfs` arg canonicalizes down; `push_dec_at` is slice-
  bounded). Conformant.
- **Refusal classes verbatim:** refused legs write `refused code=<n>`
  (provider's wire ERR code verbatim, `push_refusal_code`) or
  `refused absent` (door never resolved, `push_refusal_absent`) INTO the
  result — the spliced `t\n` turn carries the refusal as text, never a
  fabricated success (:338-357 doc + all exec arms). Conformant.
- **Door authority:** every exec binds a fresh epoch (`vfs_bind`/
  `pm_bind`) and releases it (`CLOSE` + `cnode_revoke`) on every path —
  success, typed refuse, absent (:368-374, :577-584). The exec alphabet
  reaches only `D3_VFS_LS`/`OPEN`+`READ_BULK`+`SEEK`+`CLOSE`/
  `OP_LOOKUP`/`SPAWN_OP_LIST`/`STATUS` — read-only by construction; no
  write/create/delete/kill/run op exists in the module to reach
  (`exec` :695-703 is a closed match). Conformant — no over-holding.
- **pending-G12:** this file is being extended in flight by lane G12 —
  the closed-alphabet/budget pins below freeze the audited pre-G12 shape
  at `8486d4a8`; G12's deltas (new verbs/args/exec legs) are **pending**,
  not findings, and will need a re-audit delta when they land.

### B.4 — `tmpfs/src/main.rs`: **CONFORMANT (bounds as claimed)**

- `TMPFS_MAX_FILES=8`, `TMPFS_FILE_CAP=8 KiB`, 64 KiB arena — all static
  (:74-81). `WRITE` gates `len ∈ 1..=40`, `cursor ≤ file.len` (no sparse),
  `cursor + len ≤ CAP`→`file-too-large` — all compares precede the write
  (:478-514). `READ`/`READ_BULK` clamp `len` to the stage bound and
  `avail` is `saturating_sub` (:412-477). `SEEK` clamps into `0..=len`
  with `saturating_add` on the i64 cast (:576-598). `DELETE` frees the
  slot and stale fds resolve `bad-handle` via the generation tag
  (m-U2-2, :84-91/:328-343). Session admission sweeps proven-dead tids
  before `sessions-full` (:222-252); per-message cap-deposit revoke
  (m-U2-4, :200-205).
- **The own-namespace promise, proved:** tmpfs has no per-name ACL — any
  bound session may CREATE/WRITE/DELETE any name. The `assist_history_*`
  namespace exists only on the *consumer* side: `hist_reclaim`'s DELETE
  target is constructed from the domain's own ring (`B.2`), so the
  assistant can never reach a foreign file — the boundary claim the
  consumers make is on their side and it holds. The other direction is
  the recorded bound: a foreign writer CAN delete/truncate an
  `assist_history_*` file; the consumers answer typed (`lineage-gap`,
  `forgery`) rather than consume it — documented, sanctioned, bounded →
  context register.
- Minor (context): `fd_alloc` writes `TFDS[idx][h]` before
  `sess.add_fd` (:306-320) — if `add_fd` ever failed post-find, the TFDS
  slot leaks unclosable. Unreachable under the current paired-table
  discipline (both are written together on every alloc/close/release);
  per-session bounded if it ever became reachable → context register.

### B.5 — callers (`shell`, `user/ask`): **CONFORMANT**

- Buffer provenance is const-derived, never literal (n-G3-1 fixed):
  `emit = ASSIST_MAX_OUT_BYTES`, `res = TOOL_RESULT_MAX`, `callb =
  TOOL_CALL_MAX`, `turn = ASSIST_MAX_PROMPT_BYTES` (shell :1357-1360,
  :1434-1437; ask :467-470).
- `cmd_ask` refuses prompts >1024 typed before the wire (:1350-1353);
  `cmd_tool`'s gate is `TOOL_TAG_INNER_MAX` (94) — the dead 95-96 arg
  band refuses typed (m-G3-2's fix, :1416).
- `ask_bind` probes a live sid with ABORT (BAD_SID → re-mint), HELLOs
  RESUME-first with a typed-refusal fallback to a fresh v2 epoch
  (:1268-1316). The persistent `ASK_SID` holds 1 of 4 session slots
  across commands — evictable by HELLO LRU pressure, re-minted on
  BAD_SID; sanctioned residency → context.
- `user/ask` drains with the DONE-tail rule (len-bound armed, sentinel+
  `ASK_STALE_MAX` recovery, :283-322), runs the tool loop on its own
  doors, and `process_exit`s for the pm sweep (:522). Both clients print
  refusal codes verbatim — never fabricate. Conformant.

---

## Findings

#### A-G1-1 — D3 pull legs sentinel-match `D3_OP_DONE`/`ERR` against an armed data window (minor — fail-open/data-integrity class)

- **surface:** `assistant/src/main.rs` `stage_weights` pull :1995-2017
  (`w == D3_OP_DONE` break :1997; `w == D3_OP_ERR` fail :2000) and
  `load_transcript` pull :1196-1218 (`w == D3_OP_DONE` :1202;
  `d3_vfs_is_err` :1205). Sibling legs outside the domain with the same
  shape: `userland_rt::vfs_read_bulk` (`lib.rs:443-465`),
  `toolcall.rs` `ls_rows` :401-409 / `exec_cat` :473-484, and the pm-row
  drains `exec_ps` :632-652 / `exec_status` :674-685 (low-32 `SPAWN_OP_
  DONE`/`ERR` compares — data-word collision needs a pid/state/name word
  with low-32 ∈ {0x77, 0x78}).
- **stream:** the D3 pull wire — `READ`/`READ_BULK`/`LS` arm a
  per-session stage (`arm_pull`, `d3_session.rs:143-149`), and
  `pull_next` replays it verbatim until `pull_off ≥ pull_len`, then
  answers `D3_OP_DONE` (:163-171; `vfs_server` :606-615, `tmpfs`
  :350-359). **Inside the armed window every word is file data — the
  `D3_OP_CHUNK` reply is bare and never tells the client the armed
  length, so sentinel-matching is the only terminator the wire offers.**
- **reach:** (a) `model.gguf` — image-author content, not wire-authored
  (vfs is read-only): **static-only**; (b) transcript files — the
  recorded bytes are prompt/output bytes, content-ungated, so a wire
  caller can write an aligned `0x35` word into its own persisted
  transcript (e.g. NUL-prefixed prompt bytes positioned at a record-word
  boundary) — self-poisoning only: the lineage gate (:1143-1149) means a
  poisoned file is only ever RESUMEd by its own owner, and the refusal
  is typed; (c) tmpfs dirent/file content for the `ls`/`cat` tools —
  no-ACL, so a foreign writer can plant a `0x35`-word name/data that
  truncates other clients' pulls.
- **bound analysis:** inside an armed window, a data word equal to
  `D3_OP_DONE` (0x35) breaks the pull early; the outer loop then READs
  the *next* window — but the fd's server-side cursor already advanced
  by the whole armed `n`, so the skipped tail of the aborted window is
  **never delivered** (a hole, not an overlap). Consequences per site:
  `stage_weights` — the staged blob arrives prefix-shifted with a hole;
  `off` only counts received words so nothing overruns the grant, but
  the blob's bytes are silently wrong: `GgufFile::parse`/`GgufModel::
  load` either refuse (`WGT_FAIL reason=gguf-parse`/`ASSIST_MODEL_
  ABSENT`, fail-closed) or — if the hole lands wholly inside tensor
  data leaving the descriptor region parseable — load a corrupted model
  that serves plausible garbage with no integrity check in the way.
  `load_transcript` — the hole corrupts bytes the witness tag is then
  re-derived over → `malformed`/`forgery` typed refusal (fail-closed;
  the file is refused forever while the offending turn survives).
  `ls_rows`/`exec_ps`/`exec_status` — silent early truncation (the
  `+N more` marker only counts rows that *arrived* past ROW_MAX — rows
  never delivered are invisible). `exec_cat` self-heals: `SEEK_END`
  names the true remainder, so the `+N more` marker honestly counts the
  undelivered tail (:485-499). `vfs_read_bulk` returns a short `Ok(n)`
  — honest byte count, silently early. A bare `0x37` data word hits the
  matching sentinel arm at each site (fail/abort — fail-closed, wrong
  marker). A *typed* ERR word `0x37|code<<32` mid-window is data at the
  `stage_weights` bare-compare site (absorbed; bounded by `off+8>cap` →
  `over-budget`), and a refusal at the `d3_vfs_is_err` sites (typed).
  Bounded everywhere — never a wedge, never an overrun; the defect is
  stream fidelity, not a bound.
- **severity + trigger sketch:** **minor** — the same class m-G3-1 filed
  on the ASSIST NEXT drains (there, `TOKEN` carried the armed length so
  the fix was len-bounding; the D3 wire carries no such length, so this
  sibling is unfixed at the wire layer). Worst arm: a `model.gguf`
  containing a word-aligned `0x35` mid-window loads a silently wrong
  model or fails `gguf-parse` — static-only, image-author content.
  Wire-reachable arm: `echo -e` a `35 00 00 00 00 00 00 00` byte run
  into a prompt such that it lands word-aligned in the persisted
  `assist_history_<sid>` → own RESUME refuses `cause=malformed|forgery`
  until the turn evicts. Observability: static-only (no in-tree leg
  crafts a sentinel-bearing file through the real pull; the pin suite
  reproduces the loop's hole-arithmetic host-side).
- **owner suggestion:** corrective row at the wire layer — carry the
  armed byte length in the `D3_OP_CHUNK` reply payload
  (`CHUNK | armed_bytes<<32`, a D3 amendment — architect's seat) or bound
  each window's pull client-side by `want`'s word count and let only the
  post-window reply classify (the ASSIST-side m-G3-1 shape). Until the
  wire gains the armed length, every consumer pull on a data alphabet
  that includes the sentinels shares the hazard. Audit lane does not fix.

#### A-G1-2 — `fd == D3_OP_ERR`/`w == D3_OP_ERR` bare compares never match the typed ERR form (note — dead fail-arm / marker fidelity)

- **surface:** `assistant/src/main.rs:1943` (OPEN reply check),
  `:2000` (pull-word check).
- **stream:** the vfs staging leg — provider replies are
  `d3_vfs_err(code) = 0x37 | code<<32` on every refusal
  (`vfs_server::serve_op` OPEN arms :631/:636 and peers;
  `d3_contract.rs:333-342`).
- **reach:** observability/marker surface — the two sites are the staging
  evidence path's refusal classifiers.
- **bound analysis:** `fd == D3_OP_ERR` tests equality with bare `0x37`;
  a refused OPEN returns the *typed* word, so the intended
  `WGT_SKIP reason=vfs-open` arm never runs — the bogus fd falls into the
  READ retry loop, every `D3_VFS_READ` on it is a typed `bad-handle`,
  and after 8 retries the leg lands `WGT_FAIL reason=vfs-read`
  (:1988-1993) with the epoch properly released. Still fail-closed and
  bounded — but the evidence marker equivocates the cause (a missing
  `model.gguf` reports a read fault, and `WGT_OPEN fd=` prints the raw
  ERR word), which is exactly the confusion the reason strings exist to
  prevent. Same file already uses `d3_vfs_is_err` at :1023, :1185,
  :1205, :2198 — the compare style is inconsistent, not absent.
- **severity + trigger sketch:** **note** — fail-closed; marker-fidelity
  and 8 wasted door calls only. Trigger: run a vfs profile without
  `model.gguf` → observe `WGT_FAIL reason=vfs-read` where the intent
  reads `WGT_SKIP reason=vfs-open`.
- **owner suggestion:** classify both sites with `d3_vfs_is_err(fd)` /
  `d3_vfs_is_err(w)` (typed-or-bare) so the refusal arms reachable —
  one-line each, same file's own idiom. Audit lane does not fix.

#### A-G1-3 — sid liveness oracle: `BUSY` vs `BAD_SID` distinguish a live foreign session (note)

- **surface:** `assistant/src/main.rs` `dispatch` :1580-1591 —
  `find_sid` miss→`bad-sid`; found-but-foreign owner→`busy`.
- **stream:** every sid-carrying op from any caller that can reach the
  door.
- **reach:** a caller enumerating the small sid space (`u32`, sequential
  from 1 — `NEXT_SID` mint :1521) learns which sids are currently live
  and which are dead — a liveness/count oracle over other principals'
  session occupancy.
- **bound analysis:** the oracle grants no operation — every op remains
  owner-gated, CLOSE on a foreign sid is `busy` either way, and sid
  values are sequential anyway, so liveness is inferable without the
  oracle to first order. The divergence is the *distinguisher* (live vs
  dead), which is all the two codes leak.
- **severity + trigger sketch:** **note** — information micro-leak,
  bounded, no authority follows. Trigger: HELLO two principals, CLOSE
  A's sid from A, then NEXT on that sid from B → `bad-sid`; on a live
  foreign sid → `busy`.
- **owner suggestion:** if the distinguisher matters (occupancy
  covertness), answer `busy` for every non-owned sid; otherwise record
  the oracle as sanctioned. Audit lane does not fix.

#### A-G1-4 — `xscr_tag` witness is an unkeyed public mix — the recorded residual's consequence at code level (note → context-register carry)

- **surface:** `assistant/src/main.rs` `xscr_tag` :335-360, ring commit
  :1102-1105, verify :1276-1281; contract disclosure `assist_contract.rs`
  (witness-not-MAC residual recorded verbatim).
- **stream:** RESUME verification on the no-ACL tmpfs provider.
- **reach:** the recorded residual — a writer who can place bytes on
  tmpfs (no ACL — sanctioned) and can invert/collide the public 64-bit
  mix over `(sid, canonical bytes)`.
- **bound analysis:** a colliding
  forgery passes `hist_witness` → the resuming session splices
  attacker-shaped history into *its own* context (≤ `HIST_MAX` 8184 B,
  parse-validated records, own-lineage name only — the `last_sid` gate
  means the forger must overwrite a victim's *own* `assist_history_`
  file, which names the victim's own last sid). Cross-principal context
  injection into the resuming principal's model history is the honest
  consequence bound — no wider reach exists: the file name is fixed by
  the domain's lineage, not the wire. Cost of entry is a 64-bit preimage
  on a documented-unkeyed function plus no-ACL write — the contract
  already discloses exactly this residual.
- **severity + trigger sketch:** **note → context register** —
  documented, sanctioned, bounded. Trigger shape (static-only): craft
  `buf` with `xscr_tag(lsid, buf) == ring_tag` and write it to
  `assist_history_<lsid>` on tmpfs.
- **owner suggestion:** if the residual is ever priced out of tolerance:
  mix in a per-boot domain secret (register-time nonce) so the mix isn't
  computable by the writer, or persist a self-describing record MAC keyed
  likewise. Architect's seat — the disclosure stands today.
  Audit lane does not fix.

---

## C. Coverage matrix (ops × bounds classes — `dispatch` :1453-1708)

| op (w[0]) | parsed (shape gates) | decoded (field bounds) | bounded (resource/data) | typed-refusal arms |
|---|---|---|---|---|
| HELLO `0x50` | vmin≤vmax; `w[1]` mid-u16 reserved; flags ⊆ `KNOWN`, v1-epoch flags==0; `w[4..8]`==0 | `assist_negotiate_version` VB1 | ≤4 sessions, LRU evict + auto-persist; idempotent re-HELLO | malformed, unsupported-version, fault |
| PROMPT `0x51` | `w[1]` hi32==0 | `byte_len ∈ 1..=40`, `max_new ∈ 1..=256` | stage ≤40 B; TOKEN len ≤2048 | oversize, fault, context-full |
| PROMPT_CHUNK `0x52` | `w[1]` hi32==0 | `off ≤ PROMPT_MAX-40` (compare-before-add — no wrap) | staged high-water ≤1024 | oversize |
| PROMPT_COMMIT `0x53` | `w[1]` hi32==0 | `total ∈ 1..=1024`, `max_new ∈ 1..=256`, `total ≤ staged` | stage ≤1024; generate ≤256 new | oversize, malformed, fault, context-full |
| NEXT `0x54` | `w[1]` hi32==0 | armed+cursor gates | `min(8, out_len-off)`, zero-padded tail | bad-state (unarmed), bad-sid, busy |
| ABORT `0x55` | `w[1]` hi32==0 | — | clears stage/pull only | bad-sid, busy |
| RESET `0x56` | `w[1]` hi32==0 | — | stage+KV+history cleared | bad-sid, busy |
| CLOSE `0x57` | `w[1]` hi32==0 | idempotent on unresolving sid | auto-persist + slot freed | busy (foreign) |
| SAVE `0x5e` | `w[1]` hi32==0 | v2-epoch gate | transcript ≤8192; ring ≤4; reclaim-or-refuse | unsupported-version, oversize, fault, bad-sid, busy |
| any reply-op / unknown op | `assist_op_known` closed alphabet | — | — | unknown-op |
| any op, reserved words | `w[1]` hi32==0 (sid ops), HELLO reserved rules | — | — | malformed |

Tool-call surface (client side): `find_tag` window ≤96 B; inner ≤94 B;
verbs closed at 5; args single-token; `status` digits-only ≤20 ch;
`lookup` ≤32 parse-gate, `cat` ≤32 exec-gate; `TOOL_BUDGET` 4/ask;
`TOOL_ROW_MAX` 16; result ≤896 B; turn ≤995 B ≤1024 (const-proven);
every exec binds+releases its own doors on every path.

Transcript decode (XSCR): `len < 8`/`magic`/`fmt`/`reserved` →
malformed; `pair_len > HIST_MAX` or `HDR+pair_len > len` → malformed;
each `turn_record_len` bound-checked subtraction-safe → malformed;
`hist_witness` mismatch → forgery-marked malformed; `>8192` → oversize;
io → fault; absent → none (not an error).

## D. Reproduction notes

Re-run at `8486d4a8`, neutral cwd, `RUST_MIN_STACK=16777216`:

- host suite `kernel/tests/r01a-host`: **see sidecar for the at-HEAD
  count + this lane's pins** — gate is ≥2942 + new pins, 0 failures.
- `tools/check-abi-freeze.sh`: **PASS, exit 0**.
- Source reads only — no kernel/userland code changed; the branch adds
  docs + pins + ledger row + sidecar.

## E. Findings summary

| id | surface | file:line | severity | observability |
|----|---------|-----------|----------|---------------|
| A-G1-1 | D3 pull legs (B.2 `stage_weights`/`load_transcript`; B.3 `vfs_read_bulk`/`ls_rows`/`exec_cat`; `exec_ps`/`exec_status`) | `assistant/src/main.rs:1995-2017`, `:1196-1218`; `userland_rt/src/lib.rs:443-465`; `userland_rt/src/toolcall.rs:401-409`,`:473-484`,`:632-652`,`:674-685` | **minor** — fail-open/data-integrity (sentinel words in armed windows silently hole or truncate the stream; worst arm needs image content) | static-only (host-side shape reproducer pinned) |
| A-G1-2 | `stage_weights` ERR classification | `assistant/src/main.rs:1943`,`:2000` | **note** — dead fail-arm / marker fidelity | static-only |
| A-G1-3 | sid gates | `assistant/src/main.rs:1580-1591` | **note** — liveness oracle, no authority | static-only |
| A-G1-4 | `xscr_tag` witness | `assistant/src/main.rs:335-360`,`:1276-1281` | **note → context register** — contract discloses the residual verbatim | static-only |

Counts: 0 critical / 0 major / 1 minor / 3 notes (A-G1-4 carries into the
context register per its disclosure).

## F. Context register (documented, sanctioned, bounded — not findings)

- **COMMIT high-water interiors:** `s.staged` is a high-water; a COMMIT
  may include interior bytes no CHUNK wrote this epoch — stale prior-turn
  bytes enter context (same-owner visibility only; sanctioned by the
  contract's staged-byte-fidelity rule :86-89).
- **`emit_more_rows`/`emit_more_bytes` underflow corner:** `*rows -= 1` /
  `*n -= 1` would underflow only when the result buffer is < ~24 B —
  unreachable in-tree (every caller passes 896 B). Defensive-bound gap.
- **Recovery drains:** the lapsed-prompt NEXT recovery stays
  sentinel-bound (a staged `DONE`-equal word ends it early) — the
  committed workaround, bounded by `ASK_STALE_MAX=64`; documented on the
  contract and at both client sites.
- **`w[2]` features word on HELLO** is ungated (masked by convention —
  `assist_negotiate_features` ANDs to 0); reserved-zero enforcement
  covers `w[1]` mids and `w[4..8]`. Bounded.
- **`LAST_SID` 16-entry table evicts oldest lineage** — the 17th
  persisting principal's RESUME degrades to `none` (documented bound).
- **tmpfs no-ACL:** a foreign writer may DELETE/truncate
  `assist_history_*` or exhaust the 8-file table; every consequence is a
  typed refusal on the assistant side (`lineage-gap`, `forgery`,
  `tmpfs` fault) — never a wedge; recorded bound.
- **`fd_alloc` TFDS/`sess` divergence** — unreachable under the current
  paired-table discipline; per-session bounded.
- **Persistent `ASK_SID` residency** (1 of 4 slots) — evictable,
  re-mints on BAD_SID; sanctioned.
- **Prompt byte content ungated** — arbitrary bytes (NUL included) are
  recorded verbatim; the transcript is length-delimited so content can
  never desync a consumer.
- **Word-granular pull padding:** transcript `pair_len` is the exact
  declared bound; trailing pad bytes are never parsed (documented).
- **`stage_weights` retry-on-ERR for READ arming** is sanctioned by the
  wire contract ("callers retry on ERR until the args land"); a lapsed
  reply is *not* retried — the orphan advances the server cursor —
  fail-closed by design (:1966-1972 comment).

## G. Gaps (named honestly)

- No in-tree leg drives a sentinel-bearing file through a real D3 pull —
  A-G1-1's hole consequence is proved by construction/semantics and
  reproduced host-side as the loop's arithmetic, not on TCG.
- `w[2]` features word has no exercising leg (unused by construction).
- `Emit::Every`/`Once` run on scripted legs only; the live model never
  emits a well-formed tag at this model class (`TOOL_LIVE tag=prose`
  recorded) — the live-grounding leg is an honest gap, not a defect.
- `userland_rt/src/toolcall.rs` is pending-G12 — the audited shape is
  the pre-G12 file at `8486d4a8`; deltas land under a re-audit.
- The D3 pull class (A-G1-1) on providers/consumers outside this audit's
  scope (blk loader legs, other vfs readers) is the same shape — scoped
  to this surface only.

## H. Recommendations (corrective lane shapes)

- **A-G1-1 → a D3 amendment lane:** `D3_OP_CHUNK | armed_len<<32` (or a
  window-word-count leg) so pulls bound by length, matching the
  m-G3-1 fix shape on the ASSIST wire; alternatively a client-side
  `want`-bounded pull helper in `userland_rt` that every consumer shares.
- **A-G1-2 → a one-line corrective:** `d3_vfs_is_err` at :1943/:2000 —
  restores the `vfs-open` marker arm and the pull's typed classification.
- **A-G1-3 → a policy call** (uniform `busy`, or record the oracle as
  sanctioned).
- **A-G1-4 → optional hardening** (boot-nonce-keyed witness) if the
  recorded residual is ever repriced.
- **Process:** A-G1-1's class suggests a systematic sweep for other
  sentinel-matched drains on any wire whose terminator can appear in
  data — the conformance oracle already has the mutation-leg machinery
  to pin the fix once it lands.

## I. Verdict

**`findings-filed` — `0c/0M/1m/3n`.** The ASSIST wire is disciplined:
every op's decode is shape-gated before semantics, every refusal is
typed, every resource bound is named and enforced, the `t\n` splice is
opaque end-to-end by construction, the transcript machinery refuses
malformed/hostile bytes at every parse arm with no mint over unverified
bytes, and the tool surface narrows — never widens — caller authority.
The one minor finding is the m-G3-1 class's unhandled sibling on the D3
pull legs (A-G1-1); the notes are classification/oracle/residual items
with owner suggestions. HOLD discharges: `audit: cycle delivered —
findings-filed`.
