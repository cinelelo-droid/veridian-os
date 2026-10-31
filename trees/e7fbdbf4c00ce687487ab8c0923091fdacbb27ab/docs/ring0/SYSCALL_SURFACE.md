# Syscall surface inventory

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
| 7–23 | CNODE_* / MINT / MOVE / REVOKE | IMPLEMENTED | CDT-validated, dest_slot `usize::try_from`; COPY/MINT/MOVE resolve the source through the liveness+edge gate (`cap_names_live_object` + `cap_edge_valid` — G-2/SEC-15) and deposit via the `insert_cap_slot` funnel (F-L14-3); MINT rights **reject** out-of-mask bits (SEC-15 strict decode — was: masked by `from_bits` ∩ `ALL`); REVOKE may return `SYS_ERR_RECLAIM_RETAINED` |
| 8–10 | FRAME_MAP / UNMAP / PROTECT | IMPLEMENTED | known-bits mask, W^X, rights amplification blocked |
| 11 | CSPACE_ROOT_RADIX | IMPLEMENTED | no inputs; self-query (caller's live root radix) |
| 12–20 | TCB_* | IMPLEMENTED | WRITE TCB cap → bound-thread-idx resolve → `ensure_tcb_target_isolation` (same-root or REVOKE on the Tcb cap); CREATE adopts caller's own CSpace/VSpace only, reserved arg = 0, bind-failure rollback; BIND_THREAD's raw TID resolves via `thread_idx_by_tid` (which never names the idle-reserved band 0..4 — L14/sec-capiso) then isolates; priority `u8::try_from` (NUM_PRIORITIES=256 exact); CONFIGURE entry/stack canonical, VSpace owner-or-TCB-WRITE + held `pin_vspace_walk`, CNode-READ cspace override, provisioned-stack rollback; scheduler verbs bound `thread_idx ≥ MAX_THREADS` (SEC-15) **and refuse `is_idle_thread_index` before touching scheduler state — suspend/resume/set-priority/configure/start/fault-reply/delete all fail closed on the idle-reserved band (L14/sec-capiso; the "unreachable by required states" claim was disproved: a preempted idle sits in its core's ready list as `Ready`)**; **SUSPEND refuses a `Running` target on another core — the local `execute_switch` path is self-suspend only (SEC-15 fix; no remote-suspend IPI exists)**; START requires Inactive/Suspended; resume only from Suspended; BIND_CURRENT is self-targeted, rebind needs REVOKE |
| 24–25 | SIGNAL / WAIT | IMPLEMENTED | Notification WRITE (signal) / READ (wait); the 64-bit word is the natural notification-bits payload — no narrowing needed; WAIT blocks current only |
| 26–28 | TCB fault verbs | IMPLEMENTED | SET_FAULT_HANDLER: TCB WRITE + Endpoint WRITE + isolation (a self-referential handler only deadlocks the faulted thread itself — contained); GET_SNAPSHOT: TCB READ + reserved regs = 0 + copyout; FAULT_REPLY: TCB WRITE + isolation, action dispatched strictly — unknown action refused by the scheduler (`_ → Err`, fail-closed), patch-bits mask + per-field canonical/RFLAGS validation + reserved regs = 0 |
| 29–30 | VSPACE_CREATE / MAP_FRAME | IMPLEMENTED | CREATE: no inputs; registry-capacity + per-owner quota (16) fail-closed rollback. MAP_FRAME: Frame|IoMem WRITE, target VSpace owner-or-TCB-WRITE decode, 47-bit aligned vaddr, `decode_frame_page_flags` (known-bits/W^X/READ+WRITE+EXECUTE cap rights), 4 KiB only, RAM⇔Frame / MMIO⇔IoMem split, dup-VA + mappings-table-full refusal, `pin_vspace_walk` across translate+map, `add_mapping` rollback. **No destroy/switch verb exists by design** — destroy is internal: `claim_vspace_destroy` (L13-T1) refuses affinity≠0 / `walk_pins`≠0 / `destroying` / owner-mismatch under one hold, plus active-PML4 refusal and the validate-before-free pre-pass; the orphan sweep additionally requires dead owner + `!vspace_referenced` (no thread names it) + `!pending_exit` — a foreign in-use VSpace is unreachable. Switch CR3 comes only from the incoming TCB's stored `vspace_root` (`do_switch_inner`), never a switch-time arg |
| 31 | IOPORT_ENABLE | IMPLEMENTED | TCB WRITE + IoPort READ + isolation, 4-slot bound; `object_ref` start/end extracted by `& 0xFFFF` field casts — lossless, ranges ⊆ root `0..=0xFFFF` by mint containment (legit-masked, L12) |
| 32 | INTERRUPT_BIND | IMPLEMENTED | full-cap binding (REV-01); `irq` = low `object_ref` field, `as u8` lossless under mint-containment invariant (caps ⊆ root `0..=0xFF`, not retypable); `irq_in_range` bounds to I/O APIC; dup-IRQ + table-full refusal |
| 33–34 | CALL / REPLY_RECV | IMPLEMENTED | Endpoint WRITE (CALL) / READ (REPLY_RECV); extra_words ≤ 7 + null-ptr refuse, extra_caps ≤ 3 + copyin; REPLY_RECV receive-window aligned + bounded, reply extra words rejected, R14 out-ptr pre-validated before commit (SEC-15); R15 µs timeout |
| 35 | POLICY_INJECT | IMPLEMENTED | Policy cap WRITE + fixed-size `PolicyRules` copyin (canonical/mapped — no caller length); field validation `new_period != 0`, `new_budget ≤ new_period`; raw-TID target resolve + caller-root scope — cross-root needs REVOKE on the Policy token (L14-F1); `priority_cap: u8` de-amplifies only (`old_pri.min(cap)` — never raises) |
| 36 | IRQ_ACK | IMPLEMENTED | same `object_ref` irq extraction as INTERRUPT_BIND (mint-invariant bounded); `irq_in_range` bound |
| 37–38 | TCB_MIGRATE / SET_AFFINITY | IMPLEMENTED | cpu index bounds + caller-root target scope — MIGRATE gates on the Policy WRITE token (REVOKE for cross-root, L14-F2), Ready-only remote migration or verified self-migration; SET_AFFINITY on a Tcb WRITE cap (REVOKE for cross-root), mask ≠ 0 + online-CPU intersection, blocked/running target refusal |
| 39 | VSPACE_MAP_ANON | FEATURE-GATED `vspace-map-anon` (dev concession) | canonical-top bound, atomic rollback; **map_flags masked by `MAP_ANON_KNOWN_BITS` (WRITE|EXEC only — WC is MMIO-only) — unknown bits rejected, not dropped (L12)**; caller-own VSpace only; off → `u64::MAX` + log |
| 40–47 | VIRTIO_* | FEATURE-GATED `virtio` (+`pci-program` for MMIO paths) | WRITE/READ cap + active-device gate; **queue idx/size `narrow_arg::<u16>`, status `narrow_arg::<u8>` (were `as` truncations — L12)**; see flag below |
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

## Lane-07 service liveness (70)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 71 | SYS_TCB_STATE | IMPLEMENTED | read-only tid → schedulable-state probe: `u64::MAX` when the tid names nothing live (absent/recycled slot, `dying`, or permanently `Inactive`); Suspended/Faulted stay live. Cap-free by design — the tid is the kernel-delivered `sender_tid` identity already disclosed on IPC receive, and tids are monotonic (`NEXT_TID`) so a recycled slot can never alias the target (re-checked under the slot lock). Grants no authority over the thread. Backs the registry's lazy-liveness sweep on OP_LOOKUP. |

## Lane-07 service liveness (70)

| # | Name | Status | Input validation |
|---|------|--------|------------------|
| 70 | SYS_TCB_STATE | IMPLEMENTED | read-only tid → schedulable-state probe: `u64::MAX` when the tid names nothing live (absent/recycled slot, `dying`, or permanently `Inactive`); Suspended/Faulted stay live. Cap-free by design — the tid is the kernel-delivered `sender_tid` identity already disclosed on IPC receive, and tids are monotonic (`NEXT_TID`) so a recycled slot can never alias the target (re-checked under the slot lock). Grants no authority over the thread. Backs the registry's lazy-liveness sweep on OP_LOOKUP. |

## Flags for other lanes (observed, not fixed — ownership)

- **L08 (virtio):** `SYS_VIRTIO_{SETUP_QUEUE,NOTIFY,READ_ISR,GET_STATUS,SET_STATUS}`
  return `0` when `virtio` is on but `pci-program` is off — silent
  success on a dead path. (The `as u16`/`as u8` operand truncation in
  the `pci-program` paths is now fail-closed `narrow_arg` — Lane-12.)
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
