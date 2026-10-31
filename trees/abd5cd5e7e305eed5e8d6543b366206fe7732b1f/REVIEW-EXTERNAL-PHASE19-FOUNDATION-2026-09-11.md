# EXTERNAL POST-IMPLEMENTATION REVIEW — Phase 19 Foundation

**Date:** 2026-09-11
**Repository branch:** `hoplite/parion-f1e092d0`
**Required/reviewed HEAD:** `8c9401ee525c90c6622caf538c87b22bcfd04a37`
**Implementation range:** `62aa95a1..8c9401ee`
**Method:** independent source-level conformance and correctness review, plus a targeted host-suite execution. No kernel, test, plan, design, or prior-audit file was modified.

## 1. Commit and tree confirmation

Before review:

```text
$ git branch --show-current
hoplite/parion-f1e092d0

$ git rev-parse HEAD
8c9401ee525c90c6622caf538c87b22bcfd04a37

$ git status --short
<empty>
```

The nine commits in `62aa95a1..8c9401ee` were inspected in order:

```text
a0b16e44  phase19 19.2: B-4 immediate fix
edaef1d6  phase19 19.3: R-19-1 identity mechanics
de3e0a98  phase19 19.4: R-19-1 enforcement
9c90aa31  phase19 19.5: R-19-2 provenance + typed PMM::free
31aa8bc1  phase19 19.6: ParentRef + rank-6 teardown
7b7e8498  phase19 19.6 ledger
8713271d  phase19 19.7: rights masking
3e951827  phase19 19.8: shared reclaim pass + orphan sweep
8c9401ee  phase19 19.9: deferred queue + drain + retained ABI code
```

The required audit, design, B-4 investigation, Phase 19 plan, ADR-0001, R0.6 IOMMU design, all Phase 19 tests, and all command sidecars were read. After the targeted test run the tracked tree was still clean.

Targeted verification performed by this review:

```text
RUST_MIN_STACK=16777216 rustup run nightly-2026-09-02 cargo test \
  --manifest-path kernel/tests/r01a-host/Cargo.toml r19_ \
  --no-fail-fast -- --test-threads=1

result: 61 passed; 0 failed; 0 ignored; 1076 filtered out
```

This confirms the sidecar-level Phase 19 result at this HEAD. It does not change the source findings below.

## 2. Executive verdict

# HOLD — CORRECTIVE CYCLE REQUIRED

The implementation contains sound and reusable foundation work: registry and CDT generations are monotone and retire rather than wrap; normal cap construction/copy/mint/move/IPC paths propagate both generations; `ParentRef` is stamped for all six retype products; foreign device ranges do not enter the PMM; `Untyped` is terminal rank 6; IoMem slots are reclaimed; first-cap rights obey A-19-4; the B-3 and pending-exit rollback fixes are present; and the ABI value is unique and equal in both twins.

The phase cannot be accepted as closed because four load-bearing guarantees fail in current source:

1. generation identity is checked at initial CPtr lookup but then discarded by bare-id registry resolvers and retained references;
2. a mapped `Frame` is not treated as non-capability-pinned, so its registry object and parent Untyped can be reclaimed while a foreign VSpace or GuestMemory still maps its physical page;
3. omitted and non-domain retained objects receive no production retry unless a later `destroy_cspace` succeeds;
4. revoking a non-last cap to a live non-quiesced domain queues that still-referenced domain and a later drain quiesces it despite the surviving cap.

There are also structural generation loss in reclaim candidates, an unproved queue-capacity argument, incomplete A-19-5 accounting, and a pre-hardware drain-context violation. These are not documentation nits; they invalidate F-1/F-2/F-3 and A-19-1/A-19-5 closure.

## 3. Finding-by-finding closure matrix

| Scope item | Disposition | Source adjudication |
|---|---|---|
| B-4 cross-thread vCPU lifetime | **PARTIAL / HOLD** | The `Vcpu` prepare→run window is gated correctly, but `VcpuRunContext` also exports `Vm` and `GuestMemory` pointers. A standalone `GuestMemory` candidate can bypass the park gate on the destroy trigger and be freed while its owning Vm/vCPU remains live (REV-05). |
| F-1 stale capability identity | **NOT CLOSED** | Normal lookup/copy/mint/move/IPC generation handling is sound. Bare-id use after dropping `CAP_SPACE`, TCB fault-handler use, interrupt bindings, root CNode resolution, and reclaim candidate processing discard generations (REV-01, REV-06). |
| F-2 Untyped ownership / conservation | **NOT CLOSED** | Parentage/provenance/rank are sound, but live VSpace and GuestMemory mappings do not pin a Frame. Clearing that child slot lets rank 6 return its parent range while translations remain (REV-02). |
| F-3 revoke-triggered reclamation | **NOT CLOSED** | A last, eligible domain cap is reclaimed. Candidate overflow, retained non-domain objects, and post-drain chains have no autonomous production retry (REV-03). |
| F-4 create rollback | **CLOSED IN SOURCE; TEST GAP** | `dma_domain_create` clears the allocated domain slot when CDT derivation fails and on its post-derive insert error (`space.rs:1544-1572`). No Phase 19 test actually exhausts CDT and proves this rollback. The post-derive error path also does not revoke its newly derived CDT node, although current prevalidation makes that error unreachable in a well-formed call. |
| F-5 first-cap rights | **CLOSED** | `created_cap_rights` implements the exact A-19-4 rule and is used by all five production creation groups. Bootstrap remains full-family. Identity-at-use defects remain separately blocking. |
| F-7 IoMem slot reclamation | **CLOSED** | IoMem shares the frame table, is handled at residual rank 5, and carved IoMem does not directly call PMM free. |
| Device/MMIO/framebuffer provenance | **CLOSED** | Production MMIO/reserved/fallback/framebuffer Untypeds use `new_foreign`; only PMM-owned provenance calls `PMM::free`. |
| B-3 vCPU dying-latch cleanup | **CLOSED FOR CURRENT ERROR SET** | Park-preflight refusal rolls back its own latches; the post-preflight Vm-vector and root-reference errors release the recorded list. |
| `SYS_PROCESS_EXIT` pending-exit release | **CLOSED IN SOURCE; PARTLY FACADE-TESTED** | The destroy error path calls `release_pending_exit` before returning (`syscall/mod.rs:1091-1096`). The Phase 19 test does not dispatch the production syscall. |
| A-19-1 deferred kernel reclamation | **NOT CLOSED** | Domain queue/drain exists, but it can quiesce a still-referenced domain, omits generic orphan progress, and runs quiesce while holding `CAP_SPACE` with IF=0 (REV-03, REV-04, REV-08). |
| A-19-2 terminal Untyped rank | **CLOSED** | Ranked pass is `Vcpu(1) → Vm(2) → DmaDomain(3) → GuestMemory(4) → residual(5) → Untyped(6)`. |
| A-19-4 rights attenuation | **CLOSED** | READ/WRITE/GRANT intersect; REVOKE is added if legal; EXECUTE comes only from the family mask. |
| A-19-5 retained error semantics | **NOT CLOSED** | Constants are correct, but omitted candidates and some failed free helpers can leave resources without increasing `retained`, allowing clean `0` (REV-03, REV-09). |

## 4. Invariant-by-invariant review

### 4.1 B-4 and raw registry pointers

#### What is correct

