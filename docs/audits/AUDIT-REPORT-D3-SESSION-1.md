# AUDIT-REPORT-D3-SESSION-1 — the sixth external audit (the D3 session/framing backbone)

**Engagement:** lane `audit-d3-1` — the external adversarial audit
cycle over the D3 protocol backbone itself — the framing/sequencing
machinery every service shares: the client-side pull core in
`userland_rt` (`pull_bounded`/`d3_pull_bounded`/`d3_pull_word`/
`next_word`/`vfs_read_bulk`), the wire alphabet + codecs in
`shared/src/d3_contract.rs`, the provider session machinery in
`shared/src/d3_session.rs` (`D3SessionTable`), the provider-side
session plumbing in `vfs_server`/`tmpfs`/`registry`, and the v1
blk provider door (`crates/virtio-blk-driver`) that the whole
pull/pull-lapse discipline rides — commissioned by the architect
under the prior cycles' conventions
(`AUDIT-REPORT-PHASE39-39.2.md`, `AUDIT-REPORT-ASSIST-TRACK-1.md`,
`AUDIT-REPORT-INIT-TRACK-1.md`, `AUDIT-REPORT-SHELL-TRACK-1.md`,
`AUDIT-REPORT-VFS-TRACK-1.md` replicated verbatim: anchors
re-derived, findings filed with file:line + reproduction shape, zero
fabricated severities, CONFORMANT never claimed without evidence).
Prior cycles audited clients, then providers; this one audits the
**backbone they share** — the wire contract and the pull-window
state machine itself.

