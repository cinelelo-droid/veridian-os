# PLAN-PHASE20 — R0.9 Convergence: Carry-over Burn-down + Invariant Audit

**Base:** `hoplite/parion-f1e092d0` @ `c9f3283` (Phase 19 closed —
final external verdict CONFORMANT `a7351c6`, accepted range
`8713271d..427c7405`, closure commit `c9f3283`).
**Gate:** R0.9 — Caps/IPC/MM audit (roadmap row: blocker =
invariantes/testes; prohibited = ABI freeze). Track C convergence gate
on the Kernel 1.0 critical path: R0.12 (ABI freeze) requires C+E.
**Trigger:** Phase 19 discharged the capability-space/DMA-domain half of
this audit surface under three external reviews. The remaining R0.9
surface — IPC paths under the generation-exact identity model,
scheduler placement invariants, and the non-DMA MM surface — has never
had an adversarial pass. The invariant ledger (`KERNEL_INVARIANTS.md`)
predates Phase 19 and no longer reflects the code.
**Carry-over absorption:** this phase owns the host-actionable Phase-19
carry-overs (G-19-2 evidence/doc disposition, C2-N1). The
hardware-gated items (A-18-a/c post-IR attach writer, F-8 fault-chain
caller, **G-19-2b** — the GuestMemory half of frame-unmap shootdown:
EPT/NPT guest-translation invalidation needs INVEPT/ASID machinery that
does not exist in software; disposed as hardware-gated by 20.2(c))
remain recorded constraints on future `iommu-program`/virtualization
work — no production stub may be created to fake them. G-19-1 receives
an architect ruling (20.4); its implementation is bound to the phase
that enables `iommu-program`.

## 20.0 Architect rulings (this plan)

### Ruling R-20-1 — reclaim execution context model (G-19-1 adjudication)

The Phase-19 drain shape (claim under `CAP_SPACE` → release → unlocked
software quiesce → reacquire → revalidate → free) is correct for the
non-blocking software body. When the body grows hardware work (DTE
re-point, domain-scoped IOTLB flush, bounded completion poll) it needs
IF=1 in a non-IRQ context where a bounded poll is legal.

**Ruled:** the target model is a **dedicated kernel reclaim thread** —
a kernel-owned execution context, scheduled like any TCB, that owns the
unlocked quiesce body. Drain points in caller context keep claim +
enqueue only; the reclaim thread performs the unlocked body and the
later revalidation pass re-observes completion generation-exactly.
Rejected alternatives: (a) blocking bounded poll inside the caller's
syscall context — syscall entry runs IF=0 on x86 (`SF_MASK`), and
enabling IF mid-syscall invades a context that was not designed for
interrupt re-entry; (b) softirq-style deferred work — this kernel has
no softirq layer and inventing one for a single consumer is unjustified;
(c) doing nothing and polling under `CAP_SPACE` — forbidden verbatim by
R0.6 §3.2.