`SYS_PROCESS_EXIT` invokes the CSpace/VSpace sibling gate before pending-exit registration and destruction (`kernel/src/syscall/mod.rs:1045-1091`). The gate selects another thread when either VSpace or CSpace matches and routes it through `delete_thread` (`kernel/src/cap/space.rs:4458-4484`). Production `delete_thread` checks `active_vcpu != 0` both before and under its authoritative scheduler locks (`kernel/src/sched/scheduler.rs:2954-2959,3010-3019`).

The marker lifecycle closes the original vCPU-object window:

1. `enter_vcpu_run` writes `VM_ACTIVE_VCPU_ENTERING` under the runner's TCB lock before `CAP_SPACE` (`scheduler.rs:1711-1724`; `vm.rs:351-369`).
2. No registry pointer exists while the marker is `ENTERING`; a concurrent reclaim may make the later capability lookup fail, but cannot invalidate a pointer not yet obtained.
3. While `CAP_SPACE` is held, `vcpu_run_prepare` resolves the exact cap, gets `Vcpu`/`Vm`/`GuestMemory`, changes the marker to the real vCPU id, and only then returns the pointers (`space.rs:2599-2630`).
4. From guard drop through `run`, the marker equals that vCPU id. `park_preflight` checks it for both Vm-owned and standalone vCPU candidates before latching (`space.rs:4623-4719`), and orphan recovery repeats the check in `reclaim_pins` (`space.rs:4224-4250`).
5. `ActiveVcpuGuard::drop` writes zero only after `run` returns (`vm.rs:376-379`; `syscall/mod.rs:4392-4406`).

Both destroy and revoke-triggered reclaim reach `park_preflight`; orphan sweep reaches the same condition through `reclaim_pins`. Candidate truncation can omit work but cannot free an omitted vCPU. Thus the original precise `VcpuObject` UAF interleaving is closed.

The sibling gate is nevertheless a snapshot, not a reservation. `SYS_TCB_CONFIGURE` can resolve a CNode cap, pause before `configure_user_thread`, let exit scan the target under its old root and destroy the resolved root, then install the stale root cap into the inactive target (`syscall/mod.rs:1525-1606`; `scheduler.rs:2728-2755`). The active-vCPU gate still prevents the original raw-pointer UAF if that thread reaches `run`, but later bare-id root resolution can alias a reused CNode; this is part of REV-01.

A search of `kernel/src/cap/` finds only the three pointers returned by `vcpu_run_prepare`; `vcpu_pause`'s local raw pointer remains under `CAP_SPACE` and the vCPU latch (`space.rs:2648-2660`).

#### What remains wrong

The escaped context is a triple, not only a vCPU pointer. `GuestMemory` can be reclaimed as a standalone destroy candidate without running the Vm/vCPU park gate; see REV-05. Separately, many resolved `Capability` snapshots escape one `CAP_SPACE` hold and are later turned back into mutable registry references by id only; see REV-01. Those are not raw pointers, but they recreate the same slot-reuse hazard.

### 4.2 Dual-generation identity

#### Sound mechanics

- All ten registries use `RegistrySlot<T>` with `generation`, `parent`, and `object` (`space.rs:58-105,286-316`).
- Allocation increments with `checked_add`, skips `GEN_RETIRED`, and never resets a generation (`space.rs:424-445`).
- `Capability` carries `object_gen` and `cdt_gen`; `for_object` stamps the allocator handle (`capability.rs:315-374`).
- CDT allocation increments its generation; `free_node` does not change it; a max-generation node is not returned to the free list (`cdt.rs:202-224,253-304`).
- `derive_cdt_node` checks the parent pair before deriving (`space.rs:548-556`).
- `Capability::mint` preserves `object_gen` and clears both edge fields; copy/mint install a freshly derived edge; move transports all fields unchanged (`capability.rs:396-439`; `space.rs:1235-1277,2663-2710`).
- IPC prepare snapshots the whole cap and commit revalidates both object and edge before exposing receiver slots, revoking prepared nodes on stale-source refusal (`space.rs:805-827,2840-2993`).
- `lookup_slot_cap` validates object instance and edge before returning or descending through a CNode (`space.rs:726-803`).
- `object_referenced`, `object_referenced_valid`, and `object_referenced_valid_outside_tree` validate current object generation and edge generation (`space.rs:4503-4557,4959-4989`).
- Destroy and revoke sweeps hold one CDT guard across revoke and full-CNode dead-edge removal (`space.rs:2763-2818,3885-3938`).

#### Failed invariant

The required statement—“a capability or reclaim candidate names the exact object and exact CDT edge, or is inert”—does not hold globally:

- the syscall helper validates a TCB's root only as `CapType::CNode`, then passes `root.object_ref` to a new `CAP_SPACE` acquisition (`syscall/helpers.rs:13-21,34-36`);
- `with_endpoint_mut`, `with_notification_mut`, `with_frame_mut`, `with_tcb_object_mut`, and `cnode_radix_bits` accept an id, not an `ObjectHandle`/`Capability` (`space.rs:3422-3446,3521-3536`);
- `SYS_FRAME_MAP` resolves the exact cap, releases that guard, and later calls the id-only frame resolver (`syscall/mod.rs:685-695,713-753`);
- TCB fault handlers preserve a full cap but fault routing discards both generations and the CDT edge (`interrupts.rs:519-557`);
- interrupt bindings retain only `notification_id` and later signal that id (`syscall/abi.rs:248-252`; `syscall/mod.rs:2500-2551,5177-5197`);
- reclaim carries `ObjectHandle` but nearly every preflight, pin, reference, and free decision consumes only `handle.id` (REV-06);
- under `virtio`, handoff inserts a `Capability::new` directly into a CNode, bypassing `insert_cap_slot`; `cap_edge_valid` treats `(CDT_NODE_NONE, GEN_NONE)` as valid, while revoke refuses it (REV-10).

Consequently R-19-1 is enforced at one lookup funnel but not at every later resolution.

### 4.3 Untyped ownership and PMM conservation

#### What is correct

Every production retype arm stamps the exact source `(untyped id, slot generation)` on Endpoint, Notification, CNode, Tcb, Frame, and IoMem (`space.rs:1126-1189`). `has_live_child_with_parent` scans all ten occupied registries and compares exact `ParentRef` (`space.rs:4574-4588`). Untyped is rank 6 (`space.rs:4563-4571`), and its free refuses while an exact child slot remains (`space.rs:4120-4135`).

PMM-owned and foreign ranges are distinct (`cap/untyped.rs:14-37,79-110`). Bootstrap/frame/agent pools use the recorded allocation order; reserved/MMIO/fallback/framebuffer ranges use `new_foreign` (`space.rs:906-1037`). Rank-6 free calls PMM only for `PmmOwned`, at the recorded order (`space.rs:4136-4157`). Carved Frames/IoMem do not call PMM; a parent-less frame calls PMM only when `pmm_order` is present (`space.rs:4161-4211`). IoMem's registry slot is therefore reclaimable without freeing its device range.

DMA pinning is transitive in the intended path: `dma_domain_map` increments `dma_ref_count`; the Frame slot survives while nonzero; its `ParentRef` pins the Untyped; domain free decrements before rank 5 (`space.rs:1617-1723,4171-4179,4892-4908`).

#### What is not correct

`FrameObject::mappings` and `GuestMemoryObject::mappings` are non-capability references, but `reclaim_pins(Frame)` checks only `dma_ref_count` (`space.rs:4282-4287`). `free_frame_object` likewise ignores both mapping sets (`space.rs:4171-4192`). A mapped child can therefore be cleared, after which rank 6 sees no child and returns its parent range. REV-02 gives the no-race sequence.

