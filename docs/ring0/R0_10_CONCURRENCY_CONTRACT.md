# R0.10 — Kernel Concurrency Contract

**State:** ratified by Step 21.1 (PLAN-PHASE21 R-21-1). Normative once
committed: any lock edge present in code but absent from §3 is a
contract violation for the Step 21.3 adversarial audit to cite; any new
edge added later must amend this document in the same commit.

**Baseline:** `hoplite/parion-f1e092d0` @ `df9a9268` (post-21.0 tip).
Source root `kernel/src`. Scope freeze: the ratified topology is ≤4
logical scheduler CPUs (`CORE_QUEUE_COUNT = 4`, `MAX_THREADS = 256`,
`MAX_ONLINE_TLB_CPUS = 4`); nothing here expands it. Real multi-AP
contention evidence remains KVM-gated under the standing I.3B HOLD —
this document asserts software/TCG-provable structure only and claims
no SMP maturity beyond it.

This contract consolidates every distributed-concurrency assumption
previously scattered across R0.1C.1 (MPMC mailbox), R0.1C.2 (SMP
ownership), R0.1D (TLB shootdown), C2 (priority inheritance), and the
Phase-19/20 lifecycle fixes (F-20-1..F-20-10, NF-C1-1, REV-xx). Those
documents stay authoritative for their own protocols; §3/§4 here are
the single normative lock-order and protocol-inventory source.

## 1. Synchronization-surface inventory

### 1.1 Static mutexes (production)

| Lock | Site | Protects | Acquired in |
|---|---|---|---|
| `CAP_SPACE` | `cap/space.rs:320` | The whole capability registry: CNode/Endpoint/Notification/TCB/Vm/Vcpu/GuestMemory/DmaDomain/Frame/Untyped tables, their generation counters, orphan cursor. The outermost production lock. | syscall dispatch arms, free-fn wrappers (`lookup_cap`, `cap_still_live`, `with_*_mut`, `destroy_cspace*`), reclaim drain/sweep holds, fastpath `try_lock` |
| `CDT` | `cap/cdt.rs:17` | Capability derivation tree (edge validity, derive/create_root/revoke). Leaf: never acquires anything. | only under `CAP_SPACE` (or `CAP_SPACE`+`THREADS[peer]`), plus host tests |
| `CNODE_POOL` | `cap/cnode.rs:30` | CNode backing-slot pool. Leaf. | under `CAP_SPACE` (`retype_into_slot`), under held `CDT` (cnode scans — E60), under `CAP_SPACE`+`THREADS` (IPC deposit — E61), and `without_interrupts` regions in `cnode.rs` |
| `PENDING_RECLAIM` | `cap/space.rs:391` | Deferred DMA-domain reclaim queue (`Vec<(ObjectHandle, PinReason)>`, cap `MAX_DMA_DOMAINS`). | drain top (pop loop), enqueue/dedup, purge; also under `CAP_SPACE` (`orphan_sweep` enqueue) |
| `CLAIMED_RECLAIM` | `cap/space.rs:490` | In-flight claimed-drain set. Leaf. | under `PENDING_RECLAIM` (`enqueue_pending_reclaim:476`) and under `CAP_SPACE` (claim/complete) |
| `PMM` | `mm/pmm.rs:51` | Buddy allocator free-lists + reservation table. Near-leaf (only logging inside). | everywhere allocation happens: under `CAP_SPACE`, `PAGE_TABLE_EDIT_LOCK`, `VMM`, `SMOKE_MANAGER`, `BSP_HOST`, `IOMMU_SMOKE_TOPOLOGY`, and bare (free fns, init) |
| `VMM` | `mm/vmm.rs:165` | The kernel's own `PageTableManager` (kernel PML4 / direct map). NOT used by per-process `new_for_process` instances, which are local values. | `mm::init`, `map_mmio_region`, `map_hpet_mmio_pages`, `vmm::self_test`, `r01d` smokes, `iommu/amd_vi::map` |
| `PAGE_TABLE_EDIT_LOCK` | `mm/vmm.rs:217` | Serializes every PTE edit (map/unmap/protect) against every other edit and against `destroy_vspace`; held across the edit+shootdown pair (F-20-3). | `map_page`, `unmap_page`, `map_page_no_flush`, `retry_vspace_shootdown`, `destroy_vspace` (under `CAP_SPACE`) |
| `CREATED_VSPACES` | `mm/vmm.rs:997` | `VSpaceRecord[128]` registry: root, owner cspace, live `affinity` CpuMask (R0.1D target selection, destroy guard). | `register_created_vspace`, `caller_can_use_vspace`, `vspace_registration_state`, `destroy_vspace` (under CAP_SPACE+EDIT); `update_vspace_affinity` via `try_lock` only |
| `DESTROYED_VSPACES` | `mm/vmm.rs:1031` | Tombstone ring (C2-N1 destroyed-vs-never-registered tri-state). Leaf. | `note_vspace_destroyed`, `clear_vspace_tombstone` — always under `CREATED_VSPACES`; `vspace_registration_state` (sequential) |
| `TLB_COORDINATOR` | `mm/tlb.rs:95` | `Mutex<()>` serializing shootdown initiators (one in-flight request). Leaf + release-before-wait exception, §4.1. | `flush_vspace_invalidations_batched` — under caller-held `PAGE_TABLE_EDIT_LOCK` (and transitively `VMM`/`CAP_SPACE`) |
| `CORE_QUEUES[4]` | `sched/scheduler.rs:164` | Per-CPU `CoreQueue`: ready queues, `current`, `idle_idx`, `local_ticks`, `timer_queue` (BinaryHeap), `last_programmed_delay`, `fpu_owner`. | scheduler ops (dispatch, IRQ/IPI handlers, fastpath try, drain paths) — see §3.5 for IF discipline |
| `THREADS[256]` | `sched/scheduler.rs:188` | Per-slot `Option<ThreadEntry>` (TCB + switch/sched context). Slots 0-3 = per-CPU idle. | under `CORE_QUEUES[x]`, under `CAP_SPACE` (deposit/delete), standalone (`with_tcb_mut`, `alloc_slot`, `delete_thread`, `mark_inactive_threads_stale`), try-only in fastpath/steal/fault-diagnostic paths |
| `PENDING_EXIT_VSPACES` | `sched/scheduler.rs:3394` | `(thread_idx, vspace)` records for the post-switch reaper (A3). Leaf, standalone acquisitions only. | `record_pending_exit`, `release_pending_exit`, `reap_exited_thread` |
| `A3_EXIT_BASELINE` | `sched/scheduler.rs:3425` | `#[cfg(feature="bringup-self-tests")]` conservation baseline. | boot-time feature block only (`main.rs:1017`) |
| `BOUND_INTERRUPTS` | `syscall/abi.rs:269` | `[Option<BoundInterrupt>;16]` IRQ→notification binding table. Leaf. | `SYS_INTERRUPT_BIND` dispatch; `trigger_hardware_interrupt` (IRQ ctx, scoped) |
| `VIRTIO_DEVICES` | `virtio/handoff.rs:93` | `[Option<VirtioDeviceEntry>]` handoff registry (active flag + authority). | dispatch arms `SYS_VIRTIO_*`/`SYS_DMA_*`, `CAP_SPACE`-nested bind paths, feature probe |
| `VM_AUTHORITIES` | `vm.rs:1107` | `[Option<VmAuthority>]` VM capability→authority table. Leaf-ward: acquired under `CAP_SPACE` (`vm_create`) and standalone in `vm.rs` helpers. | `SYS_VM_CREATE` dispatch, authority helpers |
| `SMOKE_MANAGER` | `iommu/mod.rs:162` | `IommuManager` (IOMMU discovery/domain/translation state). | `iommu::{smoke,program,attach_and_program_device,revoke_domain_mappings}`, dispatch DMA arms, feature probe — all feature-gated `iommu-program` |
| `PHASE2_BROKER` | `platform/wiring.rs:328` | `spin::Mutex<Option<DeviceBroker>>` — platform broker device registry. | under `CAP_SPACE` (`dma_domain_attach_device`/`detach`, `space.rs:2804,2965`); `wiring.rs:340` init |
| `SERIAL` | `serial.rs:29` | COM1 port. Terminal sink — see rule L-1. | logging macros (`serial_print*`, `kprint*`) anywhere, incl. under other locks |
| `CONSOLE` | `framebuffer.rs:18` | `Option<FramebufferConsole>`. Terminal sink; `fb_print*` additionally cli/sti around the hold. | `fb_print*`/`kprint*` macros, `enable_direct_map` under `VMM` (mm/mod.rs:182) |
| `BSP_HOST` | `arch/x86_64/vmx.rs:330` | `VmxHost` — BSP VMX state (VMXON region, active guest, exit stats). | VMX init/launch/vmexit-loop paths (BSP-only contexts) |
| `BSP_SVM` | `arch/x86_64/svm.rs:233` | `SvmHost` — BSP SVM state mirror. | SVM init/smoke paths |
| `R02BI1_FROZEN_TOPOLOGY` | `arch/x86_64/smp.rs:392` | `Option<FrozenCpuTopology>` published once at AP bring-up. Leaf. | `smp.rs:396` (boot) |
| `IOMMU_SMOKE_TOPOLOGY` | `main.rs:51` | `PciTopology` for the phase-11a probe. | `run_phase11a_probe` — feature-gated boot probe only |
| `B1_TEST_DEVICE_TREE` | `cap/space.rs:54` | test/device-tree fixture table. | under `CAP_SPACE` (`dma_domain_attach_device`) |