**Status:** design ratified, implementation DEFERRED to the phase that
enables `iommu-program`. Building the thread today is speculative —
the software body is already legal in the opportunistic drain context.
This ruling is recorded in `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum by
20.4.

### Ruling R-20-2 — audit scope boundary

The 20.5 external audit covers the R0.9 surface NOT covered by the
Phase-19 reviews: IPC data paths (send/recv/call/reply cap resolution,
cap deposit, endpoint/notification lifecycle) under the
generation-exact model; scheduler placement invariants (SCHED-001/002);
the non-DMA MM surface (vmm/pmm/loader outside the `destroy_vspace`
path); plus a cheap completeness sweep for use-side resolvers that may
have missed the `cap_usable` migration. The Phase-19-covered surface
(cap lifecycle, reclaim, DMA domain, broker) is out of scope except as
interacting context. Findings become a corrective cycle (20.6+) exactly
as in Phase 19.

### Standing constraints (unchanged)

- No hardware, VMX/SVM/IOMMU/passthrough/multi-AP claims from host or
  TCG evidence. TCG `-smp` fixtures may produce runtime markers only.
- No `cargo fmt --all`.
- Generation-exact identity everywhere; no bare-ID use-side resolvers.
- Fail-closed: no silent omission, silent reclaim failure, silent
  authority loss.
- One sidecar per step under `kernel/logs/solo-integration/`.
- Ledger rows in this file per commit; one commit per step unless a
  step is trivially doc-only.

## Step table

| Step | Task | Depends |
|---|---|---|
| 20.0 | Architect: this plan + `RING0_ROADMAP.md` sync (Phase-19 row, next-phase pointer) | — |
| 20.1 | `KERNEL_INVARIANTS.md` refresh: re-evaluate every table row against post-Phase-19 source; mark CAP-001/002/003 discharged-with-evidence; annotate IPC-001..003 / SCHED-001/002 / MM-001/002 / VIRT-001/002 / DMA-001/002 with the real remaining gap. Output = the precise audit-scope list for 20.5 | 20.0 |
| 20.2 | G-19-2 disposition: (a) verify in source that `unmap_frame_translations`→`unmap_page`→`flush_vspace_invalidations_batched` already provides acknowledged cross-CPU invalidation for the VSpace half — correct the stale "local invlpg only" comments in `space.rs` and record the correction in the ledger; (b) produce TCG `-smp 4` runtime evidence for the frame-unmap shootdown path if the existing r01d fixture harness can drive it, else classify VALIDATION-ENVIRONMENT-LIMITATION with the exact reason; (c) document the GuestMemory (EPT/NPT) half as hardware-gated sub-item G-19-2b — guest-translation shootdown needs INVEPT/ASID machinery that does not exist in software | 20.1 |
| 20.3 | C2-N1: distinguish never-registered from destroyed VSpace in the registration record (tri-state or equivalent), so `delete_thread`'s stack-skip and `unmap_frame_translations`' dead-owner record-drop are precise. If the never-registered-live case still defers correctly, implement the distinction anyway and document the deferral contract; it must not silently conflate | 20.1 |
| 20.4 | Ruling R-20-1 write-out: `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum + `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` §7 row update (G-19-1 = ratified context model, implementation deferred to iommu-program phase) | 20.0 |
| 20.5 | GLM-5.3 external adversarial audit of the R0.9 surface per R-20-2 scope; report file `AUDIT-EXTERNAL-PHASE20-*.md` — **done: HOLD — CORRECTIVE CYCLE** (`c3a9189d`, `AUDIT-EXTERNAL-PHASE20-2026-09-12.md`): 5 HIGH (F-20-1..5) + 4 MEDIUM (F-20-6..9) + 1 LOW (F-20-10). Phase-20 delta itself verified sound; all findings are pre-existing surface. Re-opened for the ledger: CAP-001/002/003 (F-20-2 carve-out), SCHED-002, MM-001/002, IPC-001/003, R0.1D bounded contract | 20.2 + 20.3 |
| 20.6a | F-20-2: generation-exact root identity — thread `ObjectHandle`/`Capability` (not bare `object_ref`) into the ~20 delayed-hold CAP_SPACE arms + `retype_into_slot`'s `source_untyped_id`; re-check `slot_matches_handle`/`cap_usable` in-hold before resolving the root; ownership compares take handles | 20.5 |
| 20.6b | F-20-1: gate the timer-expiry `push_ready_back_inner` on `is_ipc_timeout`; add `Ready && !is_migrating` filter to the work-steal candidate scan; regression: armed-then-delivered IPC leaves `ready_count` unchanged at deadline | 20.5 |
| 20.6c | F-20-3 + F-20-10: serialize `destroy_vspace` under `PAGE_TABLE_EDIT_LOCK` (or equivalent lifecycle lock) with liveness re-validation under it; implement the reserved PMM `DoubleFree`/ownership detection (bitmap or membership) as the safety net | 20.5 |
| 20.6d | F-20-4 + F-20-9: durable "shootdown-pending" state on the frame-mapping record — re-drive re-attempts the shootdown instead of `translate→None` dropping the record; `map_page` propagates `ShootdownFailed` after rolling back the just-installed PTE (no userspace-reachable panic) | 20.5 |
| 20.6e | F-20-5: `add_mapping` becomes fallible — pre-check capacity before `map_page` commits, or roll back the map on failure; 5th mapping must fail the syscall with no committed PTE | 20.5 |
| 20.6f | F-20-6/7/8: drain-and-fail waiters on endpoint/notification destroy (typed error wake — no permanent lost wakeup); `SYS_SIGNAL` pop+consume atomic under one hold + dying-filters ported to notification queues; IPC commit-window: peer state rechecked under the deposit/`set_pending_ipc` hold, `pending_ipc` consumed and `reply_thread` cleared on the timeout-resume path | 20.5 |
| 20.6g | Harness hygiene: make the host suite reliable under parallel runs (the 13 parallel failures are shared-state pollution — each test passes isolated/`--test-threads=1`) or gate the suite on the serial result; a flaky gate will eventually hide a real failure | 20.5 |
| 20.7 | GLM-5.3 re-review of the corrective cycle + R0.9 gate re-verdict | 20.6a–g |
| 20.x | Closure: verdict hand-off, docs sync, full verification matrix, ledger close | all |