The normal parent/provenance route prevents the original simple double-free, and foreign ranges no longer enter PMM. It does not establish physical-memory conservation while these uncounted translations exist.

A secondary latent robustness gap is that `free_untyped_object` clears the ownership slot before calling typed `PMM::free`; if the typed free refuses, the code increments `untypeds_pinned` even though no object remains to retry (`space.rs:4136-4156`). Current production-owned orders and initialized-PMM sequencing make that refusal unreachable in a well-formed boot, so this is not a present HOLD reason, but future `NotOwned`/`DoubleFree` implementation must reverse that order.

### 4.4 Unified reclaim

Phase A is correctly unconditional once the target cap resolves: the exact edge is revoked and every dead CNode slot is removed before the CDT guard drops (`space.rs:2741-2818`). Candidate-vector overflow cannot veto authority removal.

The destroy trigger retains its meaningful zero-mutation preflights: TCB, DmaDomain eligibility, and park refusal occur before CDT/slot mutation (`space.rs:3837-3872`). Current post-preflight error paths release latches. The test-only “root CNode still referenced” construction remains a post-commit error, so “zero mutation” should not be stated as an unconditional property of every possible `destroy_cspace` error; it is true for the ratified state/liveness refusals.

The ranked order is correct, Root CNode is held until phase 4, root-self-cap revoke skips reclaim of the caller root, and TCB objects remain scheduler-owned (`space.rs:3941-4083,4219-4233`). `dma_domain_create` has the required deterministic object-slot rollback.

Unified safety/liveness nevertheless fails:

- not all non-capability pins are enumerated (REV-01, REV-02, REV-05);
- destroy-tree candidates skip `reclaim_pins` entirely (`pin_check = !destroying`, `space.rs:3874-3883`), which is the direct cause of the standalone GuestMemory and mapped-Frame failures;
- a non-last active domain is pin-checked/queued before its surviving cap is checked (REV-04);
- the deferred drain is not a generic orphan-progress point (REV-03);
- helper `false` results are ignored rather than counted retained (REV-09);
- candidate generation is not authoritative (REV-06).

### 4.5 Rights masking

`created_cap_rights` exactly implements A-19-4 (`capability.rs:274-288`):

- READ, WRITE, and GRANT are intersected with authority;
- REVOKE is added only where the child's family mask permits it;
- EXECUTE is taken from the family mask and deliberately not intersected.

Production uses it for all retype products (`space.rs:1134-1189`), Vm (`1465-1474`), DmaDomain (`1556-1567`), Vcpu (`2379-2389`), and GuestMemory (`2442-2454`). Bootstrap creation remains explicit `CapRights::ALL` (`space.rs:894-1049`), preserving the ratified bootstrap behavior. No other production registry-object creation site grants an unmasked first cap.

The rule itself is conformant. REV-01 still permits a stale authority snapshot to be applied to a recycled object on split-lock paths; that is identity failure, not an error in the mask formula.

### 4.6 Deferred reclaim and ABI

The queue is static, heapless, generation-bearing, and generation-checked at both quiesce and free (`space.rs:323-346,1828-1864`). `DRAINING.swap(true, Acquire)` plus release-store gives nonblocking single-drainer/re-entry semantics (`space.rs:356-382`). Stale queued handles are dropped rather than applied to a new generation.

The following required properties do not hold:

- capacity is asserted, not enforced: dedup is by full handle, push failure is discarded, and stale and new generations of one slot are distinct (REV-07);
- a drain handles only `PENDING_RECLAIM`; no orphan sweep follows it (REV-03);
- quiesce executes inside a `CAP_SPACE` guard, and both drain entry points are syscalls entered with IF=0 (REV-08);
- candidate overflow can omit all Phase-B work for a distinct object and still return `retained == 0` (REV-03/REV-09);
- failed free helpers and the `Err` wrapper are not accounted robustly (REV-09).

`SYS_ERR_RECLAIM_RETAINED` is uniquely `u64::MAX - 9` in both `kernel/src/syscall/abi.rs:146-155` and `shared/src/syscall_abi.rs:227-249`; the preceding values occupy `-1` through `-8` without collision. Dispatch returns it when the reported count is nonzero (`syscall/mod.rs:1835-1846`). Equality and uniqueness are correct in source. The Phase 19 test checks only the kernel value and scans dispatch text; the existing ABI name-set gate does not prove equal values in both twins.

## 5. Disposition of Q-1 through Q-5

### Q-1 — ObjectHandle generation may be discarded: **latent**

Confirmed structural nonconformance; no fresh-state production schedule was found that creates a stale *worklist* candidate before the guard is released.

Evidence:

- destroy dedup compares `(type,id)` and omits generation (`space.rs:3787-3800`);
- ranked work extracts only `handle.id` (`space.rs:3948-3950`);
- Vm-owner candidate checks compare ids (`space.rs:3980-3984`);
- `park_preflight`, `dma_domain_teardown_preflight`, `reclaim_pins`, reference predicates, and all free helpers take ids (`space.rs:4219-4318,4623-4719,4925-4955`);
- foreign dead-cap sweep does preserve the old generation in the handle (`space.rs:3917-3929`) but the consumer does not validate it;
- orphan sweep captures the current generation, but then also calls id-only checks/free (`space.rs:4348-4443`).

Why it is not presently promoted to a reachable worklist exploit: candidate collection and ranked processing remain under one `CAP_SPACE` hold; no allocator runs inside the pass; the current revoke/destroy sweeps remove CNode corpses before objects can be reused; orphan sweep captures and frees under one hold; the deferred DmaDomain queue separately checks generation. Candidate overflow loses candidates but does not retain their dead caps.

The latent failure sequence is precise: if any current/future path leaves cap `(T,i,g)` in a CNode after object `g` dies, and slot `i` is reallocated as `g+1`, a later sweep constructs the old handle, the pass/preflight acts on id `i`, and—if the new object has no valid cap/pin—the free helper clears `g+1`. The data type was introduced specifically to make that impossible, so relying on current sweep convention is nonconformant even before reachability changes.

Required correction: one `slot_matches_handle(T, handle)` check before every preflight/pin/reference/free action; dedup and owner/worklist comparisons include generation; free helpers accept `ObjectHandle`, not id.

### Q-2 — Orphan progress outside destroy: **confirmed**

`drain_pending_reclaim` pops only domain entries and never invokes `orphan_sweep` (`space.rs:356-382`). `orphan_sweep` has one production call, after a successful `destroy_cspace` (`space.rs:3811-3818`). The source comment still says it runs from destroy “for now” (`space.rs:4408-4410`).

Two current liveness failures follow:

1. More than 256 swept caps can fill the candidate vector with duplicates before a later distinct object is seen. The sweep removes that object's cap, drops its candidate (`let _ = candidates.push`), runs no orphan sweep, reports zero retained when the kept candidates need no retention, and returns clean success. The current overflow test uses 300 copies of one Endpoint, so the Endpoint is present in the first 256 and the test cannot detect this.
2. Revoking a vCPU cap while the runner is in flight returns retained after `park_preflight`; only `DomainNotEligible` is queued. Once the runner clears its marker, no cap remains to retrigger reclaim and no drain retries it. Repeating can consume the vCPU registry until a separate successful CSpace destruction happens to advance the orphan cursor.