**Naming note (scope remap, evidence-first):** the commissioned
"`d3_session` crate" does not exist as a crate — the client-side
session core is the pull machinery in `userland_rt/src/lib.rs`
(`pull_bounded` :508-535, `d3_pull_word` :457-465, `spawn_pull_word`
:470-482, `d3_pull_bounded` :541-552, `vfs_read_bulk` :568-593) and
the provider-side session core is `shared/src/d3_session.rs`
(`D3SessionTable`, 238 lines); the commissioned "`shared/src/d3.rs`"
is `shared/src/d3_contract.rs` (406 lines). Anchors below are the
real files, re-derived at HEAD.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`38afa505` (post a-v1-corr + i2-corr + ai/g14 merges). Branch
`audit/d3-1`. All file:line cites are at `38afa505`, re-derived by
content search — the pin file
(`kernel/tests/r01a-host/src/r_d3_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — shell
verbs, spawned programs (registry resolvers on any published door),
and provider-internal pull legs (vfs's blk drain) — sending
adversarial wire words through real ops: sentinel-valued pull words
(DONE/ERR-shaped data), off-alphabet replies (lapse-valued words,
`SYS_ERR_*` family values outside the classified set), wrapped
length/fd arithmetic, short requests (declared `info.length` <
words actually delivered), cross-session fd guesses, mid-pull
non-NEXT injections, and mid-epoch death (a provider or client that
dies holding an arm). On the provider table: fd→session mapping,
SESS_* bounds, close/reuse aliasing, per-session stage windows. On
the wire: op dispatch totality, length-vs-payload arithmetic
(F-39-2-B class), sentinel contracts vs armed-length windows
(A-G1-1 class), generation/epoch fields.

**Method:** source-level re-derivation of every anchor at
`38afa505`; mechanical reproduction on the host where a reproducer
exists (the pin file carries arithmetic/word-shape models of the
filed arms); kernel IPC delivery semantics traced through
`kernel/src/syscall/mod.rs` + `helpers.rs` + `abi.rs` for the
delivered-word/error-alphabet claims; the conformance harness
(`conformance/fuzz/src/harness/d3_wire.rs`) diffed against the real
dispatch. Where a defect is contract-shaped (a doctrine amendment
rather than a code bug) it is marked amendment-class for the
architect's disposition — the *evidence gap* itself is filed.

---

## A. Surfaces table (anchors re-derived at `38afa505`)

| # | Commissioned surface | Real anchors | Disposition |
|---|---|---|---|
| 1 | client-side session core ("d3_session") | `userland_rt/src/lib.rs` — `pull_bounded` :508-535 (Sentinel-at-`got≥want`→`Done` / <want→`Ambiguous`; Data-past-want→`Overrun`; `u64::MAX`/`MAX-1`→`Lapsed`); `d3_pull_word` :457-465 (DONE exact + `d3_vfs_is_err` mask → Sentinel); `spawn_pull_word` :470-482; `d3_pull_bounded` :541-552 (bounded `out.get_mut` store, drains armed window after sink fills); `vfs_read_bulk` :568-593 (`want=min(len,4096).div_ceil(8)`; `Done|Ambiguous|Lapsed`→`Ok(got*8.min)` — `tail` unchecked, folded-short-Ok shape A-S1-2 recorded); `call_deadline_us` :267-317 (`extra_count=length-1` saturating) | **findings-filed** (F-D3-A-2 classifier gap, F-D3-A-6 codec notes) — the four-way `PullDrain` verdict state machine is itself CORRECT: no silent hole exists inside `pull_bounded`; the can't-know arm (`want=usize::MAX`) honestly types every terminator Ambiguous |
| 2 | op alphabet + wire semantics | `shared/src/d3_contract.rs` — ops 0x30-0x3A (HELLO/LOAD_RANGE/CHUNK/STORE_CHUNK/STORE_RANGE/DONE=0x35/ACK=0x36/ERR=0x37/NEXT=0x38/CLOSE=0x39), vfs band 0x40-0x4A (READ_BULK=0x4A top op, no 0x4B); ERR `D3_OP_ERR | code<<32` codes 1-12 :355-377; `d3_vfs_err`/`is_err`/`err_code`/`d3_vfs_val`/`val_payload` :333-352; `d3_wire_name_ok` :381-405; SEEK whence 1-3 :326-330 | **findings-filed** (F-D3-A-3 ERR-alias width, F-D3-A-6 codecs) — dispatch totality verified: every provider's `_` arm answers typed ERR (blk untyped — recorded taxonomy nit); no silent drops; unknown ops never silent |
| 3 | provider-side session plumbing | `shared/src/d3_session.rs` — bind find-first idempotent :67-79; `find(tid)` :82-86; `release` :104-106; `owns_fd` 0-sentinel token :109-114; `add_fd`/`drop_fd` :118-141; `arm_pull`/`lapse_pull`/`pull_next` :144-172; `vfs_server` HELLO+sweep :500-547, CLOSE teardown :557-575, `op!=NEXT→lapse_pull` :603-605, `pull_next`→`stage[off..off+8]` :607-616, READ :647-673 / READ_BULK :675-706 (`len=min(out[6],512)` / `min(out[6],4096)`), LS/STAT/SEEK/read-only trio; `tmpfs` lapse :356-358, READ :446 / READ_BULK :481 / LS :555-576 (`wlen≤buf.len`) / STAT :589-593, stage fills on CLOSE :275 + sweep :242; `registry` badge-gated REGISTER :81-104, LOOKUP :110-117, `_`→BAD_OP :122-124, `info.length>=5` decoders (a-v1-corr), deposit keep/revoke :150-153 | **findings-filed** (F-D3-A-1 blk door, F-D3-A-5 table precondition) — fd→session mapping holds (per-session token sets, generation-catch on tmpfs post-a-v1-corr); close/reuse aliasing closed (any non-NEXT op lapses the caller's own pull; stage cleared at CLOSE+sweep both providers); per-session stage windows cannot alias cross-session (static `SESS_STAGE[4]` per session index) |
| 4 | cross-service pull consistency | converted legs: `shell` ×6 (`pull_bounded` :423/:510/:565/:778/:979/:1998), `assistant` ×3 (:1218/:2032/:2270), `toolcall` ×7+ (ls :441, bulk :554, can't-know :590, …), `vfs_read_bulk` :582; raw legs: `vfs_server::domain_read_range` :890-940 (blk drain — recorded F-7), `user/fetch` :98-133, `user/filereader` :98+, `user/bulkread` :163-205, `shell fs_stat_typed` :1418-1421 + `exec_cat` can't-know (carried, i2-corr row) | **findings-filed** (F-D3-A-4 unconverted legs) — every converted leg routes the shared classifier + state machine; the unconverted remainder is enumerated, not re-hardened here |
| 5 | TOCTOU / ordering | STAT→READ window: each op resolves the file at its own time; `arm_pull` stages `min(avail,len)` at READ-time (tmpfs :450 `n=min(avail,len)`, vfs via transport `byte_len−offset`) — the stage is an arm-time snapshot → **intra-window tear impossible**; a shorter arm lands `Ambiguous` (typed) on bounded legs, `got`-count on can't-know legs; fd generation catches DELETE→CREATE (tmpfs u32 post-a-v1-corr; vfs token model unforgeable cross-session); no wire-level sequence/epoch field exists — ordering is rendezvous-strict per door, the pull cursor is the only stream state | **CONFORMANT** (with the raw-leg divergence folded into F-D3-A-4 and the blk shared-cursor hole filed as F-D3-A-1) — STAT's declared len never lies *within* a pull; it can only disagree *across* ops, which bounded pulls type |

## B. Surface dispositions

### B.1 — the client pull core (`userland_rt`): **findings-filed** (F-D3-A-2, F-D3-A-6)

`pull_bounded` (:508-535) is the hardened shape the A-G1-1 corrective
settled — the state machine is verified correct:

- **Sentinel inside the armed window** (`got < want`) → `Ambiguous
  {got, word}` — the wire can't distinguish it from a real
  terminator, so it is typed, never a silent hole.
- **Sentinel at/after the bound** (`got ≥ want`) → `Done {got, tail}`
  — `tail` carries the terminator verbatim so a caller can insist on
  `D3_OP_DONE` over a refusal-shaped terminator (toolcall does;
  `vfs_read_bulk` does not — folded into F-D3-A-6).
- **Data past the bound** → `Overrun` — provider over-delivery is a
  wire fault, refused (`vfs_read_bulk` → `Err(IO)`; toolcall →
  `RefusedCode`).
- **Lapse** (`u64::MAX`/`u64::MAX-1` only) → `Lapsed {got}` — and
  here is the filed gap: the kernel's IPC error alphabet is wider
  than the two classified values (F-D3-A-2).
- **can't-know arm** (`want = usize::MAX`): every sentinel lands
  `Ambiguous` — the honest `+? more` boundary — no silent Done can
  exist (got can never reach `usize::MAX`). Verified correct.

`d3_pull_bounded`'s store is bounded by `out.get_mut` (:548-550) —
no OOB even if `got` exceeds the buffer (the pull still drains the
armed window — the honest-cursor rule).

`call_deadline_us` (:267-317) marshals `extra_count =
length.saturating_sub(1)` words from `words[1..]` — the kernel
bounds `extra_words ≤ 7` (`syscall/mod.rs:3048-3051`, SEND twin
:214-216) and *rewrites* `msg.info.length = 1 + extra_words`
(:3070) — the receiver sees the kernel-derived length, never the
sender's declared one; undelivered words are zero-filled
(`MessageRegisters::one_word` `ipc/message.rs:72-77` builds on
`empty()` — `words[1..]=0`). A sender-declared `length=1` delivers
`words[1..8]=0` — providers' `len==0`/`nlen` gates (`malformed`)
are the real short-request bound; there is no stale-args hole on
the request path (the A-V1-5 class on providers does not apply —
`write_recv_output` `helpers.rs:307-336` copies the full
`message.words` array verbatim, all kernel-managed).

`call_deadline_us` cap marshaling reads `cptrs[i] =
cap.object_ref` for `i < min(extra_caps,3)` — bounded; the kernel
bounds `extra_caps ≤ 3` at `resolve_send_caps`.

### B.2 — the wire alphabet + codecs (`d3_contract.rs`): **findings-filed** (F-D3-A-3, F-D3-A-6)

- **Dispatch totality:** every provider's wildcard arm answers a
  typed refusal — vfs/tmpfs `d3_vfs_err(UNKNOWN_OP)` ; blk
  `D3_OP_ERR` (untyped — the recorded F-39-2 taxonomy nit, not
  re-filed); registry `status=2` BAD_OP (:122-124). No silent
  drops, no catch-all ACKs.
- **Length-vs-payload arithmetic:** `arm_pull` callers clamp before
  arming — vfs READ `min(out[6],512)` :663, READ_BULK
  `min(out[6],4096)` :697; tmpfs same :446/:481; LS `wlen ≤
  buf.len()` (tmpfs :564-567, vfs :731-738); STAT 16. blk's
  `count==0 || count > D3_MAX_SECTORS` precedes `count*512`
  (F-39-2-B corrected: `:2113-2132`, STORE_RANGE :2192-2211,
  STORE_CHUNK `off.checked_add(48) ≤ 2048` :2174-2189) — the
  F-39-2-B class is closed on every length path walked.
- **Sentinel contracts (the A-G1-1 question — does the CORE
  protocol make the no-sentinel-in-window hole possible?):** the
  hole is inherent to the framing — the NEXT pull carries no armed
  length on the wire, so a sentinel-shaped data word inside a
  window is definitionally indistinguishable from a terminator.
  The CORE cannot close it by construction; `pull_bounded`'s
  `Ambiguous` verdict is the client-side mitigation, and every
  provider arm's bound (`min(avail,len)`, table-side `pull_len`) is
  known only to the provider. Where callers use the bounded pull
  the hole is typed; on the unconverted legs it silently truncates
  (F-D3-A-4). The missing armed-length field is contract-shaped —
  amendment-class, architect disposes (recorded at §F).
- **Generation/epoch fields:** none exist on the wire — session
  identity is the kernel-delivered `sender_tid` (monotonic,
  unforgeable — `NEXT_TID.fetch_add`, `PLACEHOLDER_TID=0`);
  provider "epochs" are the open→close lifecycle only. Ordering is
  rendezvous-strict per door — one op in flight per caller — and
  the pull cursor is the only stream state. Replay across doors is
  undefined by design (each door's epoch is independent).
- **F-D3-A-3**: `d3_vfs_is_err` is a low-32 mask — ~2³² wire words
  alias `D3_OP_ERR`, wider than the recorded F-7 set.
- **F-D3-A-6**: the reply codecs shift `<<32` unmasked and
  `err_code` decodes any word — garbage codes on non-ERR replies.

### B.3 — provider session plumbing (`D3SessionTable` + vfs/tmpfs/registry): **findings-filed** (F-D3-A-1, F-D3-A-5)

- **fd→session mapping:** per-session token sets — `owns_fd(idx,
  fd+1)` stores fd+1 (0 is the empty sentinel); tmpfs adds the u32
  generation (post-a-v1-corr) catching DELETE→CREATE stale fds
  (`bad-handle` typed). vfs fd bound pre-`+1` present on all four
  arms (a-v1-corr). Cross-session fd theft unforgeable.
- **SESS_* bounds:** `MAX_SESSIONS=4`, `MAX_FDS=8`,
  `SESS_STAGE=[[u8;4096];4]` both providers; `bind` refuses
  `sessions-full` typed; all `sessions[idx]` indices come only from
  `bind`/`find` — bounded by construction (the fuzz harness pins
  this discipline).
- **close/reuse aliasing:** any non-NEXT op lapses the caller's own
  pull (`vfs_server:603-605`, `tmpfs:356-358`) — a CLOSE mid-pull
  ends the pull; a released slot's stage is zeroed (vfs CLOSE :572,
  sweep :533; tmpfs CLOSE :275, sweep :242 — the a-v1-corr parity).
  A re-bound session's stage is never its predecessor's residue.
- **stage windows:** per-session, static-indexed — aliasing across
  sessions impossible by construction.
- **F-D3-A-5**: `arm_pull(idx, len)` takes `len` unbounded and
  `pull_next` slices `stage[off..off+8]` trusting `pull_len ≤
  stage.len()` — the bound is caller-side only (all in-tree arms
  clamp); + the word-granular tail pad serves same-session residue
  past a non-multiple-of-8 arm end (possibly a different fd's
  bytes).
- **registry:** no session state — per-message dispatch; REGISTER
  badge-gated (`out.badge != 0 → REGISTER_DENIED` :86-88 — spawned
  programs cannot publish names); LOOKUP open to all (the designed
  resolver channel — the F-D3-A-1 reach); `info.length >= 5`
  decoder bound (a-v1-corr); deposit keep/revoke hygiene (:150-153)
  verified.
- **blk door**: F-D3-A-1 — the only provider whose session check
  binds HELLO/CLOSE but not stream ops (sanctioned ride-along —
  whose recorded rider set does not cover the real caller set).

### B.4 — cross-service pull consistency: **findings-filed** (F-D3-A-4)

Converted legs all route `pull_bounded`/`d3_pull_bounded` +
`d3_pull_word`/`spawn_pull_word` — the hardened path. Unconverted
raw legs are enumerated at F-D3-A-4 (fetch/filereader/bulkread) —
the m-G4-1 class did not recur on providers (the only provider raw
leg, `domain_read_range`, is the recorded F-7-documented drain);
all providers' pull serves route through `D3SessionTable::pull_next`
(vfs :609, tmpfs :362) — the table is the single pull-cursor
implementation on v2.

### B.5 — TOCTOU / ordering: **CONFORMANT** (residuals folded into F-D3-A-1/-4)

- **STAT→pull window:** each op resolves the file at op-time; the
  pull stage is an arm-time snapshot — a STAT-says-N / READ-serves-M
  divergence is possible across ops but never *tears inside* a
  window. Bounded pulls type it (`Ambiguous`); raw legs truncate
  silently (F-D3-A-4). No epoch ties STAT to READ — sanctioned
  shared-namespace posture (the fd's own cursor is per-fd,
  advance-at-arm; `READ_BULK` shares it honestly).
- **Epoch/generation fail-closed?** On v2 sessions — yes: the pull
  is per-session, lapses on any non-NEXT op, stage cleared at
  epoch end. On the v1 blk door — **no**: ONE global
  `STREAM_LEN`/`STREAM_OFF`/`PROVIDER_STAGE` shared by every tid
  (F-D3-A-1's composition).

---

## Findings

#### F-D3-A-1 — the blk door's sanctioned ride-along is reachable by every registry resolver, not just the designed probe: stream ops carry no tid check under `session_open` (which vfs holds whenever the disk is mounted — effectively always), and the post-A-V1-1 registry mint delivers the door as a WRITE Endpoint cap to any `lookup_service` caller — so every spawned program can issue `LOAD_RANGE`/`NEXT`/`STORE_CHUNK`/`STORE_RANGE` on the live session: arbitrary sector read, arbitrary sector write bypassing the vfs read-only model, and a pull-hijack arm on vfs's own drain (major — integrity boundary + whole-disk access via the designed resolver channel; the ratified doctrine's recorded rider set is narrower than the real one)

- **surface:** `crates/virtio-blk-driver/src/main.rs` door loop
  :2063-2229 — `session_open`/`session_tid` are consulted only on
  the HELLO arm (:2074-2088, `session_open && out[0] !=
  session_tid → busy`) and the CLOSE arm (:2090-2108, same gate);
  the stream arms — `D3_OP_LOAD_RANGE` :2113-2157,
  `D3_OP_NEXT` :2159-2172, `D3_OP_STORE_CHUNK` :2174-2190,
  `D3_OP_STORE_RANGE` :2192-2221 — dispatch with NO tid check
  whenever `session_open` is true; the `_ if !session_open` arm
  (:2109-2112) is the only gate and it is a door-state gate, not a
  caller gate. The pull state is ONE global pair
  `STREAM_LEN`/`STREAM_OFF` (:1171-1172) over ONE global
  `PROVIDER_STAGE` (:1168) — shared across all tids by
  construction.
- **stream:** the published `blk` service door — reached through
  `lookup_service(REG, "blk", …)` (`userland_rt/src/lib.rs:601-618`
  — `OP_LOOKUP` reply deposits the door into `out.cap_slots[0]`;
  `user/bulkread/src/main.rs:284` resolves exactly this name and
  its calls land — the busy-HELLO print at :441-444 and the
  wildcard-ERR `READ_BULK` at :446-453 are the wire-proven evidence
  that a spawned program's calls dispatch on this door). The LOOKUP
  reply cap is kernel-minted by `narrow_reply_caps`
  (`kernel/src/syscall/helpers.rs:451-460`) to `rights ∩ {WRITE}` —
  and WRITE suffices for the ops: `SYS_SEND` gates
  `Endpoint+WRITE` (`kernel/src/syscall/mod.rs:169`), `SYS_CALL`
  gates `Endpoint+WRITE` (:3031); only `SYS_RECV` needs READ
  (:443), which a rider never calls. The doctrine's recorded rider
  is `door_probe` (:2048-2052 comment: "the binding is
  single-*opener*, not per-op … `door_probe` is exactly such a
  ride-along"); the actual rider set is **every spawned program** —
  the registry has no name ACL on LOOKUP (badge gate covers
  REGISTER only, :86-88).
- **reach:** in-tree and unconditional while vfs is mounted (the
  standing posture — `session_open` is held by vfs's mount epoch).
  A rider can: (a) **read any sector** — `LOAD_RANGE(lba, count≤4)`
  → CHUNK → `NEXT`×(count·64) drains ≤2048 B per arm, loop to cover
  the disk — no fs session, no fd, no name; (b) **write any
  sector** — `STORE_CHUNK`×43 fills the shared stage (off+48 ≤ 2048
  checked :2177-2180), `STORE_RANGE(lba, count)` commits
  `write_sectors` (:2205-2212) — bypassing the vfs-level `read-only`
  refusal entirely (the door's own alphabet is r/w); (c) **hijack
  vfs's pull** — vfs's `domain_read_range`
  (`vfs_server/src/main.rs:890-940`) drains its own NEXT leg off the
  SAME global cursor/stage: a foreign `LOAD_RANGE` landing between
  vfs's LOAD_RANGE-CHUNK and its pull completion re-arms stage+cursor;
  loop-top non-NEXT lapses first (:2067-2072) but the foreign op
  then re-arms on its own merits. If the foreign arm's byte count
  equals vfs's *remaining* pull (`c·512 == stream − vfs_off`), vfs's
  terminator-NEXT returns DONE → `Ok(())` at :936 → vfs serves the
  foreign sectors to its client as honest file bytes; any
  mis-aligned arm lands DONE early → `complete=false` :911-916 →
  whole-range retry → 16 collisions (`PROVIDER_RETRIES=16`) →
  `IoError` — a standing DoS on every blk read while the adversary
  fires.
- **bound analysis:** the doctrine (28.7/DQ-28-9(a) at :2040-2047 +
  28.8/28-rev-F-6 at :2048-2052) is *recorded and ratified* — the
  39.2 cycle dispositioned it "documented, sanctioned, bounded"
  (report §4.3, carried context). What the record does not cover is
  the reach: "the session tid names who opened the door epoch, not
  who may issue ops inside it" was written for a caller set of
  designed provider probes; post-A-V1-1 the caller set is every
  program that can name `"blk"` to the registry — which is all of
  them. The consequence envelope changes class accordingly: what
  was a provider-internal convenience is an unmediated disk
  read/write + integrity primitive for the adversary class (the
  spawned program). The corrective is contract-shaped — per-op tid
  scoping or a bounded rider whitelist are doctrine amendments —
  amendment-class, architect disposes; the *premise-vs-reach gap*
  is the finding.
- **severity + trigger sketch:** **major** — in-tree reach with
  designed callers only: a spawned program
  `lookup_service`s `"blk"`, takes the busy-HELLO refusal in
  stride, then issues `STORE_CHUNK`×43 + `STORE_RANGE(lba,1)` to
  overwrite any disk sector (e.g. a D1 superblock or a file's
  backing sectors) while the vfs layer reports `read-only`; or
  `LOAD_RANGE(lba)` + `NEXT` drain to read any sector. Hijack:
  `LOAD_RANGE(lba=B, 4)` fired continuously during a `cat` — each
  aligned collision (window between vfs's CHUNK and its first NEXT,
  or a 512-aligned re-arm mid-drain) substitutes B's sectors for the
  requested file's bytes with a clean DONE; each mis-aligned
  collision forces vfs's whole-range retry, and 16 in a row →
  `IoError`.
- **owner suggestion:** a doctrine corrective — either per-op
  `out[0] == session_tid` enforcement on the stream arms (breaking
  `door_probe` — the comment itself names the casualty, so the
  probe needs a re-scope onto the bound tid or its own transport),
  or an explicit rider allowlist tid-set; alternatively formalize
  the shared-cursor semantics in the contract and accept the
  read/write reach deliberately. Also note the natural split: the
  door could serve reads to riders but keep STORE_* opener-scoped —
  the write arm is the sharpest edge. Audit lane does not fix.

#### F-D3-A-2 — the pull classifier's Lapsed set `{u64::MAX, u64::MAX−1}` is narrower than the kernel's IPC error alphabet: `SYS_ERR_IPC_COPYOUT` (`MAX−2`) and `SYS_ERR_OBJECT_DESTROYED` (`MAX−10`) classify as `Data` on every pull leg — bounded pulls fill the window with error-pattern words and mis-verdict `Overrun`; can't-know pulls (`want=usize::MAX`) never terminate (minor — termination/classification gap under peer-death or copyout failure; not adversary-steerable but real)

- **surface:** `userland_rt/src/lib.rs` — `d3_pull_word` :457-465
  (`w == u64::MAX || w == u64::MAX - 1 → Lapsed`), `spawn_pull_word`
  :470-482 (identical two-value set); every raw leg's `err()`
  mirrors it — `domain_read_range` exact-match four-set at
  `vfs_server:906`, `bulkread` :113-115, `fetch` :89-91,
  `filereader` :73-75, toolcall `fs_is_err` :403-405. The kernel
  returns the wider set through `frame.rax`:
  `SYS_ERR_IPC_TIMEOUT = MAX−1` (`abi.rs:286`),
  `SYS_ERR_IPC_COPYOUT = MAX−2` (:292 — the receiver's out-buffer
  rejected the copy after the message committed),
  `SYS_ERR_OBJECT_DESTROYED = MAX−10` (:316 — the endpoint was
  destroyed while the caller was blocked — `ipc_object_destroyed()`
  wake at `syscall/mod.rs:3128/:3209/:3326` etc.).
- **stream:** any NEXT leg on any pull — the words arrive as reply
  rax values; `MAX−2`/`MAX−10` are not `== MAX`, not `== MAX−1`,
  and `& 0xffff_ffff` is `0xFFFF_FFFD`/`0xFFFF_FFF6` ≠ `0x37` →
  `PullWord::Data`.
- **reach:** (a) provider teardown mid-pull — the door endpoint
  destroyed while a caller's NEXT is blocked → `OBJECT_DESTROYED`
  lands as a data word; subsequent calls fail `MAX` (cap gone) →
  Lapsed — so the destroyed-arm is narrow but real; (b) a caller
  whose recv buffer unmaps mid-pull → `COPYOUT` on *every*
  subsequent call — persistent — and on a **can't-know arm**
  (`want=usize::MAX` — toolcall's LS arm :441 and file arm :590;
  shell's `vfs_cat` SEEK-fail arm) the pull **never terminates**:
  every NEXT is a persistent `Data` word, `got` climbs, `store`
  caps at `out.len()`, loop forever — the pull contract's
  termination property fails; (c) bounded arm: `MAX−2`/`MAX−10`
  words fill the window until `got ≥ want` → `Overrun` — refused
  but mis-classed (the failure reads as provider over-delivery, not
  a transport fault), and the pattern words land in caller buffers
  before the refusal; (d) provider-side raw leg:
  `domain_read_range` counts `MAX−10` as a data word, drains `stream`
  words of `0xF6`-pattern into the stage, terminator-NEXT repeats it
  → retry → `IoError` — typed end-state, garbage window.
- **bound analysis:** the pull discipline exists to bound the leg —
  the can't-know arm's only terminator is a sentinel or lapse;
  widening the kernel's typed-error band without widening the
  classifier leaves an alphabet-shaped hole exactly where the
  discipline is supposed to hold. The `u64::MAX − x` family is the
  kernel's typed-error convention (`abi.rs:286-325` — the whole
  `MAX-1`..`MAX-15` band is spoken for) — the classifier's two-value
  set is a snapshot of an earlier, smaller alphabet.
- **severity + trigger sketch:** **minor** — real termination +
  classification gap, but reach needs peer-death (a provider door
  destroyed mid-pull — possible on crash/teardown, not
  adversary-steerable from the spawned-program class) or a
  self-inflicted copyout failure. Trigger (mechanical): a pull
  caller whose `out` buffer is unmapped before the NEXT's reply
  copyout — every NEXT returns `MAX−2` → bounded arm Overruns on
  pattern bytes; can't-know arm spins.
- **owner suggestion:** widen the lapse class to the typed-error
  band — e.g. `w >= SYS_ERR_CLAIM_INVALID` (`MAX−15`) or
  `w > u64::MAX − 16` — in `d3_pull_word`/`spawn_pull_word` and the
  raw-leg `err()` twins; the kernel's convention puts every typed
  failure in the top band, so the check is one comparison, not an
  alphabet chase. Audit lane does not fix.

#### F-D3-A-3 — `d3_vfs_is_err` is a low-32 mask, not a word compare: every wire word `≡ 0x37 (mod 2³²)` (~2³² values) is an ERR alias on all v2 pull/reply paths — wider than the recorded F-7 sentinel set `{0x35, 0x37, MAX, MAX−1}` — and the providers' own blk pull checks `w == D3_OP_ERR` exactly, so a file carrying `0x…0000_0037` in any word is served fine at the provider leg but unrepresentable on every client pull (minor — doc-vs-mechanism divergence + cross-leg inconsistency; outcomes typed or truncation, never a hole)

- **surface:** `shared/src/d3_contract.rs:341-343`
  `d3_vfs_is_err(word) = word & 0xffff_ffff == D3_OP_ERR` — the
  mask means `0xDEAD_BEEF_0000_0037`, `0x0000_0001_0000_0037`, etc.
  all classify ERR. `d3_pull_word` calls it
  (`userland_rt:460-462`) → `Sentinel`; the raw-leg `err()` twins
  use the identical mask (`bulkread:114`, `fetch:90`,
  `filereader:74`, toolcall `fs_is_err:404`). But the provider-side
  pull — `vfs_server::domain_read_range:906` — checks
  `w == D3_OP_DONE || w == D3_OP_ERR || w == u64::MAX || w ==
  u64::MAX-1` — four EXACT values — and its recorded restriction
  (:906-916 comment, 28.8/F-7) documents exactly those four.
- **stream:** the v2 NEXT wire — both directions: a staged data
  word `≡0x37 mod 2³²` is Sentinel→Ambiguous on bounded pulls
  (typed `wire-ambiguity` refusal) and terminator→silent-truncate
  on raw client legs (`err()` mask matches); the same word on the
  blk→vfs leg is plain data — `domain_read_range` stores it and
  vfs serves it onward — so the file's representability depends on
  which leg reads it.
- **reach:** any file whose bytes contain a `≡0x37 mod 2³²` word —
  an ordinary content shape, not a crafted one — reads fine through
  vfs's blk drain (provider side, exact match) and is then refused
  mid-window (`Ambiguous` → typed) or silently truncated (raw
  client legs) at that word. On the v1 blk wire the exact-match
  check means the same bytes are *representable* there — one disk
  image, two answers.
- **bound analysis:** the F-7 recorded set is "equal to
  `D3_OP_DONE (0x35)`, `D3_OP_ERR (0x37)`, `u64::MAX`,
  `u64::MAX-1`" — four exact words. The implemented ERR class is
  ~2³² words; the documented restriction understates the
  unrepresentable-data class by a factor of 2³² on every
  mask-using leg. Both directions stay in the typed/truncate
  channels — there is no hole — but the *recorded* contract and
  the *implemented* contract diverge, and the provider leg's exact
  match diverges from every client leg's mask.
- **severity + trigger sketch:** **minor** — fidelity +
  documentation divergence, no integrity hole. Trigger: a tmpfs
  file written `0xABCD_0000_0000_0037` as its first data word —
  `cat` (bounded arm) prints `refused wire-ambiguity`/`+? more`;
  `fetch` (raw leg) silently truncates at word 0; the same bytes
  through the blk path reach vfs's stage unscathed.
- **owner suggestion:** pick one contract — narrow `d3_vfs_is_err`
  to the exact `0x37` compare (widening the representable set back
  to the recorded four) or re-record the F-7 restriction as the
  `≡0x37 mod 2³²` family and make `domain_read_range`'s check match
  the mask; either way the two legs should share one sentinel
  alphabet. The wider set is the conservative choice — a contract
  amendment either way — architect disposes.
  Audit lane does not fix.

#### F-D3-A-4 — the raw pull legs in `user/fetch`, `user/filereader`, `user/bulkread` never adopted `pull_bounded`/`d3_pull_word`: hand-rolled `== D3_OP_DONE || err(w)` drains with no `Ambiguous`/`Overrun` classes — the A-S1-1/m-G4-1 unconverted-consumer class on a surface the shell report explicitly excluded (minor — silent truncation shapes on designed programs; the A-S1-1 recommendation already named the sweep)

- **surface:** `user/fetch/src/main.rs` `read_all` :98-133 —
  `if v == D3_OP_DONE || err(v) { break; }` at :117 (raw
  `call_words(NEXT)` loop, early-break = silent short read — no
  distinction between end-of-window and sentinel-in-window);
  `user/filereader/src/main.rs` same shape at :99; `user/bulkread`
  `pull_verify` :163, `pull_n_verify` :181, `pull_count` :197-205 —
  all break on `D3_OP_DONE || err(w)`; `err(w)` at :113-115
  (`w & 0xffff_ffff == 0x37 || MAX || MAX−1`). None of the three
  programs' legs has an `Overrun` concept — an over-delivering
  provider drains until a terminator arrives (never bounded by
  want).
- **stream:** the v2 vfs/tmpfs NEXT wire on designed callers —
  `fetch`/`filereader` are the user-facing read programs; bulkread
  is the conformance leg for bulk reads.
- **reach:** a file carrying a sentinel-shaped word truncates
  silently at that word on all three programs (no `wire-ambiguity`
  marker — the A-G1-1 hole class, unmitigated); a provider
  over-delivering past a declared window overwrites nothing (each
  drains to its own buffer or counts) but is never flagged —
  `pull_count` happily counts words from a misbehaving provider
  forever (no `want` ceiling — a stuck-armed provider that never
  sends DONE hangs the drain: the loop's only exits are DONE/err).
- **bound analysis:** same class as A-S1-1 — the corrected
  machinery exists in `userland_rt` and these programs already link
  it (they call `call_words`); the conversion just never reached
  them. The shell report's §G scoped `user/*` programs out
  ("share userland_rt's machinery but aren't the commissioned
  surface" — SHELL report :565); its §H recommendation asked for
  "every hand-rolled `== D3_OP_DONE`/sentinel test across client
  crates" — this is the enumerated remainder of that sweep,
  filed so the corrective has anchors.
- **severity + trigger sketch:** **minor** — silent truncation on
  designed callers. Trigger: tmpfs file whose second word is
  `0x35`-or-`≡0x37`-shaped → `fetch`/`filereader` print a clean
  short file; `bulkread`'s pattern-checker mis-verifies silently if
  the planted words alias terminators.
- **owner suggestion:** the pending conversion sweep — route all
  three through `d3_pull_bounded` with an armed `want` where known
  (`fetch`/`filereader` have `read_all`'s window semantics →
  `usize::MAX` can't-know arm or the STAT-then-bound convention).
  Audit lane does not fix.

#### F-D3-A-5 — `D3SessionTable::arm_pull(idx, len)` takes `len` unbounded and `pull_next` slices `stage[off..off+8]` trusting `pull_len ≤ stage.len()` — the stage bound is a caller-side convention, not a table invariant; and a non-multiple-of-8 `pull_len` serves the session's own prior-window residue as tail padding (possibly a different fd's bytes) — in-entitlement but nonzero (note — latent API precondition; every in-tree arm clamps correctly)

- **surface:** `shared/src/d3_session.rs` — `arm_pull` :144-150
  (`s.pull_len = len` — no bound); `pull_next` :161-172 returns
  `(off, pull_len)` for `off < pull_len`; the serve arms slice
  `stages[idx][off..off+8]` (vfs :612, tmpfs :362-365) — sound iff
  `pull_len ≤ 4096` holds. Every in-tree arm clamps — vfs READ
  `min(len,512)` :663 → arm `bytes` :669; READ_BULK `min(len,4096)`
  :697 → :704; tmpfs :446/:481 → `n=min(avail,len)` :450/:485; LS
  `wlen ≤ buf.len()`; STAT 16 — so the precondition holds today by
  convention.
- **stream:** provider-internal — a future arm (`len > 4096`) makes
  `pull_next` yield `off ≥ 4096` → `stage[off..off+8]` slice panic /
  OOB on a static.
- **reach:** latent — no in-tree arm exceeds the stage; the table's
  API doesn't carry the bound, so the invariant is per-callsite
  discipline plus this note.
- **bound analysis:** companion wrinkle — when `pull_len` isn't a
  multiple of 8, `pull_next` still serves a full 8-byte word at the
  last offset (e.g. `pull_len=3` → `stage[0..8]`), and the pad
  bytes are whatever the session's stage held from its *previous*
  arm — a prior READ's window residue, possibly a different fd's
  bytes (the stage is shared per session, not per fd). The pad is
  always data the session itself staged — never cross-session
  (stage index is per-session) and never foreign (cleared on CLOSE
  + sweep) — but the recorded "wire pads the tail word to 8B"
  posture reads as zero-padding in spirit where the bytes are
  actually same-session residue. Deterministic, bounded to
  `off+8 ≤ stage.len()` whenever the arm bound holds.
- **severity + trigger sketch:** **note** — latent precondition +
  residue-shape clarification; in-tree arms all clamp. Trigger
  (latent arm): a future provider arm of `len > 4096` panics the
  domain at the pull boundary.
- **owner suggestion:** carry the bound into the type —
  `arm_pull(idx, min(len, D3_BULK_MAX))` or a debug-assert +
  `pull_len.min(stage.len())` at serve time; and record the pad's
  provenance (same-session residue, not zeros) in the contract
  note. Audit lane does not fix.

#### F-D3-A-6 — reply-codec footguns: `d3_vfs_err_code(word) = word >> 32` decodes ANY reply word — `u64::MAX`→`0xFFFFFFFF`, `DONE`/`ACK`→0 — and every `r != D3_OP_CHUNK → Err(err_code(r))` arm maps non-ERR replies (lapses included) into the typed-error channel with a fabricated code; `d3_vfs_val`/`d3_vfs_err` pack `payload<<32`/`code<<32` unmasked — a payload ≥2³² silently truncates (note — fidelity; errors stay typed, codes are garbage)

- **surface:** `shared/src/d3_contract.rs` — `d3_vfs_err_code`
  :337-339, `d3_vfs_val` :346-349, `d3_vfs_err` :333-336 (all
  unmasked shifts); call sites that decode unconditionally:
  `vfs_read_bulk` `r != CHUNK → Err(d3_vfs_err_code(r))`
  `userland_rt:571-573`, toolcall :432/:547/:586,
  `fs_err_show`-adjacent code paths; bulkread's blk-door print
  `d3_vfs_err_code(r)` on the wildcard ERR (fine — it IS an ERR)
  vs the same call on a lapse (garbage).
- **stream:** any reply word outside `D3_OP_ERR|code<<32` shape —
  most sharply `u64::MAX`/`MAX−1` (lapses) → `0xFFFFFFFF`/
  `0xFFFFFFFF` — the recorded `grep: err code=4294967295` in the
  u13 TCG log is exactly this shape reaching the console; and
  `DONE`/`ACK` → code `0`, outside the providers' 1-12 band.
- **reach:** every request-level reply check of the `!= CHUNK`
  shape decodes `err_code` on the reply — a lapse reads as a typed
  refusal with a fabricated code; a misbehaving provider answering
  `DONE` to a request reads `Err(0)`. The shape is honest
  (everything lands in the Err channel) but the code is noise —
  consumers printing/branching on it see garbage. Companion:
  `vfs_read_bulk`'s `PullDrain::Done { got, .. } → Ok(got*8)`
  ignores `tail` — an ERR-family terminator at exactly the window
  bound reads as a clean `Ok` — the producer-side arm of the
  folded-short-Ok shape A-S1-2 filed on the consumer side (the got
  bytes are honest; the terminator's refusal class is dropped).
- **bound analysis:** the codecs are total-by-construction (pure
  shifts) — the gap is decode-without-classify: `err_code` is
  meaningful only when `d3_vfs_is_err` held, and no call site
  checks that first. `d3_vfs_val`'s unmasked `payload << 32`
  silently truncates ≥2³² payloads — SEEK's own sites bound
  `new_off < 4 GiB` so it is latent, but the helper carries no
  guard.
- **severity + trigger sketch:** **note** — fidelity, never a hole:
  a NEXT-lapse on a `!= CHUNK` arm reports `code=4294967295`
  (observed in the u13 log); a `Done{tail=ERR}` window reports
  `Ok(got*8)` where the terminator was a refusal.
- **owner suggestion:** callers that distinguish (the refusal-code
  print path) should gate `err_code` behind `d3_vfs_is_err` first —
  or the helper could return `Option<u64>`; `vfs_read_bulk`'s
  `Done` arm can match `tail == D3_OP_DONE` like the toolcall arms
  do. Audit lane does not fix.

#### F-D3-A-7 — the conformance fuzz harness drifts from the real v2 dispatch: it binds `D3_OP_HELLO` (`0x30`, the v1 alphabet) as a session binder where real v2 providers bind only `D3_VFS_HELLO` (`0x40`); and its pull model computes `want` from the *requested* length where the real providers arm `min(avail, len)` (note — harness-only fidelity drift; the corpus/sweep coverage it feeds is still meaningful)

- **surface:** `conformance/fuzz/src/harness/d3_wire.rs:111` —
  `d3::D3_OP_HELLO | d3::D3_VFS_HELLO => match t.bind(tid)` — the
  model's bind is hello-op-agnostic (documented at :110-111), but a
  `0x30` op on a real vfs/tmpfs door lands in the `_` arm →
  `no-session`/unknown-op typed, never a bind; and :185
  `want = (w[2]).div_ceil(8)` models the request, not the real
  `arm_pull(min(avail, len))` — the model can't express a
  shorter-arm window (the Ambiguous-producing shape).
- **stream:** host harness only — the corpus replay + seeded sweep
  it feeds (:397-420) cover the table's pull discipline, not the
  providers' arm bound.
- **reach:** none on the wire — the drift means the harness's
  coverage claims for "cross-tid session attacks" are slightly
  wider than the real dispatch (0x30 binding exists only in the
  model), and the armed-length asymmetry is unmodeled.
- **bound analysis:** the harness asserts A-G1-1's fix shape
  correctly (sentinel-in-window → ambiguity verdict, never hole);
  the drifts are modeling simplifications, not wrong assertions —
  worth recording so corpus verdicts aren't read as dispatch
  truth.
- **severity + trigger sketch:** **note** — no wire consequence;
  fidelity gap in the coverage instrument.
- **owner suggestion:** split the HELLO arm (`0x40` binds, `0x30`
  → the `_` path) and arm `want` from `min(avail-model, w[2])` when
  an avail model exists — or record the drift in the harness
  header. Audit lane does not fix.

## C. Coverage matrix (surface × bound class — the backbone surface)

| surface | framing/length arithmetic | session lifecycle | sentinel/terminator | dispatch totality | cross-caller isolation |
|---|---|---|---|---|---|
| `pull_bounded` core | want bound + word classes complete (Data/Sentinel/Lapsed) | n/a — stateless per call | Done/Ambiguous/Overrun/Lapsed typed; **Lapsed set narrower than kernel alphabet — F-D3-A-2** | all word classes classified | n/a |
| `d3_contract` alphabet/codecs | ERR/VAL shifts unmasked — F-D3-A-6 latent arm | session = tid + provider table | ERR alias ~2³² wide vs recorded 4 — F-D3-A-3 | `_`→typed on every provider | name-bound + ERR-code bands total |
| `D3SessionTable` | `arm_pull` len unbounded — F-D3-A-5 | bind/find/release total; lapse-on-non-NEXT per session | `pull_next` DONE at off≥len; tail pad = same-session residue — F-D3-A-5 | table is pull-cursor truth | per-session stage/fds/token sets — unforgeable |
| vfs_server provider | `min(len,512/4096)` + `min(avail,·)`; fd bound present | HELLO+sweep, CLOSE teardown+stage fill | sentinel set recorded F-7; `domain_read_range` exact-match — F-D3-A-3 divergence | all arms typed | per-session isolation verified; stage cannot alias |
| tmpfs provider | same clamps + `min(avail,len)` | same lifecycle + u32 generation | same NEXT shape | all arms typed | generation-catch fail-closed |
| registry | `info.length≥5` bound (a-v1-corr) | per-message, no session | n/a | `_`→BAD_OP; REGISTER badge-gated | LOOKUP open = F-D3-A-1's reach |
| blk door (v1) | bounds checked post-F-39-2-B | **tid gate only on HELLO/CLOSE — F-D3-A-1** | DONE-at-cursor + lapse-on-non-NEXT | `_`→untyped ERR (recorded) | **ONE global cursor/stage — F-D3-A-1** |
| client pull legs (inventory) | converted: want armed or can't-know; raw: unbounded | n/a | converted typed; raw silent — F-D3-A-4 | n/a | stage-side verified |

## D. Reproduction notes

- **F-D3-A-1 (mechanical, source-level):** the composite trigger is
  spelled out in the finding — the host pins assert every leg of
  the reach chain (tid-check totality = the `!= session_tid`
  compare exists exactly twice on the door, WRITE mint anchor,
  `SYS_SEND`/`SYS_CALL` WRITE gates, `lookup_service` deposit arm,
  bulkread's `"blk"` resolve + busy-HELLO + landed wildcard-ERR
  probe). A TCG reproducer would need a spawned program that STOREs
  on the looked-up door — named gap §G.
- **F-D3-A-2 (host arithmetic):** `u64::MAX-2` and `u64::MAX-10`
  run through the exact `d3_pull_word` predicate order — both land
  `Data` (the pin carries the model); the can't-know termination
  argument is structural (`want=usize::MAX` exits only on Sentinel
  or Lapsed — a persistent Data-class error word is neither).
- **F-D3-A-3 (host arithmetic):** `0xDEAD_BEEF_0000_0037 &
  0xffff_ffff == 0x37` is true while `== 0x37` is false — the pin
  models both legs verbatim.
- **F-D3-A-4 (source enumeration):** the three legs' `err()` twins
  + break shapes are pinned verbatim; no bound or verdict class
  exists in them.
- **F-D3-A-5/-6/-7 (source pins):** anchors asserted; no state
  reproduction needed for note class.
- No hardware required: every finding's trigger is a wire sequence
  or a syscall-ABI word — all provable at source + host arithmetic.

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-D3-A-1 | **major** | blk door ride-along reachable by every registry resolver — stream ops skip the tid check under `session_open`; arbitrary sector R/W bypassing vfs read-only + pull-hijack on vfs's drain |
| F-D3-A-2 | minor | pull classifiers' Lapsed set `{MAX, MAX−1}` misses `SYS_ERR_IPC_COPYOUT`/`OBJECT_DESTROYED` — Data-class error words; can't-know arms can spin forever |
| F-D3-A-3 | minor | `d3_vfs_is_err` low-32 mask = ~2³² ERR aliases vs recorded 4-word set; provider blk pull uses exact-match — cross-leg divergence |
| F-D3-A-4 | minor | raw pull legs in fetch/filereader/bulkread — A-S1-1 class, unconverted |
| F-D3-A-5 | note | `arm_pull` len unbounded (caller convention only); word-granular tail pad = same-session residue |
| F-D3-A-6 | note | `err_code` on non-ERR replies → garbage codes; `Done{tail}` unchecked at `vfs_read_bulk`; unmasked `<<32` packers latent |
| F-D3-A-7 | note | fuzz harness binds `0x30` (real providers refuse) + models requested-not-armed want |

## F. Context register (documented, sanctioned, bounded — not findings)

- **F-7 sentinel-set restriction (carried):** NEXT-pull payload
  words in the recorded sentinel set are unrepresentable —
  documented at `vfs_server:906-916`, re-stated in every prior
  report; F-D3-A-3 is the doc-vs-mechanism width divergence on
  that set, not the restriction itself.
- **blk ride-along doctrine (carried + re-scoped):** ratified
  28.8/F-6 — recorded at `virtio-blk:2040-2062`; the 39.2 report
  carried it as context ("documented, sanctioned, bounded").
  F-D3-A-1 files the premise-vs-reach gap on that record; the
  doctrine text itself is not re-filed.
- **`fs_stat_typed` raw NEXTs + `exec_cat` can't-know asymmetry
  (carried):** i2-corr's carry row ("a future sweep — not this
  lane's scope") — noted, not re-filed; F-D3-A-4 adds the
  user-program legs to the same sweep list.
- **`domain_read_range` hand-rolled drain (recorded):** the F-7
  comment documents its exact-match sentinel leg deliberately.
- **word-granular tail pad:** "the wire pads the tail word to 8B"
  documented at `vfs_read_bulk`/`d3_pull_bounded` — F-D3-A-5 only
  clarifies the pad's *provenance* (residue, not zeros).
- **blk untyped ERR taxonomy** (recorded in 39.2's context nit).
- **single-requester mailbox/door posture** (28.7/DQ-28-9(a)).
- **no wire epoch/sequence fields** — rendezvous ordering is the
  protocol's ordering story; the pull cursor is the only stream
  state — recorded here as the answer to the commissioned question,
  not a finding.

## G. Gaps (named honestly)

- **No TCG leg exercises F-D3-A-1's arms** — the ride-along is
  proven structurally (resolvability + dispatch + bounds) but no
  scripted session issues a foreign STORE/LOAD_RANGE on the
  looked-up blk door, and no TCG timing leg collides a LOAD_RANGE
  into vfs's drain window. The reach chain is host-pinned end to
  end; the on-wire fire is the named gap.
- **F-D3-A-2's destroyed/copyout arms are mechanism-named** — the
  classifier gap is pinned, but no TCG leg kills a provider mid-
  pull (peer teardown of a door cap isn't a designed leg) and no
  caller unmaps its own recv buffer mid-pull in-tree.
- **`user/*` raw legs are pinned not exercised** — a sentinel-
  aliased file + `fetch` run is not scripted; the class is the
  recorded A-S1-1 one.
- **`fs_cat`/`fs_stat_typed` carried items** stand as recorded
  (i2-corr) — not re-audited beyond confirming the anchors still
  hold at `38afa505`.
- **Assistant/toolcall converted legs** were walked for verdict
  mapping and want-shapes only — their surrounding program logic
  (GGUF parse, exec surface) is out of scope.

## H. Recommendations (corrective lane shapes)

- **F-D3-A-1 → a doctrine corrective (architect disposes):** per-op
  `out[0] == session_tid` on the four stream arms + re-scope
  `door_probe` onto the bound tid (or its own channel); or split —
  reads ride, STORE_* stays opener-scoped; or formalize the shared
  cursor and record the resolver reach in the doctrine text.
  Whichever shape: the recorded rider set must match the real one.
- **F-D3-A-2 → widen the lapse class** to the kernel's typed-error
  band (`w > u64::MAX - 16` covers `MAX-15..=MAX-1`) in
  `d3_pull_word`, `spawn_pull_word`, and every raw `err()` twin;
  consider a `PullDrain`-level termination bound or a max-words cap
  on can't-know arms as defense in depth.
- **F-D3-A-3 → unify the sentinel alphabet** — either narrow
  `d3_vfs_is_err` to exact-`0x37` (re-recording F-7 as the literal
  four-word set) or widen `domain_read_range` to the mask and
  re-record F-7 as the `≡0x37 mod 2³²` family; one alphabet across
  all legs either way.
- **F-D3-A-4 → land the pending sweep** (the A-S1-1 recommendation)
  — convert fetch/filereader/bulkread to `d3_pull_bounded`; fold in
  the carried `fs_stat_typed`/`exec_cat` arms in the same pass.
- **F-D3-A-5 → bound `arm_pull` at the table** (`pull_len.min(
  stage_capacity)` or an assert) so the invariant lives in the
  type, not at six callsites.
- **F-D3-A-6 → gate `err_code` behind `is_err`** (or return
  `Option<u64>`), and match `tail == D3_OP_DONE` in
  `vfs_read_bulk`'s `Done` arm.
- **F-D3-A-7 → split the harness HELLO + model the arm bound** so
  corpus verdicts track the real dispatch.
- **Process:** the D3 backbone now holds the complete pull-leg
  inventory (converted + raw + provider + harness) — worth
  freezing as the reference list for any future framing change
  (a tagged-word amendment would touch every row of §C's sentinel
  column).

## I. Verdict

**`findings-filed` — `0c/1M/3m/3n`.** The backbone itself is sound:
`pull_bounded`'s four-way verdict machine is correct, the provider
session tables isolate cleanly, dispatch is total and typed, and
the F-39-2-B arithmetic class is closed on every length path
walked. The one major is a doctrine reach gap — the v1 blk door's
sanctioned ride-along was recorded for designed probes and is in
fact open to every spawned program via the registry mint, with a
single global pull cursor/stage as the blast radius. The minors are
classifier gaps (a wider kernel error alphabet than the pull legs
recognize; a wider ERR-alias mask than the contract records) and
the enumerated unconverted legs. Amendment-class items (armed
length on the wire, ride-along doctrine scope) are marked for the
architect, not filed.

**HOLD discharge:** `audit: cycle delivered — findings-filed
(0c/1M/3m/3n)`. No fabricated severities; CONFORMANT only where
evidence stands at anchor; parallel-lane files read-only; in-flight
work never cited as landed. TCG-only evidence, never hardware —
deterministic arms proved by host arithmetic (pins); the major's
reach is host-pinned end-to-end with the on-wire collision named as
a gap, same convention as A-V1-1.
