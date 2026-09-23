# AUDIT-REPORT-INIT-TRACK-1 — the third external audit (init/loader spawn-lifecycle surface)

**Engagement:** lane `audit-init-1` — the external adversarial audit cycle
over init's spawn authority, the SpawnPool band territory, the KILL
lattice + reaper, the TCB `initial_rdi` handoff, the door/anchor
lifecycle, and the caller-class gate, commissioned by the architect under
the Phase-39.2 cycle's conventions
(`docs/audits/AUDIT-BRIEF-PHASE39-39.2.md`,
`docs/audits/AUDIT-REPORT-PHASE39-39.2.md` replicated: anchors re-derived,
findings filed with file:line + reproduction shape, zero fabricated
severities, CONFORMANT never claimed without evidence).

**Audited tree:** integration branch `hoplite/parion-f1e092d0`, HEAD
`9fd94ac0`. Branch `audit/init-1`. All file:line cites are at `9fd94ac0`,
re-derived by content search — the pin file
(`kernel/tests/r01a-host/src/r_i_audit1.rs`) re-derives each load-bearing
anchor at whatever HEAD it runs on.

**Adversary:** R-LDD-4 verbatim where it applies — the pm door's reachable
adversary is (a) any domain that can resolve the registered `pm` service
name (arbitrary wire words, arbitrary timing — every spawned program
carries a lookup-scoped registry copy at child slot 96), and (b) any
spawned program itself — a domain init staged and started, holding exactly
the mints the spec authors (`registry_door` copy, WRITE+badged, no untyped
authority). Boundary: other domains' memory, undelegated caps, the kernel,
init's own slot territory. `user-*.elf` member *bytes* are image-author
content — the wire picks the name, never the content — so defects gated
on member content are **static-only**.

**Method:** read-only on source (the lane authors report + host pins +
ledger row + sidecar only). The whole spawn path walked end-to-end:
`op_run`/`op_kill`/the serve loop in `init/src/spawn_door.rs`, the pool in
`init/src/loader/spawn_pool.rs`, `spawn_driver_domain` + `spawn_unwind` in
`init/src/loader.rs`, `proc_table`, `registry/src/main.rs` (the
spawn-triggered binds), the kernel's TCB verbs
(`kernel/src/syscall/mod.rs` :1128-1570), the death path
(`kernel/src/sched/scheduler.rs` `alloc_slot`/`delete_thread`/
`reap_exited_thread`), the object-level binding store
(`kernel/src/cap/space.rs` TcbObject + `tcb_object_bound_to_thread`/
`unbind_tcb_object_if_bound_to`), and the U-rev-2 corrective record
(`REVIEW-INTERNAL-TRACK-U-2-2026-09-22.md`) — every M-U2-* fix verified
at anchor, including a sequence the corrective's own evidence never ran.