Thus F-3 survives as a resource-exhaustion liveness shape, and A-19-5 can report `0` despite omitted work.

### Q-3 — Quiesce execution context: **latent**

Current software-only path: safe and bounded. Under the guard, `kernel_quiesce_dma_domain` only changes lifecycle fields; with no attached device it moves to `Quiesced`, and with an attached device it immediately fails closed to unconfirmed `Quarantined` (`space.rs:1792-1825`). It performs no wait or hardware I/O today.

Pre-hardware contract: violated. `drain_pending_reclaim` takes `CAP_SPACE` around `drain_quiesce_entry`, which directly calls that function (`space.rs:366-369,1832-1843`). The drain is invoked from syscall dispatch (`syscall/mod.rs:1051-1053,1822-1825`), while `IA32_FMASK` clears IF on syscall entry (`arch/x86_64/syscall.rs:45-47`). A future DTE re-point, IOTLB flush, or bounded completion poll inserted at the named hook would therefore execute under global `CAP_SPACE` with IF=0—the exact design alternative rejected by R0.6 §3.2 and repair design §3.5.

Disposition is a latent pre-hardware design violation, not a complaint that hardware support is missing.

### Q-4 — Reclaim error reporting: **confirmed**

The specific returned `Err` from `reclaim_pass` is not reachable in revoke mode from well-formed current bounds: park errors are converted to `Ok(report)` (`space.rs:3863-3871`), and the remaining Vm table overflow uses a vector whose capacity equals the fixed table. Nevertheless `revoke_cap_in_slot` silently treats any future/recovered `Err` as `retained = 0` (`space.rs:2826-2837`), so the interface is structurally wrong.

More importantly, clean success is reachable today through distinct-object candidate omission (Q-2), and free-helper retention is swallowed on feature-gated/backend failure because all helper booleans are discarded (`space.rs:3996,4020,4026,4032,4047,4062`). A backend detach/flush refusal can keep the object and increment `quarantined` without incrementing `retained`. A-19-5 therefore does not describe all Phase-B retention.

### Q-5 — Queue-capacity proof: **latent**

The proof is not “capacity equals table capacity.” The queue dedups `(id,generation)`, not registry slot id, and ignores `push` failure (`space.rs:329-346`). Therefore two generations of one slot count twice.

Serial syscall convention usually prevents coexistence: reclaiming syscalls drain first, and the normal drainer pops an entry before freeing it. That convention is not enforced as queue ownership. A source-permitted SMP sequence exists when combined with REV-04 and nonblocking `DRAINING` re-entry: concurrent revokes can queue a still-referenced domain below another entry; the surviving holder quiesces it; while another CPU owns `DRAINING`, a revoke syscall skips the drain and frees that queued generation; a create reuses the slot, and another skipped-drain revoke queues the new generation before the stale lower entry is popped. The old and new handles are distinct and can coexist. Repeating the shape makes silent `push` failure possible.

No Phase 19 test models this concurrency or an actual old-generation entry plus a recycled live slot. Until slot-keyed replacement/purge is implemented and mutation-tested, queue capacity is a latent SMP liveness defect, not a proved non-issue.

## 6. New defects and gaps

### REV-01 — Generation-safe lookup is bypassed at the point of use

- **Severity:** critical.
- **Reachability:** reachable now; retained TCB/IRQ forms need no tight race. Split-lock Frame alias additionally has a source-permitted SMP race.
- **Evidence:** `kernel/src/syscall/helpers.rs:13-21,34-36`; `kernel/src/cap/space.rs:726-793,3422-3446,3521-3536`; `kernel/src/syscall/mod.rs:685-753,2500-2551,5177-5197`; `kernel/src/arch/x86_64/interrupts.rs:519-557`.
- **Precise failure sequence:** T sets Endpoint E as its fault handler; revoke removes E's last CNode cap and unified reclaim clears E; another process retypes Endpoint E2 into the same first-fit registry slot; T faults; fault routing clones the stale full cap but calls `with_endpoint_mut(fault_handler.object_ref)`, resolving E2 without object-generation or CDT-generation validation. The kernel sends T's fault payload to and mutates an Endpoint for which T has no live cap. The analogous IRQ binding stores only a Notification id. On SMP, a Frame cap can be resolved, revoked/freed, and its slot reallocated before `with_frame_mut` reacquires `CAP_SPACE`, permitting `SYS_FRAME_MAP` to map the replacement physical page using stale rights.
- **Minimal fix direction:** generation-aware registry APIs that accept `Capability`/`ObjectHandle` and revalidate object and edge under the use-side `CAP_SPACE` hold; validate the TCB root before the first CNode walk; store exact handles (or explicitly pinned references) in fault handlers and interrupt bindings.
- **Required regression:** `r19_identity_a4::fault_handler_cap_is_inert_after_endpoint_slot_reuse`; remove the use-side generation/edge check and the test must deliver to E2 and fail. Also `r19_identity_a4::resolved_frame_snapshot_cannot_map_recycled_slot`; remove the use-side `ObjectHandle` check and it must fail by mapping the replacement frame.

### REV-02 — VSpace/GuestMemory mappings do not pin Frame or parent Untyped

- **Severity:** critical.
- **Reachability:** reachable now in the software lifecycle; real EPT/NPT device impact is feature-gated, but ordinary VSpace PTE reuse is not.
- **Evidence:** `kernel/src/cap/space.rs:168-180,728-753,2458-2499,3954-3975,4171-4211,4282-4287,4574-4588`.
- **Precise failure sequence:** A retypes Frame F from PMM-owned Untyped U and grants F to B; B maps F into its independent VSpace; A exits (or revokes the source). CDT revocation kills B's delegated cap and the sweep removes it. `free_frame_object` observes `dma_ref_count == 0`, ignores `FrameObject::mappings`, clears F, and does not free the carved page directly. Rank 6 now sees no child slot and returns all of U to PMM. B's PTE still names F's HPA; allocator reuse turns it into cross-component memory access. `GuestMemoryObject::mappings` has the same uncounted pin shape.
- **Minimal fix direction:** enumerate user-VSpace and GuestMemory mappings as non-cap pins for every trigger, or synchronously unmap with the required TLB/EPT/NPT invalidation before clearing the Frame. Store generation-exact Frame handles in GuestMemory mappings. Apply non-cap pin checks to destroy candidates as well as revoke/orphan candidates.
- **Required regression:** `r19_untyped_a3::vspace_mapped_frame_pins_parent_after_cap_revoke`; deleting the mapping-pin guard must make PMM log U. Add `r19_untyped_a3::gmem_mapped_frame_pins_parent_after_cap_revoke` with the same mutation criterion.

### REV-03 — Generic orphan progress is absent from revoke/drain

- **Severity:** high.
- **Reachability:** reachable now; no hardware dependency.
- **Evidence:** `kernel/src/cap/space.rs:2779-2837,356-382,3811-3818,3965-3972,4408-4447`.
- **Precise failure sequence:** arrange 256 early-scanned dead copies of an authority cap and one later-scanned distinct Created DmaDomain cap in the same revoked subtree. Phase A removes all 257 caps. The vector stores only the early entries, so the domain receives no reclaim or queue work. No orphan sweep runs after revoke or at later drains; `retained` remains zero. Repeating after CDT ids recycle consumes all 16 domain slots. Independently, an in-flight vCPU retained by park preflight has no generic retry after it parks.
- **Minimal fix direction:** maintain an explicit `orphan_work_pending` signal/cursor when any candidate/worklist push truncates or any non-domain object is retained; run a bounded orphan sweep from every approved drain point, including after domain free, until the cursor has made a complete pass across outstanding work. Include omitted/retained work in A-19-5 reporting.
- **Required regression:** `r19_reclaim_a1::overflow_omits_distinct_domain_but_drain_recovers_it`; removing drain-side orphan sweep must strand the domain. Add `r19_reclaim_b1::parked_vcpu_retained_by_revoke_is_retried_by_drain`; removing generic retry must leave the vCPU slot occupied.

