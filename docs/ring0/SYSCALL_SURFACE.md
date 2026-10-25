# Syscall surface inventory

> **Hark Lane-C drift audit — verified against `integration/native-alpha`
> @ `c3073c126` (2026-10-23).** Every number in `kernel/src/syscall/abi.rs`
> (0–77) was matched to its dispatch arm in `kernel/src/syscall/mod.rs`
> `dispatch()` (match at `mod.rs:247`, unknown arm `mod.rs:6944-6947`),
> and the kernel numbering was cross-checked against the canonical
> `shared/src/syscall_abi.rs` (all 78 numbers agree). Changes made by this
> audit are tagged **[c3073c1]** inline; the machine-generated arm index
> (§ Dispatch arm index) is new. Security observations raised during the
> audit live in `docs/hark-security-findings-c3073c1.md`, not here.
>
> Summary of drift corrected: (1) syscalls **72–77 were undocumented**
> (`SYS_KLOG_READ`, `SYS_STALLWATCH`, `SYS_GET_RANDOM`,
> `SYS_UNTYPED_RESET`, `SYS_VIRTIO_READ_CFG`, `SYS_GUEST_RUN`); (2) the
> `7–23 CNODE_*` row mislabelled a range — the CNode verbs are only 7, 21,
> 22, 23; (3) the `SYS_TCB_STATE` section was headed "(70)" — it is 71;
> (4) the return-code reference was missing `MAX-10..12` and
> `MAX-20..24`; (5) the L08 "returns 0 when `pci-program` is off" flag is
> **resolved in code** and is now struck through; (6) rights actually
> checked by several arms were missing or vague (IRQ/INTERRUPT use
> `Interrupt READ`; `FRAME_UNMAP` uses `Frame WRITE`; `CNODE_REVOKE`
> checks no right); (7) the set of **cap-free** syscalls is now listed
> explicitly.

> Lane-12 audit (syscall-e2e), 2026-10-14. Scope: every syscall number
> defined in `kernel/src/syscall/abi.rs` and its dispatch arm in
> `kernel/src/syscall/mod.rs`. Statuses: **IMPLEMENTED** (real logic),
> **TYPED-STUB** (dispatched, returns a defined typed error — never
> silent success / panic), **RESERVED** (allocated number, no verb),
> **FEATURE-GATED** (handler compiled only with the named feature;
> otherwise falls to the `_` arm → `u64::MAX` + log).

## Dispatch guarantees (post-audit)

- Unknown / unallocated numbers → `u64::MAX` + `[SYSCALL] Unknown syscall` log.
- 68 (`SYS_DMA_DOMAIN_INVALIDATE`) / 69 (`SYS_DMA_DEVICE_QUIESCE`) are
  implemented per `DMA_DETACH_REPOINT_CONTRACT.md` §5 — hardware proof
  first, bookkeeping never mutates ahead of it (fail-closed).
- All CPtr arguments resolve generation-exact under `CAP_SPACE` (REV-01).
- Scalar narrowing args (`u8`/`u16`/`u32`) are `try_from`-checked, never
  `as`-truncated (Lane-12 fix; see §VM family below and the
  `u16`/`u8` virtio operands under `pci-program`).
- Bitmask operands reject unknown bits rather than mask them:
  `SYS_CNODE_MINT` rights are refused outright when any bit outside
  `CapRights::ALL` (0x1F) is set (SEC-15 strict-decode pass — a
  silently masked mint would grant a rights set the caller did not
  write);
  `FRAME_MAP`/`MAP_ANON`/`FAULT_REPLY` masks are likewise
  known-bits-rejecting (L12).
- Cap-internal `object_ref` range fields (IoPort `start`/`end`,
  Interrupt `irq`) are extracted by mask+cast that is lossless under the
  `Capability::mint` containment invariant (child range ⊆ parent; roots
  are `0..=0xFFFF` IoPort / `0..=0xFF` Interrupt; neither type is
  retypable). These are audited as legitimately-masked, not fail-open.
- Feature-gated arms compile out cleanly to the unknown-number path.
- **Lane-15 closeout (2026-10-15):** every row in this inventory now
  carries concrete validation notes — zero bare "—" rows remain. The
  TCB/Policy/VSpace pass additionally closed one real state-machine
  hole: `suspend_thread` on a `Running` target resident on another
  core took the local `execute_switch` path (cross-core context
  corruption); it now refuses — no remote-suspend IPI exists.
  VSpace destroy/switch is deliberately NOT a syscall surface: the
  only destroy entries are PROCESS_EXIT teardown, the pending-exit
  reaper, and the owner-death orphan sweep, all funneled through
  `claim_vspace_destroy`; switch CR3 is the incoming TCB's stored
  root only.
- Feature-gated code must still COMPILE under its feature — it is
  dead to default builds, so drift there is invisible without a check.
  `r01b-runtime-ipc` is pinned: `bash tools/check-r01b-runtime-ipc.sh`
  (= `cargo check -p veridian-kernel --target x86_64-unknown-none
  --features r01b-runtime-ipc`). The r01b3_trace::event signature
  (`&Capability`, post-REV-01) is additionally source-pinned in
  r01a-host::lane12_syscall_dispatch.

## Core families (0–49)