### 1.2 Per-object mutex

| Lock | Site | Protects |
|---|---|---|
| `Vcpu.latch` | `vm.rs:502` (field) | per-vCPU run-state latch (`run_state`, `dying`). Only ever under `CAP_SPACE` (the registry owns the `Vcpu` objects) — explicitly commented `CAP_SPACE → vCPU latch` at `cap/space.rs:3348`. Leaf. |

### 1.3 Lock-free queues (no mutex)

| Queue | Site | Contract |
|---|---|---|
| `PUSH_MAILBOXES[4]` | `sched/scheduler.rs:172` | `heapless::mpmc::Q8<MigrationMessage>` — target-CPU delivery mailbox; unique TCB identity per message (R0.1C.1). |
| `PULL_REQUESTS[4]` | `sched/scheduler.rs:180` | `heapless::mpmc::Q8<usize>` — thief→victim CPU-ID pull requests (work stealing). |

MPMC push/pop carry no mutex edges; ownership transfer is enforced by
the `THREADS`/`CORE_QUEUES` locks around publish/deliver (R0.1C.2).

### 1.4 Atomics (non-blocking; no lock-order participation)

- **TLB shootdown protocol** (`mm/tlb.rs`): `ACTIVE_VSPACES[8]`,
  `PENDING_VSPACES[8]`, `ONLINE_TLB_CPUS`, `NEXT_SHOOTDOWN_ID`,
  `REQUEST_ID`, `REQUEST_VSPACE`, `REQUEST_GENERATION`,
  `REQUEST_VIRTUAL_ADDRESS`, `REQUEST_PAGE_COUNT`, `REQUEST_INITIATOR`,
  `REQUEST_TARGET_MASK`, `REQUEST_OPERATION`, `ACKNOWLEDGED_MASK`,
  `ACK_FOR_ID`, `REQUEST_STATE`, `R01E_TLB_HANDLER_STAGE[8]`,
  `TLB_TEST_FORCE_TIMEOUT`, plus `R01D_TEST_*`/`R01D_CONCURRENT_*`
  fixture atomics.
- **Scheduler** (`sched/`): `SCHEDULER_ACTIVE`, `CONTEXT_SWITCHES`,
  `MIGRATION_EPOCH`, `NEXT_TID`, `NEXT_GENERATION`, `R01E_*` trace
  atomics, `R01C1_REMOTE_*`/`R01C2_*` diagnostics, alloc-storm fixture
  atomics (`STORM_*`, `CLAIMS`).
- **Reclaim/orphan** (`cap/space.rs`): `DRAINING` (AtomicBool drain
  gate), `ORPHAN_STATE` (bit0 = pending-work flag, high bits = sweep
  epoch), `TEST_ORPHAN_MIDREV`/`TEST_RECLAIM_PASS_ERR`/
  `TEST_FREE_HELPER_FAIL` (test-only).
- **Topology/boot** (`arch/x86_64/smp.rs`): `AP_BOOT_READY`,
  `BOOTSTRAP_DEADLINE_CLOCK_SELECTED`, `R02A1_{SEQUENCE,SELECTED_MASK,
  STARTED_MASK,READY_MASK,ONLINE_MASK,APIC_IDS[4],STAGES[4]}`,
  `LAPIC_TICKS_10MS`.
- **Timer** (`arch/x86_64/timer.rs:23`): `TICKS`.
- **VMX/SVM diagnostics**: `SAVED_KERNEL_GS_BASE`, `SMOKE_*`,
  `LINUX_*` (all feature-gated observation).
- **ID generators**: `NEXT_OBJECT_ID`, `NEXT_MEMORY_DOMAIN_ID` (×2),
  `NEXT_NEGOTIATION_ID`, `NEXT_DEVICE_ID`, `NEXT_SHOOTDOWN_ID` —
  monotonic `fetch_add`, Relaxed.
- **Prereq/lifecycle flags**: `DIRECT_MAP_READY`, HPET/PMTimer
  `PREREQ_STATE`, `virtio` latch flags, `ARMED_POINT` (ipc test),
  `SEQUENCE` (r01b3 trace).

Memory-ordering rules for protocol atomics are in §4 and in the R0.1C/R0.1D
contracts (publish = Release; observe = Acquire; ACK accumulate = AcqRel).

### 1.5 Unsafe `static mut` (no lock; owner-discipline)

`CPU_LOCAL[4]` (per-CPU syscall/switch scratch — owner CPU only),
`LAST_SWITCHED_OUT[4]` (per-CPU, written under that CPU's queue lock /
cleared on resume), `KERNEL_STACKS[256]`, `CORE_GDT`, `CORE_TSS`,
`CORE_IST_STACKS`, `CORE_KERNEL_STACKS` (per-CPU, init-published),
`IDT`, `BOOT_INFO` (init-once), `TELEMETRY_PHYS_FRAME` (init-once),
`PRE_IF_HPET_CANDIDATE` / `PRE_IF_PM_TIMER_WATCHDOG` (pre-IF1 boot
windows), `VMX_RETURN_RSP` (VMX entry scratch). None participate in the
lock order; each is either per-CPU-owner or write-once-then-read.

### 1.6 Once

`PHASE2_STATE` (`platform/wiring.rs:324`) — `spin::Once` one-shot
platform wiring state.

## 2. Lock-acquisition context classes