### REV-04 — Revoking a non-last cap can quiesce a still-authorized DmaDomain

- **Severity:** high.
- **Reachability:** reachable now in the software domain state machine; device-visible consequences remain hardware-gated.
- **Evidence:** `kernel/src/cap/space.rs:3954-3975,4022-4027,1832-1864`.
- **Precise failure sequence:** owner retains parent cap P to Created/Active domain D and delegates child C. Holder revokes C. `reclaim_pass` calls `reclaim_pins` before `object_referenced_valid`; D is non-eligible, so it is queued and processing continues without noticing P. At the next revoke/exit, drain sees the same generation and calls `kernel_quiesce_dma_domain` without first checking for P. D becomes `Quiesced`; only the later free step notices P and refuses the free. The surviving owner has lost the active lifecycle it was authorized to use.
- **Minimal fix direction:** test valid-cap reachability before pin classification/enqueue; at drain, drop an entry without quiescing whenever an exact valid capability exists. A-19-1 applies only after the last valid cap is gone.
- **Required regression:** extend/replace `revoke_of_a_non_last_cap_reclaims_nothing` as `non_last_active_domain_is_not_queued_or_quiesced_after_next_drain`; deleting the valid-reference-before-enqueue/drain guard must change lifecycle and fail.

### REV-05 — Standalone GuestMemory destroy bypasses the vCPU raw-pointer gate

- **Severity:** high latent; critical memory-safety impact once a real run backend is enabled.
- **Reachability:** lifecycle path is reachable now; dereference impact is host-model/pre-hardware-gated because production VMX/SVM run intentionally returns unsupported today.
- **Evidence:** `kernel/src/cap/space.rs:2599-2630,3827-3883,4028-4033,4269-4280,4623-4719`; `kernel/src/vm.rs:868-876,985-990`.
- **Precise failure sequence:** A owns live Vm V/vCPU and directly derives the only GuestMemory cap for G into B's root CNode. CPU0 obtains `VcpuRunContext { vcpu, vm, gmem }` and drops `CAP_SPACE`. CPU1 destroys B's unrelated CSpace. Its candidate set contains G but not V or the vCPU; `park_preflight` ignores GuestMemory, destroy candidates have `pin_check=false`, and rank 4 clears G despite V's `gmem_id`. A successful run later dereferences `gmem` in `record_run_cpu`; a real backend would also be tearing down the root while it may be active.
- **Minimal fix direction:** apply `GmemOwnedByLiveVm` to every trigger, not only orphan/revoke candidates; a live Vm must pin its GuestMemory. Validate candidate generation before the pin check.
- **Required regression:** `r19_b4::destroy_of_foreign_gmem_cap_retains_live_vm_gmem`; removing universal `GmemOwnedByLiveVm` pinning must clear G and fail. A model barrier test should hold `VcpuRunContext` across the attempted destroy.

### REV-06 — ReclaimScope carries generation but the ranked pass discards it

- **Severity:** high latent structural defect.
- **Reachability:** no fresh-state current production interleaving proved; becomes reachable as soon as any stale CNode corpse survives a new free path.
- **Evidence:** `kernel/src/cap/space.rs:3682-3689,3787-3800,3874-3883,3948-3950,3980-3984,4219-4318,4623-4719,4925-4955`.
- **Precise failure sequence:** stale candidate `(T,i,g)` is collected after slot `i` contains generation `g+1`; all preflight/reference/free calls use `i`; if the new occupant has no valid cap or pin, it is reclaimed as though it were `g`.
- **Minimal fix direction:** make all candidate APIs and free helpers handle-based; require exact slot match before any state read, latch, pin, relationship, or free; dedup by `(type,id,generation)`.
- **Required regression:** `r19_reclaim_a3::stale_candidate_cannot_preflight_or_free_recycled_slot`; removing `slot_matches_handle` must touch/free the replacement and fail.

### REV-07 — Queue capacity is not structurally bounded to one entry per slot

- **Severity:** medium latent SMP liveness defect.
- **Reachability:** source-permitted under concurrent `DRAINING` re-entry; not dynamically demonstrated by the host suite.
- **Evidence:** `kernel/src/cap/space.rs:323-346,356-382,1828-1864`.
- **Precise failure sequence:** Q-5's sequence permits old and new generations of one DmaDomain slot to coexist while another CPU owns `DRAINING`. Full-handle dedup treats them as different. With a full queue, `push` silently drops the new orphan.
- **Minimal fix direction:** key queue occupancy by registry slot id and replace/drop stale generation under `CAP_SPACE`; make enqueue return an outcome and set generic orphan work on capacity refusal; add queue ownership cleanup to every domain free.
- **Required regression:** `r19_reclaim_b1::stale_and_recycled_generations_cannot_consume_two_queue_slots`; changing slot-keyed replacement back to full-handle append must increase length or lose the live entry and fail. Add an SMP/model interleaving test for `DRAINING` bypass.

### REV-08 — Deferred quiesce executes under CAP_SPACE with interrupts disabled

- **Severity:** medium latent pre-hardware design violation.
- **Reachability:** current software body is nonblocking; unsafe consequence is feature-gated to future hardware programming.
- **Evidence:** `kernel/src/cap/space.rs:348-382,1792-1843`; `kernel/src/syscall/mod.rs:1051-1053,1822-1825`; `kernel/src/arch/x86_64/syscall.rs:45-47`.
- **Precise failure sequence:** once DTE re-point/flush/poll is added at `kernel_quiesce_dma_domain`, a syscall drain holds global `CAP_SPACE` with IF=0 for that operation; other CPUs/IRQ paths spin behind it and bounded hardware progress may depend on interrupts/IPIs the CPU cannot service.
- **Minimal fix direction:** claim a generation-exact transient reclaim reference/state under `CAP_SPACE`, release it, quiesce through an independently locked domain object in IF=1 kernel context, then reacquire and revalidate to free. The opportunistic syscall hook must schedule/wake such context rather than perform hardware quiesce inline.
- **Required regression:** `r19_reclaim_context::quiesce_hook_runs_without_cap_space_and_with_if_enabled`; instrumented lock/IF probes must fail if the hook is moved back inside the guard. Hardware absence remains intentional.

### REV-09 — A-19-5 accounting can return clean success with retained resources