## Evidence discipline

Same as Phase 19: host software-model evidence, source gates where the
production body is not host-compilable, mutation-sensitive tests,
explicit honest-gap statements in every sidecar and ledger row.

## Ledger

| Step | State | Summary | Sidecar | Verification |
|---|---|---|---|---|
| 20.0 | done | this plan + roadmap sync | — | architect |
| 20.1 | done | `KERNEL_INVARIANTS.md` re-evaluated row-by-row vs post-19 source: CAP-001/002/003 discharged-with-evidence (A-19-4 rights masking, generation-exact revoke + CDT edge, `cap_usable` resolvers — commits/tests cited); IPC/SCHED/MM/VIRT/DMA real remaining gaps annotated; terminal "R0.9 audit scope" list emitted for 20.5 (incl. the MM-002 re-drive edge found during the re-read) | `kernel/logs/solo-integration/r20-1-invariants-refresh.cmd.txt` | doc review only; anchors verified in source at `707ba97` |
| 20.2 | done | G-19-2 disposed: (a) source verification CONFIRMED `unmap_frame_translations`→`unmap_page`→`flush_vspace_invalidations_batched` delivers acknowledged cross-CPU invalidation — stale "local invlpg only" comment in `space.rs` corrected; (b) TCG `-smp 4` runtime PASS for the `unmap_page`→shootdown leg (7/7 normal markers + terminal timeout markers; `verify-r01d-log.ps1` PASS; logs+ESP under `kernel/logs/r20-2/`), caller leg (`unmap_frame_translations` on a foreign VSpace) classified VALIDATION-ENVIRONMENT-LIMITATION — no runtime fixture can construct the FrameObject/mappings topology; (c) guest EPT/NPT half recorded as hardware-gated sub-item **G-19-2b** (no INVEPT/ASID machinery exists) | `kernel/logs/solo-integration/r20-2-g19-2-disposition.cmd.txt` | kernel build ×2 clean; QEMU-TCG `-smp 4` ×2 + `verify-r01d-log.ps1` PASS |
| 20.3 | done | C2-N1 resolved: `VSpaceRegistration` tri-state (`Registered`/`Destroyed`/`NeverRegistered`) in `mm/vmm.rs` + bounded 64-slot destruction-tombstone ring (eviction degrades to NeverRegistered — conservative); `destroy_vspace` tombstones every destroyed root; `register_created_vspace` clears recycled tombstones; `unmap_frame_translations` RETAINS on NeverRegistered (was: silently dropped record → frame freeable under an unproven live translation); `delete_thread` skips with distinct log per class; deferral contract documented (resolves via `destroy_vspace` tombstone; permanent non-resolution = bounded leak, fail-closed). Host mirror + `r20_c2n1` (7 tests); `r19_vspace_b2` source pin updated to the new check | `kernel/logs/solo-integration/r20-3-c2n1.cmd.txt` | `cargo check` clean ×4 profiles; host suite 1166/0/19 (+7 new), 19 doctests |
| 20.4 | done | R-20-1 written out: `R0_6_IOMMU_DESIGN.md` §3.2.1 addendum (dedicated kernel reclaim thread — IF=1 non-IRQ, owns the unlocked quiesce body; caller drain = claim+enqueue; generation-exact revalidation; rejected alternatives recorded; implementation DEFERRED to `iommu-program`); `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` §7.2 A-19-1 + §7.3 G-19-1 rows updated; §7.3 G-19-2/C2-N1 rows annotated with their 20.2/20.3 dispositions | `kernel/logs/solo-integration/r20-4-r20-1-writeout.cmd.txt` | doc-only; ruling text mirrors the R-20-1 plan verbatim |
| 20.6a | done | F-20-2 closed: all ~20 capability-bearing CAP_SPACE entry points take `ObjectHandle` + `slot_matches_handle` gate first-statement inside the hold (VM_*/VCPU/GMEM, DMA_DOMAIN_*, virtio+vm-authority bind, `caller_has_tcb_write_cap_for_vspace`); `retype_into_slot` gates root AND source-Untyped handles (wrapper `cap_usable`s both); IPC fastpaths carry `cap.object_handle()` into new `lookup_slot_cap_gated` (TCB-read→try_lock window closed); ownership stamps (`FrameObject.owner`, `FrameMapping.mapper`, `VSpaceRecord.owner`) are `ObjectHandle` — comparisons are full id+gen equality; host mirror + ~90 fixtures migrated via `cnode_h`/`untyped_h` live-handle adapters; NEW `r20_f20_2` (4 tests): recycle bumps gen, all gates refuse stale handle, zero-mutation proofs, recycled source refused, live post-recycle works | `kernel/logs/solo-integration/r20-6a-f20-2-root-identity.cmd.txt` | `cargo check` clean ×3 profiles (default/iommu/virtio); host suite 1170/0/19 (+4), 19 doctests |
| 20.6b | done | F-20-1 closed: expired-timer drain extracted to `drain_expired_timer_events` — ready-queue push gated on `is_ipc_timeout` (stale event for a delivered/Running thread no longer ghost-enqueues; SCHED-002); steal-candidate scan in `handle_pull_task_ipi` now requires `state==Ready && !is_migrating` + affinity; bringup self-test `test_ipc_timeout_stale_event` proves ready_count unchanged on stale event + exactly-once enqueue on real timeout; 20.6a follow-up: `a2_cspace_destroy_self_test` (bringup-self-tests gated) migrated to the `&Capability` retype signature missed by that profile sweep | `kernel/logs/solo-integration/r20-6b-f20-1-timer-ghost.cmd.txt` | `cargo check` clean ×3 profiles (default/virtio/bringup-self-tests); TCG -smp 2 boot: `[F201] PASS`, zero panics, workload clean (log sha256 9c4b3142…); host 1170/0/19 |
| 20.6d | done | F-20-4 closed: `FrameMapping.shootdown_pending` — a record whose PTE was cleared but whose shootdown timed out is re-driven via `PageTableManager::retry_vspace_shootdown` on the next reclaim pass (ACK⇒drop, timeout⇒retain-forever bounded leak, Destroyed-owner⇒tombstone drop); pending marked in `unmap_frame_translations` AND both syscall ShootdownFailed arms; R0.1D contract documents wedged-CPU semantics. F-20-9 closed: `map_page` timeout → PTE rollback + local invlpg + `Err` (was panic); `TLB_TEST_FORCE_TIMEOUT` seam + `[F209]` self-test; host mirror `SHOOTDOWN_WEDGED` + `r20_f20_4` (2 tests) | `kernel/logs/solo-integration/r20-6d-f20-4-f20-9-redrive.cmd.txt` | `cargo check` clean ×3 (default/virtio/bringup-self-tests); host 1176/0/19 (+2), 19 doctests; TCG -smp 2: `[F209]`+`[F201]` PASS, A1 destroy PASS, zero panics (sha256 f5c3ace6…) |
| 20.6e | done | F-20-5 closed: `add_mapping` → `Result` (was silent drop at MAX_MAPPINGS=4 AFTER the PTE commit → live PTE with no record → freeable-while-mapped); `has_mapping_capacity` pre-check BEFORE `map_page` in both map arms (SYS_FRAME_MAP, SYS_VSPACE_MAP_FRAME) + defensive post-map PTE rollback on `Err`; `r20_f20_5` proves the 5th insert is refused with the record set unchanged | `kernel/logs/solo-integration/r20-6e-f20-5-add-mapping.cmd.txt` | `cargo check` clean; host 1177/0/19 (+1), 19 doctests |
| 20.6f | done | F-20-6/7/8 closed: drain-and-fail on endpoint/notification free (NEW `SYS_ERR_OBJECT_DESTROYED = u64::MAX-10`, user-approved ABI); atomic `signal_and_consume` + T2 dying filters on notification queues; `commit_pending_ipc`/`commit_reply_link` atomic recheck+commit; `take_ipc_timeout`/`take_ipc_object_destroyed` consume-and-clear leftovers | `kernel/logs/solo-integration/r20-6f-f20-6-7-8-ipc-lifecycle.cmd.txt` | host 1183/0/19 (+6), 19 doctests; TCG `[F208]` PASS |
| 20.6g | done | Harness hygiene: single `HARNESS_TEST_LOCK` replaces 31 per-module TEST_LOCKs (cross-module races on CDT/PMM/BOOT_INFO/THREADS/vmm/drain state); `acpi::TABLE_POOL` → phys-keyed BTreeMap so phase3 set_table can't collide; `test_bootstrap_devices` runs on a 16 MiB spawned stack; lib.rs header documents external invocation + `RUST_MIN_STACK=8MiB` | `kernel/logs/solo-integration/r20-6g-harness-hygiene.cmd.txt` | parallel `cargo test` 1183/0/19 + 19 doctests ×3 consecutive |
| 20.6c | done | F-20-3 closed: `destroy_vspace` holds `CAP_SPACE` → `PAGE_TABLE_EDIT_LOCK` across classify+walk+frees+tombstone (consistent with the existing `CAP_SPACE`→EDIT edge from `free_frame_object`); `cap_owns_phys` queried on the held guard; tombstone re-check inside the hold refuses a serialized second destroy before reclaim. F-20-10 closed: `BuddyAllocator` gains a managed-segment `NotOwned` oracle + carved allocated-frame bitmap (`finalize_detector` wired to `set_direct_map_ready`; seeded all-allocated then free-list walk) — `free` returns `NotOwned` (misaligned/foreign) and `DoubleFree` before mutating; mirror `destroy_vspace` returns `Result`; NEW tests: 3 PMM detector + 1 double-destroy refusal | `kernel/logs/solo-integration/r20-6c-f20-3-f20-10-destroy-pmm.cmd.txt` | `cargo check` clean ×2 (default/virtio); host serial 1174/0/19 (+4), 19 doctests; TCG -smp 2 boot: detector live (56891 frames), `[A1] vspace destroy PASS`, all self-tests green, workload clean |
| 20.7 | done | C1 re-review `cc2724f`: **CONFORMANT WITH REQUIRED FOLLOW-UPS** — F-20-1..7/9/10 closed with mutation-failing tests; F-20-8 primary mechanism closed but one unclosed slice: NF-C1-1 (cap deposit before commit, no rollback on commit refusal — SYS_SEND + SYS_CALL). ABI amendment A-20-1 conformant (one discriminant, both twins, gated). No new defects. Accepted range `2f83a9bf..9e3061e3` | `REVIEW-EXTERNAL-PHASE20-C1-2026-09-12.md` | reviewer re-ran: serial 1183/0/19, parallel 1183/0/19 (hygiene fix holds), doctests 19, abi_gates 5/5, b1 19/19, r19 89/89, r20 21/21 |
| 20.8 | done | NF-C1-1 closed by construction (`1732597d`): `CapabilitySpace::ipc_deposit_and_commit` runs recheck → plan → deposit → commit inside one `CAP_SPACE → THREADS[peer]` hold — the timeout/destroy path needs the same peer lock, so the window is eliminated, not patched. `deposit_ipc_caps_transactional` hardened to true all-or-nothing (mid-loop CDT failure revokes the prepared prefix; inserts only after every fallible point). 8 delivery arms converted; `try_deposit_received_caps` deleted; early `reply_thread` write removed. `r20_nf_c1_1` 6 tests (mutation-verified: disabling the in-hold recheck fails 2) | `kernel/logs/solo-integration/r20-8-nf-c1-1-deposit-commit-atomicity.cmd.txt` | host 1189/0/19 (+6), 19 doctests, check ×3 clean; TCG -smp 2 `[C1-1]` PASS + F201/F208/F209 intact |
| 20.9 | done | C1 follow-up re-review `9c5ef7a`: **CONFORMANT** — NF-C1-1 closed by construction; no residual deposit sites; no new findings; **all R0.9 invariants evidence-backed with no residual caveat** (IPC-003/IPC-004 fully closed). Accepted range `cc2724f..1732597d` | `REVIEW-EXTERNAL-PHASE20-C1F-2026-09-12.md` | reviewer re-ran: serial 1189/0/19, doctests 19, r20 27/27, abi_gates 5/5, b1 19/19, r19 89/89 |
| 20.x | done | **PHASE 20 CLOSED — R0.9 gate discharged.** Verdict trail: C1 HOLD (10 findings, `c3a9189d`) → corrective cycle 20.6a–g (`7ff785e..c64b6ae`) → C1 re-review CONFORMANT-WITH-FOLLOW-UPS (`cc2724f`) → NF-C1-1 fix (`1732597d`) → C1F re-review CONFORMANT (`9c5ef7a`). Final accepted range: `707ba970..1732597d`. Evidence: all host software-model + TCG `-smp 2/4` markers; no hardware claims. Residual carry-over unchanged: G-19-1 (ruled, impl deferred to `iommu-program`), G-19-2b (EPT/NPT shootdown — hardware-gated), A-18-a/c + F-8 (post-IR attach/fault paths — hardware-gated) | — | architect closure |
