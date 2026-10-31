# PLAN-PHASE19 — Foundation Repair

**Base:** `hoplite/parion-f1e092d0` @ `4f9e1e4` (audit report `3dbf718` +
design proposal `4f9e1e4`, external, on branch `audit/external-2026-09-10`,
merged ff).
**Trigger:** `AUDIT-EXTERNAL-2026-09-10.md` — external adversarial audit,
16 confirmed findings (F-13 refuted by triage), two criticals in the
lifecycle plumbing that the R0.6 surface composes onto.
**Design:** `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` (R-19-1/2/3).

## 19.0 Architect verdict on the design proposal — **RATIFIED-AMENDED**

Reviewed clause by clause against the audit evidence and the ratified
contracts. The three repairs are sound: the dual-generation argument in
§1.2 (neither `object_gen` nor `cdt_gen` subsumes the other — the
revocation-revival counterexample is correct), `RegistrySlot<T>` +
`ObjectHandle` making migration compiler-driven, `ParentRef` in the slot
header (not `FrameObject`, because retype produces non-Frame objects),
`UntypedProvenance` closing the *unreported* device-range free
(space.rs:711-764 device untypeds → `PMM::free` at :2997 — verified real),
the terminal untyped rank (A-19-2), and — the sharpest call — Phase
A/Phase B revocation split (§3.4): **refusable revocation would let a
non-cooperating holder veto its own revocation**, which inverts the
security property the CDT exists to provide. Rejected alternatives are
argued correctly, including sweep-only (restores the invariant by
convention, not structure) and synchronous quiesce under `CAP_SPACE`
(forbidden by R0.6 §3.2 verbatim).

### Rulings on §4's open questions

1. **Generation width → `u32`, retire-not-wrap.** Ratified. The u16 DoS
   arithmetic (~10^6 cycles to permanently kill a slot) is decisive; u64
   is not worth +1 MiB. `const_assert!` on `size_of::<Option<Capability>>()`
   is the first implementation step.
2. **A-19-1 scope → revoke trigger only.** `destroy_cspace` keeps
   refuse-with-zero-mutation (R-16-1) — a live caller exists to be told
   "quiesce first". The §3.10 `SYS_PROCESS_EXIT` pending-exit rollback gap
   is a separate defect: fix it regardless (record pending exit after
   destroy, or release on the error path).
3. **`EXECUTE` on `Untyped` → stays out of the intersection.** It has no
   defined meaning there; inventing one silently is worse than
   under-reaching. Recorded as a deferred contract question — a future
   amendment may define it ("may produce executable frames") and add it to
   the intersection, or strip it from the Untyped legal mask.
4. **PMM free bitmap → deferred.** Land typed `PMM::free` (`Result`,
   `PmmError`) now. When the bitmap lands, size it from the boot memory
   map's highest managed frame at init — not a compile-time constant.
5. **Reclaim drain context → option 3 this phase** (opportunistic drain at
   the top of `SYS_CNODE_REVOKE` / `SYS_PROCESS_EXIT`, before `CAP_SPACE`).
   The dedicated reclaim thread (option 1) is scheduler-visible and gets
   its own design gate later. Idle-path drain (option 2) may be added as
   a second drain point.
6. **`lookup_cap_in_cnode` → delete.** Zero callers, bypasses the guard
   walk — a loaded footgun for the first future caller.
7. **Broker identity → parallel epoch scheme now.** Per-device
   `attachment_epoch` bumped by `clear_dma_attachment`/`revoke_device`
   (F-9); domain-side epoch owned by `DmaDomainObject`, not borrowed from
   the device cycle (F-10); `Failed` made terminal + `revoke_device` state
   guard + `Revoked → Provisioned` documented (F-11). Unifying with
   `ObjectHandle` crosses the broker/kernel boundary — separate step.

### Additional items folded into scope (from the audit + proposal)

- **B-4 — CONFIRMED REAL (third critical).** `INVESTIGATION-B4-CSHARING.md`
  (`d8c7554`): `SYS_PROCESS_EXIT` destroys the CSpace root but selects
  threads to stop by `vspace_root` comparison (`syscall/mod.rs:1071-1078`)
  — a sibling sharing the CSpace on a different VSpace escapes the scan,
  and `destroy_cspace` frees the `VcpuObject` while another thread holds
  the raw pointer from `vcpu_run_prepare`. Sharing is the norm:
  `SYS_TCB_CREATE` hands the child the parent's root; `SYS_TCB_CONFIGURE`
  installs any `CNode` cap with `READ` as another thread's root
  (`:1534-1541`). Reachable on multi-CPU only (the window runs IF=0).
  **Ordering consequence:** R-19-3 wiring reclaim into `CNode::revoke`
  creates a *second* trigger for the same window — `revoke_cap_in_slot`
  has no sibling gate at all. Therefore the `active_vcpu` check moves into
  `park_preflight` itself (where both triggers reach it) **before** step
  19.7, and a CSpace-keyed sibling gate in `SYS_PROCESS_EXIT` lands
  independently as the immediate B-4 fix.
- **Interrupt-context `CAP_SPACE`:** IRQ handlers reach a blocking
  `CAP_SPACE.lock()` (vector 32 timer → `with_notification_mut` at
  space.rs:2686 — verified). Safe today only because every critical
  section runs IF=0, unasserted. Add
  `debug_assert!(!interrupts_enabled())` to the `CAP_SPACE` wrappers.
- **B-3:** consume the `latched` list from `park_preflight` — two dead
  error returns would leak `dying` latches if the bounds ever moved
  (R-19-2 deletes one outright).