- **Severity:** medium current; additional backend cases feature-gated.
- **Reachability:** current through distinct candidate omission; backend/free-helper form is feature-gated.
- **Evidence:** `kernel/src/cap/space.rs:2826-2837,3863-3871,3996,4020,4026,4032,4047,4062`; `kernel/src/syscall/mod.rs:1835-1846`.
- **Precise failure sequence:** REV-03 omits a distinct object after authority removal and leaves `retained=0`, so dispatch returns `0`. On a backend detach/GuestMemory flush refusal, helper `false` is discarded and only `quarantined` changes, again leaving `retained=0`.
- **Minimal fix direction:** make revoke-mode reclaim infallible by type or map every internal error/failed free/omission to an explicit retained-or-orphan-work count; return A-19-5 whenever authority is gone and any Phase-B work remains.
- **Required regression:** `r19_reclaim_b1::omitted_distinct_candidate_returns_reclaim_retained` and `phase_b_backend_refusal_returns_reclaim_retained`; removing failure accounting must produce `0` and fail. Add `reclaim_pass_err_after_phase_a_never_maps_to_clean_success` with a test injection seam.

### REV-10 — VirtIO handoff installs a rootless CDT capability

- **Severity:** medium, feature-gated (`virtio`).
- **Reachability:** reachable in a `virtio` build; default profile is unaffected.
- **Evidence:** `kernel/src/cap/space.rs:623-636,1279-1297,2754-2759`; `kernel/src/virtio/handoff.rs:186-218`.
- **Precise failure sequence:** handoff creates `Capability::new` with no edge and inserts it directly into CNode. Lookup treats `(NONE,GEN_NONE)` as edge-valid, but revoke rejects the cap for having no CDT node. It therefore names no exact derivation edge and cannot participate in Phase A.
- **Minimal fix direction:** have broker handoff return the constructed cap and install it through `insert_cap_slot`, or otherwise stamp a root edge before CNode visibility; installed edge-less caps must be inert.
- **Required regression:** `r19_identity_a3::virtio_handoff_cap_has_live_cdt_edge_and_is_revocable` under `virtio`; bypassing `insert_cap_slot` must fail it.

## 7. Verified non-issues

1. **Original vCPU-object prepare→run UAF:** refuted after 19.2 for `Vcpu`/`Vm` candidates; marker coverage and park/reclaim checks form a closed three-state proof.
2. **Registry generation wrap:** no wrap; a max-generation slot becomes unavailable after its last occupant is freed.
3. **CDT LIFO revival:** node id is reused, but generation changes and `is_valid_at` prevents revival.
4. **Normal mint/copy/move propagation:** object generation is preserved; copied/minted caps get a fresh edge; moves preserve the existing edge.
5. **IPC prepare/commit:** both object and edge are revalidated before receiver visibility; prepared edge rollback exists on stale-source refusal.
6. **Foreign CSpace sweep atomicity:** both revoke and destroy hold one CDT guard across revoke+sweep.
7. **Parent generation:** `ParentRef` uses the actual current Untyped slot generation, not a reconstructed or bare id.
8. **Foreign MMIO/framebuffer PMM injection:** production constructors use `new_foreign`; no device range is passed to PMM by rank-6 free.
9. **IoMem registry leak:** normal destroy and orphan helper both have an IoMem/frame-table path; no IoMem-specific physical free occurs.
10. **DMA mapping pin:** `dma_ref_count` retain/release ordering itself is correct; REV-02 concerns other mapping classes.
11. **Rank ordering:** the shared ranked pass preserves `Vcpu → Vm → DmaDomain → GuestMemory → residual → Untyped`.
12. **DmaDomain creation rollback on CDT derive failure:** the allocated registry object is cleared deterministically.
13. **A-19-4 formula and creation-site coverage:** exact and complete for the scoped first-cap sites.
14. **Pending-exit rollback source path:** failed CSpace destroy releases the speculative record.
15. **DRAINING's basic atomic exclusion:** one caller owns the drain and re-entry returns without waiting; REV-07 concerns queue ownership/capacity, not the atomic's mutual exclusion.
16. **ABI allocation:** `u64::MAX - 9` is unique and source-equal in both twins.
17. **Missing VMX/SVM/IOMMU hardware support:** intentionally host-gated and not reported as a defect.

## 8. Test-coverage assessment

### 8.1 Every Phase 19 test

Legend: **strong** reaches the named production branch and proves its precondition; **partial** reaches the branch but relies on a facade/direct state write or omits a load-bearing postcondition; **weak** is source-text/pure-helper evidence or does not establish the property in its name.

#### `r19_b4.rs` (5)

| Test | Assessment |
|---|---|
| `process_exit_refuses_cross_vspace_cspace_sharer_with_active_vcpu` | **partial** — reaches the real gate, but `delete_thread` is the host facade (`lib.rs:536-551`), not production scheduler locking/SMP. |
| `destroy_cspace_refuses_parked_vcpu_with_active_vcpu_runner` | **strong host-model** — proves the active marker, not `run_state`, reaches the park refusal and rolls back latches. |
| `destroy_cspace_releases_preflight_latches_on_root_reference_error` | **partial** — reaches the real post-preflight error and cleanup, but constructs an independent root cap and ModelOnly cross-CPU detach state through test seams. |
| `destroy_cspace_refuses_same_vspace_sibling_with_active_vcpu` | **partial** — real gate, facade deletion; preserves old selection behavior. |
| `process_exit_succeeds_when_sibling_can_be_stopped` | **weak/partial** — facade `delete_thread` never removes the thread and explicitly resets `dying`; it proves only gate return logic. |

No test holds the real `ENTERING → id → 0` lifecycle concurrently with revoke/destroy, and none tests standalone GuestMemory lifetime.

#### `r19_identity_a1.rs` (5)

| Test | Assessment |
|---|---|
| `stale_cap_does_not_resolve_after_slot_reuse` | **strong for `lookup_slot_cap`** — proves first-fit id reuse and a changed generation, but uses test-only forced object free and never exercises a use-side id resolver. |
| `generation_is_stable_while_the_object_lives` | **strong local invariant**. |
| `generation_advances_on_every_allocation_of_a_slot` | **strong allocator invariant**, test-only free seam. |
| `slot_retires_instead_of_wrapping` | **strong boundary test** — explicitly seeds `MAX-1` and proves the next allocation skips the retired slot. |
| `non_registry_cap_types_carry_gen_none` | **strong for object generation**; it does not establish that every installed non-registry cap has a CDT edge (REV-10). |

#### `r19_identity_a2.rs` (5)

| Test | Assessment |
|---|---|
| `revoked_cap_stays_invalid_after_node_id_is_reused` | **strong** — proves the LIFO id-equality precondition and generation inequality. |
| `derive_from_a_recycled_parent_id_is_refused` | **strong** for `derive_cdt_node`; direct generation-blind `CapDerivationTree::derive` remains an internal footgun. |
| `foreign_cspace_cap_is_inert_after_destroy_cspace` | **strong host object-model** — proves sweep, object slot reuse, and stale pair rejection. |
| `destroy_cspace_sweeps_foreign_slots` | **strong hygiene branch**. |
| `sweep_removes_ioport_caps_and_signals_recompute` | **strong report flag**; it does not dispatch the real recomputation. |

#### `r19_identity_a3.rs` (5)

| Test | Assessment |
|---|---|
| `mint_and_copy_preserve_object_generation_and_take_a_fresh_edge` | **strong**. |
| `move_preserves_both_generations` | **strong field propagation**; moving an already inert cap is not tested. |
| `ipc_deposit_rejects_a_snapshot_whose_object_was_reallocated` | **strong commit-time object check**, with test-only forced free/reallocation. |
| `ipc_deposit_rejects_a_snapshot_whose_edge_was_revoked_and_recycled` | **strong commit-time edge check** and proves node reuse. |
| `object_referenced_ignores_dead_caps` | **strong predicate branch**, using direct CDT mutation to leave a corpse. |

