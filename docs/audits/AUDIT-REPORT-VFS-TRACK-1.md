# AUDIT-REPORT-VFS-TRACK-1 — the fifth external audit (file-system providers + shared machinery)

**Engagement:** lane `audit-vfs-1` — the external adversarial audit
cycle over the file-system *providers* and their shared machinery —
the `tmpfs` RAM-backed provider, the `vfs_server` blk-backed provider,
the shared `D3SessionTable` multi-requester machinery they mount, the
`registry` naming authority, and the wire-level contract edges of
`shared/src/d3_contract.rs` — commissioned by the architect under the
Phase-39.2 cycle's conventions
(`docs/audits/AUDIT-REPORT-PHASE39-39.2.md`,
`AUDIT-REPORT-ASSIST-TRACK-1.md`, `AUDIT-REPORT-INIT-TRACK-1.md`,
`AUDIT-REPORT-SHELL-TRACK-1.md` replicated: anchors re-derived,
findings filed with file:line + reproduction shape, zero fabricated
severities, CONFORMANT never claimed without evidence). Every prior
cycle audited *clients* of the service plane; this one audits the
*serving* side.

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`83b3a269`. Branch `audit/vfs-1`. All file:line cites are at
`83b3a269`, re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_v_audit1.rs`) re-derives each
load-bearing anchor at whatever HEAD it runs on.

**Adversary:** a caller inside the designed caller set — the shell
and spawned programs are the designed callers of every provider door —
sending adversarial wire words through real ops: sentinel-valued fd
words (`0`/`u32::MAX`/`u64::MAX`), wrapped arithmetic (`fd+1`,
`off+4096`, `flen+i64::MAX`), interior-NUL and non-UTF8 name fields,
cross-session fd token guesses, HELLO re-binds, and mid-epoch death
(a holder that exits without CLOSE). On the registry: a badge-0
service domain is trusted to register — the adversary is the
*registered object itself* (what the deposit mints back out to every
resolver) plus the collision/lifecycle posture of the name table.
Boundary: other sessions' pull windows and fd sets, the providers'
own memory, the authority the lookup mint hands out.

**Method:** read-only on source (the lane authors report + host pins +
ledger row + sidecar only). The whole provider surface walked
end-to-end: `tmpfs/src/main.rs` (623 lines — arena accounting, fd
generation, the serve loop, sweep, all op arms), `vfs_server/src/main.rs`
(1136 lines — both arms, mount, the sector closures, serve_op), the
transport crates `crates/veridian-vfs-core/src/{client,fd_table,
block_transport}.rs`, `shared/src/d3_session.rs` (238 lines, full),
`shared/src/d3_contract.rs` (377 lines, full), `registry/src/main.rs`
(189 lines, full), `libveridian/src/{ipc,syscalls}.rs` (the name and
ABI layers), `init/src/loader.rs` (the mint points + badge model),
`kernel/src/cap/{space,cnode}.rs` + `kernel/src/syscall/mod.rs` +
`kernel/src/sched/tcb.rs` (the IPC cap-transfer path and the tid
machinery the session table leans on), `userland_rt/src/toolcall.rs`
(the `assist_mem_*` fence), `assistant/src/main.rs` (the
`assist_history_<sid>` lineage), and `Cargo.toml` (overflow-check
posture).

**Verdict: `findings-filed`** — 8 findings (1 major — a corrective
recorded as landed is dead declaration: the LOOKUP mint's WRITE-only
narrowing never reaches the kernel and every resolver still receives
RW|GRANT on the service door; 4 minor; 3 notes), 0 critical. The
record moves to `audit: cycle delivered — findings-filed
(0c/1M/4m/3n)`.

---

## A. Surfaces table (anchors re-derived at `83b3a269`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. `tmpfs/` provider — arena accounting + file lifecycle | bounds `TMPFS_ARENA_BYTES=64KiB` :74, `TMPFS_MAX_FILES=8` :76, `TMPFS_FILE_CAP=8KiB` :79, `TMPFS_WRITE_CAP=40` :81; per-file arena slice `ARENA[8][8192]` :103-104; CREATE truncate-in-place vs slot-claim :382-399 (generation bump only on claim :398); WRITE bounds :480-498; DELETE :599-614; fd alloc/get :306-343; LS/STAT/SEEK :531-598 | **findings-filed** (A-V1-4 generation wrap; A-V1-7 close-stage residue; A-V1-6/A-V1-8 name-plane rows) — no op sequence exceeds the arena (structural per-slice accounting, name bytes live in the fixed slot); every refusal arm typed |
| 2. `vfs_server/` provider — blk read path + sessions | serve loop + deposit hygiene :486-496; HELLO+sweep :500-547; CLOSE teardown :557-575; serve_op arms :605-826 (READ :640-667, READ_BULK :675-700, CLOSE :701-712, LS :717-740, STAT :742-758, SEEK :761-815, read-only write trio :818-821); `domain_read_range` pull-drain :872-923; mount validators `block_transport.rs` :100-181; fd wrap at `owns_fd(idx, out[5]+1)` :647/:680/:762 and `fdv+1` :703 | **findings-filed** (A-V1-2 fd-bound absence + u64::MAX wrap; A-V1-3 seek-overflow parity; A-V1-6 name row) — stage/pull isolation per session holds; O_RDONLY fidelity is structural; every refusal typed |
| 3. `shared/src/d3_session.rs` `D3SessionTable` | `bind` find-first idempotent :67-79; `find(tid)` :82-86; `release` :104-106; `owns_fd` contains-check :109-114; `add_fd`/`drop_fd` first-free :118-141; `arm_pull`/`lapse_pull`/`pull_next` :144-173; kernel tid monotonicity `tcb.rs` `NEXT_TID.fetch_add(1)` :432 + `PLACEHOLDER_TID=0` :401 | **CONFORMANT** — recycled-tid → foreign-session is impossible by construction (monotonic tids, kernel-authored `sender_tid`); HELLO idempotence, sessions-full gating, per-session pull lapse, fd ownership all verified; `pull_next` OOB is unreachable (off multiples of 8 under `pull_len ≤ 4096`) |
| 4. `registry/` naming authority | `register` append-only :26-33; `lookup` first-hit :35-43; badge gate `out.badge != 0 → REGISTER_DENIED` :89-90; deposit keep/revoke :92-99 + :142-147; LOOKUP mint `rights: WRITE` :152-165 — dead declaration vs the ABI `cptrs[i] = cap.object_ref` `syscalls.rs` :95/:177/:275 → verbatim clone `cap/space.rs` :1697 + :7064 → door mint `RW|GRANT` `loader.rs` :3142; `from_message` no length bound `ipc.rs` :55-62/:80-87; `to_str` first-NUL/`""` `ipc.rs` :21-24 | **findings-filed** (A-V1-1 dead WRITE mint — every LOOKUP delivers RW|GRANT; A-V1-5 append-only register posture; A-V1-6 name-plane row) — the M-U-2a badge gate itself is real and live (spawned programs cannot REGISTER) |
| 5. Wire-level adversarial — `d3_contract.rs` edges | sentinel set 0x35/0x37/MAX/MAX-1 — documented restriction `vfs_server` :889-902; `d3_vfs_is_err` low-32 mask :341-343; `d3_vfs_val`/`d3_vfs_err` packing :333-352; ERR codes 1-12 :355-377; ops alphabet — READ_BULK=0x4A top op, no 0x4B; `D3_BULK_MAX=4096` :306; `D3_VFS_SESS_STAGE=512` :296; SEEK whence band starts at 1 :326 | **findings-filed** (A-V1-2 fd `u64::MAX`; A-V1-3 `SEEK_END`+positive overflow) — LS dirent sentinel-equal name words are the recorded F-7 restriction (carried, §F); 0-byte STAT serves `size=0` (not a sentinel); `fd=0`/`u32::MAX` refuse typed; cross-session fd theft is unforgeable (per-session token sets) |

## B. Surface dispositions

### B.1 — tmpfs provider: **findings-filed** (A-V1-4, A-V1-6, A-V1-7, A-V1-8)

- **Arena accounting is structural, not summable:** each file owns a
  dedicated `ARENA[f][8192]` slice (:103-104) — `TMPFS_FILE_CAP =
  ARENA/MAX_FILES` (:79) — so create+write overlap and append growth
  can never exceed the 64 KiB total: WRITE gates `len == 0 ||
  len > TMPFS_WRITE_CAP → malformed` (:480-483) and
  `cursor + len > FILE_CAP → file-too-large` (:496-498), and name
  bytes live in the fixed `TFile.name[32]` (:85-86) — never counted
  against the arena. No op sequence exceeds a bound; verified against
  every arm.
- **Write-partial-window is contiguous-only:** `cursor > file.len`
  refuses `malformed` (:490-494) — a write can sit *at* `len` (append)
  or inside it (interior overwrite), never past it — so no stale-tail
  hole can be authored (`file.len = max(len, cursor+len)` :508).
- **`too-many-files`/`file-too-large`/`bad-handle` totality:** the
  ninth file → `too-many-files` (:401-404); the over-cap write →
  `file-too-large` (:496-498); a foreign/dead/wrapped fd → `bad-handle`
  through `fd_get`'s triple gate (`fd >= MAX_FDS || !owns_fd` +
  live+generation :328-343). Totality holds.
- **DELETE→CREATE fd aliasing — the m-U2-2 fix is live but bounded:**
  `generation: u8` bumped `wrapping_add(1)` only on slot *claim*
  (:389-399), checked per-op at `fd_get` (:338). The wrap is the filed
  residual — **A-V1-4**. The truncate-in-place CREATE arm
  (:385-388 — the amendment's recorded semantics) keeps the file
  object, so existing fds legitimately survive it — cursor past the
  new `len` degrades typed (`avail` saturates → 0-byte pull; write
  `> len` → malformed).
- **Cross-requester visibility is the sanctioned shared namespace:**
  `file_index`/`D3_VFS_DELETE` are name-keyed on the single shared
  `FILES` table (:297-302, :599-614) — session A *can* delete session
  B's file; B's fds degrade to `bad-handle` via `used=false` (typed,
  not silent). Recorded as the multi-requester posture; the
  consequence on the assistant's namespace is **A-V1-8**.
- **CLOSE never clears `SESS_STAGE[idx]`** (:257-269) where vfs does
  (:570-571) — residue-only, unreachable by pull (fresh session's
  `pull_len=0` → DONE) — **A-V1-7**.

### B.2 — vfs_server provider: **findings-filed** (A-V1-2, A-V1-3, A-V1-6)

- **READ window bounds hold:** `len = min(out[6], SESS_STAGE)` chunked
  / `min(out[6], D3_BULK_MAX)` bulk (:652, :685); the transport caps
  `count = min(byte_len - offset, buf.len)` (`block_transport.rs` :375)
  so `arm_pull` can never stage past the 4096-B session buffer; both
  feed the same per-fd cursor (interleaved bulk/chunked reads keep one
  honest position — comment :668-674).
- **The fd ownership gate is missing tmpfs's pre-bound:** every vfs fd
  arm is `owns_fd(idx, out[5] + 1)` with no `fd >= D3_VFS_MAX_FDS`
  check first — `u64::MAX` wraps the token to the empty-slot sentinel
  0 and `contains(&0)` admits it whenever the session holds <8 fds —
  mistyped `io` on READ/BULK, bogus `ACK` on CLOSE; a dev build panics
  → `halt()` wedges the provider — **A-V1-2**.
- **SEEK clamp vs tmpfs diverges on positive overflow:** `send_seek`'s
  i128 gate rejects `new_offset > i64::MAX` as `InvalidInput`
  (`block_transport.rs` :596-597); the serve arm maps *any*
  `InvalidInput` to a re-seek-0 ACK (:793-808) where tmpfs's
  `saturating_add` + `clamp(0, flen)` lands at `flen` — **A-V1-3**.
- **D1 mount validation is thorough:** magic, `entry_count ≤ MAX`,
  ASCII/`/`-free names, NUL-padding checked, no duplicate names,
  `lba_start != 0`, `checked_add` LBA ends, no entry overlap,
  unused-region-zero (`block_transport.rs` :100-181). The one posture
  gap — member extents are never bounded against *device capacity* —
  degrades to the blk driver's device-status refusal (typed `io`),
  not corruption; carried in §F.
- **Session machinery verified live:** deposit hygiene loop-top
  (:491-495), dead-tid sweep on sessions-full (:513-537) with
  `d3 session reaped` journal and stage clear, CLOSE releases only the
  caller's session and its recorded tokens (:557-575), `no-session`
  gate on every non-HELLO op (:576-582).
- **`d3_vfs_is_err` vs typed ERR post-a-g1-corr:** coherent — the
  low-32 mask catches both bare and typed ERR
  (`d3_contract.rs` :341-343); every refusal arm emits
  `d3_vfs_err(code)` and the v1-visible low word stays `D3_OP_ERR`.
- **`SESS_STAGE` isolation is real:** per-session stage arrays +
  per-session pull state; a foreign session's NEXT cannot drain this
  session's staged bytes (the pull resolves `idx` from `find(tid)` and
  the stage is indexed by the same slot). Two fds of one session on
  one file keep independent cursors (vfs client fd entries) and the
  single-pull-per-session rule means a second READ simply re-arms —
  lapse-then-arm order is guaranteed by the `op != NEXT` lapse at
  serve_op top (:602-604). O_RDONLY fidelity is structural —
  `client.open(.., OpenFlags::READ, ..)` is the only open path (:622)
  and the write trio is typed `read-only` (:818-821).

### B.3 — `D3SessionTable`: **CONFORMANT**

- **HELLO bind idempotence vs sessions-full:** `bind` runs `find(tid)`
  first (:67-70) — a same-tid re-HELLO re-ACKs its own slot *even when
  the table is full* (a live holder can't wedge itself); a fresh tid
  takes the first free slot or `sessions-full` after the provider-side
  sweep.
- **`find(tid)` + recycled tid:** `sender_tid` is kernel-authored at
  delivery and `NEXT_TID` is `fetch_add` monotonic (`tcb.rs` :432;
  `PLACEHOLDER_TID=0` never matches :397-401) — a dead tid can never
  resolve to a different live thread; the dead-tid sweep (verified live
  on both providers — tmpfs :222-243, vfs :513-537) exists for the
  leaked-session case, not tid reuse. `HELLO` on an already-bound tid
  targeting a *different* service is trivially safe: the tables are
  per-provider, not shared.
- **CLOSE scope:** `find(tid)` gates everything; `release` drops the
  whole session (slot + fds + pull state) and each provider then
  closes what the session owned — tmpfs clears the TFDS row by
  recorded token (:259-265 — position/token alignment holds under the
  shared first-free insertion order), vfs closes each recorded token's
  client fd (:560-564). Idempotent on a dead epoch by design
  (:101-106 comment).
- **Pull isolation + bounds:** `arm_pull`/`lapse_pull`/`pull_next` are
  per-session (:144-173); `pull_next` serves `stage[off..off+8]` with
  `off` a multiple of 8 and `off < pull_len ≤ 4096` — `off+8 ≤ 4096`
  by arithmetic, OOB unreachable; a non-NEXT op lapses first
  (tmpfs :346-348, vfs :602-604).
- **fd tokens:** 0 is the empty sentinel so recorded tokens are `fd+1`;
  `owns_fd` is a `contains` — correct for every real token; the
  sentinel-0 admission via wrap is filed on the vfs side (A-V1-2).

### B.4 — registry naming authority: **findings-filed** (A-V1-1, A-V1-5, A-V1-6)

- **The M-U-2a badge gate is real:** spawned programs mint their
  registry copy at `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE` + `WRITE`
  (`loader.rs` :3098-3110) and the registry refuses `OP_REGISTER` from
  any badged caller (`out.badge != 0 → status 5` :89-90); the copy
  carries no GRANT so the badge is unforgeable in-domain; a spec
  cannot declare both `registry_door` and `service` (:2480-2483). A
  spawned program can resolve names but can never publish one — the
  prompt's `REGISTER vfs` hijack vector is closed *for that class*.
- **But the LOOKUP mint's WRITE narrowing never landed** — the
  declared `rights: CapRights::WRITE` at :162 is dead declaration: the
  syscall ABI marshals only `cap.object_ref`, the kernel clones the
  resolved cap verbatim under a GRANT gate, and the receiver's slot
  gets the deposit's real `RW|GRANT` — **A-V1-1**, the major.
- **Collision semantics:** append-only, no dedup, first-hit lookup —
  the retry-dup posture is documented (`vfs_server` :404-405) but the
  success verdict on a definitionally-shadowed row, the missing
  `info.length` bound, and the absence of any unregister are the
  filed residual — **A-V1-5**.
- **Name resolution:** `to_str` truncates at first NUL and collapses
  non-UTF8 to `""` (`ipc.rs` :21-24) — same first-NUL class as both
  providers — **A-V1-6**.
- **Deposit hygiene is correct:** a successful REGISTER keeps
  `cap_slots[0]`; every refusal/non-REGISTER deposit is revoked per
  iteration (:142-147 — the m-U-1 bound); reply-failure tolerated +
  receive re-armed (:170-182).

### B.5 — Wire-level edges: **findings-filed** (A-V1-2, A-V1-3 carried; rest CONFORMANT)

- **LS dirent sentinel-equal name words:** a file named `5`/`7`
  (word0 `0x35`/`0x37`) or a `byte_len` of 53/55 produces pull words
  equal to the terminator alphabet — this is the *documented*
  wire restriction (28.8/F-7, `vfs_server` :889-902 — payload words in
  the sentinel set are unrepresentable on the NEXT stream). Carried in
  §F, not re-filed; the prior cycle filed the unconverted *client*
  consumers (A-S1-1, now corrected on the a-s1-corr merge).
- **bulk-read `off` near EOF:** requests carry `len`, never `off` —
  the cursor lives provider-side and `avail` is `saturating_sub`
  (tmpfs :426-427, transport :375) — no wrap exists to drive.
- **STAT 0-byte file / SEEK_END sentinel size:** `byte_len=0` mounts
  (sector_count 0 skips overlap), STAT serves `size=0` — 0 is not a
  sentinel. A *size* in the sentinel set (53/55) is the same F-7
  payload-alias record.
- **fd `0`/`u32::MAX`:** fd 0 is a real fd (token 1); `u32::MAX` →
  `u64::MAX`+… no wrap → `bad-handle` typed on both providers;
  `u64::MAX` wraps on vfs only — A-V1-2.
- **Cross-session fd theft:** unforgeable — tmpfs fd numbers index the
  session's own TFDS row (a guessed number resolves *that session's*
  slot), vfs tokens are shared-table FileDescriptor indices a foreign
  session can never hold in its own set.
- **HELLO already-bound tid / different service:** per-provider tables
  + find-first idempotence — no cross-provider confusion exists.

## Findings

#### A-V1-1 — the registry LOOKUP mint's WRITE-only narrowing is dead declaration: the ABI carries only `cap.object_ref`, the kernel clones the resolved cap verbatim, and every resolver receives the service door's full `RW|GRANT` — READ alone suffices to `ipc_receive` on the provider's door (major — a corrective recorded as landed is inert; the A-I1-5 hazard it was chartered to kill is live in full)

- **surface:** `registry/src/main.rs` — the LOOKUP reply builds
  `reply_msg.cap_transfer[0] = Some(Capability { cap_type: Endpoint,
  object_ref: cptr, rights: CapRights::WRITE, badge: 0 })` :152-165,
  where `cptr` is the registry-held deposit slot kept at :92-94; the
  ABI marshals only the cptr — `cptrs[i] = cap.object_ref` on all
  three paths (`libveridian/src/syscalls.rs` :95 `ipc_send`, :177
  `ipc_call`, :275 `ipc_reply_recv`); kernel
  `resolve_send_caps` → `lookup_slot_cap` → `caps[index] = Some(cap)`
  — the resolved cap verbatim, gated only by GRANT
  (`kernel/src/cap/space.rs` :1687-1697, called for REPLY_RECV at
  `kernel/src/syscall/mod.rs` :3503); deposit inserts
  `caps[index].clone()` verbatim (`cap/space.rs` :7063-7068) through
  `CNode::insert`'s `replace(cap)` (`cap/cnode.rs` :177-182). The
  deposited object is the service door minted `RW|GRANT` at spawn
  (`init/src/loader.rs` :3142 — the comment at :3115-3118 states the
  intent: "a copy is handed to each requester"). The recv gate the
  delivered READ right opens is `lookup_typed_cptr(frame.rdi,
  CapType::Endpoint, CapRights::READ)` for SYS_RECV
  (`kernel/src/syscall/mod.rs` :443).
- **stream:** the service-resolution plane — the single IPC transfer
  by which every in-tree caller (shell, `user/*` programs, assistant)
  receives its working copy of `vfs`/`tmpfs`/`pm`/`blk`/`assistant`'s
  request door.
- **reach:** the record chain says the a-i1-corr corrective narrowed
  this mint to WRITE (ledger :422 — "registry LOOKUP mint ALL →
  WRITE"), and i-rev-1 verified it ("WRITE-only mint faithful" :424 —
  ambient-WRITE recorded as the sanctioned residual). Both describe a
  field that never leaves userspace. What actually reaches the
  resolver is a verbatim clone of the door's deposited capability —
  `READ | WRITE | GRANT`: (a) READ on an endpoint satisfies the
  SYS_RECV rights gate, so a resolver can `ipc_receive` on the
  service's *request* door — draining or answering other clients'
  queued calls (spoof replies, starve the provider, MITM every
  caller of that service); (b) GRANT satisfies
  `resolve_send_caps`'s transfer gate, so the resolver can re-deposit
  the door onward to any thread — the R-capability on provider doors
  propagates past the badge model that was supposed to scope what
  resolvers hold; (c) the door's badge survives the clone, so
  delivered copies carry whatever badge the registrant's deposit had.
  The same dead-field shape exists on the deposit side:
  `register_service` declares `rights: CapRights::ALL`
  (`userland_rt/src/lib.rs` :639) — equally never marshaled, though
  the real cap it names already is RW|GRANT so the delta is nil there.
- **bound analysis:** bounded by construction to the badge-0 deposit
  chain — what transfers is exactly what was registered — but that is
  the provider's *server* door with receive rights. Constructible
  in-tree: a spawned program calling `lookup_service("vfs")` then
  `ipc_receive` on the returned slot is a two-call sequence on
  existing, designed callers' machinery; no fabrication needed. The
  hijack requires a designed caller misbehaving — which is precisely
  the adversary the corrective claimed to bound (resolver need = SEND).
- **severity + trigger sketch:** **major** — a corrective whose ledger
  record and review both assert a boundary that does not exist at the
  mechanism layer; the ABI has no rights-narrowing verb on IPC
  transfer at all, so the narrowing cannot work by construction as
  written. Trigger is deterministic (the delivered cap's rights are
  the deposit's — testable host-side via the marshal path).
- **owner suggestion:** either give IPC transfer a rights clamp (an
  ABI field the kernel honors, e.g. mint-with-mask against the source
  cap's rights at resolve time), or have the registry pre-mint a
  narrowed child of the deposit in its own CSpace
  (`cnode_mint(deposit_slot, scratch, WRITE, 0)`) and serve *that*
  cptr in `cap_transfer` — the latter needs no kernel change.
  Audit lane does not fix.

#### A-V1-2 — vfs's fd ownership checks never bound the fd word: `owns_fd(idx, out[5] + 1)` wraps `u64::MAX` to the session-table's `0` empty sentinel, `contains(&0)` then means "any free slot" — READ/READ_BULK answer `io` and CLOSE answers `ACK` on a handle that was never owned; under a dev build the unguarded `+ 1` panics → `halt()` (minor — typed-refusal fidelity + a bogus success verdict; dev-build wedge arm)

- **surface:** `vfs_server/src/main.rs` — `sess.owns_fd(idx, out[5] +
  1)` at :647 (READ), :680 (READ_BULK), :762 (SEEK); `fdv + 1` at
  :703 (CLOSE); the cast `FileDescriptor::new(out[5] as i32)` :651,
  :684, :776 / `(fdv as i32)` :707; the sentinel shape in
  `shared/src/d3_session.rs` — `fds: [0; 8]`, `owns_fd` =
  `s.fds.contains(&fd)` :109-114; the downstream backstop
  `fd_table.rs` `index()` `idx < 0 || idx >= MAX_FD_COUNT` :580-587;
  the parity twin `tmpfs/src/main.rs` `fd >= D3_VFS_MAX_FDS as u64 ||
  !sess.owns_fd(..)` :329 and :517. Dev-panic arm: workspace
  `Cargo.toml` :35-42 sets no `overflow-checks`; vfs's panic handler
  is `userland_rt::halt()` :105-108.
- **stream:** the per-op fd gate — the single check that decides
  whether a wire fd word is this session's.
- **reach:** `out[5] = u64::MAX` → `out[5] + 1` → `0` →
  `fds.contains(&0)` is true whenever the session has a free fd slot
  (always true below the 8-fd bound) → the gate passes →
  `FileDescriptor::new(-1)` → `fd_table.index(-1)` → `None` →
  `InvalidFd`. READ/READ_BULK then answer `d3_vfs_err(D3_VFS_ERR_IO)`
  (:664, :697) — an `io` (device-fault) verdict for what is a
  `bad-handle` — while CLOSE answers `D3_OP_ACK` (:707-711: the
  `client.close` error is `let _`-dropped, `drop_fd(idx, 0)` no-ops,
  the ACK ships) — a success verdict for a close that closed nothing,
  against the contract's own `bad-handle` typing for unowned handles.
  SEEK routes `InvalidFd` through the `Err(_) → bad-handle` arm
  (:810-813) so it alone lands the right code. tmpfs is immune — the
  `>= MAX_FDS` pre-bound rejects `u64::MAX` before the token math.
  Under a debug build (`[profile.dev]` overflow checks on) the add
  itself panics — `[VFS]` process halts → every bound session and
  future caller wedges on a dead door.
- **bound analysis:** bounded to refusal fidelity on release builds
  (wrong ERR code on READ/BULK; bogus ACK on CLOSE — no state moves:
  the `None` lookup and `drop_fd` no-op mutate nothing). The dev-build
  arm is a one-word provider DoS but only outside the shipped
  (release) image. No cross-session reach: the wrap admits the op but
  fd `-1` never resolves a real entry.
- **severity + trigger sketch:** **minor** — silent-fidelity class:
  typed-refusal totality breaks on one crafted word, and one arm ACKs
  a no-op as success; plus a dev-build panic wedge. Trigger is a
  single deterministic wire word — constructible by any bound client.
- **owner suggestion:** hoist tmpfs's pre-bound — `fd >=
  D3_VFS_MAX_FDS → bad-handle` — into a shared gate before the
  `+1` token arithmetic on all four arms (or check
  `fd < MAX_FDS` inside `owns_fd` itself, which also kills the
  wrap). Audit lane does not fix.

#### A-V1-3 — vfs SEEK folds positive overflow into `InvalidInput` and the serve arm re-seeks to **0** for any `InvalidInput`, where tmpfs's saturating add + clamp lands at `flen`: `SEEK_END`+a large positive delta (or `SEEK_CUR` pushing past `i64::MAX`) ACKs position 0 on vfs vs EOF on tmpfs (minor — same-request parity divergence, silent wrong position)

- **surface:** `vfs_server/src/main.rs` `D3_VFS_SEEK` :761-815 — the
  `Err(VfsError::InvalidInput)` arm :793-808 whose comment scopes the
  clamp to "below-zero target"; the transport gate
  `block_transport.rs` `new_offset < 0 || new_offset > i64::MAX →
  InvalidInput` :595-597 (one error for both signs); tmpfs's
  `base.saturating_add` + `want.clamp(0, flen)` :592-593.
- **stream:** the per-fd position channel — `ACK | new_off << 32` is
  presented as the clamped absolute position on both providers.
- **reach:** a SEEK_END or SEEK_CUR whose `base + offset` exceeds
  `i64::MAX` — e.g. `SEEK_END, offset = i64::MAX` on any file —
  returns `InvalidInput` from `send_seek`; the serve arm treats it as
  underflow, stats the (live) handle, and re-seeks to **0**, ACKing
  `0`. tmpfs `saturating_add` saturates to `i64::MAX` and clamps to
  `flen`, ACKing `flen`. Both answers are ACKs — a client portable
  across providers silently lands at the file's *head* on vfs where
  it asked for (and tmpfs gives) the end; a subsequent READ streams
  the wrong region with no error anywhere on the wire. The underflow
  side converged correctly (m-U2-1's fix): negative targets re-seek 0
  on both. The divergence is only the positive-overflow half, folded
  into the same `InvalidInput`.
- **bound analysis:** bounded to a wrong-but-valid position — no OOB
  (the resulting offset is 0, inside every file), no state beyond the
  fd's own cursor. The parity record is what breaks: "clamped to the
  file" is only true for underflow.
- **severity + trigger sketch:** **minor** — same class as the m-U2-1
  divergence it extends; trigger is deterministic host-side
  arithmetic (an offset operand, no timing). A file whose byte_len is
  small enough that `byte_len + delta > i64::MAX` — i.e. every file —
  plus a `SEEK_END + huge` request any bound caller can mint.
- **owner suggestion:** split the `InvalidInput` arm — distinguish
  `new_offset < 0` (re-seek 0) from `new_offset > i64::MAX` (re-seek
  `flen`), or have `send_seek` saturate like tmpfs so both signs clamp
  to the file. Audit lane does not fix.

#### A-V1-4 — tmpfs's m-U2-2 `generation: u8` wraps: `wrapping_add(1)` on slot claim returns a stale fd's snapshot after 256 DELETE→CREATE cycles on one slot — the stale-fd anti-alias is a mitigation with a hard bound, not a closed class (minor — bounded fix; deterministic)

- **surface:** `tmpfs/src/main.rs` — `generation: u8` on `TFile` :91
  and `TFd` :113; the bump `files[f].generation =
  files[f].generation.wrapping_add(1)` on slot claim :389-399; the
  check `file.used && file.generation == tf.generation` at `fd_get`
  :336-341; slot recycling `position(|e| !e.used)` :389 + DELETE's
  `used = false` :604.
- **stream:** the per-fd file binding — what decides whether an open
  handle still names the file it was opened on.
- **reach:** a session that opens a file then holds the fd through 256
  DELETE→CREATE cycles on the *same slot* ends with a live fd whose
  `generation` snapshot equals the slot's wrapped byte — `fd_get`
  passes and every subsequent op (READ/WRITE/SEEK) binds the *new*
  file's bytes to the old handle. The slot is deterministic:
  `file_index`/`position(first-free)` recycles the lowest free slot,
  so a loop of DELETE `x` + CREATE `x2` (or re-CREATE of the same
  name — the claim arm, not the truncate arm) on a known-lowest slot
  wraps the byte in 256 iterations. In-tree constructible: 256
  request pairs is a trivial scripted loop through the designed ops.
- **bound analysis:** bounded by the u8 width — the window is exactly
  256 net slot claims, and every intermediate generation value kills
  the stale fd; a dead fd dies permanently unless the full cycle
  lands. No other file's slot is affected — the wrap is per-slot.
- **severity + trigger sketch:** **minor** — the fix's own bound:
  m-U2-2's record claims the aliasing dead; it recurs deterministically
  after a bounded (if unusual) cycle count. Trigger: 256 DELETE→CREATE
  pairs on one slot while a session holds a stale fd — deterministic,
  in-tree, no timing.
- **owner suggestion:** widen the field (`u64` has the bytes — `TFile`
  is 48 B today) or flip a tombstone on delete (`used=false` plus an
  always-increasing claim counter); if the u8 is a deliberate space
  economy, record the 256-claim wrap as the explicit bound in the
  contract text. Audit lane does not fix.

#### A-V1-5 — the registry's name table is append-only with no dedup, no unregister, and no `info.length` bound: a re-issued REGISTER of a taken name ACKs `OK` on a row that can never resolve (first-hit shadowing), a badge-0 caller can burn the 32-slot table permanently, and a short request mints a name from words the caller never sent (minor — authority-posture gaps under a success verdict)

- **surface:** `registry/src/main.rs` — `register` is
  `services[count] = (name, cap); count += 1` unconditionally
  :26-33, gated only by `count >= MAX_SERVICES`; `lookup` returns the
  *first* `to_str` match :35-43; the op alphabet is `OP_REGISTER = 1`
  / `OP_LOOKUP = 2` — no unregister exists (`libveridian/src/ipc.rs`
  :4-6); the decoders read `msg.words[1..5]` without consulting
  `msg.info.length` (:55-62, :80-87); the badge gate
  `out.badge != 0 → status 5` :89-90. Documented posture on the
  caller side: "a re-issued REGISTER is at worst a duplicate name
  (LOOKUP takes the first hit)" (`vfs_server/src/main.rs` :404-405).
- **stream:** the service-name table — the authoritative mapping every
  `lookup_service` resolves through for the whole system lifetime.
- **reach:** (a) the success verdict lies — a duplicate REGISTER
  returns `status 0`/OK while the appended row is definitionally
  unreachable (first-hit resolution can only ever mint the earlier
  row); the caller has no way to learn its registration is a no-op.
  (b) Permanence: nothing ever frees a row — a dead registrant's
  entry keeps minting its stale door to every lookup forever; the
  documented "at worst a duplicate" understates the case where the
  *first* row is the dead one (a re-issued register after the
  original holder died is shadowed by its own corpse — lookups mint
  the dead endpoint, never the new one; no respawn exists in-tree so
  this arm is named, not exercised). (c) Table burn: a badge-0 domain
  can REGISTER 32 names (duplicates count) and exhaust the table —
  `REGISTRY_FULL` then refuses every later service — bounded to the
  boot-fixed badge-0 set. (d) The missing length bound: a REGISTER or
  LOOKUP arriving with `info.length < 5` mints a name from
  out-of-length/stale delivered words — a garbage row burned
  permanently (REGISTER) or a garbage lookup resolution (LOOKUP).
- **bound analysis:** bounded to badge-0 callers (service domains +
  init) — spawned programs are refused at :89-90 — and to the 32-slot
  table. The table-exhaustion and stale-shadow arms need a
  misbehaving or crashing service domain; the duplicate-accept and
  length-gap arms are fully constructible as two wire requests.
- **severity + trigger sketch:** **minor** — the posture the comment
  records is the benign half; the unrecorded half is a name authority
  that ACKs unreachable registrations, holds dead doors forever, and
  reads name words a short request never sent. Trigger: two REGISTERs
  of one name — both OK, the second never resolves; or a length<5
  REGISTER — a garbage name takes a permanent slot.
- **owner suggestion:** dedup in `register` (reject-or-replace on
  `to_str` equality — replace heals the dead-first-hit case a respawn
  would need), an `OP_UNREGISTER` bound to the registrant's own name,
  and a `msg.info.length >= 5` check in both `from_message` decoders.
  Audit lane does not fix.

#### A-V1-6 — the name plane truncates at the first NUL on all three authorities, and the registry additionally collapses non-UTF8 names to `""`: `"a\0x"`, `"a\0y"`, and `"a"` are one object; every non-UTF8-prefixed name is the same lookup key (note — needs a non-standard caller; consistent across tmpfs/vfs/registry)

- **surface:** `tmpfs/src/main.rs` `name_len` = `position(|&b| b == 0)`
  :292-294 feeding `file_index` :297-302; `vfs_server/src/main.rs`
  `position(|&byte| byte == 0)` :619 (OPEN) and :744 (STAT); the D1
  side can never hold an interior NUL — mount enforces NUL-padding
  after `name_len` (`block_transport.rs` :115-121); the registry's
  `to_str` — `position(c == 0)` then `from_utf8(..).unwrap_or("")`
  (`libveridian/src/ipc.rs` :21-24).
- **stream:** name resolution on the 32-byte wire field — OPEN/STAT/
  DELETE/CREATE on the providers, REGISTER/LOOKUP on the registry.
- **reach:** wire-level `name0..3` words carrying an interior NUL or
  non-UTF8 byte resolve by prefix: `a\0x` and `a\0y` both resolve
  whatever `a` names — a crafted CREATE/DELETE name can truncate onto
  a sibling's file (create `a\0x` → `file_index("a")` hits an
  existing `a` → *truncate-in-place*, not a new file); on the
  registry, a lookup name with a non-UTF8 prefix resolves as `""` —
  matching any registered name whose own `to_str` is `""` (a NUL-led
  or non-UTF8 registered name). An ASCII-name caller (every in-tree
  client — `ServiceName::from_str` is the only producer) can never
  author these words; the surface needs a raw-wire client.
- **bound analysis:** bounded to prefix-aliased resolution of
  same-authority objects — a wrong file/service resolved, never a
  wrong *authority* (the closed namespace still gates which provider);
  and bounded to a caller that hand-forms wire words rather than
  `ServiceName::from_str`.
- **severity + trigger sketch:** **note** — the A-S1-3 class at the
  resolving end: not the client truncating its own operand, but the
  server collapsing distinct wire names onto one object. Deterministic
  host-side (the `to_str`/`name_len` arithmetic is provable without
  booting).
- **owner suggestion:** reject names containing interior NULs /
  non-UTF8 bytes at the boundary (the providers already have the
  position walk; a `!= name_len` total-NUL check after the first zero
  closes the window on all three surfaces). Audit lane does not fix.

#### A-V1-7 — tmpfs `D3_OP_CLOSE` releases the session and clears its TFDS row but never clears `SESS_STAGE[idx]` — the m-U-6 parity gap vs vfs, which zeroes the stage on teardown (note — residue posture; the staged bytes are unreachable but persist)

- **surface:** `tmpfs/src/main.rs` — the CLOSE arm :257-269 clears
  `tfds[idx][h]` for recorded tokens and returns `D3_OP_ACK` with no
  `SESS_STAGE[idx].fill(0)`; the only tmpfs stage clear is inside the
  sweep arm :237-239. vfs clears on both teardown paths :531-533 and
  :570-571 ("m-U-6: staged read bytes die with the epoch").
- **stream:** the per-session staged-pull buffer — the 4096-byte
  window a session's armed pulls serve from.
- **reach:** a clean-closed session's last staged window sits in
  `SESS_STAGE[idx]` until the next bound session's first arm
  overwrites it. It is *not* observable over the wire — a new
  session's `pull_len` starts at 0 (`release` drops the whole
  `D3Session`, `d3_session.rs` :104-106) so `pull_next` serves DONE —
  but the byte residue lives in the provider indefinitely, and any
  future code path that reads the stage without the pull_len gate
  would surface a dead session's file bytes.
- **bound analysis:** residue-only — the pull machinery cannot serve
  unarmed bytes by construction (the pull_len gate is per-session and
  starts at 0); the finding is the parity divergence and the latent
  surface it leaves, not a live disclosure.
- **severity + trigger sketch:** **note** — a documented m-U-6
  invariant exists on one provider and silently doesn't on the other;
  no wire-observable consequence today.
- **owner suggestion:** add the same `SESS_STAGE[idx].fill(0)` to
  tmpfs's CLOSE arm (and it already exists in its sweep arm) — one
  line restores the m-U-6 invariant symmetrically.
  Audit lane does not fix.

#### A-V1-8 — `assist_mem_*`/`assist_history_<sid>` are convention, not authority: the tmpfs namespace is a single shared table and every bound session can CREATE/WRITE/DELETE the assistant's files; the `MEM_FILES_MAX`/`mem_name_ok` bounds live in the toolcall client, not the provider (note — same-authority answer; the shared-namespace posture is sanctioned, the naming surface is just unprotected)

- **surface:** `tmpfs/src/main.rs` — the shared `FILES` table
  :102-104, `file_index` name-keyed with no owner :297-302, DELETE
  :599-614 (no session check — any bound session frees any slot);
  `userland_rt/src/toolcall.rs` — the client-side fence
  `mem_name_ok` :919, `mem_census` + `MEM_FILES_MAX` :934-950,
  `exec_write` binding `"tmpfs"` :927; `assistant/src/main.rs` — the
  `assist_history_<sid>` lineage (`LAST_SID` table :208-243, the
  ring-reclaim documented :274+).
- **stream:** the assistant's persistence/memory files — written
  through the same designed tmpfs door as everything else.
- **reach:** the names are a prefix convention only: any caller that
  knows the pattern can `CREATE assist_mem_x`/`assist_history_7`,
  overwrite their bytes, or DELETE them mid-lineage — the assistant's
  own reclaim (DELETE-then-CREATE) treats foreign squatters
  identically. A caller bypassing `toolcall` also bypasses
  `MEM_FILES_MAX`: the provider knows only `TMPFS_MAX_FILES=8`
  globally — squatting all 8 starves the assistant's persist with a
  typed `too-many-files` it cannot route around. This answers the
  prompt's authority question: same authority — nothing in the
  provider distinguishes the namespace.
- **bound analysis:** the shared flat namespace is the sanctioned
  A-U6-VFS posture — multi-requester file visibility is the design —
  and the assistant files carry the same `bad-handle` degradation for
  foreign fds. The residual worth naming is that a *client-side*
  bound (MEM_FILES_MAX, the name grammar) is load-bearing for a
  domain whose storage the provider exposes unmediated; the assistant
  mitigates internally (lineage ring, `cause=` refusals) but can't
  stop a squatting peer.
- **severity + trigger sketch:** **note** — sanctioned shared
  namespace + a real-but-thin consequence (DoS/mutation of the
  assistant's files by a designed caller). Constructible: a bound
  session's CREATE/WRITE/DELETE on the well-known names.
- **owner suggestion:** if the namespace is meant to be protected, it
  needs a provider-side mechanism (a reserved prefix the provider
  refuses to non-assistant sessions, or a per-service file ACL —
  neither exists); if the exposure is the intended posture, record it
  in the contract so the assistant's client-side bounds aren't read
  as enforced. Audit lane does not fix.

## C. Coverage matrix (surface × bound class — the provider-executed surface)

| surface | arena/fd bound | session lifecycle | typed refusal | name resolution | cross-session isolation |
|---|---|---|---|---|---|
| tmpfs provider | structural — per-slice 8 KiB cap, `too-many-files`/`file-too-large`/`bad-handle` total; fd bound present `fd >= 8`; generation `u8` wraps at 256 (A-V1-4) | HELLO idempotent, sweep live :222-243, CLOSE frees caller's fds; stage residue on CLOSE (A-V1-7) | every arm typed — `malformed`/`not-found`/`too-many-files`/`bad-handle`/`file-too-large`; `no-space` reserved-never-emitted (§F) | first-NUL truncate aliases wire names (A-V1-6); `assist_*`/`history` names unprotected (A-V1-8) | TFDS per-session; foreign fd → `bad-handle`; DELETE cross-invalidates typed; shared namespace sanctioned |
| vfs_server provider | stage `min(len, 512/4096)` + transport `byte_len − offset` caps; fd bound **absent** — `u64::MAX` wraps into `owns_fd(0)` (A-V1-2) | HELLO+sweep live :513-537, CLOSE closes tokens + clears stage :557-575 | all arms typed; the wrap mistypes `io`/ACK on a sentinel fd (A-V1-2); write trio → `read-only` :818 | same first-NUL class (A-V1-6); D1 entries can't hold interior NUL (mount :115-121) | per-session SESS_STAGE + pull_len; fds owned per session, shared fd_table tokens unforgeable cross-session |
| D3SessionTable | fds bound at 8, `owns_fd` contains-check, `add_fd` first-free | `bind` find-first idempotent even at full; `release` total; sweep is provider-side | `sessions-full` typed post-sweep; `no-session` gate on all non-HELLO | n/a — resolves kernel-authored `sender_tid` only; monotonic NEXT_TID closes recycled-tid (tcb.rs :432) | pull state per-session; `pull_next` OOB unreachable (off ≤ 4088); another session's traffic can't lapse or drain |
| registry | 32-row table; append-only, no dedup/unregister (A-V1-5); deposits bounded by m-U-1 revoke loop :142-147 | n/a — stateless per request; reply-failure tolerated + re-armed :170-182 | status codes total (0-5); `from_message` lacks `info.length` bound (A-V1-5) | `to_str` first-NUL + non-UTF8→`""` aliasing (A-V1-6) | **LOOKUP mints the deposit verbatim — `RW|GRANT`, not the declared WRITE (A-V1-1)**; REGISTER badge gate live (spawned programs can't publish) |
| wire edges | bulk `len` clamps to 4096; reads bound to `avail` | n/a — per-word pull | sentinel set = documented unrepresentable restriction (F-7, carried); 0-byte STAT → `size=0` clean; fd `0`/`u32::MAX` typed; fd `u64::MAX` = A-V1-2; SEEK positive-overflow = A-V1-3 | dirent `name0..3` words can hold sentinel values — recorded posture | foreign fd numbers resolve the caller's own row (tmpfs) or reject `bad-handle` (vfs owns token) — theft unforgeable |

## D. Reproduction notes

| finding | mechanism | anchors | severity | observability |
|---|---|---|---|---|
| A-V1-1 | declared `rights` never marshaled: `cptrs[i]=cap.object_ref` → `caps[index]=Some(cap)` → `clone()` into receiver slot → RW|GRANT delivered | `registry/src/main.rs`:162; `libveridian/src/syscalls.rs`:95,:177,:275; `kernel/src/cap/space.rs`:1697,:7064; `kernel/src/cap/cnode.rs`:181; `init/src/loader.rs`:3142; `kernel/src/syscall/mod.rs`:443,:3503 | **major** — resolver gains recv+re-deposit on the provider's request door; dead corrective | deterministic host-side (the marshal path is provable — the declared field structurally absent from the ABI); the TCG leg is `lookup_service` → `ipc_receive` on the returned slot, readable in two syscalls |
| A-V1-2 | `out[5]+1` wrap → `contains(&0)` under a free slot → `FileDescriptor::new(-1)` → InvalidFd → `io`/`ACK` | `vfs_server/src/main.rs`:647,:680,:703,:762; `shared/src/d3_session.rs`:109-114; `crates/veridian-vfs-core/src/fd_table.rs`:582; `tmpfs/src/main.rs`:329,:517 | **minor** — mistyped refusal + bogus ACK on one wire word; dev-build `out[5]+1` panics → `halt()` (`Cargo.toml` no overflow-checks; `vfs_server`:105-108) | deterministic — single crafted fd word; dev-panic arm host-provable |
| A-V1-3 | `new_offset > i64::MAX` → InvalidInput → re-seek 0 vs tmpfs `clamp(0,flen)` | `crates/veridian-vfs-core/src/block_transport.rs`:596-597; `vfs_server/src/main.rs`:793-808; `tmpfs/src/main.rs`:592-593 | **minor** — opposite-position ACKs for one request; silent wrong region on the next READ | deterministic host arithmetic (pin reproduces both answers) |
| A-V1-4 | `generation: u8` `wrapping_add(1)` wraps to the stale fd's snapshot after 256 slot claims | `tmpfs/src/main.rs`:91,:113,:398,:338,:389,:604 | **minor** — stale fd aliases the new file (read+write a wrong object) | deterministic — 256 DELETE→CREATE pairs on the lowest slot; host-provable wrap |
| A-V1-5 | append-only register: `services[count]=(name,cap);count+=1`, first-hit `lookup`, no `OP_DELETE`, no `info.length` bound | `registry/src/main.rs`:26-43,:89-90; `libveridian/src/ipc.rs`:4-6,:55-62,:80-87; documented first-hit `vfs_server/src/main.rs`:404-405 | **minor** — OK verdict on a never-resolvable row; permanent table burn; dead-door minting; garbage-name registration on a short request | constructible: two same-name REGISTERs (second ACKs OK, unreachable); a length<5 REGISTER burns a slot on stale words |
| A-V1-6 | first-NUL truncation + non-UTF8→`""` collapse on all three name resolvers | `tmpfs/src/main.rs`:292-302; `vfs_server/src/main.rs`:619,:744; `libveridian/src/ipc.rs`:21-24; `crates/veridian-vfs-core/src/block_transport.rs`:115-121 | **note** — `a\0x`≡`a\0y`≡`a`; non-UTF8 names all alias `""` | deterministic host arithmetic (pin reproduces the collapse) |
| A-V1-7 | CLOSE clears TFDS+slot, never `SESS_STAGE[idx]` — vfs clears on teardown (m-U-6 parity) | `tmpfs/src/main.rs`:257-269 vs :237-239 (sweep-only); `vfs_server/src/main.rs`:570-571 | **note** — residue-only; pull_len gates it out of wire reach | static — the absent fill(0) is provable in source |
| A-V1-8 | name-keyed ops on a single shared `FILES` table; memory bound is client-side only | `tmpfs/src/main.rs`:102-104,:297-302,:599-614; `userland_rt/src/toolcall.rs`:919,:927,:934-950; `assistant/src/main.rs`:206-243 | **note** — assistant files squat/deletable by any bound session; sanctioned shared-namespace posture | constructible — designed ops on well-known names |

Counts: 0 critical / 1 major / 4 minor / 3 notes.

## E. Findings summary

| id | severity | title shape |
|---|---|---|
| A-V1-1 | **major** | LOOKUP mint WRITE-only = dead declaration — verbatim RW|GRANT door to every resolver |
| A-V1-2 | minor | vfs fd-bound absent — `u64::MAX` wraps to the empty-slot sentinel; mistyped `io`/bogus `ACK`; dev-build panic wedge |
| A-V1-3 | minor | SEEK positive-overflow folds to re-seek-0 on vfs vs clamp-to-`flen` on tmpfs |
| A-V1-4 | minor | tmpfs `generation: u8` wraps — stale-fd aliasing recurs at 256 claims |
| A-V1-5 | minor | registry append-only: dup-accept-as-OK, no unregister, no length bound |
| A-V1-6 | note | first-NUL / non-UTF8→`""` name aliasing on all three resolvers |
| A-V1-7 | note | tmpfs CLOSE never clears `SESS_STAGE` (vfs does — m-U-6 parity) |
| A-V1-8 | note | `assist_*` namespace is convention not authority — provider exposes it unmediated |

## F. Context register (documented, sanctioned, bounded — not findings)

- **F-7 sentinel-set restriction (carried):** NEXT-pull payload words
  equal to `D3_OP_DONE`/`D3_OP_ERR`/`u64::MAX`/`u64::MAX-1` are
  unrepresentable on the data stream — documented at
  `vfs_server/src/main.rs`:893-902; a deliberate contract posture for
  a future framing change, recorded, not re-filed.
- **`no-space` (code 7) reserved-never-emitted:** tmpfs's per-slice
  arena makes the code unreachable by construction — documented
  `tmpfs/src/main.rs` doc comment; the reserved code stays in the
  closed alphabet.
- **Shared multi-requester namespace:** any session may open/delete
  any file — the A-U6-VFS amendment's deliberate posture
  (`d3_contract.rs` U6 text + the flat single table); foreign fds
  degrade to `bad-handle` typed, not silent.
- **Stage persistence across epochs (contract text):** "stage state,
  not epoch state" — the stage surviving the arm boundary is
  sanctioned in the A-31-BLK text; A-V1-7 files only the *parity*
  gap (vfs clears on teardown, tmpfs doesn't), not the residue
  concept.
- **Parked ≠ dead:** the sweep's provable-death rule — a
  parked-but-alive holder is a legitimate lease and survives every
  sweep; `sessions-full` still answers honestly when all four holders
  are live (both providers, same probe mechanism — tmpfs :222-243,
  vfs :513-537).
- **CREATE-on-existing-name = truncate in place:** the amendment's
  recorded semantics (tmpfs :383-388) — existing fds survive the
  truncate legitimately (same file object, generation unchanged —
  not the A-V1-4 hole, which is the fresh-claim arm).
- **Duplicate-REGISTER first-hit posture:** documented on the caller
  side ("at worst a duplicate name — LOOKUP takes the first hit",
  `vfs_server` :404-405); A-V1-5 files only the unrecorded arms
  (OK-on-shadowed, no unregister, no length bound), not the
  first-hit rule itself.
- **blk member extents vs device capacity:** mount validates the
  image's internal geometry (magic/count/name/overlap/`lba_start≠0`/
  `checked_add`/unused-zero, `block_transport.rs` :100-181) but never
  bounds a member's extent against the physical device — a
  member extending past media fails typed at read time via the
  virtio status leg (`read_sectors` status check :396-398 →
  `BlockStatus` → `io`), never corruption. An image-author surface;
  recorded.
- **The reply-failure tolerance:** a vanished reply target re-arms the
  receive — C1 posture (`registry` :170-182); the deposit-revoke loop
  keeps the CSpace bounded (m-U-1).

## G. Gaps (named honestly)

- **No TCG leg exercises A-V1-2/A-V1-3/A-V1-5's wire words** — all
  three are host-arithmetic provable (the pins reproduce the wrap, the
  clamp split, the append-only append) but no in-image reproducer
  mints a `u64::MAX` fd or a `SEEK_END + i64::MAX` request today;
  named, not fabricated.
- **A-V1-1's live consequence is verified through the marshal path,
  not a boot:** the chain is structural (the declared field provably
  absent from the ABI + verbatim clone + verbatim insert + the R|W|G
  mint + the READ recv gate) — each anchor pin'd — but no TCG test
  runs `lookup → ipc_receive(door)` today. The two-syscall sequence is
  constructible; naming the leg rather than running it.
- **The sweep's liveness probe is trusted, not re-derived:** both
  providers' `tcb_bind_thread` verdicts are taken at face value — the
  probe mechanism itself (a scratch TCB binding a dead tid fails iff
  the tid table has no entry) is the U-corr2 record, verified live at
  anchor, not re-litigated.
- **vfs's agent-mbx arm** shares `serve`/`serve_op` with the door arm
  (the `&mut dyn` closure collapse at :459-461) — every finding
  applies to both entry paths equally; the mbx path is in-domain so
  the wire-adversary exposure is the door arm.
- **`assistance`'s internal lineage table (`LAST_SID`)** is
  domain-internal — audited for posture, not for its eviction
  arithmetic.
- **Parallel lanes untouched:** U14 (`shell/`), G14 (`user/ask/`),
  i1-corr2 (`kernel/sched`) — read-only to this lane; nothing
  in-flight was cited as landed (the `a-s1-corr` merge *is* at HEAD
  — `83b3a269` — and its converted legs are the base state, not a
  claim).

## H. Recommendations (corrective lane shapes)

- **A-V1-1 → `corr/a-v1-1`:** the narrow fix needs no kernel work —
  the registry mints a WRITE-only child of the deposit
  (`cnode_mint(cap_slots[0], scratch_slot, CapRights::WRITE, 0)`)
  once at REGISTER success, stores the *child's* cptr, and serves it
  in `cap_transfer`. The ABI-level fix (rights clamp on transfer) is
  the bigger change — mint-narrow-on-deposit is the honest contract
  change. Whichever lands, the ledger's a-i1-corr record and i-rev-1's
  verification note need a re-aimed truth statement — the current text
  describes a dead field.
- **A-V1-2 → one-line parity:** hoist `fd >= D3_VFS_MAX_FDS →
  bad-handle` before the `+1` on all four vfs arms (or fold the bound
  into `owns_fd`). Cheapest fix in the set.
- **A-V1-3 → sign-split the InvalidInput arm:** underflow → 0,
  overflow → `flen` — matches tmpfs and the "clamped to the file"
  text.
- **A-V1-4 → widen or record:** `u32`/`u64` generation has the
  bytes; else write "256 net claims" into the contract as the bound.
- **A-V1-5 → dedup + length + (optionally) unregister:** dedup on
  `to_str` equality (replace = respawn-healing), `info.length >= 5`
  on both decoders, and an `OP_UNREGISTER` constrained to the
  registrant's own name if service domains are ever meant to die.
- **A-V1-6 → boundary reject:** interior-NUL/non-UTF8 name words
  refused `malformed` at all three resolvers — a future wire cleanup
  could also document the byte rules in the contract.
- **A-V1-7 → the one-line parity fill** on tmpfs's CLOSE arm.
- **A-V1-8 → posture record or provider gate:** either write the
  convention-not-authority answer into the contract, or gate the
  `assist_` prefix to a tid class in the provider.
- **Suite note:** the A-V1 pins re-derive every anchor at whatever
  HEAD they run — the corrective lanes above land free of pin churn
  except where a fix *changes* the pinned line (the pin asserts the
  defect; the corrective then flips it, same as the a-s1-corr
  re-aim).

## I. Verdict

**`findings-filed` — 0 critical / 1 major / 4 minor / 3 notes.**

The providers' core machinery is in better shape than the client
plane was: session isolation, pull bounds, mount validation, typed
refusals, and the dead-tid sweeps all verify live and hold under
adversarial reading. The one major — the registry LOOKUP mint — is
the fifth cycle's structural lesson: a corrective whose fix lives in
a field the ABI provably never carries, recorded as landed by the
ledger and verified as faithful by the internal review. The
capability that reaches every resolver is the provider's request
door with READ + WRITE + GRANT — the exact authority the badge model
exists to withhold from spawned programs. Everything else is the
familiar audit shape: bounds that are structural where they exist
and thin where they don't, two provider-parity seams (fd gate, seek
clamp), a u8 that wraps at 256, an append-only name table that ACKs
dead registrations, and two namespace postures that are convention
rather than authority.

The lane's HOLD discharges: `audit: cycle delivered — findings-filed
(0c/1M/4m/3n)`.