- **B-2:** transient `dying` observable by `VcpuObject::run` — document;
  low.
- **VM_AUTHORITY_TAG is a third reuse channel** with no epoch — flagged
  for a later phase, not this one.
- **Small findings queue:** F-6/A-18-b (pin register maps incl. the
  `SYS_DMA_MAP` doc/dispatch transpose), F-16 (detach cfg polarity), F-17
  (typed check vs `debug_assert!` in the IOMMU drivers), F-14/F-15
  (`pi-inheritance-order` lock cycle + unlink rollback — opt-in feature),
  F-12 (test repairs: real overflow, exact-unmap, rank-order event log,
  stale-cap refusal, guard-deletion run).

## Step structure (dependency order, per §6 of the proposal)

| Step | Content | Depends on |
|---|---|---|
| 19.1 | B-4 investigation — **REAL** (`INVESTIGATION-B4-CSHARING.md`, `d8c7554`) | — |
| 19.2 | **B-4 immediate fix:** CSpace-keyed sibling gate in `SYS_PROCESS_EXIT` (destroy refuses while a same-*CSpace* sibling is alive/running — not same-VSpace); plus `active_vcpu` consultation moved into `park_preflight` so BOTH reclaim triggers (destroy now, revoke at 19.8) are gated. Regression test: cross-VSpace sibling holding the same root refuses exit | — |
| 19.3 | R-19-1 mechanics: `RegistrySlot<T>`, `ObjectHandle`, `Capability` +2×u32, `is_valid_at`, tuple returns — **stamp, don't check**; suite green | — |
| 19.4 | R-19-1 enforcement: checks in `lookup_slot_cap` + reference predicates + `destroy_cspace` foreign sweep + `r19_identity_*` tests. **F-1 closes.** | 19.3 |
| 19.5 | B-3 fix (consume `latched`); typed `PMM::free` + `UntypedProvenance` (device-range free closes) | 19.3 |
| 19.6 | R-19-2 parentage + rank-6 untyped (A-19-2) + `r19_untyped_*` tests. **F-2, F-7 close.** | 19.4 |
| 19.7 | Rights masking (A-19-4): `created_cap_rights`, thread authority rights into retype. `r19_rights_*`. **F-5 closes.** | 19.4 |
| 19.8 | R-19-3 reclaim pass + orphan sweep + deferred queue + drain (A-19-1, A-19-5). **F-3, F-4 close.** | 19.2 + 19.6 |
| 19.9 | R-19-3 tail: `PENDING_RECLAIM` + opportunistic drain + `SYS_ERR_RECLAIM_RETAINED` (A-19-5) | 19.8 |
| **19.C corrective cycle** | **External review `9c360748` returned HOLD — see `REVIEW-EXTERNAL-PHASE19-FOUNDATION-2026-09-11.md`. Accepted range: `62aa95a1..8713271d` (mechanisms); `8713271d..8c9401ee` held pending corrective amendment.** | — |
| 19.10 | ~~REV-06 + REV-04: generation-authoritative reclaim~~ **done** — `slot_matches_handle` before every preflight/pin/reference/free action; free helpers and `park_preflight`/`reclaim_pins`/reference predicates consume `ObjectHandle`; dedup by `(type, id, generation)`; valid-cap check BEFORE pin classification/enqueue AND before drain-time quiesce (a non-last revoke must not mutate object lifecycle). Tests: `r19_reclaim_a3::stale_candidate_cannot_preflight_or_free_recycled_slot`, `non_last_active_domain_is_not_queued_or_quiesced_after_next_drain` | 19.9 |
| 19.11 | ~~REV-02 + REV-05: complete non-cap pin inventory on EVERY trigger~~ **done** — `pin_check` asymmetry removed; `reclaim_pins` runs at free time for every candidate on every trigger and RETAINS (never refuses); destroy's refuse-preflights (TCB, A-16-5, park gate) unchanged; co-candidate pins resolved by ranked order (no exclusion logic). Frame/IoMem live mappings resolved by **unmap-then-free** (ruling 9): `unmap_frame_translations` tears down recorded VSpace translations (CREATED_VSPACES liveness, `unmap_page` + acknowledged invalidation; dead owner = stale record dropped; ShootdownFailed/mismatch = retain) and gmem `frame_ref` mappings before the slot clears; `dma_ref_count` check follows. Tests: `vspace_mapped_frame_is_unmapped_before_free`, `gmem_mapped_frame_is_unmapped_before_free`, `destroy_of_foreign_gmem_cap_retains_live_vm_gmem` | 19.10 |
| 19.12 | ~~REV-01 + REV-10: use-side identity — generation-aware resolvers (`with_endpoint_mut`, `with_notification_mut`, `with_frame_mut`, `with_tcb_object_mut`, `cnode_radix_bits`, root-CNode validation) take `ObjectHandle`/`Capability` and revalidate object+edge under the use-side `CAP_SPACE` hold; TCB `fault_handler` and `BOUND_INTERRUPTS` store exact handles, not bare ids; VirtIO handoff installs through `insert_cap_slot` so the cap carries a CDT edge~~ **done** | 19.10 |
| 19.13 | ~~REV-03 + REV-07 + REV-09: generic orphan progress + structural queue + complete A-19-5 — `orphan_work_pending` set on candidate/worklist truncation and any non-domain retention; every ratified drain point runs a bounded `orphan_sweep` until a complete pass or budget exhaustion; queue keyed by registry slot id (stale generation replaced/purged, never two entries per slot); enqueue returns an outcome; every failed free helper and omission increments `retained`; revoke-mode `reclaim_pass` is infallible at the interface~~ **done** | 19.10 + 19.11 |
| 19.14 | ~~REV-08: ratified drain shape — claim a generation-exact entry under `CAP_SPACE`, release, run the (software-only today) quiesce body, reacquire, revalidate, free. The body MUST stay non-blocking; the IF=1 non-IRQ context for hardware DTE/flush/poll is bound to the reclaim-thread gate — recorded as open item G-19-1 and re-adjudicated before `iommu-program` is enabled~~ **done** | 19.13 |
| 19.15 | ~~Test honesty (§8.3 remainder): replace duplicate-only overflow test with distinct objects; IoMem same-slot reuse generation test; foreign-IoMem-parent PMM-absence test; `dma_domain_create` CDT-exhaustion rollback test; ABI twin value-equality gate (not just name-set); real bootstrap-profile test; `all_six_retype_products_stamp_exact_parent` table-driven~~ **done** | 19.10–19.14 |
| 19.16 | ~~GLM-5.3 external re-review of `8713271d..<tip>`~~ **done — HOLD** (second corrective cycle required): REV-01/03/05/06/07/08/09/10 + Q-1..Q-5 verified closed; REV-02 closed for the reclaim path; REV-04 closed for domains but the generic referenced-skip regressed the vCPU unlatch. NEW-1 (high, 19.10 regression): referenced Vcpu/Vm candidates keep `dying` — arm-level unlatches are dead code. NEW-2 (high, pre-existing undispositioned): `destroy_vspace` PMM-frees cap-owned leaves at order 0 + stack page double-freed across `destroy_vspace`/`delete_thread`. NEW-3 (medium, SMP-latent): `ORPHAN_WORK_PENDING` clear races a mid-revolution set behind the cursor | 19.15 |
| **19.C2 corrective cycle** | **Second corrective cycle — `REVIEW-EXTERNAL-PHASE19-CORRECTIVE-2026-09-11.md` (`7785f0e6`): accepted range `8713271d..7785f0e6` as mechanisms; F-1 + A-19-5 closure accepted; F-2 and F-3/A-19-1 closure withheld pending NEW-1..NEW-3.** | — |
| 19.16a | ~~NEW-1: unlatch `dying` in the generic referenced-skip — Vcpu candidates clear their own latch; Vm candidates clear every `vcpu_table` latch (single point, before `continue`); the arm-level copies become unreachable and are removed~~ **done** | 19.15 |
| 19.16b | ~~NEW-2: `destroy_vspace` never PMM-frees a cap-owned leaf — leaf phys matching a live `FrameObject` (or inside a live untyped range) is skipped; kernel-provisioned leaves (stack etc.) free exactly once; `delete_thread` skips the provisioned-stack unmap/free when its VSpace is already dead (destroy_vspace owns every leaf at process teardown)~~ **done** | 19.15 |
| 19.16c | ~~NEW-3: orphan-work signal becomes an epoch+pending word — setters bump atomically; the drainer's clean-revolution clear is a CAS that fails if any set landed mid-revolution (behind the cursor included)~~ **done** | 19.16a |
| 19.16d | ~~GLM-5.3 re-review of the NEW-1..NEW-3 fixes + the accepted range~~ **done — CONFORMANT WITH REQUIRED FOLLOW-UPS**: NEW-1/2/3 closed; accepted range → `6c34c2e7`; F-2/F-3/A-19-1 closure restored. Follow-ups landed: C2-H1 vmm.rs LF renormalization (`6cf7aa2`); C2-N2 translate-before-unmap in `unmap_frame_translations` + stale doc refs (`86347b2`); C2-N1 (never-registered vs destroyed VSpace conflation) accepted as documented deferral — the stack page is freed when the VSpace dies | 19.16a–c |
| 19.17 | ~~Broker epochs (F-9/F-10/F-11) per ruling 7~~ **done** — per-device `attachment_epoch` (monotone, bumped by clear+revoke) + `attachment_domain` binding record; `DeviceAttachmentToken` carries domain-epoch `generation` + `attachment_epoch` (T1≠T2 on re-issue); `issue_dma_attachment` validates the presented token against the live `DmaDomainObject::broker_token()` and owns the §6.6 elsewhere-guard; detach is (device,domain,generation)-scoped; `revoke_device` is Bound/Active-only, `release_provisioned` is the Provisioned→Unprovisioned exit, `Failed` terminal (bootstrap no longer launders it); `Revoked→Provisioned` documented | 19.16d |
| 19.18 | Small findings queue (F-6, F-12, F-16, F-17, F-14/F-15) | 19.16d |
| 19.19 | ~~Closure: docs sync, ledger, full verification, verdict hand-off~~ **done** — verdict CONFORMANT (`a7351c6`), Phase 19 closed; carry-over open items listed below the ledger | all |