**Verdict: `findings-filed`** — 6 findings (1 major death-path binding
gap — the U10 identity fix's unhandled sibling; 2 minor; 3 notes), 0
critical. The record moves to `audit: cycle delivered — findings-filed
(0c/1M/2m/3n)`.

---

## A. Surfaces table (anchors re-derived at `9fd94ac0`)

| surface | anchors (file:line) | verdict |
|---|---|---|
| 1. Spawn authority + ELF staging | `init/src/spawn_door.rs` `op_run` :333-455, `decode_name` :242-259, `arm_spawn_door` :205-237; `init/src/loader/spawn_pool.rs` geometry :72-145; `init/src/spawn_door.rs` spec :399-415; `init/src/loader.rs` `spawn_driver_domain` :2421-3153 (preflights :2429-2618, ELF stage :2703-2773, `spawn_unwind` :2376-2415); `init/src/tar.rs` :16-63; `shared/src/spawn_contract.rs` ops/errors | **findings-filed** (A-I1-2 staged-ELF file-bounds; A-I1-3 uninitialized staged frames) — spawn itself init-only by construction: **CONFORMANT** on the authority question |
| 2. Band territory lifecycle (4-band pool) | `spawn_pool.rs` `program_band` :137-154, `band_index_of` :156-165, `acquire` :223-240, `release` :242-250, `record_tid` :252-260, `tid_is_spawned` :262-267; `SPAWN_POOL_BASE=3760`/`LIMIT=3888`/`STRIDE=32`/`SPAWNED_STAGE_SLOTS=29` :98-117 | **findings-filed** (A-I1-1) — alloc/free ordering, band re-use, tid-map clear, typed `pool-exhausted` all verified; the `bound_thread_idx` identity-binding fix is single-binding-complete (A-I1-1) |
| 3. KILL lattice + reaper + liveness probes | `spawn_door.rs` `reap_dead_bands` :307-319, `reap_dead_band` :294-305, `revoke_band` :279-285, `op_kill` :473-515, epoch probe :609-617; `kernel/src/sched/scheduler.rs` `thread_idx_by_tid` :1805-1817, `alloc_slot` :884-899, `delete_thread` bound-capture+unbind :3406-3599, `reap_exited_thread` :3757-3976; `kernel/src/cap/space.rs` `bound_thread_idx` :371-392, `tcb_object_bound_to_thread` :7684-7697, `unbind_tcb_object_if_bound_to` :7703-7710; `vfs_server/src/main.rs` sweep :470-529 | **findings-filed** (A-I1-1, A-I1-4) — kill→revoke→reclaim ordering, pool-only kill scope, dead-vs-parked probe semantics verified; the probe's stale-index arm is the filed hole |
| 4. TCB handoff (`initial_rdi`, DDENV) | `init/src/loader.rs` `tcb_create(tcb,DDENV_MAP_VADDR)` :2682, `tcb_configure_rdi(..., DDENV_MAP_VADDR)` :2689-2701; `shared/src/ddenv.rs` `Ddenv` :218-228, `Ddenv::new` :269-278; `init/src/runtime.rs` `tcb_configure_rdi` wrapper | **findings-filed** (A-I1-3) — per-program `initial_rdi`/arg0 both = `DDENV_MAP_VADDR`, a fresh authored block; no foreign-RDI path exists; the DDENV page tail + stack pages stage uninitialized |
| 5. Door/anchor lifecycle | `spawn_door.rs` EP retype :521, `pm` register :530-559 (cap_transfer `rights:ALL, badge:0`), serve loop :581-766; `spawn_door.rs` `registry_door` mint :3023-3036 (child slot 96, WRITE, `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`); `registry/src/main.rs` REGISTER badge-gate :81-103, LOOKUP mint :151-158 | **findings-filed** (A-I1-5) — mints before `tcb_start` (:3144), die with the child root on `revoke_band`; no per-spawn door objects → no gen-1-resolve hazard; epoch (`bound_tid`) is a monotonic tid → no alias; anchor band unconsumed on spawned rows by design |
| 6. Caller-class gate | `spawn_door.rs` `sender = out.sender_tid` :591, gate :671-676, `record_tid` :453; `kernel/src/syscall/mod.rs` `sender_tid = tcb.tid` at commit :542-600; `kernel/src/cap/tcb.rs` `NEXT_TID` monotonic :390-432; `user/pmprobe/src/main.rs` (in-tree gate evidence) | **findings-filed** (A-I1-4, A-I1-6) — `sender_tid` is kernel-written, unforgeable, verified; the U-corr2 `forbidden` x3 evidence stands; live-epoch parking is a recorded residual re-verified reachable |

## B. Surface dispositions

### B.1 — Spawn authority + ELF staging: **findings-filed** (authority chain CONFORMANT)

Walked: `op_run` end-to-end, `decode_name`, the tar member resolution,
the demand preflight, `spawn_driver_domain`'s whole pipeline, and
`spawn_unwind`'s rollback.

- **Who may run:** the pm door endpoint is `retype_endpoint(1059)` inside
  init's own root (:521) and is never minted into a child — every client
  reaches it through the registry's LOOKUP mint. Mutating ops are gated
  by the kernel-delivered sender class (surface 6). A spawned program
  holds `grant_untyped:false` (spec :399-415) — no bootstrap untyped, so
  it cannot retype objects, cannot create threads, and cannot mint its
  own service — **spawn is init-only by construction**, not convention:
  the R-U-3 verbatim test (a spawned program cannot obtain spawn
  authority) holds at `9fd94ac0`. A nested-RUN ordering bypass was
  checked and does not exist: `record_tid` lands inside `op_run` (:453)
  before the door's single-threaded loop can serve the child's own
  queued RUN, so the class map is complete before the child can be
  classified.
- **Manifest bound:** `user-<name>.elf` only (:346-349), name charset
  `[alnum_-]` ≤28 B (:242-259) — a service name decodes but resolves to
  an absent member, never a spawn.
- **stage_span geometry:** the prompt's stale citation ("stage_span
  3888..3947 with 3947..4096 fence headroom") is wrong at HEAD — the
  pool is four 32-slot bands at `3760..3888` with per-band stage spans
  `base+3..base+32` (29 slots each: ≤24 PT_LOAD + 4 stack + 1 DDENV) and
  the fence is `INIT_ROOT_SLOTS=4096` — 208 slots of headroom
  (`3888..4096`), asserted in-file at `spawn_pool.rs:61-62`. A staged
  ELF cannot write past its span: demand is preflighted
  (`demand + 5 > SPAWNED_STAGE_SLOTS` → `program-too-large`
  :377-379; the loader's own `stage_demand_fits` at :2604-2618) AND the
  consumption counter is belt-bounded (`stage >= spec.stage_span.limit`
  → abort :2726-2730, :2776-2779, :2895-2898). The door mints land
  strictly after staging and before `tcb_start` — mint ordering is
  fail-closed via `spawn_unwind`.
- **Rollback:** `spawn_unwind` (:2376-2415) revokes claimed anchors,
  sync/service/aux mints, mem-grant stores, the stage span, the TCB
  (deleted if created — its last-binder VSpace reclaim runs
  kernel-side), and both band caps; `op_run` then `release`s the band
  and never records a row. `proc_table` pid==0 → full rollback +
  `PROC_TABLE_FULL` (m-U2-6 fix, present at :437-449).
- **Filed:** the staged-file bound is incomplete — phdr file ranges
  never validated against the member length (A-I1-2); staged frames
  carry uninitialized physical residue (A-I1-3).

### B.2 — Band territory lifecycle: **findings-filed** (A-I1-1)

Walked: `program_band`/`band_index_of` geometry, `acquire`/`release`,
`record_tid`/`tid_is_spawned`, band re-use across generations.

- **alloc/free ordering:** `acquire` is lowest-free (:223-240),
  `release` clears `used` + `tids` (:242-250) — every release path in
  the door (spawn-failed, proc-table-full, reaped, killed) clears the
  tid. `pool-exhausted` is the typed refusal at :381-385 (code-present;
  see §G — no recorded leg fills 4/4 live bands).
- **Band re-use:** band caps are init-root caps re-created per spawn
  (`retype_tcb`/`retype_cnode_into` fresh objects into the same slot
  numbers); `cnode_revoke` on reap kills the old caps and the child's
  whole root. Init-side references are slot-number geometry resolved
  fresh each syscall; proc rows anchor on `band_base=cnode_slot` with at
  most one `live` row per band (`mark_exited`/`mark_killed` find-first
  live, `proc_table.rs:177-199`). No generation aliasing at the
  cap/slot level.
- **`bound_thread_idx` identity binding — the commissioned question:**
  the U10 fix is identity-guarded but *single-object* — `delete_thread`
  captures `tcb_object_bound_to_thread(thread_idx)` which returns the
  **first** registry hit only (`space.rs:7684-7697`), then unbinds just
  that object (`unbind_tcb_object_if_bound_to` :7703-7710). The
  corrective's own probe machinery legitimately creates *second*
  bindings to the same thread index (pm probe :612; vfs/tmpfs session
  sweeps `vfs_server:513-529`, `tmpfs:179-188`) — and every probe TCB is
  retyped before any RUN, so the band TCB is always the higher object
  ref and always the one left stale. Filed as **A-I1-1**.

### B.3 — KILL lattice + reaper: **findings-filed** (A-I1-1, A-I1-4)

Walked: `reap_dead_bands`, `reap_dead_band`, `revoke_band`, `op_kill`'s
typed lattice, the kernel's `delete_thread`/`reap_exited_thread` and the
two probe sites.

- **Ordering:** kill → revoke → reclaim is correctly sequenced —
  `tcb_delete` first (:503, checked — a refusal means nothing was torn
  down), then `revoke_band` (tcb cap, cnode, whole stage span, all
  tolerated), then `mark_killed`, then `release`. The exit path
  converges through the same `delete_thread` (reaper :3846) — the
  identity-scoped unbind runs on both death doors.
- **Reaper authority:** `reap_dead_bands` only iterates `pool.is_used`
  bands — foreign bands and never-registered bands are outside its
  reach; `band_index_of` (:482-484) confines `op_kill` to pool-band
  rows — a service/agent/boot pid earns `not-spawned`.
- **Dead vs parked — verified at the mechanism:** the probe resolves
  `tid → thread_idx` fresh on every call (`thread_idx_by_tid`
  :1805-1817) and tids are monotonic (`NEXT_TID.fetch_add`,
  `tcb.rs:390-432`) — a dead tid never resolves to another thread, so
  proven-dead and parked-alive are honestly distinguished. The U-corr2
  legs evidence this (`SYS_TCB_BIND_THREAD: target tid not found` →
  `pm epoch reclaimed dead-tid`).
- **Zombie window:** a dead program's band + row + tid-map entry + stage
  frames stay held between death and the next RUN/STATUS sweep —
  bounded, self-healing on the acquire path (`op_run` sweeps before
  `acquire` :334), and the `live` row is documented optimistic. The one
  case where the window never closes is the filed hole: when the band
  TCB's binding went stale, the sweep reads the band live forever.
- **Filed:** A-I1-1 (stale binding → wedge + wrong-thread kill);
  A-I1-4 (probe priority-apply is a no-op only at priority 128).

### B.4 — TCB handoff: **findings-filed** (A-I1-3)

- `tcb_configure_rdi` (the wfix-1 wrapper) is called per spawn with
  `initial_rdi = DDENV_MAP_VADDR` (:2689-2701); `tcb_create`'s arg0 is
  the same constant (:2682) — both entry-register channels agree. There
  is no path that delivers a foreign RDI: the value is a per-domain
  constant, not inherited state, and each child's DDENV page is a fresh
  retype authored `Ddenv::new()` (magic + version + `device_count=0` +
  empty device table — `ddenv.rs:269-278`) before being mapped read-only
  at `DDENV_MAP_VADDR`. Spawned programs get claims-free honesty.
- **Filed:** the authored struct is ~1104 B of a 4096 B page — the tail
  is unwritten physical residue (A-I1-3), as are all four stack pages.

### B.5 — Door/anchor lifecycle: **findings-filed** (A-I1-5)

- **Door minting:** the spawn-door EP exists once, inside init's root,
  retyped by the door thread itself before it serves; spawned programs
  receive only the registry endpoint copy (child slot 96, WRITE-only,
  `DOMAIN_SERVICE_REGISTRY_CLIENT_BADGE`) — minted in
  `spawn_driver_domain`'s mint phase (:3023-3036), strictly after
  staging and before `tcb_start`. On kill/reap the child's whole root
  CNode dies under `revoke_band`'s `cnode_slot` revoke — minted copies
  die with it.
- **Epoch collisions:** the door's `bound_tid` epoch is a tid — monotonic
  under `NEXT_TID` — so a gen-1 holder's epoch can never alias a later
  thread; reclaim fires only on proven-dead (probe fail), and a
  parked-live holder's `busy` is the recorded lease posture.
- **Anchors:** spawned rows declare `anchor_base = band+2` but
  `requests:&[]` mints nothing — the band field is declared-but-unused
  (documented on the spec comment :389-398).
- **Registry binds on spawn:** `OP_REGISTER` is badge-gated
  (`out.badge != 0 → REGISTER_DENIED`, registry/main.rs:89-90) —
  verified: the spawn-triggered bind surface refuses a badged caller.
  **Filed:** `OP_LOOKUP` replies mint `rights:ALL` copies of the
  registered endpoint to every caller, badged or not (:151-158) —
  READ-right mints mean any resolver can receive on the service's
  endpoint (A-I1-5).

### B.6 — Caller-class gate: **findings-filed** (A-I1-4, A-I1-6)

- **Delivery path — verified unforgeable:** `out.sender_tid` is written
  by `write_recv_output` from `tcb.tid` inside `ipc_deposit_and_commit`
  at commit time (`syscall/mod.rs:542-600`) — the value is the sender's
  kernel TCB field, never a message word the caller authors. The door
  reads it at :591. The badge-mint design's rejection is correct at the
  mechanism level too: IPC transfer requires GRANT on the deposited cap
  (`space.rs:6910-6911`) and GRANT is re-mintable — a cap-carried badge
  is forgeable in-domain; the tid class is not.
- **The map:** `record_tid(index, spawn_tid)` writes the
  `SYS_TCB_CREATE`-returned tid post-start (:453); `release` clears it;
  `tid_is_spawned` gates RUN/KILL/BUDGET → `forbidden` (14) — all three
  evidenced `code=14` by `pmprobe` in the U-corr2 legs.
- **Reachability of the gate:** spawned programs CAN reach the door —
  `pmprobe` resolves `pm` via its badged registry copy and HELLOs — so
  the gate is genuinely load-bearing, and it holds.
- **Filed:** A-I1-6 — the epoch itself is ungated: a *live* spawned
  program holding `bound_tid` starves every other pm client for its
  lifetime (the contract's recorded residual — verified reachable);
  A-I1-4 — the same probe machinery's hidden priority write.

## Findings

#### A-I1-1 — `delete_thread` unbinds only the first-bound TCB object; probe-created second bindings leave a spawned band TCB stale-bound → false-live reap (permanent pool wedge) and wrong-thread `SYS_TCB_DELETE` on `op_kill` (major — cross-domain termination / authority class)

- **surface:** the death path's binding clear — `kernel/src/cap/space.rs`
  `tcb_object_bound_to_thread` :7684-7697 (returns `(i+1)` of the **first**
  `tcbs` registry slot bound to the index) + `unbind_tcb_object_if_bound_to`
  :7703-7710; `kernel/src/sched/scheduler.rs` `delete_thread` captures that
  single object before freeing the slot (:3406-3599); the binding creators —
  `SYS_TCB_CREATE` binds the band TCB (`syscall/mod.rs:1196`) and the
  corrective's probes bind scratch TCBs to live holder indexes:
  `SYS_TCB_BIND_THREAD` :1435-1511, exercised at `spawn_door.rs:612`
  (`SPAWN_DOOR_PROBE_TCB_SLOT=944`), `vfs_server/src/main.rs:516-520` and
  `tmpfs/src/main.rs:179-188` (`DOMAIN_SERVICE_PROBE_TCB_SLOT=103`); the
  consumers of the stale binding — `reap_dead_bands`' probe
  `tcb_set_priority(band.tcb_slot, 128)` :313 and `op_kill`'s
  `tcb_delete(band.tcb_slot)` :503 resolving `bound_tcb_thread_idx`
  (`syscall/helpers.rs:291-305`).
- **stream:** the band liveness channel. Every band TCB object holds
  `bound_thread_idx = child_idx` (set at `SYS_TCB_CREATE`). The reaper and
  KILL resolve the *object's* stored index → thread slot: dead ⇒
  `with_tcb_mut(idx)` is `None` ⇒ `u64::MAX` ⇒ reap; live ⇒ `Ok` ⇒
  treated live. The design's invariant is "one TCB object bound per
  thread index" — the probes break it.
- **reach:** in-tree, with existing program shapes — (a) `run filereader`
  parks `epochs-held` while alive; a sessions-full admission (`fsbind x3`
  bind+exit dead → `fsprobe` HELLO at a full table) sweeps every bound
  session tid, binding each provider's probe TCB to filereader's live
  index — the U-corr2 legs park filereader through exactly two such
  sweeps; (b) a spawned program holding the pm epoch while another client
  HELLOs collides gets the pm probe bound to its index (`pmprobe` HELLOs
  by design — the collision just needs the holder still alive). Then:
  the spawned program exits via `SYS_PROCESS_EXIT` → the reaper calls
  `delete_thread(child_idx)` → `tcb_object_bound_to_thread` returns the
  *lowest* object ref — every probe TCB was retyped at door-arm/provider
  boot, strictly before any RUN-time band TCB — so a probe is unbound and
  the band TCB's `bound_thread_idx` stays pointing at the freed index.
  `alloc_slot` (:884-899) recycles thread indexes lowest-first, so the
  *next spawned program lands exactly on that index*.
- **bound analysis:** two arms, both on the stale `Some(idx)`:
  (1) **wedge** — the next RUN/STATUS sweep calls
  `tcb_set_priority(band.tcb_slot, 128)`; `bound_tcb_thread_idx` resolves
  the recycled *live* thread → `Ok` → `continue` (:313-314) — the dead
  band reads live forever: `is_used` never clears, the proc row stays
  `live`, the stage frames/band caps stay minted, and one of four pool
  bands is permanently lost (repeatable to full wedge →
  `pool-exhausted` forever); (2) **wrong-thread kill** — `op_kill` on
  the stale pid passes the same probe, then `tcb_delete` resolves the
  recycled thread: `ensure_tcb_target_isolation`
  (`syscall/helpers.rs:247-259`) passes because init's retype-minted caps
  always carry REVOKE (`created_cap_rights`, `capability.rs:318-324` —
  "without it the creator could never destroy what it created"), so
  `delete_thread` terminates the innocent domain and the last-binder
  scan destroys its VSpace; the tail check `bound_idx == target_idx`
  clears the stale binding and returns `Ok` — the door replies
  `ACK|stale_pid` and `mark_killed`s the stale row while a different
  program died. The reciprocal arm also holds: a stale-bound band TCB
  whose index is still empty fails the probe — correct reap, so the bug
  is deterministic only once recycling lands. Nothing recovers a wedged
  band without a kill that itself hits the wrong target.
- **severity + trigger sketch:** **major** — the KILL lattice terminates
  a domain that was never the named target (an authority violation
  across the pool boundary), and the pool silently degrades one band per
  occurrence. Not critical: it needs the multi-step choreography
  (probe-bound-while-alive → exit → index recycle → sweep/KILL) and is
  not wire-triggerable by a bare caller — but every step is a designed
  in-tree path, and the post-recycle wrong-kill is a silent wrong-victim
  ACK. Observability: `K-or-HW-parked` for the full chain (no in-tree
  leg currently exits a probe-bound spawned program then recycles —
  §G); the mechanism chain is pinned host-side (r_i_audit1).
- **owner suggestion:** make the death clear all-bindings —
  `tcb_object_bound_to_thread` → iterate every `tcbs` registry slot with
  `bound_thread_idx == Some(thread_idx)` and unbind each
  (`unbind_all_tcb_objects_bound_to`), or invert the index (a per-thread
  binder list/refcount on `ThreadEntry`) so the death path has the full
  set. A cheaper-but-weaker alternative: `SYS_TCB_BIND_THREAD` refuses
  when any *other* object is bound to the target — but that breaks the
  probes' whole idiom, so the all-bindings clear is the honest fix.
  Audit lane does not fix.

#### A-I1-2 — the ELF stager never bounds `p_offset + p_filesz` (or `p_memsz`, `p_vaddr+memsz`) against the member length — an over-declared phdr reads out-of-bounds init memory into the staged frames, or faults init (minor — static-only reach; worst arm is roottask death)

- **surface:** `init/src/loader.rs` `spawn_driver_domain`'s PT_LOAD
  stage loop :2706-2773 — `file_off_base = phdr.p_offset + (page_vaddr
  - phdr.p_vaddr)`, `copy_file_end = phdr.p_offset + phdr.p_filesz`,
  the copy guard `file_pos < copy_file_end` :2745 — with the only phdr
  validation being the *header* offset bound :2712 (shared with
  `elf_load_pages` :1556). The bounded idiom already exists in the same
  file: the agent-path staging loop clamps
  `(file_offset as usize) + (copy_size as usize) <= elf_data.len()`
  :1115 — it was simply never applied to the spawn path.
- **stream:** `spawn_driver_domain`'s staging — each PT_LOAD's pages are
  zeroed then `copy_nonoverlapping`'d from `elf_data` byte-by-byte into
  the scratch-mapped frame before `vspace_map_frame` installs it in the
  child.
- **reach:** **static-only** — `elf_data` is a tar member slice bounded
  against the archive (`tar.rs:40-45`); the wire adversary picks the
  member *name* (`user-<name>.elf`, charset-bound) but cannot author its
  bytes — so the trigger needs image-author control of a `user-*.elf`
  (corrupt build artifact, bad linker script, or hostile image member),
  plus a `run` of that name.
- **bound analysis:** `p_filesz`, `p_offset`, `p_memsz` are read
  verbatim from the phdr — no `p_offset + p_filesz ≤ elf_data.len()`
  check anywhere; `p_vaddr + p_memsz` is unchecked wrapping arithmetic
  (:2722 — overflow yields `end_page < start_page`, silently staging
  nothing — benign). The live arm: a phdr with `p_offset` inside the
  member and `p_filesz` extending past it makes `file_pos <
  copy_file_end` true past the member end → `elf_data.as_ptr().
  add(file_pos)` reads whatever follows in init's VSpace — adjacent
  initramfs bytes staged into the child (bounded adjacent-member
  disclosure) — or, pushed far enough, an unmapped address → a page
  fault *in init* → the roottask dies → the whole system. A
  `p_filesz > p_memsz` phdr additionally copies bytes past the segment's
  declared range within the last page (page-granular, self-VSpace,
  inert). The staged-page *count* stays bounded (the `stage < limit`
  counter still aborts over-span) — the defect is the read's source
  bound, not the write's destination.
- **severity + trigger sketch:** **minor** — the worst consequence (init
  fault → roottask death → whole-system unavailability) is real, but
  the reach is image-author-only: no runtime adversary can author the
  member. This is the same severity calibration the cycle applied to
  image-content arms (A-G1-1's `model.gguf` leg). Trigger: author
  `user-evil.elf` with `p_offset` valid, `p_filesz` exceeding the member
  → `run evil` stages adjacent memory or faults init.
- **owner suggestion:** apply the same file-range clamp the :1115
  agent loop already uses — refuse (or clamp) `p_offset + p_filesz >
  elf_data.len()`, `p_filesz > p_memsz`, and `p_vaddr + p_memsz`
  overflow in `elf_load_pages`' per-phdr pass, typed `malformed`,
  before any frame is minted. Audit lane does not fix.

#### A-I1-3 — staged stack pages and the DDENV page tail are delivered uninitialized — every spawned domain's VSpace carries ~20 KB of residual physical bytes (minor — bounded cross-domain residual channel)

- **surface:** `init/src/loader.rs` — the stack stage loop :2774-2794
  (`retype_frame_4k_into` → `vspace_map_frame` straight to the child, no
  scratch pass at all) and the DDENV page :2895-2916 (`core::ptr::
  write(SCRATCH as *mut Ddenv, env)` writes `size_of::<Ddenv>` ≈ 1104 B,
  leaving ~2992 B unwritten). Contrast the ELF-page path which does
  `write_bytes(SCRATCH, 0, 4096)` before copying (:2739-2740) — the zero
  pass exists in this file, just not on these two stage legs.
- **stream:** `retype` never zeroes — `untyped.rs:161-199` advances the
  watermark over the untyped's physical range verbatim — so a retyped
  4K frame's contents are whatever those physical pages last held.
  Init's stage frames carve `CPTR_BOOTSTRAP_UNTYPED`
  (`runtime.rs:429-431`); the watermark is monotonic, so the bytes are
  the region's pre-existing contents (boot/residual state — and on any
  profile where PMM pages recycle into an untyped range, prior domain
  contents).
- **reach:** every spawned program (and every DRIVER_DOMAINS/agent
  spawn) — the residual is in the child's own VSpace, so the reader is
  the spawned program itself: `memset`-free observation of whatever
  physical residue the untyped range carried.
- **bound analysis:** bounded by construction — 4 stack pages
  (16,384 B) + the DDENV tail (~2,992 B) ≈ 19-20 KB per spawn — but the
  content is uncontrolled: no guarantee the pages were ever zeroed
  anywhere upstream, and nothing in the spawn records what residue was
  delivered (a child that diffs its stack/DDENV tail against expectations
  reads a covert, unaudited channel). Within a spawned program's
  authority it's *its own* memory — the defect is that "fresh" memory
  isn't fresh; the confidentiality consequence depends entirely on what
  the untyped range last held, which the code neither bounds nor
  acknowledges.
- **severity + trigger sketch:** **minor** — a principled
  residual-memory leak of bounded size per spawn; in-tree trigger is
  any `run` (a program dumping its initial stack pages observes the
  residue verbatim — `static-only` to observe the content, T-reachable
  to prove the nonzero tail).
- **owner suggestion:** zero-pass both stage legs — `write_bytes` on the
  stack frames (map scratch, zero, unmap, then `vspace_map_frame` — the
  ELF path's own idiom) and a page-wide zero before the `Ddenv` write;
  or push zeroing into `retype`/`frame_map` if the contract wants
  fresh-memory as a global invariant. Audit lane does not fix.

#### A-I1-4 — every liveness probe writes: `SYS_TCB_BIND_THREAD` applies the probing TCB's stored priority to the probed thread, and the band sweep's `tcb_set_priority(tcb, 128)` writes 128 onto live bands — a no-op only while every domain runs at the retype default (note — latent demotion)

- **surface:** `kernel/src/syscall/mod.rs` :1489-1500 —
  `SYS_TCB_BIND_THREAD`'s success path is `bind_thread(idx)` **then**
  `scheduler::set_thread_priority(target_idx, tcb_obj.priority())`;
  `SYS_TCB_SET_PRIORITY` :1555-1562 applies `new_priority` to the bound
  thread. Probing callers: `spawn_door.rs:612` (epoch collision),
  `:313` (band sweep — `SPAWNED_DOMAIN_PRIORITY=128`), `vfs_server:516`,
  `tmpfs` peer.
- **stream:** the probe contract — "the retype's default priority 128
  makes its priority-apply on a live thread the same-priority no-op"
  (door comment :562-569; provider comment `vfs_server:470-476`).
- **reach:** latent — today every ring-3 domain runs at 128 and no
  spawned/boot path ever calls `SYS_TCB_SET_PRIORITY` with a different
  value on a probed thread, so the write is a true no-op at HEAD. The
  syscall exists and takes `[0..255]` — the first priority-diverse
  domain inherits silent demotion from every sweep/probe that touches
  it.
- **bound analysis:** each probe is one priority write to a thread the
  prober shouldn't be scheduling at all — a spawned program's band probe
  writes 128 onto the child's live thread (harmless at 128, wrong at
  anything else); the epoch sweep writes the probe TCB's stored value
  (128) onto the holder. Never a wedge, never a bound — a mutation
  side-channel on a read-intent operation.
- **severity + trigger sketch:** **note** — inert at HEAD; the
  "no-op" claim is load-bearing on a global constant, not enforced.
  Trigger shape: any future leg calling `tcb_set_priority(child_tcb,
  p≠128)` then being probed demotes silently.
- **owner suggestion:** a non-mutating liveness arm (a read-only
  `tid→exists` syscall or a probe verb that skips the priority apply),
  or lift the invariant into the contract ("probe TCBs and probed
  domains run at 128 — enforced by pin"). Audit lane does not fix.

#### A-I1-5 — the registry's LOOKUP reply mints `rights:ALL` copies of the registered endpoint to every caller — a spawned program (or any resolver) gets READ on the service's receive queue and can steal calls and spoof replies (note — channel impersonation / confused-deputy class)

- **surface:** `registry/src/main.rs` — `OP_REGISTER` is badge-gated
  (:89-90, the M-U-2a arm), but `OP_LOOKUP`'s reply mint is uniform:
  `Capability{cap_type:Endpoint, object_ref:cptr, rights:CapRights::ALL,
  badge:0}` :151-158. Kernel rights gates: `SYS_RECV`/`SYS_REPLY_RECV`
  on an Endpoint need **READ** (`syscall/mod.rs:443,3448`); `SYS_SEND`/
  `SYS_CALL` need WRITE (:169,:3001).
- **stream:** name resolution — every spawned program holds the badged
  WRITE registry copy at child slot 96 and may LOOKUP any published
  name (`pm`, `vfs`, `tmpfs`, `console`…) by design.
- **reach:** in-tree — `pmprobe` already resolves `pm` (`lookup_service`
  → ALL-rights mint). A spawned program that calls `ipc_receive` on that
  mint queues as a *second consumer* on the real service's endpoint:
  whichever waiter is first gets the next call — so it can steal
  `run`/`ps`/`kill` messages meant for the pm door and, since calls are
  reply-bound, reply directly to the caller with forged words (a fake
  pid ACK, a fabricated `ps` row).
- **bound analysis:** bounded — no authority objects move: the thief
  holds the endpoint, not init's pool/bands/proc table, so it can
  impersonate the *channel* but never perform the *op*; messages it
  steals are starved, not redirected (the real door just never sees
  them). Systemic shape: every registered service's EP mints ALL to
  every resolver — vfs reply spoofing feeds forged file bytes to any
  client that resolved through the registry. Racy by construction (the
  real server is also queued), which bounds but does not remove the
  hole. Note also the registered-mint posture the other way: REGISTER
  stores the deposited cap's slot and re-mints it `ALL` — a service
  that registered with a narrower mint would still be delegated at ALL.
- **severity + trigger sketch:** **note** — message theft + reply
  forgery on every registry-resolved channel; no object authority
  transfers, the real server stays live, and the theft is racy and
  observable (clients see stolen/starved calls). `K-or-HW-parked` for
  the live chain — in-tree shape proven by construction (mint +
  READ-gated recv + reply-bound call), no in-tree leg does it.
- **owner suggestion:** mint `WRITE` (call direction only) on LOOKUP
  replies — the resolver's need is send; if a service needs GRANT on
  its delivered copy, make rights a registration field.
  Audit lane does not fix.

#### A-I1-6 — a live spawned program holding the pm epoch starves every other pm client for its lifetime (note — contract-recorded residual, re-verified reachable)

- **surface:** `spawn_door.rs` HELLO :596-634 — `bound_tid = sender` on
  any successful HELLO; the only outs are CLOSE (:636-644) or
  proven-dead probe (:609-617). Foreign callers get `busy` (:618-619).
- **stream:** the epoch lease — HELLO/CLOSE/LIST/STATUS/NEXT stay open
  to the spawned class deliberately ("a bound spawned-program holder is
  a bounded read lease" :667-670; the contract's recorded residual:
  "a LIVE spawned-program holder occupies the epoch for its lease —
  legitimate, never a permanent brick",
  `track-u-corr2.cmd.txt` M-U2-3 disposition).
- **reach:** designed-in — `pmprobe` HELLOs `pm` and exits epoch-held;
  a parked-live variant (HELLO then `park()`) holds the epoch for its
  whole lifetime.
- **bound analysis:** while a spawned program holds the epoch live,
  every other client's HELLO → `busy` — so the shell's `run`/`ps`/
  `kill`/`budget` are all starved for the holder's lifetime (the ops all
  need the epoch). Bounded: the holder can never run mutating ops itself
  (the tid-class gate still refuses them) and the lease dies with it —
  but nothing bounds the lease's length, and the pool's four-program cap
  means at most four programs can ever hold it once each before churn.
  It is the documented posture, filed as a note because the audit's job
  is to verify the recorded residual's real cost: indefinite pm
  starvation, recoverable only by the holder dying or closing.
- **severity + trigger sketch:** **note** — availability only, and
  sanctioned verbatim in the contract amendment. Trigger:
  `run <prog>` where prog HELLOs and parks → shell's next `run` spins
  `busy`.
- **owner suggestion:** policy — either extend the tid-class gate to
  HELLO (spawned programs then can't lease at all — their read ops are
  already dead without an epoch), or bound the lease (lapse after N ops
  or on a count of foreign HELLO collisions). Recorded residual may be
  the architect's ruling already — flagged for the corrective lane's
  ledger only. Audit lane does not fix.

## C. Coverage matrix (lifecycle stage × bound class — the spawn/KILL/reap machinery)

| lifecycle stage | cap authority | slot geometry | memory content | tid identity | liveness |
|---|---|---|---|---|---|
| spec/preflight (`spawn_driver_domain` :2429-2618) | ✓ `registry_door&&service` refused; aux↔reserved_slot enforced; `grant_untyped:false` on spawned spec | ✓ claim-span windows vs reserved spans; stage demand ≤ span | — | — | — |
| object mint (`:2620-2632`, mints `:2918-3141`) | ✓ WRITE-only badged registry copy; no untyped granted; sync/service/aux mints declared | ✓ mints land in child root's declared slots | — | — | — |
| stage (`:2703-2916`) | — | ✓ `stage < limit` abort per page | **✗** A-I1-2 file-bounds; A-I1-3 uninit stack/DDENV tail | — | — |
| start (`:2682-2701,:3143-3152`) | — | — | ✓ RDI=arg0=`DDENV_MAP_VADDR`, fresh DDENV per spawn | ✓ `tcb_create`→`spawn_tid`; TCB binds idx | — |
| record (`op_run` :431-453) | — | — | — | ✓ `record_tid` before ACK; single-threaded → no serve-before-classified window | ✓ row `live` optimistic, converges |
| serve (`:581-766`) | ✓ tid-class gate RUN/KILL/BUDGET→forbidden; sender_tid kernel-authored | — | — | ✓ epoch=monotonic tid | ✓ dead-vs-parked verified; **n** A-I1-6 park residual |
| exit (reaper/`delete_thread`) | — | ✓ slot freed | — | **✗** A-I1-1 single-unbind vs multi-binding | converges next sweep when binding honest |
| kill (`op_kill` :473-515) | ✓ pool-band-only; `kill-failed` checked | — | — | — | **✗** A-I1-1 wrong-thread arm on stale binding |
| reap/sweep (`:294-319`, providers) | — | ✓ tolerated revokes cover every band slot | — | ✓ `release` clears tid | **✗** A-I1-1 stale-idx false-live; **n** A-I1-4 priority write |
| band recycle | ✓ cap revoke + fresh retype per gen | ✓ same geometry re-issued | — | ✓ tid map cleared per gen | — |

## D. Reproduction notes

Re-run at `9fd94ac0`, neutral cwd, `RUST_MIN_STACK=16777216`:

- host suite `kernel/tests/r01a-host`: **see sidecar for the at-HEAD
  count + this lane's pins** — gate is ≥3000 + new pins, 0 failures.
- `tools/check-abi-freeze.sh`: **PASS, exit 0**.
- Source reads only — no kernel/userland code changed; the branch adds
  docs + pins + ledger row + sidecar.
- A-I1-1's chain is reproduced host-side in `r_i_audit1.rs` as the
  mechanism arithmetic (first-hit unbind × probe-retype ordering ×
  lowest-first index recycle); no TCG leg exists for it — §G.

## E. Findings summary

| id | surface | file:line | severity | observability |
|----|---------|-----------|----------|---------------|
| A-I1-1 | death-path binding clear × band probes × KILL | `kernel/src/cap/space.rs:7684-7710`; `kernel/src/sched/scheduler.rs:3406-3599`,`:884-899`; `init/src/spawn_door.rs:313`,`:496-503`,`:612`; `kernel/src/syscall/mod.rs:1196`,`:1435-1511`; `kernel/src/syscall/helpers.rs:247-259`,`:291-305`; `kernel/src/cap/capability.rs:318-324`; `vfs_server/src/main.rs:513-529`; `tmpfs/src/main.rs:179-188` | **major** — stale `bound_thread_idx` via probe-created second bindings → false-live band reap (permanent pool-band wedge) + `op_kill` deleting the recycled innocent thread (cross-domain termination ACK'd as the stale pid) | K-or-HW-parked (mechanism chain pinned host-side; no TCG leg — §G) |
| A-I1-2 | ELF staging file bounds | `init/src/loader.rs:2710-2773`,`:1550-1568` | **minor** — `p_offset`/`p_filesz`/`p_memsz` unbounded vs member len → OOB read staged into child, or init fault → roottask death | static-only (image-author content) |
| A-I1-3 | staged-frame initialization | `init/src/loader.rs:2774-2794`,`:2895-2916`; `kernel/src/cap/untyped.rs:161-199`; `init/src/runtime.rs:429-431` | **minor** — 4 stack pages + ~3 KB DDENV tail delivered as residual physical bytes to every spawned domain (~20 KB/spawn, content uncontrolled) | static-only content / T-reachable to observe |
| A-I1-4 | liveness-probe side-effect | `kernel/src/syscall/mod.rs:1489-1500`,`:1555-1562`; `init/src/spawn_door.rs:313`,`:612`; `vfs_server/src/main.rs:516-520` | **note** — bind/set-priority writes the probing TCB's stored priority onto the probed thread; no-op only while every domain is 128 | static-only (latent at HEAD) |
| A-I1-5 | registry LOOKUP mint rights | `registry/src/main.rs:89-90`,`:151-158`; `kernel/src/syscall/mod.rs:443`,`:169`,`:3001` | **note** — `rights:ALL` EP mints give every resolver READ → receive-queue theft + reply spoofing on pm/vfs/etc.; bounded (no authority objects move, racy) | K-or-HW-parked (proven by construction) |
| A-I1-6 | pm epoch lease | `init/src/spawn_door.rs:596-644`,`:667-670` | **note** — live spawned-program holder starves all pm clients until exit/CLOSE; contract-recorded residual re-verified | K-or-HW-parked (reachable — pmprobe shape) |

Counts: 0 critical / 1 major / 2 minor / 3 notes.

## F. Context register (documented, sanctioned, bounded — not findings)

- **Optimistic `live` row:** a dead program's proc row reads `live`
  between its death and the next RUN/STATUS sweep — documented lazy-reap
  posture; every acquire path sweeps first so the pool never wedges on
  the optimism (when the band binding is honest — A-I1-1 names the
  exception).
- **Parked-alive epoch = legitimate lease:** "parking is not death" —
  verified at the mechanism (probe binds by fresh tid→idx; monotonic
  tids); the starvation cost is the filed A-I1-6 note.
- **`anchor_base` declared-but-unconsumed** on spawned bands
  (`requests:&[]` → zero claims minted) — documented on the spec
  comment; the band field is reserved territory, not a bug.
- **Probe unarmed → conservative busy:** if the scratch TCB retype
  fails, collided HELLOs get `busy` forever rather than a possibly-false
  reclaim (:567-570) — documented fail-safe.
- **HELLO version gate:** `w[2]!=0 || length<3` → malformed; KILL/BUDGET
  need `epoch_ver ≥ 2` → `unsupported_version` on v1 epochs
  (:705-728) — versioned authority, verified.
- **Append-only proc rows:** a recycled band carries one `exited`/
  `killed` history row per prior life (`proc_table.rs:177-199` comment +
  find-first-live update) — documented evidence posture.
- **Spawned spec `elf_name` is metadata** ("spawned-program.elf");
  the real name rides the proc row + `[SPAWN]` log — documented.
- **Deposited caps revoked per message** (m-U-1) on every op —
  `revoke_deposits` :325-329 runs before dispatch; verified.
- **`SPAWN_DOOR_PROBE_TCB_SLOT=944` territory** sits in the shell's
  freed staging window — documented in `spawn_pool.rs`; the corr2
  disposition record notes the sibling stale span comments stay
  recorded (comment-only).

## G. Gaps (named honestly)

- **No TCG leg exercises A-I1-1's chain** — the designed evidence parks
  the probe-bound holder forever (filereader) or probes only dead tids
  (pmprobe exits before the collision). The chain is proved by the
  mechanism arithmetic (first-hit unbind, retype ordering, lowest-first
  recycle, REVOKE-always isolation) and pinned host-side; a dedicated
  leg (probe-bind a spawned holder while alive → it exits → `run`
  another program → `kill` the stale pid / observe the wedged band)
  would make it T-visible.
- **`pool-exhausted` is code-verified, never observed** — every recorded
  leg parks holders alive (the pool never reaches 4/4 live). The typed
  refusal exists at :381-385; its wire surface is unexercised.
- **Anchor lifecycle on claiming specs** is exercised only through the
  tcg/pt choreography legs; spawned programs mint no anchors — the
  revoke-on-kill of a claimed anchor is outside the spawned class by
  construction.
- **`pm` door mint rights at registration** — the door registers its EP
  with `rights:ALL` (:538-543); A-I1-5 covers the delegation side.
- **Parallel lanes:** `a-g1-corr` (`assistant/`, `userland_rt/`) and
  `42-rev` (docs+pins) were in flight — read, never edited; deltas
  against those files land under a re-audit.
- **`spawn_agent` boot path** (agents, vfs fallback) shares
  `spawn_driver_domain`'s machinery but adds agent-kind mints — audited
  only where it shares the spawn core; the agent-specific band is U6's
  recorded territory.

## H. Recommendations (corrective lane shapes)

- **A-I1-1 → a binding-set corrective:** `unbind_all_tcb_objects_bound_to
  (thread_idx)` on the death path (iterate every registry TCB whose
  `bound_thread_idx` matches — the single-object find becomes a scan),
  or invert to a per-thread binder backlink on `ThreadEntry`. The
  corrective owns the ordering proof: all probes then die with the
  thread regardless of mint order. Host pin: a multi-binding fixture
  asserting the sweep empties every object.
- **A-I1-2 → a phdr validator:** `elf_load_pages` (or a sibling it
  calls) refuses `p_offset + p_filesz > elf_data.len()`,
  `p_filesz > p_memsz`, and `p_vaddr + p_memsz` wrap — checked
  arithmetic, `malformed`-typed, before minting.
- **A-I1-3 → zero the staged frames:** the ELF path's
  `write_bytes(SCRATCH, 0, 4096)` idiom applied to the 4 stack pages and
  the DDENV page before the struct write (or a contract-level "retype
  hands zeroed frames" if the invariant is wanted globally).
- **A-I1-4 → either** a read-only liveness verb (no priority apply) or
  a pinned contract line making `128` the load-bearing probe priority.
- **A-I1-5 → WRITE-only LOOKUP mints** (resolver need = send; make
  granted rights a registration field if a service ever needs more).
- **A-I1-6 → policy ruling** — extend the class gate to HELLO or bound
  the lease; the recorded residual may already be the ruling.
- **Process:** A-I1-1's class (stale identity surviving a scoped-fix)
  argues a sweep for other "clear the first match" sites that assume
  single-object binding — `rg` on `bound_thread_idx`/`_bound_to_` in the
  corrective lane's opening move.

## I. Verdict

**`findings-filed` — `0c/1M/2m/3n`.** The spawn authority itself is
clean: init-only by construction (no untyped delegated, EP never
minted), the manifest bound is honest, stage geometry is double-bounded,
`sender_tid` is kernel-authored and unforgeable, the tid-class gate
holds at all three init-authority ops, and the U-corr2 death-blind
fixes verify at anchor (dead-vs-parked is genuinely distinguished —
monotonic tids + fresh tid→idx resolution). The major finding is the
U10 identity-binding fix's unhandled sibling: the corrective's own
probe machinery creates the second binding that leaves a spawned band
TCB stale-bound, which turns the lazy reaper into a permanent band leak
and `op_kill` into a wrong-thread delete once the index recycles. The
two minors are staging-hygiene (file bounds, uninitialized frames); the
notes are a latent priority write, a rights-overgrant on registry
mints, and the recorded epoch-park residual. HOLD discharges:
`audit: cycle delivered — findings-filed`.