Every acquisition site is classified by execution context, because
context determines which other contexts can contend:

| Class | Definition | Members |
|---|---|---|
| **DISPATCH** | syscall dispatch + fastpath, IF=0 by `IA32_FMASK = 0x200` (`syscall.rs:46`) | all `SYS_*` arms, `try_fastpath_lookup` |
| **IRQ** | hardware IRQ 32–47 / IPI 250–252 handlers, IF=0 by interrupt gate | `timer_tick` (try-only), `yield_now` (IPI 250), `handle_pull_task_ipi` (IPI 252), `handle_tlb_shootdown_ipi` (IPI 251, atomics only), `trigger_hardware_interrupt` (IRQ 33-47) |
| **KCTX** | kernel-context code running outside dispatch/IRQ — post-switch continuations (`reap_exited_thread`, `clear_last_switched_out`), AP init (`init_ap_idle`), boot init | IF=1 possible → these may NOT hold an IRQ-taken lock while preemptible (see R-6) |
| **BOOT** | BSP-only init before `sched::scheduler::start()`; APs parked in idle loops, IRQs on | `mm::init`, `cap::init`, `run_bringup_self_tests`, `run_phase11a_probe`, spawn-time `A3_EXIT_BASELINE` block |
| **TEST** | `#[cfg(test)]` host-harness or `bringup-self-tests`/`r01*` feature code | `cap/mod.rs`, `sched/mod.rs` tests, `test_dma_window_validation`, `r01d_*` smokes |

**R-6 (IRQ-taken-lock rule).** IRQ/IPI handlers acquire —
`BOUND_INTERRUPTS` (scoped), `CAP_SPACE` (`with_notification_mut`),
`THREADS` (`with_tcb_mut`, `unblock_thread`), `CORE_QUEUES`
(`unblock_thread`, `yield_now`, `handle_pull_task_ipi`), `SERIAL`
(EOI/log paths). Therefore any thread-mode hold of one of those locks
with IF=1 is a potential same-CPU deadlock (handler spins on the held
lock while the holder is preempted). The ratified mitigation is:
(a) dispatch runs IF=0 (FMASK); (b) `yield_now`/`block_current`/
`block_current`-family paths cli-guard their `CORE_QUEUES` hold
(`scheduler.rs:2167,2181,2550,3269,3308`); (c) `timer_tick` uses
`try_lock` + re-arm (`scheduler.rs:2030`); (d) steal-scan inside the
PULL_TASK handler uses `THREADS[i].try_lock` (`scheduler.rs:3756`);
(e) page-fault diagnostics use `try_lock` only (`scheduler.rs:353`).

**Residual risk, recorded not asserted:** the rule currently relies on
every *other* blocking acquisition of an IRQ-taken lock running either
IF=0 or in a context where the contending interrupt cannot fire. The
post-switch reaper (`reap_exited_thread`, `scheduler.rs:3439`) runs in
the resumed context and takes `PENDING_EXIT_VSPACES`, then
`destroy_vspace`/`delete_thread` (→ `CAP_SPACE`, `EDIT`, `PMM`,
`THREADS`, `CORE_QUEUES`) — if that context runs IF=1 while a
notification-bound IRQ is live, the IRQ-side `CAP_SPACE` acquisition
could spin on the reaper's hold. Step 21.2 evidence covers the ordering
law; the IF-window question is carried as row L-IRQ-1 in §6 (class (d)
— requires real IRQ injection under KVM to falsify).

## 3. Ratified partial lock order

Convention: `A → B` = "B is acquired while A is held". Blocking unless
marked `try`. Feature-gated or test-only edges are tagged; they count
for order-consistency but do not run in production builds.

### 3.1 The order (outermost → leafward)

```
CAP_SPACE                                        (outermost production lock)
 ├─ CDT                        (leaf)
 ├─ CNODE_POOL                 (innermost leaf; also under CDT holds — cnode
 │                              scans, and bare under cli in cnode.rs)
 ├─ PENDING_RECLAIM → CLAIMED_RECLAIM   (claim/drain pair)
 ├─ CLAIMED_RECLAIM            (leaf, under CAP_SPACE claim/complete)
 ├─ VIRTIO_DEVICES → { CORE_QUEUES, THREADS, SMOKE_MANAGER }
 ├─ VM_AUTHORITIES             (leaf)
 ├─ PHASE2_BROKER              (leaf)
 ├─ B1_TEST_DEVICE_TREE        (test fixture, leaf)
 ├─ vcpu.latch                 (per-object leaf)
 ├─ PAGE_TABLE_EDIT_LOCK → { CREATED_VSPACES → DESTROYED_VSPACES,
 │                           PMM, TLB_COORDINATOR, THREADS }
 ├─ PMM                        (leaf; logging only)
 ├─ THREADS[i]                 (see T-rules below)
 ├─ CORE_QUEUES[x] → THREADS[i]
 ├─ TLB_COORDINATOR            (leaf; release-before-THREADS, §4.1)
 └─ SERIAL                     (sink)

IOMMU_SMOKE_TOPOLOGY → {SMOKE_MANAGER, VMM, VIRTIO_DEVICES, PMM, SERIAL}   [feature]
SMOKE_MANAGER → {VMM, PMM, SERIAL}                                       [feature]
VMM → {PAGE_TABLE_EDIT_LOCK, PMM, THREADS, TLB_COORDINATOR, CONSOLE, SERIAL}
CORE_QUEUES[x] → {THREADS[i], SERIAL};  CORE_QUEUES → CREATED_VSPACES is try-only
THREADS[i] → {CDT (under CAP_SPACE), CNODE_POOL (under CAP_SPACE+THREADS),
              CORE_QUEUES (init only / try), CAP_SPACE (try only)}
CDT → CNODE_POOL               (cnode get/remove under the CDT guard)
PMM → {SERIAL, CONSOLE}              (leaf logging)
BSP_HOST / BSP_SVM → {PMM, SERIAL}   (VMX/SVM init+run paths)
BOUND_INTERRUPTS → SERIAL            (leaf logging)
Sinks: SERIAL, CONSOLE, DESTROYED_VSPACES, CLAIMED_RECLAIM, CNODE_POOL,
TLB_COORDINATOR, PENDING_EXIT_VSPACES, VM_AUTHORITIES,
PHASE2_BROKER, B1_TEST_DEVICE_TREE, vcpu.latch, R02BI1_FROZEN_TOPOLOGY
(CDT is a sink only w.r.t. CNODE_POOL/SERIAL — E60/E56)
```

### 3.2 Verified edge table — complete within the audited host+TCG surface; production-path completeness remains KVM-gated under I.3B

`mode`: B = blocking `lock()`, T = `try_lock`, C = transitive via callee
locking inside the hold. `ctx`: production context classes from §2.