### Rulings added by the corrective cycle (external review `9c360748`)

8. **Pin asymmetry abolished; pins retain on every trigger.**
   `reclaim_pins` runs at free time for every candidate on every
   trigger — destroy included (`pin_check` asymmetry removed). A pin is
   *retain* semantics on all triggers: the object survives, the dead cap
   is gone either way. The destroy trigger's EXISTING refuse-preflights
   (TCB-present, DmaDomain A-16-5 eligibility, vCPU park gate) are
   unchanged — they gate the object's *own* transient state, which the
   caller can resolve and retry. Foreign-ownership pins
   (`GmemOwnedByLiveVm`, `CspaceRoot`, `DmaRefCount` by a non-candidate
   domain, `UntypedChildren` by a live foreign child) must NOT refuse a
   destroy — the caller cannot repair a pin it does not own. Co-candidate
   pins need no exclusion logic: pins are re-checked at free time and
   the ranked order resolves them (Vm rank 2 before GuestMemory rank 4).
9. **Mapped frames are unmapped, not merely pinned.** At rank-5
   `free_frame_object`, before the slot clears: (a) walk
   `frame.mappings` and tear down each recorded user-VSpace translation
   (`vmm` unmap + record removal + local `invlpg`; cross-CPU shootdown
   deferred to the SMP gate, `G-19-2`); (b) scan the GuestMemory table
   and remove any mapping whose `frame_ref` names this frame's live
   handle. A stale entry naming a dead owner is skipped. This closes the
   dangling-PTE window while preserving teardown liveness — a foreign
   mapping the cap owner cannot remove must not block reclaim.