| # | Name | Status | Input validation notes |
|---|------|--------|------------------------|
| 0 | SYS_YIELD | IMPLEMENTED | no inputs; unconditional scheduler yield |
| 1 | SYS_SEND | IMPLEMENTED | Endpoint WRITE cptr, extra_words ≤ 7 + null-ptr refuse, extra_caps ≤ 3 (MAX_EXTRA_CAPS) + copyin, R15 µs timeout; R0.1B.3 fault-arm hook (`r01b-runtime-ipc`) narrows the fault point via `narrow_arg::<u8>` — was `rsi as u8` (0x101 armed valid point 1) |
| 2 | SYS_RECV | IMPLEMENTED | Endpoint READ cptr, R8 receive-window aligned + <0x8000_0000_0000; R14 out-ptr contract (L12, prev. task); copyout-after-commit → `SYS_ERR_IPC_COPYOUT` |
| 3 | SYS_RETYPE | IMPLEMENTED | Untyped WRITE; cap type decode rejects >u8; size_bits `u8::try_from`; count > 0 |
| 4 | SYS_PRINT | IMPLEMENTED | test verb; len ≤ 4096, chunked copyin per 256 B |
| 5 | SYS_THREAD_ID | IMPLEMENTED | no inputs; self-query only (current thread's TID) |
| 6 | SYS_THREAD_ARG0 | IMPLEMENTED | no inputs; self-query only (current thread's arg0) |
| 7, 21–23 | CNODE_COPY (7) / CNODE_MINT (21) / CNODE_MOVE (22) / CNODE_REVOKE (23) **[c3073c1: was "7–23", which overlapped FRAME_* 8–10 and TCB_* 12–20]** | IMPLEMENTED | CDT-validated, dest_slot `usize::try_from`; COPY/MINT/MOVE resolve the source through the liveness+edge gate (`cap_names_live_object` + `cap_edge_valid` — G-2/SEC-15) and deposit via the `insert_cap_slot` funnel (F-L14-3); MINT rights **reject** out-of-mask bits (SEC-15 strict decode — was: masked by `from_bits` ∩ `ALL`); REVOKE may return `SYS_ERR_RECLAIM_RETAINED` · **[c3073c1 added]** `MAX-10`
`SYS_ERR_IPC_PEER_DEAD` (`abi.rs:414`) · `MAX-11` `SYS_ERR_TIMER_EXHAUSTED`
(`abi.rs:429`) · `MAX-12` `SYS_ERR_UNTYPED_BUSY` (`abi.rs:436`) ·
`MAX-13..19` unallocated · `MAX-20..24`
`SYS_ERR_GUEST_{UNSUPPORTED,ACTIVE,PAYLOAD,RETRY,OP}` (`abi.rs:343-360`).
`SYS_KLOG_READ` / `SYS_STALLWATCH` / `SYS_GUEST_RUN` return packed status
words, so their high-bit values must be decoded per-verb, not against this
table. **[c3073c1]** REVOKE checks **no `CapRights` bit** on the target — holding the cap in a root-CNode slot suffices (arm `mod.rs:2482-2513` → `CapSpace::revoke_cap_in_slot` `cap/space.rs:4217-4252`: slot-range + CDT generation check only) · **[F-10 (b), 2026-10-25]** now: a **subtree** revoke (target has live CDT descendants) requires `REVOKE` on the target, else `u64::MAX` (`F10_ERR_SUBTREE_REVOKE_NEEDS_REVOKE`, nothing swept); a **leaf** delete needs no right; kernel-internal CDT revokes are ungated; the post-revoke sweep walks every CNode slot under `CAP_SPACE` (`cap/space.rs:4261-4300`) |
| 8–10 | FRAME_MAP / UNMAP / PROTECT | IMPLEMENTED | known-bits mask, W^X, rights amplification blocked. **[c3073c1]** Base right: MAP and PROTECT look the cap up with `Frame READ` (`mod.rs:1096`, PROTECT arm `mod.rs:1352+`) and `decode_frame_page_flags` (`syscall/helpers.rs:103-135`) additionally demands WRITE / EXECUTE for the requested bits; UNMAP requires `Frame WRITE` (`mod.rs:1209+`); cross-root mapping needs REVOKE (`mod.rs:1139-1143`) |
| 11 | CSPACE_ROOT_RADIX | IMPLEMENTED | no inputs; self-query (caller's live root radix) |
| 12–20 | TCB_* | IMPLEMENTED | WRITE TCB cap → bound-thread-idx resolve → `ensure_tcb_target_isolation` (same-root or REVOKE on the Tcb cap); CREATE adopts caller's own CSpace/VSpace only, reserved arg = 0, bind-failure rollback; BIND_THREAD's raw TID resolves via `thread_idx_by_tid` (which never names the idle-reserved band 0..4 — L14/sec-capiso) then isolates; priority `u8::try_from` (NUM_PRIORITIES=256 exact); CONFIGURE entry/stack canonical, VSpace owner-or-TCB-WRITE + held `pin_vspace_walk`, CNode-READ cspace override, provisioned-stack rollback; scheduler verbs bound `thread_idx ≥ MAX_THREADS` (SEC-15) **and refuse `is_idle_thread_index` before touching scheduler state — suspend/resume/set-priority/configure/start/fault-reply/delete all fail closed on the idle-reserved band (L14/sec-capiso; the "unreachable by required states" claim was disproved: a preempted idle sits in its core's ready list as `Ready`)**; **SUSPEND refuses a `Running` target on another core — the local `execute_switch` path is self-suspend only (SEC-15 fix; no remote-suspend IPI exists)**; START requires Inactive/Suspended; resume only from Suspended; BIND_CURRENT is self-targeted, rebind needs REVOKE |
| 24–25 | SIGNAL / WAIT | IMPLEMENTED | Notification WRITE (signal) / READ (wait); the 64-bit word is the natural notification-bits payload — no narrowing needed; WAIT blocks current only |
| 26–28 | TCB fault verbs | IMPLEMENTED | SET_FAULT_HANDLER: TCB WRITE + Endpoint WRITE + isolation (a self-referential handler only deadlocks the faulted thread itself — contained); GET_SNAPSHOT: TCB READ + reserved regs = 0 + copyout; FAULT_REPLY: TCB WRITE + isolation, action dispatched strictly — unknown action refused by the scheduler (`_ → Err`, fail-closed), patch-bits mask + per-field canonical/RFLAGS validation + reserved regs = 0 |
| 29–30 | VSPACE_CREATE / MAP_FRAME | IMPLEMENTED | CREATE: no inputs; registry-capacity + per-owner quota (16) fail-closed rollback. MAP_FRAME: Frame|IoMem WRITE, target VSpace owner-or-TCB-WRITE decode, 47-bit aligned vaddr, `decode_frame_page_flags` (known-bits/W^X/READ+WRITE+EXECUTE cap rights), 4 KiB only, RAM⇔Frame / MMIO⇔IoMem split, dup-VA + mappings-table-full refusal, `pin_vspace_walk` across translate+map, `add_mapping` rollback. **No destroy/switch verb exists by design** — destroy is internal: `claim_vspace_destroy` (L13-T1) refuses affinity≠0 / `walk_pins`≠0 / `destroying` / owner-mismatch under one hold, plus active-PML4 refusal and the validate-before-free pre-pass; the orphan sweep additionally requires dead owner + `!vspace_referenced` (no thread names it) + `!pending_exit` — a foreign in-use VSpace is unreachable. Switch CR3 comes only from the incoming TCB's stored `vspace_root` (`do_switch_inner`), never a switch-time arg |
| 31 | IOPORT_ENABLE | IMPLEMENTED | TCB WRITE + IoPort READ + isolation, 4-slot bound; `object_ref` start/end extracted by `& 0xFFFF` field casts — lossless, ranges ⊆ root `0..=0xFFFF` by mint containment (legit-masked, L12) |
| 32 | INTERRUPT_BIND | IMPLEMENTED | **[c3073c1]** `Interrupt READ` (`mod.rs:3338`) + `Notification WRITE` (`mod.rs:3349`); full-cap binding (REV-01); `irq` = low `object_ref` field, `as u8` lossless under mint-containment invariant (caps ⊆ root `0..=0xFF`, not retypable); `irq_in_range` bounds to I/O APIC; dup-IRQ + table-full refusal |
| 33–34 | CALL / REPLY_RECV | IMPLEMENTED | Endpoint WRITE (CALL) / READ (REPLY_RECV); extra_words ≤ 7 + null-ptr refuse, extra_caps ≤ 3 + copyin; REPLY_RECV receive-window aligned + bounded, reply extra words rejected, R14 out-ptr pre-validated before commit (SEC-15); R15 µs timeout |
| 35 | POLICY_INJECT | IMPLEMENTED | Policy cap WRITE + fixed-size `PolicyRules` copyin (canonical/mapped — no caller length); field validation `new_period != 0`, `new_budget ≤ new_period`; raw-TID target resolve + caller-root scope — cross-root needs REVOKE on the Policy token (L14-F1); `priority_cap: u8` de-amplifies only (`old_pri.min(cap)` — never raises) |
| 36 | IRQ_ACK | IMPLEMENTED | **[c3073c1]** `Interrupt READ` (`mod.rs:5289`) — a READ right authorizes the EOI/unmask; same `object_ref` irq extraction as INTERRUPT_BIND (mint-invariant bounded); `irq_in_range` bound |
| 37–38 | TCB_MIGRATE / SET_AFFINITY | IMPLEMENTED | cpu index bounds + caller-root target scope — MIGRATE gates on the Policy WRITE token (REVOKE for cross-root, L14-F2), Ready-only remote migration or verified self-migration; SET_AFFINITY on a Tcb WRITE cap (REVOKE for cross-root), mask ≠ 0 + online-CPU intersection, blocked/running target refusal |
| 39 | VSPACE_MAP_ANON | FEATURE-GATED `vspace-map-anon` (dev concession) | canonical-top bound, atomic rollback; **map_flags masked by `MAP_ANON_KNOWN_BITS` (WRITE|EXEC only — WC is MMIO-only) — unknown bits rejected, not dropped (L12)**; caller-own VSpace only; **Lane-09 r7: per-VSpace leaf budget `MAP_ANON_VSPACE_BUDGET` (=init `ROW_QUOTA_PAGES` 256) enforced at the map site via `count_user_leaf_pages` before first alloc → `[MM] map-anon quota refused`, and each PMM frame zeroed through the direct map before install**; off → `u64::MAX` + log |
| 40–47 | VIRTIO_* | FEATURE-GATED `virtio` (+`pci-program` for MMIO paths) | **[c3073c1]** READ for READ_ISR/GET_STATUS, WRITE for SETUP_QUEUE/NOTIFY/SET_STATUS/DMA_MAP/DMA_UNMAP (VirtioDevice); BIND (47) needs `Policy WRITE` + dest `CNode WRITE` (`mod.rs:6202`, `6214`) and mints fixed RW+GRANT+REVOKE. Without `pci-program` every MMIO verb now returns `u64::MAX` (`mod.rs:5775`, `5817`, `5886`, `5927`, `6036`). Active-device gate; **queue idx/size `narrow_arg::<u16>`, status `narrow_arg::<u8>` (were `as` truncations — L12)**; see flag below |
| 48 | VIRTIO_ROUNDTRIP_RESULT | FEATURE-GATED `virtio` + `pci-program` | VirtioDevice WRITE + active-device idx bound + single-fire latch (dup report refused); verdict code must equal `G3_VERDICT_OK`, then kernel-side window verification |
| 49 | PROCESS_EXIT | IMPLEMENTED | no inputs; shared-sibling gate refuses while another live thread shares the CSpace or VSpace; pending-exit table bound; TCB-bearing CSpace refuses; never returns on success |

## R0.5 virtualization family (50–59)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 50 | SYS_VM_CREATE | IMPLEMENTED | authority grant WRITE + CDT valid; hint via `probe_backend` (`InvalidHint`); dest slot `usize::try_from`; full rollback on failure |
| 51 | SYS_VCPU_CREATE | IMPLEMENTED | Vm cap WRITE + CDT; table/registry capacity fail-closed; rights ≤ Vm cap (A-19-4) |
| 52 | SYS_VCPU_RUN | IMPLEMENTED | Vcpu cap WRITE + CDT; runner latch; exit in RDX/R8/R9 |
| 53 | SYS_VCPU_PAUSE | IMPLEMENTED | Vcpu cap WRITE + CDT; dying-latch refusal |
| 54 | SYS_GMEM_MAP | IMPLEMENTED | Gmem+Frame caps WRITE + CDT; 4 KiB frame only; GPA aligned, no dup; perms reserved-bits rejected both in `gmap_perms_from_bits` and `map_4k` |
| 55 | SYS_GMEM_UNMAP | IMPLEMENTED | Gmem cap WRITE; GPA aligned + mapping exists |
| 56 | SYS_VM_INJECT_INTERRUPT | IMPLEMENTED | Vm cap WRITE + CDT; **vector now `narrow_arg::<u8>` — >0xFF → `SYS_ERR_VM_INVALID` (was `as u8` truncation)** |
| 57 | SYS_VM_SET_MSR_INTERCEPT | IMPLEMENTED | Vm cap WRITE + CDT; **msr `narrow_arg::<u32>`, flags `narrow_arg::<u8>` (were `as` truncations)**; flags mask + R/W required; real backends → typed `UnsupportedBackendFeature` |
| 58 | SYS_VM_SET_IO_INTERCEPT | IMPLEMENTED | Vm cap WRITE + CDT; **port `narrow_arg::<u16>`, flags `narrow_arg::<u8>`**; size ∈ {1,2,4}, port+size ≤ 0x10000; real backends → typed unsupported |
| 59 | SYS_VM_DERIVE_GMEM | IMPLEMENTED | Vm cap GRANT + CDT; rights ≤ Vm cap |

## R0.6 DMA-domain family (60–69)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 60 | SYS_DMA_DOMAIN_CREATE | IMPLEMENTED | VirtioDevice-authority or Vm cap WRITE + CDT; registry capacity; rollback |
| 61 | SYS_DMA_DOMAIN_QUIESCE | IMPLEMENTED | domain cap WRITE; lifecycle gate (attached device → Quarantined, fail-closed) |
| 62 | SYS_DMA_MAP | IMPLEMENTED | domain WRITE + Frame cap; perms `u8::try_from` + known-bits + no amplification; IOVA/len page-aligned, overflow-checked, ≤ frame size, no overlap |
| 63 | SYS_DMA_UNMAP | IMPLEMENTED | domain WRITE; exact (iova,len) mapping required; ref-count decrement |
| 64 | SYS_DMA_ATTACH_DEVICE | TYPED-STUB | cap-gated; **production returns `SYS_ERR_DMA_UNSUPPORTED`** (full model only under test profile — A-17 broker/IR not in this build) |
| 65 | SYS_DMA_DETACH_DEVICE | TYPED-STUB | same — `SYS_ERR_DMA_UNSUPPORTED` |
| 66 | SYS_DMA_DOMAIN_GETFAULT | IMPLEMENTED | domain cap READ; fault fields → RSI/RDX/R10; none → `u64::MAX` |
| 67 | SYS_DMA_DOMAIN_BIND_NOTIFICATION | IMPLEMENTED | domain cap WRITE + Notification cap WRITE (signal-authority right); both cptrs resolve in the caller's CSpace (owner scope); stores the generation-exact `ObjectHandle` of the live instance (R-16-D); re-bind replaces, dead binding released by fault path |
| 68 | SYS_DMA_DOMAIN_INVALIDATE | IMPLEMENTED | domain cap WRITE; generation-exact domain in GuestCandidate with bound authority; IOVA/len nonzero, page-aligned, overflow- and domain-coverage-checked; materialized IOMMU domain required; every fallible check precedes any backend call — no bookkeeping mutation on this verb at all. Intel: domain-selective IOTLB invalidate (IIRG=0b10, DID[47:32], ECAP drain bits) + bounded poll; AMD-Vi: ranged `INVALIDATE_IOMMU_PAGES` (S=0) for short ranges, whole-domain (S=1) otherwise + completion wait. No covering unit / unproven unit state → `SYS_ERR_DMA_UNSUPPORTED`; timeout → `SYS_ERR_DMA_INVALID` |
| 69 | SYS_DMA_DEVICE_QUIESCE | IMPLEMENTED | VirtioDevice cap WRITE + live handoff entry + live domain-scoped attachment record (token+generation exact); ordering pinned: transport/device stop → disarm all armed queues → drain pending IOMMU fault/event records → only then bookkeeping may change. No quiesce primitive / unproven drain → `SYS_ERR_DMA_UNSUPPORTED`; stale device/domain caps → typed stale; missing attachment → `SYS_ERR_DMA_INVALID`; on any refusal, active state, queue records, DMA window, and attachment stay authoritative |

## Memory management (70+)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 70 | SYS_VSPACE_DESTROY | IMPLEMENTED | RDI = PML4 phys from SYS_VSPACE_CREATE, nonzero + page-aligned (`parse_vspace_root`); owner-exact — caller's CSpace root must still own the `CREATED_VSPACES` record (`destroy_vspace_owned` atomic claim: record-present + owner-match + affinity-clear + `!destroying` + `walk_pins == 0`); callers run it AFTER their cap revokes unmap the leaf frames (LANE-09 SpawnGuard step 7) |

## Lane-07 service liveness (71) **[c3073c1: heading said 70]**

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 71 | SYS_TCB_STATE | IMPLEMENTED | read-only tid → schedulable-state probe: `u64::MAX` when the tid names nothing live (absent/recycled slot, `dying`, or permanently `Inactive`); Suspended/Faulted stay live. Cap-free by design — the tid is the kernel-delivered `sender_tid` identity already disclosed on IPC receive, and tids are monotonic (`NEXT_TID`) so a recycled slot can never alias the target (re-checked under the slot lock). Grants no authority over the thread. Backs the registry's lazy-liveness sweep on OP_LOOKUP. |

## Diagnostics, entropy, pool reset, virtio cfg, guest console (72–77) **[c3073c1: whole section new — these numbers were undocumented]**

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 72 | SYS_KLOG_READ | IMPLEMENTED; **PEEK cap-free, consume/CLEAR need `Policy READ`** (Hark F-5, round 5) | RDI dst, RSI len clamped to `klog::KLOG_SIZE`, RDX flags strict-decoded by `klog::klog_read_mode` (`klog.rs:69`): 0 = consume, bit0 `KLOG_READ_F_CLEAR` = drain without copy (dst ignored), bit1 `KLOG_READ_F_PEEK` = copy without advancing; unknown bits or CLEAR\|PEEK → `u64::MAX` (`mod.rs:6835`). Consume/CLEAR move the **shared** cursor and require a Policy cap with READ in R10 (`mod.rs:6843`); init's shell holds a READ-only mint (`init/src/main.rs` `SHELL_CPTR_LOG_POLICY`), and READ confers nothing else since every other Policy verb needs WRITE. 512 B bounce; each chunk is `peek`ed, copied out, and only then `commit`ted (`mod.rs:6878`, `klog.rs:172`, `:203`) — a faulting buffer no longer erases bytes; fault before any byte → `u64::MAX`, later fault → partial count (`mod.rs:6886`). Returns `(dropped_total << 32) \| bytes`. `abi.rs:177-203`, arm `mod.rs:6817-6896` |
| 73 | SYS_STALLWATCH | IMPLEMENTED, **cap-free** | RDI op ∈ {STATUS 0, ARM 1, DISARM 2, MUTE 3, DUMP 4}, else `u64::MAX`; MUTE delay/duration each clamped to `stallwatch::MUTE_MAX_TICKS` = 600 000 ticks (`stallwatch.rs:256-260`). `abi.rs:191-218`, arm `mod.rs:6857-6884` |
| 74 | SYS_GET_RANDOM | IMPLEMENTED, **cap-free** | RDX flags must be 0 (`entropy::get_random_flags_ok`); len clamped **per call** to `GET_RANDOM_MAX_LEN` = 64 = pool/4 (Hark F-6, `entropy.rs:51-65`) so one call cannot empty the 256 B pool; drain semantics; under `virtio-rng` an empty pool triggers one device refill; bad range → `u64::MAX`. A looping caller can still keep the pool low (see findings §F-6). `abi.rs:233-248`, arm `mod.rs:6925-6974` |
| 75 | SYS_UNTYPED_RESET | IMPLEMENTED | Untyped cap in root CNode with WRITE (`cap/space.rs:4369-4372`), live/generation checks (`:4375-4382`); `SYS_ERR_UNTYPED_BUSY` while any child still parent-stamped. Runs `drain_pending_reclaim` before the `CAP_SPACE` hold. `abi.rs:235-251`, arm `mod.rs:2514-2541` |
| 76 | SYS_VIRTIO_READ_CFG | FEATURE-GATED `virtio` (+`pci-program` for the read) | `VirtioDevice READ` (`mod.rs:6246`); active entry with a `device_cfg` window; width ∈ {1,2,4,8}; `offset+width` checked-add and ≤ cfg length and within the granted BAR (`mod.rs:6270-6282`); abs offset `u32::try_from`; without `pci-program` → `u64::MAX`. Note: an 8-byte read of all-ones is indistinguishable from the error value; alignment of `offset` to `width` is not required. `abi.rs:253-262`, arm `mod.rs:6239-6314` |
| 77 | SYS_GUEST_RUN | IMPLEMENTED under `hypervisor-linux-smoke`, otherwise TYPED-STUB (`SYS_ERR_GUEST_UNSUPPORTED`, `guest_console.rs:174-177`); **cap-free** | RDI op ∈ {ATTACH 0, KILL 1, FRESH 2}, else `SYS_ERR_GUEST_OP`; single session via `GUEST_CONSOLE_ARMED` swap (`guest_console.rs:134`, `:156`); off-CPU0 callers get their own `affinity_mask \|= 1` + self-migration and `SYS_ERR_GUEST_RETRY` (`guest_console.rs:191-204`). `abi.rs:264-361`, arm `mod.rs:6933-6943` |

### Cap-free syscalls (complete list at c3073c1) **[c3073c1: new]**

Reachable by every ring-3 thread with no capability argument (there is no
per-component syscall filter in the kernel): 0 YIELD, 4 PRINT, 5 THREAD_ID,
6 THREAD_ARG0, 11 CSPACE_ROOT_RADIX, 29 VSPACE_CREATE (quota-bounded),
49 PROCESS_EXIT, 70 VSPACE_DESTROY (owner-exact, not cap-gated),
71 TCB_STATE, 72 KLOG_READ (PEEK mode only since Hark F-5; consume/CLEAR need Policy READ), 73 STALLWATCH, 74 GET_RANDOM, 77 GUEST_RUN.
39 VSPACE_MAP_ANON is cap-free too when `vspace-map-anon` is compiled in
(caller's own VSpace, per-VSpace budget). See the findings doc for the
security assessment of 4/72/73/74/77.

## Dispatch arm index (generated at c3073c1) **[c3073c1: new]**

"Rights checked inline" lists only the `lookup_typed_cptr(..., CapType::X,
CapRights::Y)` calls that appear literally inside the arm; arms marked
*delegated* do their cap checks in a callee (`cap::space::*`, `vm.rs`,
`dma_domain.rs`, `sys_policy_inject` at `mod.rs:7690+`) — see the family
tables above for those. All paths are relative to `kernel/src/syscall/`.

| # | Name | abi.rs | mod.rs arm | Arm gate | Rights checked inline in arm | Inner cfg |
|---|------|-------:|-----------:|----------|------------------------------|-----------|
| 0 | SYS_YIELD | :14 | :2394-2397 | — | (delegated / none — see row) | — |
| 1 | SYS_SEND | :15 | :248-615 | — | Endpoint WRITE | r01b-runtime-ipc |
| 2 | SYS_RECV | :16 | :616-994 | — | Endpoint READ | pi-inheritance, r01b-runtime-ipc |
| 3 | SYS_RETYPE | :17 | :995-1062 | — | Untyped WRITE | — |
| 4 | SYS_PRINT | :18 | :2340-2393 | — | (delegated / none — see row) | r01e-tcb-pf-diagnostic |
| 5 | SYS_THREAD_ID | :19 | :2328-2333 | — | (delegated / none — see row) | — |
| 6 | SYS_THREAD_ARG0 | :20 | :2334-2339 | — | (delegated / none — see row) | — |
| 7 | SYS_CNODE_COPY | :21 | :1063-1091 | — | (delegated / none — see row) | — |
| 8 | SYS_FRAME_MAP | :22 | :1092-1208 | — | Frame READ | — |
| 9 | SYS_FRAME_UNMAP | :23 | :1209-1351 | — | Frame WRITE | — |
| 10 | SYS_FRAME_PROTECT | :24 | :1352-1504 | — | Frame READ | — |
| 11 | SYS_CSPACE_ROOT_RADIX | :25 | :1505-1516 | — | (delegated / none — see row) | — |
| 12 | SYS_TCB_BIND_CURRENT | :26 | :1761-1809 | — | Tcb WRITE | — |
| 13 | SYS_TCB_SET_PRIORITY | :27 | :1886-1944 | — | Tcb WRITE | — |
| 14 | SYS_TCB_BIND_THREAD | :28 | :1810-1885 | — | Tcb WRITE | — |
| 15 | SYS_TCB_SUSPEND | :29 | :1945-1992 | — | Tcb WRITE | — |
| 16 | SYS_TCB_RESUME | :30 | :1993-2035 | — | Tcb WRITE | — |
| 17 | SYS_TCB_CONFIGURE | :31 | :2036-2284 | — | CNode READ, Tcb WRITE | — |
| 18 | SYS_TCB_START | :32 | :2285-2327 | — | Tcb WRITE | — |
| 19 | SYS_TCB_CREATE | :41 | :1517-1616 | — | Tcb WRITE | — |
| 20 | SYS_TCB_DELETE | :42 | :1701-1760 | — | Tcb WRITE | — |
| 21 | SYS_CNODE_MINT | :43 | :2398-2452 | — | (delegated / none — see row) | — |
| 22 | SYS_CNODE_MOVE | :44 | :2453-2481 | — | (delegated / none — see row) | — |
| 23 | SYS_CNODE_REVOKE | :45 | :2482-2513 | — | (delegated / none — see row) | — |
| 24 | SYS_SIGNAL | :46 | :2542-2601 | — | Notification WRITE | r01c2-smp-migration |
| 25 | SYS_WAIT | :47 | :2602-2665 | — | Notification READ | r01c2-smp-migration |
| 26 | SYS_TCB_SET_FAULT_HANDLER | :48 | :2666-2712 | — | Endpoint WRITE, Tcb WRITE | — |
| 27 | SYS_TCB_FAULT_REPLY | :49 | :2781-2969 | — | Tcb WRITE | — |
| 28 | SYS_TCB_FAULT_GET_SNAPSHOT | :50 | :2713-2780 | — | Tcb READ | — |
| 29 | SYS_VSPACE_CREATE | :51 | :2970-3003 | — | (delegated / none — see row) | — |
| 30 | SYS_VSPACE_MAP_FRAME | :52 | :3004-3194 | — | (delegated / none — see row) | — |
| 31 | SYS_IOPORT_ENABLE | :53 | :3228-3332 | — | IoPort READ, Tcb WRITE | — |
| 32 | SYS_INTERRUPT_BIND | :54 | :3333-3469 | — | Interrupt READ, Notification WRITE | — |
| 33 | SYS_CALL | :55 | :3470-4129 | — | Endpoint WRITE | pi-inheritance |
| 34 | SYS_REPLY_RECV | :56 | :4130-5272 | — | Endpoint READ | pi-inheritance |
| 35 | SYS_POLICY_INJECT | :57 | :5273-5279 | — | (delegated / none — see row) | — |
| 36 | SYS_IRQ_ACK | :58 | :5280-5328 | — | Interrupt READ | — |
| 37 | SYS_TCB_MIGRATE | :59 | :5329-5406 | — | (delegated / none — see row) | — |
| 38 | SYS_SET_AFFINITY | :60 | :5407-5450 | — | Tcb WRITE | — |
| 39 | SYS_VSPACE_MAP_ANON | :61 | :5451-5612 | — | (delegated / none — see row) | virtio, vspace-map-anon |
| 40 | SYS_VIRTIO_SETUP_QUEUE | :62 | :5613-5777 | virtio | VirtioDevice WRITE | pci-program, virtio |
| 41 | SYS_VIRTIO_NOTIFY | :63 | :5778-5819 | virtio | VirtioDevice WRITE | pci-program, virtio |
| 42 | SYS_VIRTIO_READ_ISR | :64 | :5820-5888 | virtio | VirtioDevice READ | pci-program, storage-d1, virtio |
| 43 | SYS_VIRTIO_GET_STATUS | :65 | :5889-5929 | virtio | VirtioDevice READ | pci-program, virtio |
| 44 | SYS_VIRTIO_SET_STATUS | :66 | :5930-6038 | virtio | VirtioDevice WRITE | pci-program, virtio |
| 45 | SYS_VIRTIO_DMA_MAP | :67 | :6039-6111 | virtio | VirtioDevice WRITE | virtio |
| 46 | SYS_VIRTIO_DMA_UNMAP | :68 | :6112-6190 | virtio | VirtioDevice WRITE | iommu-program, virtio |
| 47 | SYS_VIRTIO_BIND | :69 | :6191-6238 | virtio | CNode WRITE, Policy WRITE | virtio |
| 48 | SYS_VIRTIO_ROUNDTRIP_RESULT | :70 | :6315-6315 | all(virtio, pci-program) | (delegated / none — see row) | — |
| 49 | SYS_PROCESS_EXIT | :75 | :1617-1700 | — | (delegated / none — see row) | — |
| 50 | SYS_VM_CREATE | :87 | :6316-6372 | — | (delegated / none — see row) | — |
| 51 | SYS_VCPU_CREATE | :90 | :6373-6392 | — | (delegated / none — see row) | — |
| 52 | SYS_VCPU_RUN | :92 | :6523-6583 | — | (delegated / none — see row) | — |
| 53 | SYS_VCPU_PAUSE | :94 | :6584-6600 | — | (delegated / none — see row) | — |
| 54 | SYS_GMEM_MAP | :97 | :6414-6436 | — | (delegated / none — see row) | — |
| 55 | SYS_GMEM_UNMAP | :99 | :6437-6451 | — | (delegated / none — see row) | — |
| 56 | SYS_VM_INJECT_INTERRUPT | :101 | :6452-6472 | — | (delegated / none — see row) | — |
| 57 | SYS_VM_SET_MSR_INTERCEPT | :103 | :6473-6497 | — | (delegated / none — see row) | — |
| 58 | SYS_VM_SET_IO_INTERCEPT | :105 | :6498-6522 | — | (delegated / none — see row) | — |
| 59 | SYS_VM_DERIVE_GMEM | :109 | :6393-6413 | — | (delegated / none — see row) | — |
| 60 | SYS_DMA_DOMAIN_CREATE | :115 | :6601-6624 | — | (delegated / none — see row) | — |
| 61 | SYS_DMA_DOMAIN_QUIESCE | :117 | :6667-6681 | — | (delegated / none — see row) | — |
| 62 | SYS_DMA_MAP | :123 | :6625-6651 | — | (delegated / none — see row) | — |
| 63 | SYS_DMA_UNMAP | :125 | :6652-6666 | — | (delegated / none — see row) | — |
| 64 | SYS_DMA_ATTACH_DEVICE | :127 | :6705-6718 | — | (delegated / none — see row) | — |
| 65 | SYS_DMA_DETACH_DEVICE | :129 | :6719-6732 | — | (delegated / none — see row) | — |
| 66 | SYS_DMA_DOMAIN_GETFAULT | :131 | :6682-6704 | — | (delegated / none — see row) | — |
| 67 | SYS_DMA_DOMAIN_BIND_NOTIFICATION | :140 | :6733-6758 | — | (delegated / none — see row) | — |
| 68 | SYS_DMA_DOMAIN_INVALIDATE | :152 | :6759-6781 | — | (delegated / none — see row) | — |
| 69 | SYS_DMA_DEVICE_QUIESCE | :162 | :6782-6800 | — | (delegated / none — see row) | — |
| 70 | SYS_VSPACE_DESTROY | :174 | :3195-3227 | — | (delegated / none — see row) | — |
| 71 | SYS_TCB_STATE | :372 | :6801-6816 | — | (delegated / none — see row) | — |
| 72 | SYS_KLOG_READ | :195 | :6817-6896 | — | Policy READ (consume/CLEAR only; PEEK none) | — |
| 73 | SYS_STALLWATCH | :220 | :6897-6924 | — | (delegated / none — see row) | — |
| 74 | SYS_GET_RANDOM | :248 | :6925-6974 | — | (delegated / none — see row) | virtio-rng |
| 75 | SYS_UNTYPED_RESET | :251 | :2514-2541 | — | (delegated / none — see row) | — |
| 76 | SYS_VIRTIO_READ_CFG | :262 | :6239-6314 | virtio | VirtioDevice READ | pci-program |
| 77 | SYS_GUEST_RUN | :296 | :6933-6943 | — | (delegated / none — see row) | — |

## Flags for other lanes (observed, not fixed — ownership)

- ~~**L08 (virtio):** `SYS_VIRTIO_{SETUP_QUEUE,NOTIFY,READ_ISR,GET_STATUS,SET_STATUS}`
  return `0` when `virtio` is on but `pci-program` is off — silent
  success on a dead path.~~ **RESOLVED [c3073c1 verified]:** all five
  return `u64::MAX` without `pci-program` (`mod.rs:5775`, `5817`, `5886`,
  `5927`, `6036`). The only remaining `0` is READ_ISR on a device that
  has no `isr_cfg` capability (`mod.rs:5844`) — a true "nothing pending"
  fact, documented in-code. (The `as u16`/`as u8` operand truncation in
  the `pci-program` paths is fail-closed `narrow_arg` — Lane-12.)
- **[c3073c1] Stale in-code comments (doc-only note, code untouched):**
  `abi.rs:173` says "68–69 stay reserved" and `mod.rs:6139` says
  "matching the reserved 67-69 arms" — 67, 68, 69 are all IMPLEMENTED
  (`mod.rs:6733-6800`).
- ~~**L16 (iommu):** `SYS_VIRTIO_DMA_UNMAP` returns `0` without
  `iommu-program` — a no-op reported as success.~~ **RESOLVED (L08):**
  without `iommu-program` the arm returns `SYS_ERR_DMA_UNSUPPORTED`
  (nothing could have been mapped — the `SYS_VIRTIO_DMA_MAP` twin fails
  closed via the `dma_map_and_record` stub). Under `iommu-program` the
  verb is exact-match: `(iova, len)` must name the entry's recorded DMA
  window, else `SYS_ERR_DMA_DENIED` (unmap-of-unmapped is never a silent
  success); a bound device with no programmed domain also reports
  `SYS_ERR_DMA_UNSUPPORTED`. On commit the record retires via
  `retire_window` strictly AFTER the IOTLB flush (G-19-2 ordering —
  a failed unmap or flush returns `MAX` and keeps the record live as
  evidence the device may still translate), so a repeated unmap reports
  nothing-mapped.
- ~~`SYS_VIRTIO_DMA_UNMAP` has a redundant `if !entry.active` check after
  the `Some(e) if e.active` match arm (harmless dead check).~~
  **RESOLVED (L08):** removed — the match guard already proves `active`.

## Return-code reference (abi.rs)

`u64::MAX` generic error · `MAX-1` `SYS_ERR_IPC_TIMEOUT` · `MAX-2`
`SYS_ERR_IPC_COPYOUT` · `MAX-3..5` `SYS_ERR_VM_{UNSUPPORTED,DENIED,INVALID}`
· `MAX-6..8` `SYS_ERR_DMA_{UNSUPPORTED,DENIED,INVALID}` · `MAX-9`
`SYS_ERR_RECLAIM_RETAINED`.