No identity test covers TCB-retained caps, BOUND_INTERRUPTS, root-cap validation, split-lock `with_*` use, reclaim candidates, or feature-gated VirtIO insertion.

#### `r19_untyped_a1.rs` (5)

| Test | Assessment |
|---|---|
| `untyped_free_is_refused_while_a_retyped_frame_lives` | **partial** — reaches parent pinning, but uses the unstamped cap returned by `retype_into_slot`; reinsertion creates an independent CDT root not obtainable by normal derivation. No mapping pin is tested. |
| `endpoint_child_pins_its_parent_untyped` | **partial** for the same independent-root test construction; source stamping is still real. |
| `stale_parent_reference_does_not_pin_a_reused_untyped_slot` | **strong exact-parent comparison**, but the stale parent is injected by a test setter. |
| `untyped_returns_exactly_its_allocation_order` | **strong call-argument evidence against TestPmm**, not the real buddy allocator. |
| `untyped_range_returns_after_the_last_child_dies` | **strong event-order evidence** for Frame rank 5 before Untyped rank 6. |

#### `r19_untyped_a2.rs` (3)

| Test | Assessment |
|---|---|
| `device_range_untyped_never_returns_to_the_pmm` | **strong production-constructor path** for fallback MMIO/framebuffer addresses, but observes TestPmm rather than BuddyAllocator. |
| `pmm_owned_untyped_uses_recorded_order_not_size_bits_guess` | **strong argument-selection evidence**, TestPmm. |
| `pmm_free_reports_order_out_of_range_instead_of_silently_ignoring` | **weak for production PMM** — it calls the host facade's reimplemented `free`, not `kernel/src/mm/pmm.rs::BuddyAllocator::free`. |

#### `r19_untyped_a3.rs` (2)

| Test | Assessment |
|---|---|
| `dma_pinned_frame_pins_its_parent_untyped` | **strong for DMA pin transitivity** through real model map/quiesce. It does not cover VSpace or GuestMemory mappings. |
| `domain_teardown_at_rank_3_unpins_frame_then_untyped` | **strong host event order** and proves domain/frame/untyped preconditions. |

#### `r19_untyped_a4.rs` (3)

| Test | Assessment |
|---|---|
| `iomem_registry_slot_is_reclaimed_at_residual_rank` | **strong slot/rank evidence**, but its MMIO Untyped is constructed as `PmmOwned`, unlike production. |
| `iomem_free_never_calls_pmm_free` | **weak** — it asserts only that every logged order is 4. The PmmOwned parent is in fact allowed by the test to free the MMIO base, so it does not prove the stated foreign-range property. |
| `iomem_and_frame_same_table_distinguished_by_generation` | **weak/mislabeled** — IoMem and Frame occupy different ids; no slot is reused and no generation comparison is asserted. |

#### `r19_rights_a1.rs` (8)

| Test | Assessment |
|---|---|
| `dma_domain_created_from_a_write_only_authority_lacks_grant` | **strong host production-method path**. |
| `vm_creation_masks_against_the_authority_cap` | **strong host model**. |
| `vcpu_creation_masks_against_the_vm_cap` | **strong host model**. |
| `gmem_derivation_masks_against_the_vm_cap` | **strong host model**. |
| `retype_masks_against_the_untyped_cap_rights` | **partial** — calls the method with caller-supplied `source_rights`; it does not prove the syscall threads rights from the same exact Untyped instance across the lock gap. |
| `created_cap_always_carries_revoke` | **strong pure table plus one Endpoint integration**. |
| `execute_is_not_intersected_and_stays_illegal_on_vm_family` | **strong for the ratified deliberate rule**. |
| `bootstrap_profile_rights_are_unchanged` | **weakly named** — compares pure function output to `family_mask`; it does not construct or inspect a bootstrap root. |

#### `r19_reclaim_a1.rs` (6)

| Test | Assessment |
|---|---|
| `revoke_of_the_last_domain_cap_reclaims_the_domain` | **strong basic F-3 branch** for an already-Quiesced domain. |
| `revoke_of_a_non_last_cap_reclaims_nothing` | **partial and misses REV-04** — independent edge is test-created; it asserts object/ref only, not queue depth or lifecycle after the next drain. |
| `revoke_never_fails_because_an_object_is_not_teardown_eligible` | **strong Phase-A/retain immediate state**, but does not prove eventual progress. |
| `revoke_succeeds_when_the_candidate_list_overflows` | **weak for overflow recovery** — all 300 caps name one Endpoint, so that object is in the retained prefix. It does not place a distinct object after entry 256 or inspect omitted work/A-19-5. |
| `revoke_of_the_root_self_cap_retains_the_root_cnode` | **strong local root-self branch**, without a production current-thread TCB. |
| `pending_exit_released_on_destroy_failure` | **partial/source-scan** — separately calls facade record/destroy/release, then scans source order; no production syscall dispatch or real scheduler table. |

#### `r19_reclaim_a2.rs` (7)

| Test | Assessment |
|---|---|
| `orphan_sweep_collects_an_object_with_no_caps` | **strong helper branch**, but directly allocates the F-4 shape rather than forcing `dma_domain_create` CDT failure; invokes a full test sweep unavailable at a production drain. |
| `orphan_sweep_collects_leaked_iomem_entries` | **partial** — test materialization creates the frame-table entry, then direct cap removal orphans it. |
| `orphan_sweep_respects_dma_ref_count` | **strong DMA pin branch**. |
| `orphan_sweep_respects_untyped_parentage` | **strong multi-pass helper behavior**, manually invokes full sweeps. |
| `orphan_sweep_respects_a_gmem_referenced_by_a_live_vm` | **strong pin predicate**, but does not prove destroy candidates use it; they do not. |
| `orphan_sweep_respects_an_entered_vcpu` | **strong pin predicate** with direct run-state write; no marker/SMP. |
| `orphan_sweep_is_bounded_by_its_budget_and_makes_progress` | **strong cursor precondition** for CNode then Untyped table order; it does not prove any production non-destroy caller advances the cursor. |

#### `r19_reclaim_b1.rs` (7)

| Test | Assessment |
|---|---|
| `retained_domain_is_enqueued_exactly_once` | **strong same-handle dedup**; manually calls orphan sweep. |
| `stale_generation_entry_is_dropped_on_drain` | **partial** — fabricates a wrong future generation; it does not free/recycle an old generation or test stale+live coexistence. |
| `pending_reclaim_queue_is_bounded_and_dedups` | **weak capacity proof** — queues 16 simultaneously live handles and repeats one exact handle; cannot expose two generations of one slot or silent overflow. |
| `drain_converts_retained_into_freed` | **partial** — uses `drain_pending_reclaim_for`, which holds an exclusive `&mut CapabilitySpace`; it does not execute the production CAP_SPACE release/reacquire or syscall IF context. |
| `revoke_reports_retained_as_reclaim_retained` | **source-scan/pure constant** — checks the kernel constant and textual ordering, not shared-value equality or dispatch behavior. |
| `drain_is_idempotent_under_the_guard` | **partial** — forces the atomic directly; no concurrent caller/enqueue/free interleaving. |
| `retained_chain_unwinds_across_drain_and_sweep_passes` | **reveals the production gap** — it manually calls two orphan sweeps after the drain. Production `drain_pending_reclaim` calls neither, so the test proves helper composition, not automatic progress. |

### 8.2 Evidence boundary