10. **A-19-5 completeness.** `retained` counts every Phase-B omission and
    failure: truncated candidates, failed free helpers, backend refusals,
    pins. Revoke-mode `reclaim_pass` is infallible at the interface —
    internal `Err` folds into retained/orphan work, never into silent 0.
11. **Queue keyed by slot.** `PENDING_RECLAIM` occupancy is one entry per
    registry slot id; a stale generation is replaced/purged under
    `CAP_SPACE`, never coexisting with a live one. Enqueue returns an
    outcome; a capacity refusal sets `orphan_work_pending`.
12. **Drain shape is claim → release → quiesce → reacquire → revalidate →
    free.** The quiesce body runs with no `CAP_SPACE` held and MUST stay
    non-blocking software-only until the reclaim-thread gate provides an
    IF=1 non-IRQ context (open item G-19-1; re-adjudicated before any
    `iommu-program` enablement). `drain_pending_reclaim` may never be
    called from an IRQ handler — assert this.

## Rules (carried, verbatim in force)

- One commit per step; sidecar per step; ledger in the same commit.
- Amendments are marked `A-19-x`; ratified body text stays verbatim.
- Failing test first for every fix; never weaken a test.
- No `iommu-program`/`iommu-program-confirm` in any default profile; no
  passthrough; no hardware claims.
- No new feature flags beyond `pmm-free-bitmap` (deferred, ruling 4).
- `#[cfg(test)]` helpers stay test-only.
- STOP-and-report on any contradiction with ratified text.

## Host-gated opens (unchanged, verbatim)

1. KVM/multi-AP PI donation/ordering under contention.
2. I.3B multi-AP KVM matrix (WS4-CANON-1 + T1 storm).
3. Real `vmlaunch`/`vmrun`, INVEPT/SVM ASID flush, cross-CPU `vmclear`,
   multi-AP §9 teardown (R0.5 §7.5).
4. Any AMD-Vi hardware programming or DMA fault evidence.
5. `F-15-2` (per-device DTE on hardware) and `F-15-12` (real AMD-Vi
   hardware test) — the contract paths land there; the hardware half does
   not.

## Carry-over open items at Phase 19 close (2026-09-11, `427c7405`)

Explicit carry-over list from the closure verdict (`a7351c6`). Owners:
Phase 20+ unless stated otherwise.

1. **G-19-1 — hardware quiesce context.** The drain's unlocked quiesce body
   is software-only; the per-device DTE/context re-point, domain-scoped
   IOTLB flush, and bounded completion poll require an IF=1 non-IRQ
   reclaim-thread context. Re-adjudicate **before** any `iommu-program`
   enablement (ruling 12; `R0_6_IOMMU_DESIGN.md` §3.2.1).
2. **G-19-2 — cross-CPU shootdown wiring for frame unmap.** Ruling 9's
   `unmap_frame_translations` issues local invalidation only; cross-CPU
   shootdown wiring lands with the SMP gate.
3. **C2-N1 — unregistered-vs-destroyed VSpace deferral class.** A
   never-registered (or `CREATED_VSPACES`-full) but live VSpace defers
   stack-leaf and frame-record reclamation to VSpace death (accepted
   deferral, review `b029a611`). Distinguish record-cleared from
   never-registered, or document the deferral contract, when a production
   writer for unregistered VSpaces exists.
4. **A-18-a — post-IR attach wiring.** `issue_dma_attachment` has no
   production call site; when the post-IR attach success path is
   implemented it must mint via `issue_dma_attachment(device,
   domain.broker_token())` before recording `attached_devices`.
5. **A-18-c — `attached_devices` production writer.** None exists; the
   §6.6 guard and detach success path are host-fixture-only until the
   post-IR attach path lands (A-18-a).
6. *(A-18-b — discharged by 19.18a: register maps for the whole R0.6 DMA
   block pinned in the shared ABI twin; listed for completeness.)*
7. Deferred contract questions carried unchanged: `EXECUTE` on `Untyped`
   (ruling 3), PMM free bitmap (ruling 4), reclaim drain thread / idle-path
   drain point (ruling 5), broker `ObjectHandle` unification (ruling 7),
   VM_AUTHORITY_TAG epoch, B-2 transient `dying` documentation.

## Execution ledger