| # | Edge (held → acquired) | Representative sites (all verified) | Mode | Ctx |
|---|---|---|---|---|
| E1 | `CAP_SPACE → CDT` | `cap_edge_valid` space.rs:964; `cap_usable` 981→1737/1905/1991/2009; `derive` paths 877/888/3467/3641/4840; `destroy_cspace` 5831/5866; `lookup_cap` 4283→4286; fastpath `lookup_slot_cap_gated` syscall.rs:318,593; `deposit_ipc_caps_transactional` space.rs:3798 | B | DISPATCH/IRQ |
| E2 | `CAP_SPACE → THREADS[i]` | `ipc_deposit_and_commit` space.rs:3771 (NF-C1-1); `drain_pending_reclaim`→`orphan_sweep`/`free_*` 676; `revoke_cap_in_slot` 4431; `destroy_cspace{,_handle}` 5753/5764; fastpath `THREADS[receiver]`/`[reply]` try at syscall.rs:346,405,518,622,702,712,818 | B (+T in fastpath) | DISPATCH/IRQ |
| E3 | `CAP_SPACE → CORE_QUEUES[x]` | `orphan_sweep`→`free_orphan`→`delete_thread` (space.rs:676→5556); `revoke_cap_in_slot` 4431; `destroy_cspace*` 5753/5764 | B (transitive) | DISPATCH |
| E4 | `CAP_SPACE → PAGE_TABLE_EDIT_LOCK` | `destroy_vspace` vmm.rs:1157-1158 (F-20-3); `orphan_sweep`/`revoke`/`destroy_cspace` → vspace teardown | B | DISPATCH |
| E5 | `CAP_SPACE → PMM` | `destroy_vspace` vmm.rs:1246-1259; bootstrap untypeds space.rs:1274/1297/1315; untyped free 5201; `orphan_sweep`/`revoke`/`destroy_cspace` frees; `dispatch` `vcpu_create` 4504 | B | DISPATCH/BOOT |
| E6 | `CAP_SPACE → CREATED_VSPACES` | `destroy_vspace` vmm.rs:1162/1166/1270; orphan/revoke/destroy teardown | B | DISPATCH |
| E7 | `CAP_SPACE → DESTROYED_VSPACES` | `destroy_vspace` via `note_vspace_destroyed` vmm.rs:1278; teardown paths | B | DISPATCH |
| E8 | `CAP_SPACE → TLB_COORDINATOR` | teardown→unmap→`flush_vspace_invalidations_batched` (orphan 676, revoke 4431, destroy_cspace 5753/5764; `delete_thread` stack-unmap path) | B (transitive) | DISPATCH |
| E9 | `CAP_SPACE → PENDING_RECLAIM` | `enqueue_pending_reclaim` inside `orphan_sweep` 672, `complete_drain_entry` 655 | B | DISPATCH |
| E10 | `CAP_SPACE → CLAIMED_RECLAIM` | `claim_drain_entry` 637, `complete_drain_entry` 655, `orphan_sweep` 676, revoke/destroy teardown 4431/5753/5764 | B | DISPATCH |
| E11 | `CAP_SPACE → CNODE_POOL` | `retype_into_slot` space.rs:4358 | B | DISPATCH |
| E12 | `CAP_SPACE → VIRTIO_DEVICES` | `bind_virtio_to_cnode_slot` dispatch:4414; `dma_domain_attach_device`/`detach` 4796/4810 | B | DISPATCH |
| E13 | `CAP_SPACE → VM_AUTHORITIES` | `vm_create` dispatch:4473 | B | DISPATCH |
| E14 | `CAP_SPACE → PHASE2_BROKER` | `dma_domain_attach_device`/`detach_device` space.rs:2804/2965 via dispatch:4796/4810 | B | DISPATCH |
| E15 | `CAP_SPACE → B1_TEST_DEVICE_TREE` | `dma_domain_attach_device` dispatch:4796 | B | DISPATCH (fixture static) |
| E16 | `CAP_SPACE → vcpu.latch` | `cap/space.rs` 2242/3350/4936/5458/5472/5939/6002/6041/6091 | B | DISPATCH |
| E17 | `CAP_SPACE → SERIAL` | logging inside holds (dispatch arms, self-test) | B (sink) | all |
| E18 | `CORE_QUEUES[x] → THREADS[i]` | 49 sites: `timer_tick`/`drain_expired_timer_events`/`timer_tick_inner`/`schedule_next_timer` (2036-2041), `yield_now`→`reschedule_current_inner` 2171, `block_current` 2188, `unblock_thread` 2380, `rollback_timed_out_migration` 1136/1151, `create_user_thread` 1641, `handle_pull_task_ipi` steal scan (try) 3756, delete/migrate/affinity paths, fastpath `q.current`/`pick_next` under `q` | B (+T in steal/diag) | DISPATCH/IRQ/KCTX |
| E19 | `CORE_QUEUES[x] → CREATED_VSPACES` | `update_vspace_affinity` via fastpath syscall.rs:473/678 | **T only** | DISPATCH |
| E20 | `CORE_QUEUES[x] → SERIAL` | `create_user_thread` 1643/1656 logging | B (sink) | DISPATCH |
| E21 | `THREADS[i] → CAP_SPACE` | `try_fastpath_lookup` syscall.rs:314,585 | **T only** | DISPATCH |
| E22 | `THREADS[i] → CDT` | fastpath `lookup_slot_cap_gated` 318/593 (under try-held CAP_SPACE); `ipc_deposit_and_commit` `peer_slot`→`deposit_ipc_caps_transactional`→CDT (space.rs:3771→3798) | B | DISPATCH |
| E23 | `THREADS[i] → CORE_QUEUES[x]` | `init_ap_idle` scheduler.rs:1586→1593 (bounded, §3.3-X2); fastpath try 385/631/746 | B (init) / T (fastpath) | KCTX/DISPATCH |
| E24 | `THREADS[i] → CREATED_VSPACES` | `update_vspace_affinity` under fastpath-held `THREADS[current]` | **T only** | DISPATCH |
| E25 | `THREADS[i] → PMM` | `Tcb::new` under held slot lock — host tests only (`sched/mod.rs` 130/191/282/418). Production `alloc_slot` uses `reserved_placeholder` — `Some(None)` cache-color ⇒ **no PMM touch** (tcb.rs:373-458) | B | TEST only |
| E26 | `PAGE_TABLE_EDIT_LOCK → PMM` | `map_page`→`map_page_no_flush` vmm.rs:492; `destroy_vspace` frees 1246/1249/1252/1255/1259 | B | DISPATCH/BOOT |
| E27 | `PAGE_TABLE_EDIT_LOCK → CREATED_VSPACES` | `destroy_vspace` vmm.rs:1162/1166/1270 | B | DISPATCH |
| E28 | `PAGE_TABLE_EDIT_LOCK → DESTROYED_VSPACES` | `destroy_vspace` via `note_vspace_destroyed` 1278 | B | DISPATCH |
| E29 | `PAGE_TABLE_EDIT_LOCK → TLB_COORDINATOR` | `map_page` 500 / `retry_vspace_shootdown` 528 / `unmap_page` 583 → `flush_vspace_invalidations_batched` | B | DISPATCH/KCTX |
| E30 | `PAGE_TABLE_EDIT_LOCK → THREADS` | same three sites → `mark_inactive_threads_stale` tlb.rs:501-510 (post-release, §4.1) | B (transitive) | DISPATCH/KCTX |
| E31 | `PAGE_TABLE_EDIT_LOCK → SERIAL` | `map_page` logging vmm.rs:509 | B (sink) | all |
| E32 | `PENDING_RECLAIM → CLAIMED_RECLAIM` | `enqueue_pending_reclaim` dedup check space.rs:476 | B | DISPATCH |
| E33 | `CREATED_VSPACES → DESTROYED_VSPACES` | `note_vspace_destroyed` vmm.rs:1278 (under destroy's registry hold); `clear_vspace_tombstone` via `register_created_vspace` helpers.rs:195 | B | DISPATCH |
| E34 | `CREATED_VSPACES → SERIAL` | `register_created_vspace` full-registry log helpers.rs:199 | B (sink) | DISPATCH |
| E35 | `VMM → PAGE_TABLE_EDIT_LOCK` | `init` mm/mod.rs:149; `r01d_*` smokes tlb.rs:649-751; `vmm::self_test` 898-976; `amd_vi::map` 472 | B | BOOT/feature |
| E36 | `VMM → PMM` | `init` (setup_direct_map/map_page_no_flush) mm/mod.rs:118-149; `map_mmio_region` vmm.rs:206; `map_hpet_mmio_pages` mm/mod.rs:243; smokes; `amd_vi::map` | B | BOOT/feature |
| E37 | `VMM → THREADS` | via map/unmap→shootdown→`mark_inactive_threads_stale` (same call sites as E35) | B (transitive) | BOOT/feature |
| E38 | `VMM → TLB_COORDINATOR` | same | B (transitive) | BOOT/feature |
| E39 | `VMM → CONSOLE` | `enable_direct_map` mm/mod.rs:182 | B (sink) | BOOT |
| E40 | `VMM → SERIAL` | init/smoke logging | B (sink) | BOOT/feature |
| E41 | `SMOKE_MANAGER → VMM` | `iommu::{smoke,program,attach_and_program_device,revoke_domain_mappings}` iommu/mod.rs:765/787/884/978/979 | B | feature |
| E42 | `SMOKE_MANAGER → PMM` | `discover_into`, `create_blocked_domain`, `set_blocked_domain`, `flush_iotlb`, `unmap_iova`, selftest — iommu/mod.rs:747-979 | B | feature |
| E43 | `SMOKE_MANAGER → SERIAL` | iommu logging | B (sink) | feature |
| E44 | `IOMMU_SMOKE_TOPOLOGY → {VMM, PMM, SMOKE_MANAGER, VIRTIO_DEVICES, SERIAL}` | `run_phase11a_probe` main.rs:202-234 | B | feature BOOT probe |
| E45 | `VIRTIO_DEVICES → CORE_QUEUES` | `SYS_VIRTIO_DMA_MAP` `current_vspace_root`→`current_thread_idx` dispatch:4335→scheduler.rs:2422 | B | DISPATCH |
| E46 | `VIRTIO_DEVICES → THREADS` | same site → `with_tcb_mut` (scheduler.rs:1706) | B (transitive) | DISPATCH |
| E47 | `VIRTIO_DEVICES → SMOKE_MANAGER` | `SYS_VIRTIO_DMA_UNMAP` → `iommu::{unmap_domain_iova,flush_domain_iotlb}` dispatch:4383/4388 | B | DISPATCH+feature |
| E48 | `VIRTIO_DEVICES → SERIAL` | dispatch logging | B (sink) | DISPATCH |
| E49 | `BOUND_INTERRUPTS → SERIAL` | dispatch logging under bind registry | B (sink) | DISPATCH |
| E50 | `BSP_HOST → PMM` | `VmxRegion::new`, `Vmcs::new`, `GuestPage::new_smoke_code`, `Ept::new`, `map_4k`, `build_prepared_linux_guest` — vmx.rs:2470-2641 | B | BOOT/VMX ctx |
| E51 | `BSP_HOST → SERIAL` | vmx logging | B (sink) | VMX ctx |
| E52 | `BSP_SVM → PMM` | `ensure_hsave`/`ensure_vmcb` svm.rs:1492/1497 | B | BOOT/SVM ctx |
| E53 | `BSP_SVM → SERIAL` | svm logging | B (sink) | SVM ctx |
| E54 | `PMM → SERIAL` | `init` mm/mod.rs:103-106; `pmm::self_test` 956-992; `dispatch` 1635/4052 | B (sink) | BOOT/DISPATCH |
| E55 | `PMM → CONSOLE` | `kprintln` mm/mod.rs:106 | B (sink) | BOOT |
| E56 | `CDT → SERIAL` | `cap/mod.rs:140` test | B (sink) | TEST |
| E57 | `A3_EXIT_BASELINE → {PMM, CAP_SPACE}` and `PMM → CAP_SPACE` | one statement `*A3_EXIT_BASELINE.lock() = Some((PMM.lock().free_frames(), registry_counts()))` main.rs:1017 — `#[cfg(feature="bringup-self-tests")]`, spawn-time, pre-scheduler-start | B | feature BOOT |
| E58 | `PMM → {PAGE_TABLE_EDIT_LOCK, THREADS, TLB_COORDINATOR}` | `test_dma_window_validation` cleanup `vmm.unmap_page` under `PMM.lock()` syscall/mod.rs:5053 — `bringup-self-tests`, runs at main.rs:971 with APs parked-idle, pre-`scheduler::start()` | B | feature BOOT |
| E59 | `R02BI1_FROZEN_TOPOLOGY` — leaf | smp.rs:396 | B | BOOT |
| E60 | `CDT → CNODE_POOL` | `object_referenced{,_valid}` cnode scan space.rs:5848/5883 (`cnode.get` under the CDT guard); `revoke_cap_in_slot` scan 3497-3538 (`cnode.get`/`remove` under `cdt` 3484-3539); `destroy_cspace` teardown scans | B | DISPATCH |
| E61 | `THREADS[i] → CNODE_POOL` | `ipc_deposit_and_commit` receiver `cnode_mut`/`insert` space.rs:3729-3738 (under CAP_SPACE+THREADS[peer]) | B (transitive) | DISPATCH |

**Deliberately absent (non-edges, verified):**
- `THREADS[i] → PAGE_TABLE_EDIT_LOCK` / `→ TLB_COORDINATOR` / `→ VMM`:
  `delete_thread` drops `THREADS` and `CORE_QUEUES` *before* the
  VSpace stack unmap/shootdown (scheduler.rs `delete_thread`, F-20-3
  cycle break). Violating this re-creates the AB-BA the fix removed.
- `CORE_QUEUES → CAP_SPACE`: `timer_tick` collects `ipc_timeouts`
  under the queue lock and purges them *after* release
  (scheduler.rs:2026-2060, C1). Same law in `delete_thread`.
- `TLB_COORDINATOR → *`: the coordinator is released before the
  wait-loop and before `mark_inactive_threads_stale` (tlb.rs:391-398
  region) — it is a pure serializer, never a parent.
- `BOUND_INTERRUPTS → CAP_SPACE/THREADS`: the registry read is scoped
  (`syscall/mod.rs:5455-5462`); the notification delivery happens after
  the guard drops.
- `SERIAL/CONSOLE → *`: no lock is acquired while a logging macro's
  guard is live (the one scanner hit, `SERIAL → PMM` at svm.rs:2140,
  is a string literal `"Npt::new() ok"`, not a call — verified false).
- `PENDING_EXIT_VSPACES → *`, `CLAIMED_RECLAIM → *`,
  `DESTROYED_VSPACES → *`, `vcpu.latch → *`, `VM_AUTHORITIES → *`,
  `PHASE2_BROKER → *`, `R02BI1_FROZEN_TOPOLOGY → *`,
  `B1_TEST_DEVICE_TREE → *`: verified sinks.

### 3.3 Documented exceptions

- **X1 — Syscall fastpath try-order.** `try_fastpath_lookup`
  (syscall.rs:291-818) takes `THREADS[current]` **blocking**, then
  `try_lock` on `CAP_SPACE`, `THREADS[peer]`, `CORE_QUEUES[cpu]` —
  a reversed-direction acquisition made deadlock-free because every
  step after the first is try/fail-closed (`return 0` → slowpath).
  Its only *blocking* inner acquisitions are `CDT` (uncontended while
  CAP_SPACE is try-held: every CDT acquisition requires a CAP_SPACE
  hold, which is then exclusively the fastpath's) and
  `CREATED_VSPACES` (itself try). PI donation under
  `pi-inheritance` adds only `THREADS[head].try_lock`
  (C2-D3/D4: bounded staleness on contention).
- **X2 — `init_ap_idle` `THREADS[cpu]→CORE_QUEUES[cpu]`.** AP/BSP
  idle-init path (scheduler.rs:1586-1593). Bounded exception: the slot
  is `None`/placeholder and invisible to every scheduler protocol
  (queue scans only visit populated members) until the write
  completes; no `CORE_QUEUES`-holder can be waiting on `THREADS[cpu]`
  at that instant. New code must not acquire `CORE_QUEUES` while
  holding a populated `THREADS[i]` guard against the order E18.
- **X3 — TLB coordinator release-before-wait.** Inside
  `flush_vspace_invalidations_batched` the coordinator guard is
  dropped before the ACK wait and before `mark_inactive_threads_stale`
  — so `TLB_COORDINATOR → THREADS` is deliberately *not* an edge.
- **X4 — `delete_thread` lock release.** Scheduler locks are dropped
  before VSpace unmap/shootdown — `THREADS/CORE_QUEUES → EDIT/COORD`
  is deliberately *not* an edge (F-20-3).
- **X5 — `update_vspace_affinity` try.** `CREATED_VSPACES.try_lock()`
  only (vmm.rs:1095): a contended affinity update is skipped —
  bounded staleness, never a wait.
- **X6 — `vspace_registration_state` sequential read.** CREATED then
  DESTROYED in separate scopes (vmm.rs:1042-1053) — not a nested edge.
- **X7 — Feature/boot reverse edges.** E57/E58 run in
  `bringup-self-tests`-gated BOOT context (post-`boot_aps`, APs parked
  in idle loops, pre-`scheduler::start()`); they reverse the production
  direction on paper (`PMM → EDIT/CAP_SPACE`) but cannot contend —
  recorded so 21.3 does not flag them as violations and so no future
  code imitates them in production context.
- **X8 — `fb_print*` cli.** The console macro disables interrupts
  around `CONSOLE` (framebuffer.rs:304) — sink discipline preserved in
  IRQ-adjacent contexts.

### 3.4 Forbidden edges (instant violations)

1. Any blocking `X → CAP_SPACE` for X ∉ {none} — CAP_SPACE must be
   acquired with no production lock held (sole exceptions: X1 try,
   E57 feature-boot statement).
2. `THREADS → PAGE_TABLE_EDIT_LOCK / TLB_COORDINATOR / VMM`,
   `CORE_QUEUES → CAP_SPACE / PAGE_TABLE_EDIT_LOCK / TLB_COORDINATOR /
   VMM / PMM / CDT` (see non-edges list).
3. `TLB_COORDINATOR → anything` (violates X3).
4. `SERIAL → anything`, `CONSOLE → anything` (sink rule L-1: logging
   arguments must not take locks).
5. `CLAIMED_RECLAIM → PENDING_RECLAIM` (order is P→C only, E32);
   `DESTROYED_VSPACES → anything`.
6. `THREADS[i] → THREADS[j]` blocking (i≠j) outside X1's try forms —
   the only multi-slot holds today are X1 (try) and `unblock_thread`'s
   same-slot recheck loop.
7. Any new blocking edge from an IRQ-taken lock reachable at IF=1
   (violates R-6).
8. Holding `PAGE_TABLE_EDIT_LOCK` across a `CAP_SPACE` acquisition —
   the direction is fixed `CAP_SPACE → EDIT` (destroy_vspace comment,
   vmm.rs:1151-1156).

## 4. Cross-CPU protocols

### 4.1 TLB shootdown (R0.1D) — unchanged; registered here for order completeness

State machine `Idle → Preparing → Published → IpisSent →
WaitingForAcks → Completed`; failure → `TimedOut`|`Faulted`
(panic-on-reclaim). Coordinator mutex serializes initiators; request
fields Release-published before IPI 251; handler Acquire-reads, reloads
CR3, AcqRel-ACKs one bit; initiator Acquire-polls for exact mask +
`ACK_FOR_ID`. Handler takes **no** lock. `mark_inactive_threads_stale`
(tlb.rs:501) takes `THREADS[i]` *after* the coordinator release and is
what produces the legal `EDIT → THREADS` transitive edge E30.

### 4.2 Migration mailbox + PULL_TASK (R0.1C.1/.2)

`PUSH_MAILBOXES[target]` (Q8) carries unique `MigrationMessage`/TCB
identity; `PULL_REQUESTS[victim]` (Q8) carries thief CPU IDs. Source
migration takes source `CORE_QUEUES[src]` + `THREADS[idx]`; a full
destination mailbox rolls back the reservation. Delivery (target
context) takes `CORE_QUEUES[dst]` + `THREADS[idx]` to move
`InTransit → QueuedAtDestination → Runnable`. PULL_TASK IPI 252 →
`handle_pull_task_ipi`: `CORE_QUEUES[my]` blocking (IPI context,
IF=0 already) + `THREADS[i].try_lock` steal scan (F-20-1 revalidates
candidate under the guard). Timeout: `MIGRATION_EPOCH` +
`rollback_expired_migrations` after queue release.

**F-21-2-1 (defect found by the 21.2 TCG evidence run — RESOLVED in
21.4a, publish-after-save):** remote-ready publication preceded the
deferred context save. `reschedule_current_inner` published
`PUSH_MAILBOXES[dst]` + the preemption IPI while the outgoing thread's
register save was still pending — the save is deferred to `switch_to`
in `execute_switch` (AUD-055), so a destination CPU could `switch_to`
the migrated thread while `switch_ctx.rsp` still referenced the
pre-save stack: `ret` consumed whatever later execution wrote there.
Reproduced twice under TCG `-smp 4` by the r01c2 composed fixture
(first-ever full execution — init requires `r01c2-runtime`, which no
prior run enabled): race-dependent supervisor #PF (run 1
`RIP=0x600000002`, a live `message_id`; run 2 executing inside `.data`
in the `THREADS` region).

**Resolution (21.4a).** The decision *stages* the message:
`reschedule_current_inner` writes `CoreQueue.staged_migration` under
the source-queue lock instead of calling `enqueue_remote_ready`. The
publish (mailbox enqueue + IPI) runs in `clear_last_switched_out`,
strictly after the deferred `switch_to` save is durable — that hook is
the post-save point on every path (execute_switch tail for resumed
threads, entry trampolines for fresh threads, syscall fastpath), and it
fires only when the pending-save flag of the staged owner was actually
cleared (`switch_out_pending == Some(cpu)` → `save_completed`). The
publication itself is the release edge; the destination needs no
save-completion gate, and `pick_next_inner` is unchanged. Every revert
cancels the staged slot: `rollback_timed_out_migration` takes it under
the source-queue lock (sequence + tcb scoped), and the defensive
do_switch-None path in `reschedule_current_inner` cancels before
`rollback_remote_migration`. The mailbox failure at publish time rolls
back + restores source placement exactly as before. `set_affinity`
additionally rejects `is_migrating` threads before mutation so a staged
in-flight migration cannot be double-placed by the begin-failure
restore. No new lock-order edge: the staged slot lives inside the
existing `CORE_QUEUES` guard, and the publish path acquires it bare
(post-switch, no other scheduler lock held). Verified by r01c2 `-smp 4`
(both previously-missing markers present, no #PF) plus host model +
source-pin tests (`r21_4` module).

**F-21-4-1 (related defect found while verifying the 21.4a fixture —
RESOLVED in 21.4a):** idle threads (idx < `CORE_QUEUE_COUNT`) were
migratable. Every TCB defaults `affinity_mask = u64::MAX` (tcb.rs:455),
so the `PULL_TASK` steal scan could admit a queued idle thread —
`begin_remote_migration` had no idle check — and the destination would
accept + queue it. The home CPU's unconditional `idle_idx` fallback in
`pick_next_inner` could then re-pick the same slot, and
`do_switch_inner`'s `migrated` guard exempts `new_idx < 4` — two CPUs
could `switch_to` one saved `switch_ctx` and run on a single kernel
stack (double execution → race-dependent supervisor #PF). Surfaced in
the instrumented r01c2 log as a staged `tcb_id=0` message (the staged
slot correctly carried the anomalous decision; the anomaly was that the
decision was reachable at all). Resolution: `begin_remote_migration`
rejects `thread_idx < CORE_QUEUE_COUNT` — the single admission funnel
for steal, affinity, direct, and staged self-migration — so an idle can
never enter remote migration, and the `:1841` `assigned_cpu` reset plus
the begin-failure restore still heal any already-displaced idle back to
its home queue. Host regression: `r21_4::idle_threads_never_enter_remote_migration`.

### 4.3 Timer events

`CoreQueue.timer_queue` (BinaryHeap) lives inside `CORE_QUEUES[cpu]`.
`timer_tick` (vector 32): `try_lock` → `drain_expired_timer_events`
(wakes waiters, fills `ipc_timeouts`) → `timer_tick_inner` →
`schedule_next_timer`; on contention re-arms 10 µs. IPC-timeout purge
runs **after** the queue guard drops — `CAP_SPACE` is never taken under
`CORE_QUEUES` (comment scheduler.rs:2026-2060). `TICKS` is a plain
atomic. `schedule_next_timer` programs the LAPIC oneshot from
`timer_queue.peek()`.

### 4.4 Orphan epoch (`ORPHAN_STATE`)

`AtomicU64`: bit0 = work-pending flag, bits≥1 = sweep epoch.
`mark_orphan_work` sets pending (bumps epoch). `drain_pending_reclaim`
snapshots the epoch at revolution start and CAS-clears bit0 only if the
epoch is unchanged — a mid-revolution setter makes the CAS fail and the
pending bit survives for the next revolution (cap/space.rs:669-676).
`DRAINING` (AtomicBool swap-Acquire) is the single-drainer gate;
`DRAINING` holds across the whole drain call but is an atomic, not a
mutex.

### 4.5 Reclaim drain/claim (REV-03/07/08)

`enqueue_pending_reclaim` dedups against `PENDING_RECLAIM` then
`CLAIMED_RECLAIM` (E32: same-generation re-entry behind an in-flight
claim refused; different generation replaces stale). Drain: pop batch
(PENDING only) → per entry, **claim under `CAP_SPACE`**
(`claim_drain_entry`: generation-exact revalidate → move to
`CLAIMED_RECLAIM`) → **quiesce unlocked** (snapshot-only, non-blocking;
hardware re-point stays `iommu-program`-gated per G-19-1) →
**re-acquire `CAP_SPACE`** → `complete_drain_entry` (compare
pre/post lifecycle, write back or re-enqueue). `purge_pending_reclaim`
(owner teardown) scrubs both sets. Ranked frees run through
`orphan_sweep`/`free_orphan` under `CAP_SPACE` — the source of the deep
`CAP_SPACE → *` teardown edges E3-E10.

### 4.6 Exit reaper (`PENDING_EXIT_VSPACES`, A3)

`record_pending_exit` (dispatch, fail-closed when full) → the exiting
thread blocks itself permanently → `clear_last_switched_out` on the
*resumed* CPU runs `reap_exited_thread` with **no locks held** →
`destroy_vspace` (must be inactive on all CPUs per affinity; refuses →
record stays, retried on next switch-out) → `delete_thread`. Retry
discipline is the liveness argument; a non-active refusal is a bounded
leak, never a wedge.

### 4.7 AP bootstrap

`boot_aps` (inside `IntCtrl::init`, main.rs:938 → arch mod.rs:234)
serially INIT/SIPIs each AP through the R02A1 stage/mask atomics
(`STARTED/READY/ONLINE`), `AP_BOOT_READY`, frozen topology mutex,
bootstrap slots, and the I.3A deadline clock. `init_ap_idle` on each AP
does the X2 edge then parks in the idle loop. APs are online-but-parked
before `run_bringup_self_tests` (main.rs:971) and before
`sched::scheduler::start()`.

## 5. Lifecycle state machines

### 5.1 Thread (`ThreadState`, tcb.rs:14)

`Inactive` (reserved/placeholder — T1 `alloc_slot` protocol: slot
reserved by placeholder install under `THREADS[i]`, MUST be overwritten
or released by `*THREADS[i].lock() = None`) → `Ready` (enqueued on
`CORE_QUEUES[assigned_cpu]`) → `Running` (`q.current` + `active_on_cpu`)
→ `BlockedOnSend/Receive/Notification/Exception` | `Suspended` |
`Faulted` → `Ready` (unblock under CORE_QUEUES→THREADS) → terminal:
`Inactive` + slot `None` via `delete_thread`. Additional audited
transitions: `Suspended → Ready` (`resume_thread`, scheduler.rs:2678 —
re-enqueues on `assigned_cpu` under CORE_QUEUES→THREADS);
`Suspended` is entered from `Ready`/`BlockedOn*`/`Faulted`/`Running`
(`suspend_thread`, scheduler.rs:2617-2644). Fault-reply exits
(`fault_reply_thread`, gated on `Faulted|BlockedOnException` at
scheduler.rs:2998): action 0 parks `Faulted|BlockedOnException →
Inactive` (scheduler.rs:3011); actions 1–3 restart `Faulted|
BlockedOnException → Ready` (scheduler.rs:3017/3048/3097). Migration
adds `is_migrating` + `MigrationRequested → InTransit →
QueuedAtDestination` (R0.1C.2 states). `dying` + `switch_out_pending`
mark the reap path; `vcpu_run_active` (`ActiveVcpuGuard` atomic cell)
pins the slot during vCPU runs.

### 5.2 IPC wait/delivery

Sender: capability gate (`lookup_typed_cptr`) → endpoint queue under
`CAP_SPACE` → `BlockedOnSend` → partner arrival delivers → `Ready`.
Receiver symmetric (`BlockedOnReceive`). Delivery commits are atomic:
`ipc_deposit_and_commit` (NF-C1-1) = recheck `(generation,state,
ipc_timed_out)` → plan → `deposit_ipc_caps_transactional` (all-or-
nothing slots) → commit, all inside `CAP_SPACE`+`THREADS[peer]`.
Timeout: `ipc_deadline`/`ipc_timed_out`; the timer drain collects
timeouts under the queue lock and purges endpoint queues after release
(C1, §4.3) — a timed-out waiter can never receive a late delivery.
`reply_thread` links CALL/REPLY_RECV partners (fastpath + slowpath).

### 5.3 Migration

`Runnable(src)` → `MigrationRequested` (mailbox push) → `InTransit`
(source queue remove + TCB flag) → `QueuedAtDestination` (target
deliver) → `Runnable(dst)`. Rollback on full mailbox / expiry:
`rollback_timed_out_migration` requeues at source under
CORE_QUEUES→THREADS. `MIGRATION_EPOCH` bounds staleness. Steal (pull)
is the mirror: victim scan under `CORE_QUEUES[victim]` + `THREADS`
try-lock, F-20-1 revalidation in-hold.

### 5.4 VSpaceRegistration (tri-state, C2-N1)

`NeverRegistered → Registered` (`register_created_vspace`,
CREATED→DESTROYED tombstone clear) → `Destroyed`
(`note_vspace_destroyed` tombstone under CREATED). `vspace_registration_state`
fails closed: unproven lifecycle ⇒ not `Registered`. Destroy requires
`affinity == 0` everywhere + not the active CR3 + tombstone recheck
in-hold (E27/E28 under CAP_SPACE+EDIT).

### 5.5 Broker device

`PHASE2_STATE` (`Once`) → `PHASE2_BROKER` populated → device records
attach/detach via `dma_domain_{attach,detach}_device` under
`CAP_SPACE` (E14); authority checks via `VIRTIO_DEVICES[i].authority`
under E12. Device lifecycle ranks with the DmaDomain reclaim
lifecycle below.

### 5.6 Reclaim ranks

DmaDomain lifecycle: live → `PinReason::DomainNotEligible` (deferred
queue) → claimed (`CLAIMED_RECLAIM` + snapshot `pre_lifecycle`) →
quiesced (unlocked) → commit (`post_lifecycle` +
`containment_confirmed`) or `Quarantined`+`containment_confirmed=false`
(A-16-5 bounded leak) → freed. Re-authorized or stale-generation
entries drop at claim; `DomainNotEligible` re-enqueues; `SchedulerManaged`
is never cap-reclaim work.

## 6. Invariant evidence matrix (R-21-2)

Exactly one class per row: (a) host-model interleaving test,
(b) TCG `-smp` marker + verifier, (c) source-level proof argument,
(d) `VALIDATION-ENVIRONMENT-LIMITATION` + missing environment.
Step 21.2 implements the (a)/(b) rows marked ▶; the rest are assigned
now and stay unless 21.3 refutes.

| Row | Invariant | Class | Evidence |
|---|---|---|---|
| L-ORD-1 | The declared order is acyclic: every blocking edge in §3.2 respects the §3.1 direction | (a) | `r21_2::l_ord_1_*` — armed lock-edge monitor over real harness paths + reversed-order self-test (r21-2) |
| L-ORD-2 | `CAP_SPACE → THREADS[peer]` deposit/commit atomicity (NF-C1-1): no peer state change between recheck and commit | (a) | existing `test_ipc_*`/`r20_nf_c1_1` + `r21_2::xcpu_3_deposit_commit_vs_timeout_purge` |
| L-ORD-3 | `CAP_SPACE → EDIT → PMM` in `destroy_vspace`; destroy-vs-map serialization under EDIT | (a) + existing | `r21_2::l_ord_3_destroy_serializes_against_concurrent_map` + F-20-3 TCG evidence |
| L-ORD-4 | TLB coordinator release-before-THREADS; handler lock-free | (c) + existing (b) | source argument (§4.1) + r01d fixtures |
| L-ORD-5 | `CORE_QUEUES → THREADS` queue-before-TCB; steal scan uses THREADS try-only | (a) | `r21_2::l_ord_1_declared_order_holds_across_real_paths` + `xcpu_6_*` steal-scan model + `l_ord_6_source_gates` |
| L-ORD-6 | try-lock carve-outs (X1/X5, PI `try_lock` fallbacks) never block while holding | (a) | `r21_2::l_ord_6_*` — monitor + source gates pin the carve-outs |
| L-ORD-7 | `PENDING_RECLAIM → CLAIMED_RECLAIM` claim discipline; claimed entry never re-queued same-generation | (a) | `r21_2::l_ord_7_claim_discipline_and_drainer_exclusion` |
| L-ORD-8 | `CREATED_VSPACES → DESTROYED_VSPACES` tombstone order | (a) | `r21_2::l_ord_8_register_destroy_interleave_tri_state` |
| L-IRQ-1 | IRQ-taken locks never held at IF=1 by preemptible kernel code | (d) | needs real IRQ injection under KVM — I.3B HOLD; mitigation documented in R-6, reaper window named |
| XCPU-1 | Shootdown ACK completeness (exact mask + ID before reclaim) | (b) | r01d `-smp 4` runtime+timeout fixtures + `verify-r01d-log.ps1` PASS (r21-2 re-run) |
| XCPU-2 | Mailbox/PULL_TASK identity + rollback | (a)/(b) | r01c1 host MPMC tests + `r01c1-runtime-mpmc` `-smp 4` diagnostic PASS (r21-2); r01c2 composed fixture exposes F-21-2-1 — rollback untested at runtime |
| XCPU-3 | Timer drain vs IPC delivery commit: no deliver-after-timeout | (a) | `r21_2::xcpu_3_deposit_commit_vs_timeout_purge` |
| XCPU-4 | Orphan epoch CAS: mid-revolution setter survives (no lost wakeup) | (a) | `r21_2::xcpu_4_orphan_epoch_cas_never_loses_a_setter` |
| XCPU-5 | Reclaim drain: unlocked quiesce sees only the claimed snapshot; commit revalidates | (a) | `r21_2::l_ord_7_claim_discipline_and_drainer_exclusion` (shared drain interleave) |
| XCPU-6 | Steal-scan vs migration interplay: a candidate cannot be both stolen and mid-migration (F-20-1 revalidation) | (a) | `r21_2::xcpu_6_steal_scan_skips_migrating_or_locked_candidates` |
| XCPU-7 | Multi-AP real contention on the order as a whole | (d) | KVM multi-AP required — I.3B HOLD; TCG proves markers, not contention freedom |
| LIFE-1 | TCB ownership exclusivity (no dup queue/running/blocked) | (a)/(b) | SCHED-001/002 rows + r01c2 `-smp 4` fixture: wakeup/dup-wake/BSP↔AP3/contention markers PASS; fixture FAILS overall (F-21-2-1, timeout-rollback phase) |
| LIFE-2 | VSpaceRegistration tri-state fail-closed | (a) existing | r20_c2n1 host tests |
| LIFE-3 | Exit reaper retry = liveness (record survives refused destroy) | (a) | `r21_2::life_3_pending_exit_table_is_bounded_and_exact` |
| LIFE-4 | Broker/DmaDomain lifecycle ranks under drain | (a) | `r21_2::l_ord_7_*` drain/claim interleave over a real `DmaDomain` |
| PI-1 | PI donation depth ≤4, effective≠base, single head-waiter, try-fallback | (a)/(b) | `pi-inheritance` + `bringup-self-tests` `-smp 4` re-run PASS — all `[PI]` markers (r21-2); live multi-AP contention still (d) |

## 7. Non-goals

No claim of SMP maturity; no CPU-topology expansion beyond ≤4;
PCID/ASID/hotplug/NUMA out of scope (R0.1D limits). KVM-only questions
(real multi-AP contention, real IRQ timing, hardware quiesce) stay
classified (d) until I.3B unblocks. Carry-over bookkeeping from
PLAN-PHASE21 (G-19-1, G-19-2b, A-18-a/c, F-8) is unchanged.