The 61 green tests are useful software-object-model evidence. They are not SMP evidence, do not run the production syscall entry IF state, do not exercise real `CAP_SPACE` release/reacquire in the drain, and do not exercise VMX/SVM/IOMMU hardware. The test headers usually disclose the hardware boundary honestly. Source-text scans in `pending_exit_released_on_destroy_failure` and `revoke_reports_retained_as_reclaim_retained` are not behavioral ABI/syscall tests.

### 8.3 Exact missing mutation-sensitive regressions

In dependency order:

1. `r19_identity_a4::fault_handler_cap_is_inert_after_endpoint_slot_reuse` — remove use-side object/edge revalidation; stale handler must incorrectly send to replacement and fail.
2. `r19_identity_a4::resolved_frame_snapshot_cannot_map_recycled_slot` — remove use-side generation match; replacement frame must be mapped and fail.
3. `r19_identity_a4::current_cspace_root_rejects_recycled_cnode` — remove exact root validation; stale TCB root must walk a replacement CNode and fail.
4. `r19_identity_a3::virtio_handoff_cap_has_live_cdt_edge_and_is_revocable` (`virtio`) — bypass `insert_cap_slot`; edge/revoke assertion must fail.
5. `r19_reclaim_a3::stale_candidate_cannot_preflight_or_free_recycled_slot` — remove `slot_matches_handle`; replacement object must be touched/freed and fail.
6. `r19_untyped_a1::all_six_retype_products_stamp_exact_parent` — remove any one of the six parent assignments; table-driven case must fail.
7. `r19_untyped_a3::vspace_mapped_frame_pins_parent_after_cap_revoke` — remove mapping pin; parent PMM free must fail the test.
8. `r19_untyped_a3::gmem_mapped_frame_pins_parent_after_cap_revoke` — remove GuestMemory mapping pin; same.
9. `r19_b4::destroy_of_foreign_gmem_cap_retains_live_vm_gmem` — bypass universal Gmem owner pin; live Gmem must disappear and fail.
10. `r19_untyped_a4::iomem_to_frame_same_slot_reuse_rejects_stale_iomem_cap` — remove generation check; stale IoMem cap must resolve Frame and fail. This replaces the current distinct-slot test.
11. `r19_untyped_a4::foreign_iomem_parent_never_reaches_pmm` — change parent to `PmmOwned`; exact MMIO-address absence assertion must fail.
12. `r19_reclaim_a1::dma_domain_create_cdt_exhaustion_rolls_back_registry` — remove the slot clear at `space.rs:1552`; registry count/capacity restoration must fail.
13. `r19_reclaim_a1::non_last_active_domain_is_not_queued_or_quiesced_after_next_drain` — remove valid-reference short circuit; lifecycle must change and fail.
14. `r19_reclaim_a1::overflow_omits_distinct_domain_but_drain_recovers_it` — remove drain-side orphan sweep; domain remains and fail.
15. `r19_reclaim_b1::parked_vcpu_retained_by_revoke_is_retried_by_drain` — remove generic orphan progress; vCPU remains and fail.
16. `r19_reclaim_b1::stale_and_recycled_generations_cannot_consume_two_queue_slots` — replace slot-keyed stale replacement with full-handle append; length/ownership assertion must fail.
17. `r19_reclaim_b1::phase_b_backend_refusal_returns_reclaim_retained` — discard helper boolean; dispatch result must become `0` and fail.
18. `r19_reclaim_context::quiesce_hook_runs_without_cap_space_and_with_if_enabled` — move hook under CAP_SPACE or IF=0; instrumentation must fail.
19. `abi_gates::typed_error_values_are_equal_and_unique_in_both_twins` — change either twin's `SYS_ERR_RECLAIM_RETAINED` value to `-8` or `-10`; equality/uniqueness must fail.
20. An SMP scheduler test for the exact `ENTERING → vcpu_id → 0` state transitions and simultaneous revoke/destroy; deleting either active marker check must reproduce refusal failure.

## 9. Dependency-ordered corrective work order

1. **Make identity exact at every use.** Introduce generation-aware root/endpoint/notification/frame/TCB resolver APIs; migrate syscall split-lock uses and retained TCB/IRQ references; route VirtIO insertion through the CDT funnel. Add identity-a4 tests first.
2. **Make reclaim candidates generation-authoritative.** Change preflight, pin, relationship, reference, owner and free APIs to consume `ObjectHandle`; dedup on the full identity; stale candidates become no-ops.
3. **Complete the non-capability pin inventory.** At minimum: live Vm→GuestMemory, active vCPU→Vm/GuestMemory, VSpace Frame mappings, GuestMemory Frame mappings, DmaDomain Frame mappings, CSpace roots, and scheduler-owned TCBs. Decide whether Endpoint/Notification wait/bind state is retained or explicitly unwound. Apply pins to every trigger, not only `pin_check` candidates.
4. **Repair last-cap detection before deferral.** Check exact valid references before classifying/enqueuing a domain, and again before quiesce. A non-last revoke must not mutate object lifecycle.
5. **Provide generic bounded orphan progress.** Run cursor work at each ratified drain point and after a domain free; set persistent work on candidate/worklist truncation and non-domain retention. Ensure a complete pass eventually occurs without requiring successful process destruction.
6. **Make queue capacity structural.** One entry per registry slot, stale-generation replacement/purge, explicit enqueue outcome, cleanup on every domain free, and an overflow fallback to generic orphan work. Exercise DRAINING/SMP interleavings.
7. **Move quiesce to the ratified context.** Claim exact temporary ownership under CAP_SPACE, then run quiesce outside it in IF=1 non-IRQ kernel context, reacquire, revalidate, and free. Do not add hardware support as part of this corrective cycle unless separately authorized; only make the hook safe for it.
8. **Make A-19-5 complete.** Count candidate omission, generic pending work, and every failed helper/backend free as retained. Eliminate or explicitly map revoke-mode `Err`; authority removal must remain unconditional.
9. **Close test honesty gaps.** Replace duplicate-only overflow and distinct-slot IoMem tests; add actual F-4 CDT exhaustion, production-shaped drain, shared ABI value equality, and the mapping/raw-context regressions above.
10. **Re-run gates.** Targeted Phase 19 tests, full r01a-host serial suite, doctests, default and relevant feature `cargo check`, plus an SMP/model schedule for the two concurrency invariants. Hardware support/evidence remains host-gated and is not a closure prerequisite.

## 10. Exact accepted commit range

**Accepted without rollback as the forward-correction foundation:**

```text
62aa95a1..8713271d
```

That range contains Phase 19.2 through 19.7 (`a0b16e44` through `8713271d`). Its B-4 vCPU marker mechanics, dual-generation data model and normal funnels, provenance/ParentRef/rank-6 mechanics, IoMem slot handling, and rights attenuation should be retained. “Accepted” here means the mechanisms remain valid building blocks; it does **not** accept the existing F-1/F-2 closure claims until REV-01/REV-02/REV-05/REV-06 are repaired.

**Held pending corrective amendment:**

```text
8713271d..8c9401ee
```

This is Phase 19.8–19.9 (`3e951827`, `8c9401ee`). The shared pass and queue should be corrected forward rather than reverted, but F-3/A-19-1/A-19-5 closure is not accepted at `8c9401ee`.

No commit outside `62aa95a1..8c9401ee` was adjudicated by this review, and no missing VMX/SVM/IOMMU hardware implementation is included in the HOLD.