| Step | Status | Artifacts | Sidecar | Verification |
|---|---|---|---|---|
| 19.0 | done | `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` RATIFIED-AMENDED; this plan | — | architect review of the 1622-line proposal; F-1/F-2/F-3/F-4/F-5/F-6/F-9/F-10/F-11/F-16 verified in code; F-13 refuted; Appendix-B interrupt claim verified at `space.rs:2686` + `syscall/mod.rs:5175-5192` |
| 19.1 | done | `INVESTIGATION-B4-CSHARING.md` (`d8c7554`, external) — verdict **B-4 REAL** | — | architect re-verified: vspace-keyed sibling scan vs cspace destroy (`syscall/mod.rs:1071-1078`), `SYS_TCB_CONFIGURE` CNode-cap install (`:1534-1541`), `delete_thread`/`active_vcpu` gating (`scheduler.rs:2957`, `:3013`) — all confirmed in source |
| 19.2 | done | B-4 immediate fix: `process_exit_shared_sibling_gate`, `any_thread_active_vcpu_is`, `park_preflight`/`destroy_cspace` B-3 latch release; `SYS_PROCESS_EXIT` CSpace-keyed scan; `r19_b4.rs` tests; `lib.rs` `TestTcb.cspace_root` | `kernel/logs/solo-integration/19.2-b4.cmd.txt` | `r19_b4`: 5/5; full r01a-host 1062 passed, 0 failed, 19 ignored; 19 doctests passed; kernel/shared checks clean |
| 19.3 | done | R-19-1 mechanics: `RegistrySlot<T>` on all ten tables; `ObjectHandle`; `Capability` +`object_gen`/`cdt_gen`; `alloc_*` returns `ObjectHandle`; `create_root`/`derive` return `(node, gen)`; `is_valid_at`; `CapType::registry_table()`; `lookup_cap_in_cnode` deleted; test-only `test_insert_cap`/`test_slot_generation`/`test_force_registry_fill` updated | `kernel/logs/solo-integration/19.3-r19-1-mechanics.cmd.txt` | `r01a-host` 1062 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check -p veridian-kernel` (+`iommu`, +`iommu-program`) and `veridian-shared` clean |
| 19.4 | done | R-19-1 enforcement: `lookup_slot_cap` uses `cap_names_live_object` + `cap_edge_valid`; reference predicates use exact triple; `destroy_cspace` foreign-CSpace sweep; `deposit_ipc_caps_transactional` commit-time revalidation; `Capability::mint`/copy/move generation semantics; `r19_identity_a1/a2/a3`; fixture migration for `Endpoint`/`Notification`/`Frame` and `CdtInvalid` -> absent errors | `kernel/logs/solo-integration/19.4-r19-1-enforcement.cmd.txt` | `r01a-host` 1077 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check -p veridian-shared -p veridian-kernel --target x86_64-unknown-none` clean |
|| 19.5 | done | R-19-2 slice 1: `UntypedProvenance` (`PmmOwned`/`Foreign`); typed `PMM::free` (`PmmError`/`Result`); exact-order rank-0 reclaim; `Foreign` untypeds never returned to PMM; frame order from `size_bits`; bootstrap/agent untypeds use exact order; `r19_untyped_a2` | `kernel/logs/solo-integration/19.5-r19-2-slice1.cmd.txt` | `r01a-host` 1080 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default/`iommu`/`iommu-program`/`pci-program` clean; `veridian-shared` clean |
| 19.6 | done | R-19-2 slice 2 (`31aa8bc1`): `ParentRef::Untyped{index,generation}` stamped at `retype_into_slot` for all six carved types; `has_live_child_with_parent` authoritative 10-table scan (no child counter); `Untyped` moved to terminal rank 6 (A-19-2); `untyped_ranges`/`covered` deleted; `IoMem` residual arm (F-7); DMA-pinned frame transitively pins parent (F-2 var B); `DestroyCspaceReport.events` order log; `r19_untyped_a1/a3/a4` | `kernel/logs/phase19/LEDGER-PHASE19.md` + `REPORT-19.6.md` (note: implementer used `logs/phase19/` instead of `logs/solo-integration/` and non-conventional commit subject — recorded, not blocking) | architect-verified: 33/33 `r19_*` pass incl. `untyped_free_is_refused_while_a_retyped_frame_lives`, `dma_pinned_frame_pins_its_parent_untyped`, `iomem_registry_slot_is_reclaimed_at_residual_rank`; suite 1090/0/19; post-commit `cargo fmt` churn (90 files) stashed, not committed |
| 19.7 | done | A-19-4 rights masking (F-5): `created_cap_rights` + `CapType::family_mask` in `capability.rs` — R/W/G intersected with authority, REVOKE always, EXECUTE family-only (ruling 3, not intersected); masked first caps at `dma_domain_create`, `vm_create`, `vcpu_create`, `vm_derive_gmem`; `retype_into_slot` signature now takes the resolved source Untyped cap's rights (SYS_RETYPE dispatch, syscall self-test, public wrapper, A2 self-test, host callers updated); `r19_rights_a1` (8 tests) | `kernel/logs/solo-integration/19.7-rights.cmd.txt` | `r19_rights_a1` 8/8 pass; full `r01a-host` 1098 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `bringup-self-tests` clean |
| 19.8 | done | R-19-3 core (synchronous slice): `ReclaimScope` + `reclaim_pass` extracted (destroy trigger identical; revoke trigger = best-effort Phase B after the CDT guard drops, §3.4/§3.6); revoke sweep collects candidates bounded-256 truncate-never-fail; `reclaim_pins` single pin enumeration (dma_ref_count, ParentRef children, A-16-5 eligibility, vCPU in-flight, gmem-owned-by-live-Vm, cspace_root §3.11.2, TCB scheduler-owned); `orphan_sweep` persistent cursor from the destroy tail; F-4 rollback in `dma_domain_create`; `release_pending_exit` + §3.10 rollback in `SYS_PROCESS_EXIT`; `free_vcpu` self-latches `dying` for the sweep path; `r19_reclaim_a1/a2` (13 tests) | `kernel/logs/solo-integration/19.8-reclaim.cmd.txt` | `r19_reclaim_*` 13/13 pass; full `r01a-host` 1111 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `bringup-self-tests` clean |
| 19.9 | done | R-19-3 tail: `PENDING_RECLAIM` queue (bounded `MAX_DMA_DOMAINS`, dedup by `ObjectHandle`, stale-gen drop on drain §3.11/7); `DomainNotEligible` pins enqueue from reclaim_pass + orphan_sweep; `kernel_quiesce_dma_domain` extracted (§3.2 software-model sequence; hardware steps stay `iommu-program`-gated); `drain_pending_reclaim` at the top of `SYS_CNODE_REVOKE`/`SYS_PROCESS_EXIT` before `CAP_SPACE` (ruling 5 option 3, `DRAINING` guard §3.11/5); A-19-5 `SYS_ERR_RECLAIM_RETAINED = u64::MAX - 9` in both ABI twins + dispatch mapping (success-with-information); `r19_reclaim_b1` (7 tests) | `kernel/logs/solo-integration/19.9-drain.cmd.txt` | `r19_reclaim_*` 20/20 pass; full `r01a-host` 1118 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `bringup-self-tests` clean |
| 19.R | **HOLD** | `REVIEW-EXTERNAL-PHASE19-FOUNDATION-2026-09-11.md` (`9c360748`, external reviewer — Opus role now held by GLM-5.3): verdict **HOLD — CORRECTIVE CYCLE REQUIRED** over `62aa95a1..8c9401ee` | — | architect spot-verified the load-bearing claims in source before accepting: `pin_check = !destroying` skips `reclaim_pins` for destroy candidates (REV-05/REV-02 mechanism, `space.rs:3882`); pin check precedes `object_referenced_valid` for DmaDomain (REV-04, `:3957` vs `:4023`); `with_endpoint_mut(fault_handler.object_ref)` resolves by bare id with no generation/edge check (REV-01, `interrupts.rs:519-557`); `reclaim_pins(Frame)` checks only `dma_ref_count`, ignoring `frame.mappings` (REV-02, `:4282-4287`); `let _ = self.reclaim_pass(...)` swallows `Err` leaving `retained=0` (REV-09, `:2829-2834`); quiesce runs under `CAP_SPACE` at IF=0 syscall context (REV-08, `:366-369`). **F-1/F-2/F-3/A-19-1/A-19-5 closure revoked; accepted range `62aa95a1..8713271d` stands as mechanisms.** Corrective cycle = steps 19.10–19.15 + rulings 8–12; re-review at 19.16 |
| 19.10 | done | REV-06 + REV-04: `slot_matches_handle` gates every reclaim decision; `object_referenced[_valid]`/`reclaim_pins`/`park_preflight`/`dma_domain_teardown_preflight` and all free helpers take `ObjectHandle` (stale = no-op); dedup + Vm-owner check generation-exact; valid-cap check BEFORE pin/enqueue and before drain quiesce; `r19_reclaim_a3` (3) + `r19_reclaim_a1` non-last-domain test | `kernel/logs/solo-integration/19.10-authoritative.cmd.txt` | `r19_reclaim_*` 24/24 pass; full `r01a-host` 1122 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `bringup-self-tests` clean |
| 19.11 | done | REV-05 + REV-02: `pin_check` asymmetry removed — every candidate gets identity → reference → pin → free on every trigger, pins retain (never refuse; destroy refuse-preflights unchanged); `unmap_frame_translations` tears down live VSpace + GuestMemory translations before the frame slot clears (dead owner = stale record; shootdown failure/mismatch = retain, fail-closed); `r19_untyped_a3` (2 unmap-ordering tests) + `r19_b4` foreign-gmem retention; corrected `r05_vm_a4` quarantine test to ruling 8 | `kernel/logs/solo-integration/19.11-pins-unmap.cmd.txt` | `r19_*` 68/68 pass; full `r01a-host` 1125 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `bringup-self-tests` clean |
| 19.12 | done | REV-01 + REV-10: `cap_usable` is the single use-side contract (type-table match + `slot_matches_handle` + `cap_edge_valid` inside the `CAP_SPACE` hold); all `with_*_mut`/`cnode_radix_bits`/`lookup_cap` resolvers and the root-walking boundary ops (`retype_into_slot`, copy/mint/move, `revoke_cap_in_slot`, `destroy_cspace[_handle]`, `resolve_ipc_send_caps`, `deposit_ipc_caps_transactional`) take `&Capability`/`ObjectHandle` and revalidate inside their own hold; `current_cspace_root` revalidates the stored TCB root via `cap_still_live`; `BoundInterrupt` retains the full Notification cap; `ensure_tcb_target_isolation` compares `ObjectHandle`s; `BootedComponent.cspace_root` stores the exact handle; VirtIO handoff mints then installs through `insert_cap_slot` (live CDT root edge); `r19_identity_a4` (3) + `r19_identity_a3` virtio test | `kernel/logs/solo-integration/r19-12-identity.cmd.txt` | `r19_*` 72/72 pass; full `r01a-host` 1129 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `virtio` + `bringup-self-tests` + `x86_64-unknown-none` (+`component-manifest`) clean |
| 19.13 | done | REV-03 + REV-07 + REV-09: `ORPHAN_WORK_PENDING` flags every deferred non-domain reclaim (truncated candidates/worklist, non-domain pins, refused enqueues, failed frees, folded pass errors); both drains run bounded `orphan_sweep` loops under a fresh `CAP_SPACE` hold until a full clean revolution or the `REGISTRY_SLOTS_TOTAL` visit bound; `PENDING_RECLAIM` keyed by slot id with `EnqueueOutcome` + `purge_pending_reclaim` on every domain free + re-enqueue after a failed drain quiesce; A-19-5 `retained` counts omissions, helper refusals and folded `Err` — revoke-mode `reclaim_pass` is infallible at the interface; `OrphanReport` gains `visited`/`retained`; fixed a `PENDING_RECLAIM` guard-lifetime deadlock in the test drain; `r19_reclaim_a1` overflow regression extended + `r19_reclaim_b1` (5 new) | `kernel/logs/solo-integration/r19-13-orphan.cmd.txt` | `r19_*` 78/78 pass; full `r01a-host` 1135 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `virtio` + `bringup-self-tests` + `x86_64-unknown-none` (+`component-manifest`) clean |
| 19.14 | done | REV-08: three-phase drain per entry — `claim_drain_entry` under `CAP_SPACE` (generation-exact revalidate + move to `CLAIMED_RECLAIM`) → `kernel_quiesce_dma_domain_unlocked` on a `DmaDomainClaim` snapshot with NO `CAP_SPACE` held (compile-time via signature — no `&mut CapabilitySpace`; source gate pins it) → `complete_drain_entry` revalidates, commits the snapshot iff the live lifecycle still matches the claimed pre-state, re-checks pins, frees. Claimed set bounded by `MAX_DMA_DOMAINS`; same-gen enqueues report `AlreadyQueued` while claimed; `purge_pending_reclaim` covers queue + claimed; queue pop now batches entries present at call start (a mid-drain re-enqueue waits for the next drain — fixes a livelock on permanently non-eligible domains); `kernel_quiesce_dma_domain` keeps the shared body for the cap-gated user path; G-19-1 stands (IF=1 non-IRQ context for the hardware body); `r19_reclaim_b1` +3 | `kernel/logs/solo-integration/r19-14-drain.cmd.txt` | `r19_*` 81/81 pass; full `r01a-host` 1138 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` default + `virtio` + `bringup-self-tests` + `x86_64-unknown-none` (+`component-manifest`) clean |
| 19.15 | done | §8.3 test honesty: `iomem_free_never_calls_pmm_free` → `foreign_iomem_parent_never_reaches_pmm` (Foreign parent, zero PMM frees incl. the MMIO base); `iomem_and_frame_same_table_distinguished_by_generation` → `iomem_to_frame_same_slot_reuse_rejects_stale_iomem_cap` (same-slot reuse + live-edge stale-gen cap rejected by `cap_usable`); `bootstrap_profile_rights_are_unchanged` now builds a real root and inspects installed caps; NEW `dma_domain_create_cdt_exhaustion_rolls_back_registry` (CDT init(4) → derive fails → slot cleared → retry reuses id 1); NEW `abi_gates::typed_error_values_are_equal_and_unique_in_both_twins` (SYS_ERR_* values equal across twins + unique); NEW `all_six_retype_products_stamp_exact_parent` (table-driven); `pending_exit_released_on_destroy_failure` strengthened (real sequence + rollback evidence + success-keeps-record complement, host-dispatch gap documented) | `kernel/logs/solo-integration/r19-15-honesty.cmd.txt` | `r19_*` 83/83 + abi_gates 4/4; full `r01a-host` 1141 passed, 0 failed, 19 ignored; 19 doctests passed; `cargo check` all five invocations clean |
| 19.16a | done | NEW-1: generic referenced-skip unlatches — Vcpu self, Vm via `unlatch_vm_vcpus` (same pair on the pin arm); dead arm-level unlatches removed | `kernel/logs/solo-integration/r19-16a-vcpu-unlatch.cmd.txt` | `r19_*` 85/85; `cargo check` clean |
| 19.16b | done | NEW-2: `cap_owns_phys` (bounded frame+untyped scan); `destroy_vspace` skips cap-owned leaves + no PMM hold across the walk (CAP_SPACE → PMM order); `vspace_is_registered`; `delete_thread` dead-vspace stack skip; host-model mirrors + source gate | `kernel/logs/solo-integration/r19-16b-cap-owned-leaf.cmd.txt` | `r19_*` 88/88; `cargo check` clean |
| 19.16c | done | NEW-3: `ORPHAN_STATE` epoch+pending word; `mark_orphan_work` single-CAS set; revolution CAS clear fails on any mid-revolution set; both drain loops updated | `kernel/logs/solo-integration/r19-16c-orphan-epoch.cmd.txt` | `r19_*` 89/89; full `r01a-host` 1147 passed, 0 failed, 19 ignored; 19 doctests; `cargo check` all five clean |
| 19.17 | done | F-9/F-10/F-11 broker epochs: `attachment_epoch` (monotone, bumped on clear+revoke) + `attachment_domain` scope; `DeviceAttachmentToken` carries domain-epoch `generation` + `attachment_epoch`; `issue_dma_attachment` validates presented token against the live `DmaDomainObject::broker_token()` and owns the §6.6 elsewhere-guard; `DmaDomainObject::new(domain_epoch)` (registry-slot epoch — `alloc_dma_domain` two-phase); `deliver_dma_domain` stamps the attachment epoch; detach (device,domain,generation)-scoped incl. `clear_dma_attachment(id, domain_token)`; 3 unwraps → `map_err`; `revoke_device` Bound/Active-only, `release_provisioned` (Provisioned→Unprovisioned), `retire_session`, bootstrap no longer launders `Failed`; `Revoked→Provisioned` documented in lifecycle.rs; 6 new b1 tests + Provisioned-session callers migrated | `kernel/logs/solo-integration/r19-17-broker-epochs.cmd.txt` | full `r01a-host` 1153 passed, 0 failed, 19 ignored (1147 + 6); `r19_*` 89/89; `r06_iommu_b1` 18/18; 19 doctests; `cargo check` all five clean |
| 19.18a | done | F-6 ABI arg order: ratified `map(domain, iova, frame_cptr, len, perms)` pinned — dispatcher SYS_DMA_MAP arm re-decoded to RSI=iova RDX=frame_cptr; `abi.rs` doc gains explicit register mapping; `shared/src/syscall_abi.rs` documents registers for the whole R0.6 DMA block (60–66) matching the implemented ABI (attach/detach R8=device_cptr); new `abi_gates::sys_dma_map_argument_order_is_pinned` source gate | `kernel/logs/solo-integration/r19-18a-abi-arg-order.cmd.txt` | `abi_gates` 5/5; `cargo check -p veridian-kernel` clean |
| 19.18b | done | F-16 detach polarity inverted: `not(iommu-program)` is now the refusal arm (`UnsupportedBackend`, zero mutation); bookkeeping mutation moved exclusively into the `iommu-program` arm behind new `dma_detach_repoint_proven` (fail-closed stub until re-point lands); (device,domain,generation) scope + scoped `clear_dma_attachment` preserved; new `detach_without_programmable_backend_refuses_and_mutates_nothing` | `kernel/logs/solo-integration/r19-18b-detach-polarity.cmd.txt` | `detach` 5/5; `cargo check` default + `iommu-program` clean; feature-arm-inside-cfg(test) compile gap documented |
| 19.18c | done | F-17: `VtdRegs::map`/`AmdRegs::map` alignment now returns `IommuError::InvalidAcpiTable` in all profiles + stored base masked to the mapped page; VT-d `.expect` OOM → `OutOfMemory` propagated; `graph.rs::representable_slot` debug_assert → release `assert!` (no silent u16 truncation / NodeId aliasing) | `kernel/logs/solo-integration/r19-18c-iommu-windows.cmd.txt` | `cargo check --features iommu-program` clean; `capacity_contract` 5/5; feature-code compile-verified only (documented) |
| 19.18d | done | F-12 honesty: #4 `dma_domain_unmap_requires_exact_range` (4 refused shapes + positive control); #5 overflow rewrite (page-aligned iova reaching checked_add, mutation-sensitive); #7 `dma_pinned_frame_retained_when_domain_survives_destroy` (F-2 var B foreign-cap shape → has_dma_ref branch); #8 zero-mutation strengthened (cap snapshots + CDT-edge still resolving + frame/untyped live + PMM free log empty + repeatable refusal); #9 `destroy_cspace_observes_vcpu_vm_dma_gmem_rank_order` (all four types, event positions + ranks); #10 `dma_domain_map_and_unmap_reject_revoked_domain_cap` (real revoke path, CapSpace|CdtInvalid) | `kernel/logs/solo-integration/r19-18d-test-honesty.cmd.txt` | `r06_iommu_a2` 11/11; `r06_iommu_a3` 13/13; `r05_vm_a4` 10/10 |
| 19.18e | done | F-14/F-15 (`pi-inheritance-order`, off by default): `select_max_effective` walk now `try_lock`-only — queue-order walk can no longer close the THREADS[a]⇄THREADS[b] cycle against `do_switch_inner` while callers hold THREADS[current]+CAP_SPACE; `unlink_ordered_already_locked` acquires BOTH neighbour locks before any link write (contended second lock = zero mutation, no lost wakeup). Host-test lacuna documented (feature never compiles in the host crate); pre-existing `pi_selftest` lone-feature E0433 recorded | `kernel/logs/solo-integration/r19-18e-pi-lock-order.cmd.txt` | `cargo check --features pi-inheritance-order,bringup-self-tests` clean; compile+review evidence only |
| 19.19 | done | **Phase 19 closed.** External final review `REVIEW-EXTERNAL-PHASE19-FINAL-2026-09-11.md` (`a7351c6`): verdict **CONFORMANT** — post-C2 delta (`6cf7aa2` C2-H1 vmm.rs LF blob; `86347b2` C2-N2 translate-before-unmap; `2591d49` 19.17 broker epochs; `8bb601e..427c740` 19.18a–e) verified item-by-item, no new blocking defects, both token anti-replay claims confirmed simultaneous, detach polarity fail-closed with the 19.17 scope preserved, pi unlink atomic. Accepted range `8713271d..427c7405`. Docs synced: `DESIGN-PROPOSAL-FOUNDATION-REPAIR.md` §7 (F-1..F-17 + A-19-1..5 final states), `R0_6_IOMMU_DESIGN.md` (verdict row + §2.4.1/§3.2.1/§6.4.2 amendments + Phase-19 addendum), this ledger + carry-over list | `kernel/logs/solo-integration/r19-19-closure.cmd.txt` | full `r01a-host` 1159 passed, 0 failed, 19 ignored; `r19_*` 89/89; `r06_iommu_b1` 19/19; `abi_gates` 5/5; 19 doctests; `cargo check` ×5 clean (default, `virtio`, `bringup-self-tests`, `x86_64-unknown-none`, `+component-manifest`) |
