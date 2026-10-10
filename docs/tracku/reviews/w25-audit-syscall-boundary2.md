# w25-audit-syscall-boundary2 -- record-only hostile audit of the syscall door boundary

Lane `w25-audit-syscall-boundary2`, branch `devin/1791660682-w25-audit-syscall-boundary2`, frozen base `2fcdfc2094a6be8e3670163d34f7918db88260ed` (the `wave1/integration` tip at dispatch; slash and dash aliases equal).

**VERDICT: findings-filed -- 0c / 1M / 0m / 3n.**

Amendment note (integrator review round 1): base advanced to `799ba63ef` and was union-merged into this branch (merge commit `80a5119fe`; the frozen `BASE..LANE_HEAD` window stays literal); own live census cells re-aimed. Review corrections applied: F-SB2-2 re-aimed to the serialized-revalidation heal (a bare `without_interrupts` wrap does NOT close the cross-CPU window -- IF=0 serializes only the local CPU) and the `msi_rearm` narration corrected to the observed truth (`MSI_VECTORS.lock().is_allocated` -- writes no hardware); the `unbind` "unconditional free is owner-safe" checked-negative was FALSE since F-IO-2 folded the hardware-revert verdict into `release_msi_route`'s return (false on IEC-failure too) and both downstream callers discard it -- minted F-SB2-4; F-SB2-1's pin now strips comments and asserts the exact comparator clause plus the INTx identity residual; the coverage matrix below is now a full per-arm/per-function inventory.

Amendment note (integrator review round 2/3 + tip refresh): base advanced to `4128429c8` (rev-corr-sched-switch-reap merge #843, records-only tip) and was union-merged as `aa0ddb956` -- zero content lines lost vs either parent, production tree byte-identical to the tip, zero anchored conflict markers. Live census re-aimed: rows 1_256 / decls 1_470 / sites 1_591+mine(6) / dir_loc 175_270. The paired full-run below stays labeled pre-R4/pre-merge (evidence of the fd143f698-vs-a83fd6f65 window, production identical). Earlier: base advanced again to `a83fd6f65` (rev-corr-io-irte merge, PR #842) and was union-merged into this branch (merge commit `9e563c413`; unions on `.gitignore`/`TRACK-U`/`AUDIT_FINDINGS`/`lib.rs`, zero CONTENT lines lost vs either parent -- the union keeps both negation blocks verbatim (sibling first); the only dropped bytes are blank/conflict-marker lines). Own live census cells re-aimed (rows 1,256 / decls 1,470 / sites 1,591+mine(6)). Pin redesigns: `defect_sb2_4` is now a name-scoped, comment-stripped, green-reachable classifier over the two caller fns (no defect-site counting for green; host-model bad/heal fixtures self-test it); `defect_sb2_2` strips comments and is disclosed as a lexical advisory (no hold-lifetime proof), with the lock-order map + negative reverse-edge proof written into the finding; `defect_sb2_1` now requires the `entry.msi == bound.msi` clause AND a handler-edge identity leg -- `claim` alone is proven insufficient (non-generational `(DeviceId,u32)` tag). Own post-LANE_HEAD commits are pinned by the new `amendment_window_is_records_only` gate: literal SHAs `6482d4012`/`59364b68c`/merges `80a5119fe`/`9e563c413` plus a first-parent name-only walk confined to the records allowlist.

Scope: every dispatcher arm and cfg branch of `kernel/src/syscall/mod.rs` (9,872 lines, ~94 selector arms `SYS_YIELD` .. `SYS_VM_VCPU_INIT` plus the `_` catch-all), the bound-interrupt/MSI machinery of `kernel/src/syscall/abi.rs` (1,660), the door helpers of `kernel/src/syscall/helpers.rs` (683), the r01b trace hook (36) and telemetry page (149), with `shared/src/syscall_abi.rs` (1,580) as the published selector/error mirror -- 6 files, 13,980 lines deep-walked. `cap/space.rs`, `sched/scheduler.rs`, `mm/usercopy.rs`, `iommu/mod.rs` and `vm.rs` callees were traced as read-only support to prove mechanisms.

Axes walked per arm: selector/arity decoding and reserved-register gates; saved-register/user-return invariants (which frame fields each arm writes back); checked range arithmetic on user inputs; usercopy cross-page bounds and copy sizes; rights + object-type gates (`lookup_typed_cptr`, `lookup_cptr`); generation/ABA discipline on every consult->mutate pair; mutation-before-refusal and rollback legs; lock order and execution context (ISR vs thread, `without_interrupts` vs bare `CAP_SPACE`).

Prior heals re-verified live at the frozen base (checked negatives, not re-minted): kernel/shared `SYS_*` selector tables byte-identical (104 consts each); `parse_cap_type`'s `u8::try_from` (F-FP-1-3); decode gates W^X / rights / canonical bounds / RFLAGS masks; every `copy_from_user`/`copy_to_user` in mod.rs fixed-size or bounded-chunked (SYS_PRINT <= 4,096 B); IPC wake-flag consumes mutually exclusive and clear all siblings (F-20-6 / F-IPC-1-10 / F-SCH-REV-1-4); timer-event replay keyed on (deadline, wait_seq, generation) (F-ISWR-2); `arm_ipc_timeout_from_frame` fail-closed on lapsed/refused arm (28-rev F-3, F-IPC5-REV-2); `dispatch` clears `tcb.syscall_frame` only on real exit (F-FE-8); peer-frame raw reads gen+state pinned (F-IPC-1-11);  `handler == None` mint window unwound on door failure; `drain_orphaned_msi_routes` verdict-gates frees (the ONLY caller that honours the F-IO-2 release verdict -- contrast F-SB2-4); `queue_pending_irq_delivery` coalesces on `msi`; reap/drain callers run before `CAP_SPACE` holds (F-SCHED-11 ordering); SYS_DEVICE_CLAIM reserved-zero register gate; SYS_WAIT refuses `r15` (F-IPC-1-13); `sys_policy_inject` priority-before-commit ordering (F-SYS-POLICY-02).

## Findings

### F-SB2-1 (M) -- `reap_dead_bound_interrupts` evict predicate lacks route identity: re-mint race evicts a live binding

`kernel/src/syscall/abi.rs:1506-1573` vs `:1379-1386`.

The reap runs three phases outside any single hold: snapshot `BOUND_INTERRUPTS` under `without_interrupts` (:1516-1525), `cap_still_live` consult on notification + handler (:1526-1536), then a per-entry evict sweep (:1539-1563). The evict sweep's `same_entry` predicate (:1542-1546) matches only `(irq, notification.cdt_node, notification.cdt_gen)` -- while its sibling sweep inside `drain_pending_irq_deliveries` (:1379-1386) was healed class2-r3 (R-CLASS2-R2-1-1) to also compare `reg.msi == entry.msi`, with the comment there stating verbatim why: without `msi` in the predicate the sweep would evict a live re-minted entry.

That exact race is live in the reap. Window: CPU-A snapshots binding B (dead handler, live notification N); between the snapshot and the evict sweep, claim teardown evicts B via `unbind_irq_lines_for_claim` (releases the band slot by owner verdict, then frees the vector unconditionally at :1470); a rebind mints B' carrying the same `irq` and the same live notification cap -- the same `(cdt_node, cdt_gen)` pair -- plausibly recycling the same band slot and vector (lowest-free allocators). The evict sweep's 3-field predicate matches B', evicts a LIVE binding, and pushes its irq to the caller's mask list. The comment at :1553-1555 -- "the band slot still carries this route's tag, so the owner verdict is true" -- is false in this window: `release_msi_route` on the snapshot's stale route verdicts `false` (slot re-minted), so nothing is unprogrammed, while the unconditional `MSI_VECTORS.free(route.vector)` frees a vector that has very plausibly been recycled into B' itself. Net: silent IRQ loss, an armed IRTE left delivering on a freed vector, and the freed vector re-mintable into a third binding that then receives misattributed deliveries.

Same defect class the class2-r3 heal closed on the drain sweep; the reap sweep was left with the weaker predicate. Fix shape: carry `entry.msi` (the production comparator clause `entry.msi == bound.msi`, not a comment mention) into the reap's `same_entry` AND a real handler-incarnation leg for the INTx residual. For an INTx binding `msi == None` on both sides, so `None == None` cannot distinguish B' from B -- the identity leg must discriminate a re-mint. Verified from the struct + mint path: `claim` is a plain `(DeviceId, u32)` tag (abi.rs:939) -- non-generational, and a live claim CAN mint a fresh binding after the dead one's teardown, so `entry.claim == bound.claim` alone does NOT close the ABA. `handler` IS generational: it stores the bound Interrupt `Capability` (`Some(interrupt_cap.clone())` at mod.rs:5095, also for INTx), a `cdt_node`/`cdt_gen` pair where a re-mint lands on a fresh CDT node. `Capability` derives `Clone` only (capability.rs:385 -- no `PartialEq`), so `entry.handler == bound.handler` cannot even be the comparator: the heal is a real comparand over the Option-mapped edge tuple, e.g. `entry.handler.as_ref().map(|h| (h.cdt_node, h.cdt_gen)) == bound.handler.as_ref().map(|h| (h.cdt_node, h.cdt_gen))`, or equivalent cdt-node/gen legs on `handler`. The pin asserts the exact `entry.msi == bound.msi` clause plus a handler-edge-tuple leg (handler token + a third `cdt_node`/`cdt_gen` pair beyond the notification legs) on comment-stripped production text; claim-only heals stay red. Gating the release/free on the evicted entry's own route like the drain does closes the downstream half (F-SB2-4).

### F-SB2-2 (n) -- SYS_IRQ_ACK consult->act TOCTOU

`kernel/src/syscall/mod.rs:6767-6795` (MSI arm) and `:6797-6839` (INTx arm).

Both arms snapshot the binding under one `without_interrupts` consult, drop the hold, run `abi::irq_ack_allowed(&bound, &interrupt_cap)` on the snapshot, then act (`abi::msi_rearm(irq)` / `ioapic::unmask(irq)`) outside the hold. Observed truth on the act: `msi_rearm` (:1582-1584) is only `MSI_VECTORS.lock().is_allocated(vector)` -- it writes no hardware; a vector recycled to a foreign binding verdicts true and the door reports success for a route the acking cap no longer governs. For INTx, `ioapic::unmask` re-arms an RTE for a now-unbound line, which stays unmasked until the next bind programs it masked. Bounded consequence: no misdelivery (`trigger_hardware_interrupt` drops lines with no registry entry), only a spurious success return and masked-line ISR trips; the stale-consult direction fails closed on claim generation + cap liveness. Fix shape (re-aimed after integrator review): merely wrapping consult+authority+act in one `without_interrupts` does NOT close the race -- IF=0 serializes only the local CPU, so a cross-CPU claim teardown + rebind still lands between consult and act. The heal requires a serialized re-validation of the registry entry's identity under `BOUND_INTERRUPTS` (the same guard serializing mint/evict) fused with the act.

Lock-order map (verified against guard lifetimes, not asserted from doc lines): the consult CANNOT move inside the registry hold -- `irq_ack_allowed` itself takes `CDT.lock()` (:1607-1609) and `CLAIM_TABLES.lock()` via `binding_of` (ownership.rs:837-839), and the documented order is `CAP_SPACE -> BOUND_INTERRUPTS` (abi.rs:1497, mod.rs:5033-5034), so `BOUND_INTERRUPTS -> CDT`/`CLAIM_TABLES` would be forbidden new reverse edges. The serialized shape is therefore two-phase: consult outside the guard as today, then inside one IRQ-atomic `BOUND_INTERRUPTS` hold re-read the live entry, compare its stored identity fields against the consulted snapshot (pure field compare, no cap locks), and act BEFORE releasing the guard -- dropping the guard between revalidate and act reopens the window and is not the heal. Edge inventory, exact: `BOUND_INTERRUPTS -> MSI_VECTORS` exists ONLY at reap :1558 (the claim-sweep `MSI_VECTORS.free` :1470 runs AFTER the sweep guard drops -- `evicted` is iterated out-of-hold -- and the drain's gated free :1182 is out-of-hold too); `BOUND_INTERRUPTS -> SMOKE_MANAGER` exists via the same in-hold `release_msi_route` at reap :1557 (abi.rs:1114-1116, iommu/mod.rs:2895-2912); `BOUND_INTERRUPTS -> IOAPIC_LOCK` exists via `configure_irq_shaped` called inside the bind's `registry_hold` closure (mod.rs:5134, which takes `IOAPIC_LOCK` under `without_interrupts`, ioapic.rs:149-185) -- the `ioapic::mask` calls at abi.rs:1413 and :1477 are both POST-drop and add nothing. So under the two-phase recipe, holding `BOUND_INTERRUPTS` across the act adds NO NEW EDGES: `msi_rearm -> MSI_VECTORS` reuses the reap edge, `ioapic::unmask -> IOAPIC_LOCK` reuses the bind edge. Negative reverse-edge proof: `BOUND_INTERRUPTS` has zero references in `arch/x86_64/ioapic.rs`; in `iommu/mod.rs` the only mentions document that it is dropped before the write (:2912); `MSI_VECTORS` is a documented leaf taken only under `BOUND_INTERRUPTS` (:1040-1042). Pin honesty: the needle asserts `BOUND_INTERRUPTS` appears in COMMENT-STRIPPED code between the consult and the act -- a lexical advisory of the serialized shape, not a proof that the guard is held continuously through the act; a guard-drop-before-act recipe does NOT satisfy the doc even where a token passes.

### F-SB2-4 (n) -- `release_msi_route` verdict discarded by both downstream callers: unconditional vector free on possibly-cached IRTE

`kernel/src/syscall/abi.rs:1469-1470` (claim-teardown sweep) + `:1557-1558` (reap evict) vs `:1181-1183` (drain, correct sibling); producer `kernel/src/iommu/mod.rs:1338-1375` (F-IO-2 fold-in) + `:2877`.

Since F-IO-2 (corr-w25-io-irte) `release_msi_route` reports `false` not only on owner-loss but on IEC-failure: `unprogram_msi_irte` error -> band slot freed, residue serial-logged, `false` returned -- the authored route may still be cached in the IRTE. The verdict contract requires the caller to refuse the vector free (the fail-closed direction; a re-mint re-writes and re-invalidates the slot, self-healing the cached line). Two of the three callers honour none of that: `unbind_irq_lines_for_claim` binds the return as `let _released` (:1469) and `reap_dead_bound_interrupts` likewise (:1557), each then executing `MSI_VECTORS.lock().free(route.vector)` unconditionally. `drain_orphaned_msi_routes` (:1181-1183) is the only caller that gates the free on the verdict. Consequence: on IEC-failure the vector returns to the allocator while the stale authored IRTE still targets it; a subsequent bind re-mints that vector for a different route and the cached line's deliveries land on the new owner -- misattributed interrupts, owner-safe but not hardware-revert-safe. Distinct from F-IO-2 itself (that row minted the verdict inside iommu; this row is the downstream-caller contract breach at the two abi.rs sites). Fix shape: gate the `MSI_VECTORS.free` on the release verdict at both sites (or funnel both through a verdict-checking release wrapper). The pin locates each caller scope BY NAME (`fn unbind_irq_lines_for_claim`, `fn reap_dead_bound_interrupts`), strips comments, and runs a pure lexical classifier asserting the ABSENCE of the defective unconditional discard+free -- green-reachable by a normal heal (`if release_msi_route(&route) { .. free .. }` or `let released = ..; if released { .. free .. }`), with the drain's gated shape riding as positive contrast and host-model fixtures (bad/inline-heal/var-heal) self-testing the classifier; the pin never counts defect sites to go green.

### F-SB2-3 (n) -- `ORPHANED_MSI_ROUTES` documentation describes an ISR producer that no longer exists

`kernel/src/syscall/abi.rs:1108-1126`.

The doc block claims "the ISR pushes to this queue bare" and derives the `without_interrupts` take discipline from an ISR<->syscall deadlock edge. Post-F-EXPIRQ-REV-3 the ISR (`trigger_hardware_interrupt`, mod.rs:9763) only queues `PendingIrqDelivery`; `orphan_msi_route` (:1131) has exactly one caller, the thread-side evict leg of `drain_pending_irq_deliveries` (:1406). No ISR-reachable producer exists today, so the bare push is safe but the documented contract is stale -- a future reader could either "fix" a non-problem or wrongly assume the queue already tolerates an ISR producer. Fix shape: correct the comment, or move `orphan_msi_route`'s take inside `without_interrupts` to match the documented contract.

## Ledger rows appended

`docs/tracku/AUDIT_FINDINGS.md` section `### w25-audit-syscall-boundary2 findings`: F-SB2-1 (M), F-SB2-2 (n), F-SB2-3 (n), F-SB2-4 (n), all `fix lane pending` / OPEN.

## Residuals / boundaries

- The audit is static: the F-SB2-1 race window is proven by interleaving analysis against the allocator's lowest-free shape, not by a runtime repro; the pins assert the documented healed shapes (comparator clause / serialized revalidation / verdict-gated free), so a fix that closes a window differently re-aims the pin rather than flipping it green.
- F-SB2-2 residual after a serialized-revalidation heal: none for MSI (the verdict+free ordering is field-level) and for INTx the RTE write is hardware-point but idempotent under re-bind reprogramming; the pin's `BOUND_INTERRUPTS`-before-act needle is a lexical advisory of the serialized shape -- no token presence proves the guard's hold lifetime, and a comment token is excluded by stripping.
- F-SB2-1 residual: the comparator is the Option-mapped `(cdt_node, cdt_gen)` edge tuple on `handler` (no `PartialEq` on `Capability`, so a whole-capability `==` cannot compile); `handler == None` on BOTH sides occurs only inside the door's mint window, which is unwind-on-failure, so a None==None false-positive requires an entry the sweep can never reach alive.
- `shared/src/syscall_abi.rs` mirrors the kernel selector/error table byte-for-byte at the base; a future ABI addition must edit both.
- The 92 explicit selector arms + `_` catch-all are inventoried per-arm below; per-function notes live in the same matrix and in the evidence `census.txt`/`sites.txt`.

## Coverage matrix (per arm / per function)

Method: 92 explicit selector arms `SYS_YIELD`..`SYS_VM_VCPU_INIT` (+ one combined `SYS_DMA_DETACH_DEVICE | SYS_DMA_RESERVED_69` arm) + the `_` catch-all, each walked end-to-end at the frozen base with its callee traced (cap/space, sched, mm, iommu, ioapic, vm, virtio). Columns: arm | span | gates observed (proof literals inside the span) | verdict. `lookup_typed_cptr`/`lookup_cptr` = cap object-type+rights gate; `!= 0`/`reserved` = reserved-register-zero gate; `CAP_SPACE`/`current_cspace_root` = the space-hold pattern; `without_interrupts`/`BOUND_INTERRUPTS`/`ioapic` = IRQ-context legs; `as_return_code` = typed-error band return; `u64::MAX` = legacy -1 refusal. Verdicts: `clean` = all checked axes clean at frozen base; `armed` = live defect pinned to a finding.

| arm | span | gates observed | verdict |
| --- | --- | --- | --- |
| SYS_SEND | 745-1082 | lookup_typed_cptr(Endpoint+WRITE); current_cspace_root; CAP_SPACE; copy_from_user bounded; r01b-runtime-ipc cfg legs; !=0 arity | clean |
| SYS_RECV | 1083-1560 | lookup_typed_cptr(Endpoint+READ); CAP_SPACE; reserved; r01b-runtime-ipc cfg; !=0 | clean |
| SYS_NBSEND | 1561-1785 | lookup_typed_cptr(Endpoint+WRITE); current_cspace_root; CAP_SPACE; copy_from_user bounded | clean |
| SYS_NBRECV | 1786-2031 | lookup_typed_cptr(Endpoint+READ); CAP_SPACE; reserved; r01b-runtime-ipc cfg; !=0 | clean |
| SYS_RETYPE | 2032-2093 | lookup_typed_cptr; current_cspace_root; try_from decode | clean |
| SYS_CNODE_COPY | 2094-2126 | current_cspace_root; try_from decode | clean |
| SYS_FRAME_MAP | 2127-2252 | lookup_typed_cptr; current_cspace_root; !=0 arity | clean |
| SYS_FRAME_UNMAP | 2253-2384 | lookup_typed_cptr; current_cspace_root; VSpaceRegistration arms | clean |
| SYS_FRAME_PROTECT | 2385-2517 | lookup_typed_cptr; current_cspace_root; W^X decode via decode_frame_page_flags | clean |
| SYS_CSPACE_ROOT_RADIX | 2518-2529 | current_cspace_root | clean |
| SYS_TCB_CREATE | 2530-2620 | lookup_typed_cptr; CAP_SPACE; current_cspace_root; reserved !=0 | clean |
| SYS_PROCESS_EXIT | 2621-2725 | CAP_SPACE; current_cspace_root; pending-record keyed (idx,vspace,generation) | clean |
| SYS_TCB_DELETE | 2726-2881 | lookup_typed_cptr; CAP_SPACE; current_cspace_root | clean |
| SYS_TCB_BIND_CURRENT | 2882-2944 | lookup_typed_cptr | clean |
| SYS_TCB_BIND_THREAD | 2945-3069 | lookup_typed_cptr; CAP_SPACE; current_cspace_root; dying-arm refusal | clean |
| SYS_TCB_SET_PRIORITY | 3070-3128 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_TCB_SET_IPC_BUFFER | 3129-3223 | lookup_typed_cptr; CAP_SPACE; current_cspace_root; reserved | clean |
| SYS_TCB_BIND_NOTIFICATION | 3224-3331 | lookup_typed_cptr; CAP_SPACE; current_cspace_root | clean |
| SYS_TCB_SUSPEND | 3332-3386 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_TCB_RESUME | 3387-3429 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_TCB_CONFIGURE | 3430-3745 | lookup_typed_cptr; CAP_SPACE; current_cspace_root | clean |
| SYS_TCB_START | 3746-3788 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_THREAD_ID | 3789-3794 | none needed (self-id) | clean |
| SYS_THREAD_ARG0 | 3795-3800 | none needed (self arg0) | clean |
| SYS_PRINT | 3801-3847 | copy_from_user chunked <= 4,096 B; cfg diag | clean |
| SYS_YIELD | 3848-3851 | none needed | clean |
| SYS_CNODE_MINT | 3852-3902 | current_cspace_root; try_from rights+type decode | clean |
| SYS_CNODE_MOVE | 3903-3949 | CAP_SPACE; current_cspace_root; try_from | clean |
| SYS_CNODE_REVOKE | 3950-4001 | CAP_SPACE; current_cspace_root; ioapic revoke legs | clean |
| SYS_SIGNAL | 4002-4115 | lookup_typed_cptr; CAP_SPACE; badge-0 refusal; single-hold deliver; cfg | clean |
| SYS_WAIT | 4116-4185 | lookup_typed_cptr; r15 deadline refusal !=0; r01c2-smp-migration cfg | clean |
| SYS_TCB_SET_FAULT_HANDLER | 4186-4250 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_TCB_FAULT_GET_SNAPSHOT | 4251-4326 | lookup_typed_cptr; current_cspace_root; reserved !=0 | clean |
| SYS_TCB_FAULT_REPLY | 4327-4512 | lookup_typed_cptr; current_cspace_root; reserved !=0; FAULT_REPLY_* sub-arms + `_` refusal | clean |
| SYS_VSPACE_CREATE | 4513-4561 | current_cspace_root | clean |
| SYS_VSPACE_MAP_FRAME | 4562-4795 | lookup_cptr; CAP_SPACE; current_cspace_root; !=0 | clean |
| SYS_IOPORT_ENABLE | 4796-4925 | lookup_typed_cptr; CAP_SPACE; current_cspace_root; allowed_io_ranges slot gate | clean |
| SYS_INTERRUPT_BIND | 4926-5187 | lookup_typed_cptr; CAP_SPACE; reserved; cfg; ioapic program; BOUND_INTERRUPTS; without_interrupts; try_from | clean |
| SYS_CALL | 5188-5857 | lookup_typed_cptr(Endpoint+WRITE); CAP_SPACE; current_cspace_root; copy_from_user+to_user bounded; reserved !=0; r01b-runtime-ipc cfg | clean |
| SYS_REPLY_RECV | 5858-6658 | lookup_typed_cptr; CAP_SPACE; copy_to_user bounded; reserved !=0; r01b-runtime-ipc cfg | clean |
| SYS_REPLY | 6659-6698 | reserved gates; reply-owed pairing via pair_pending_call/gate_reply_owed | clean |
| SYS_POLICY_INJECT | 6699-6714 | priority-before-commit ordering (F-SYS-POLICY-02) | clean |
| SYS_IRQ_ACK | 6715-6842 | lookup_typed_cptr; reserved; cfg; ioapic; BOUND_INTERRUPTS consult; without_interrupts | armed -> F-SB2-2 |
| SYS_TCB_MIGRATE | 6843-6945 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_SET_AFFINITY | 6946-6989 | lookup_typed_cptr; current_cspace_root | clean |
| SYS_VSPACE_MAP_ANON | 6990-7184 | !=0 arity; cfg | clean |
| SYS_VIRTIO_SETUP_QUEUE | 7185-7400 | lookup_typed_cptr; CAP_SPACE; cfg virtio; try_from | clean |
| SYS_VIRTIO_NOTIFY | 7401-7461 | lookup_typed_cptr; cfg virtio; try_from | clean |
| SYS_VIRTIO_READ_ISR | 7462-7524 | !=0 arity; cfg virtio | clean |
| SYS_VIRTIO_GET_STATUS | 7525-7568 | lookup_typed_cptr; cfg virtio | clean |
| SYS_VIRTIO_SET_STATUS | 7569-7700 | !=0 arity; cfg virtio; try_from | clean |
| SYS_VIRTIO_DMA_MAP | 7701-7759 | lookup_typed_cptr; !=0 arity; cfg virtio | clean |
| SYS_VIRTIO_DMA_UNMAP | 7760-7856 | lookup_typed_cptr; CAP_SPACE; cfg virtio | clean |
| SYS_VIRTIO_BIND | 7857-7892 | lookup_typed_cptr; CAP_SPACE; current_cspace_root; cfg virtio; try_from | clean |
| SYS_VIRTIO_ROUNDTRIP_RESULT | 7893 | thin wrapper -> virtio_roundtrip_result | clean |
| SYS_VM_CREATE | 7894-7951 | CAP_SPACE; current_cspace_root; try_from; typed-error band | clean |
| SYS_VCPU_CREATE | 7952-7971 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_VM_DERIVE_GMEM | 7972-7992 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_GMEM_MAP | 7993-8019 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_GMEM_MAP_IOMEM | 8020-8043 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_GMEM_UNMAP | 8044-8058 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_VM_INJECT_INTERRUPT | 8059-8079 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_VM_SET_MSR_INTERCEPT | 8080-8105 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_VM_SET_IO_INTERCEPT | 8106-8131 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_VCPU_RUN | 8132-8197 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_VCPU_PAUSE | 8198-8214 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_VCPU_KICK | 8215-8236 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_GMEM_MAP_RANGE | 8237-8285 | CAP_SPACE; current_cspace_root; reserved; typed-error | clean |
| SYS_VCPU_REGS | 8286-8308 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_VCPU_SREGS | 8309-8331 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_DMA_DOMAIN_CREATE | 8332-8357 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_DMA_MAP | 8358-8384 | CAP_SPACE; current_cspace_root; try_from; typed-error | clean |
| SYS_DMA_UNMAP | 8385-8399 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_DMA_DOMAIN_QUIESCE | 8400-8414 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_DMA_DOMAIN_GETFAULT | 8415-8437 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_DMA_ATTACH_DEVICE | 8438-8451 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_DMA_DETACH_DEVICE / SYS_DMA_RESERVED_69 | 8452-8483 | CAP_SPACE; current_cspace_root; reserved; typed-error; reserved selector folded into detach arm | clean |
| SYS_DEVICE_CLAIM | 8484-8525 | CAP_SPACE; current_cspace_root; reserved-zero r9/r12-r15 !=0; typed-error | clean |
| SYS_INTERRUPT_MSI_BIND | 8526-8572 | CAP_SPACE; current_cspace_root; cfg; ioapic/IRTE program; typed-error | clean |
| SYS_DEVICE_CFG | 8573-8595 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_TCB_EXIT_STATUS | 8596-8619 | lookup_typed_cptr; keyed exit record | clean |
| SYS_SHAREDFRAME_DERIVE | 8620-8649 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_SHAREDFRAME_MAP | 8650-8718 | CAP_SPACE; current_cspace_root; !=0; typed-error | clean |
| SYS_SHAREDFRAME_UNMAP | 8719-8741 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_SHAREDFRAME_DMA_BIND | 8742-8772 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_SHAREDFRAME_DMA_PROGRAM | 8773-8819 | CAP_SPACE; current_cspace_root; reserved; typed-error | clean |
| SYS_SHAREDFRAME_DMA_UNBIND | 8820-8859 | CAP_SPACE; current_cspace_root; reserved; typed-error | clean |
| SYS_SHAREDFRAME_PROTECT | 8860-8883 | CAP_SPACE; current_cspace_root; typed-error | clean |
| SYS_SHAREDFRAME_DMA_WIDEN | 8884-8924 | CAP_SPACE; current_cspace_root; reserved; typed-error | clean |
| SYS_IRQ_CONTROL | 8925-8974 | CAP_SPACE; current_cspace_root; cfg; ioapic; typed-error | clean |
| SYS_VM_RESET | 8975-8995 | CAP_SPACE; current_cspace_root; boot generation writeback; typed-error | clean |
| SYS_VM_VCPU_INIT | 8996-9006 | CAP_SPACE; current_cspace_root; typed-error | clean |
| `_` catch-all | 9007-9011 | unknown-selector refusal `u64::MAX` + serial log | clean |

### mod.rs non-arm surfaces walked

`dispatch` prologue (syscall_frame clear on real exit only, F-FE-8); `dispatch_inner` = drain -> record -> vspace-sync -> frame arm; `arm_ipc_timeout_from_frame` (:96-99 fail-closed on lapsed arm); IPC consume legs (`consume_ipc_message`, `pair_pending_call`, `gate_reply_owed`, wake-flag exclusivity); `ipc_copyout` sinks; `resolve_send_caps` gates; PROCESS_EXIT pending record; `r01b-runtime-ipc` trace hooks; `pi-inheritance` cfg arms (:1341,:1970,:5437); `r01c2-smp-migration` cfg arms (:4038,:4162); `r01e-tcb-pf-diagnostic` cfg (:3833); sub-match tables at :106-112 (door naming), :4490 (fault-reply catch), :2907/:3028/:3070s refusal arms.

### abi.rs per-function inventory (all walked)

| surface | span | verdict |
| --- | --- | --- |
| selector/error/GMAP/VCPU consts | :1-~700 | clean (parity vs shared checked) |
| `BoundInterrupt`/`MsiRoute`/`MsiVectorSet`/`MSI_VECTORS` (+alloc/free/count) | ~:1000-1057 | clean |
| `ORPHANED_MSI_ROUTES`(+DROPPED)+`orphan_msi_route` | :1108-1160 | armed -> F-SB2-3 (stale ISR-producer doc) |
| `PENDING_IRQ_DELIVERIES`+flag+`queue_pending_irq_delivery` (coalesce on msi) | ~:1190-1250 | clean |
| `drain_orphaned_msi_routes` (verdict-gated frees) | ~:1161-1200 | clean |
| `drain_pending_irq_deliveries` (sweeps incl. class2-r3-healed `reg.msi == entry.msi`) | ~:1260-1420 | clean |
| `unbind_irq_lines_for_claim` (evict sweep + `_released` discard + unconditional free) | ~:1440-1490 | armed -> F-SB2-4 site 1 |
| `reap_dead_bound_interrupts` (snapshot -> consult -> 3-field evict + `_released` discard) | :1506-1573 | armed -> F-SB2-1 + F-SB2-4 site 2 |
| `msi_rearm` = `MSI_VECTORS.lock().is_allocated` | :1582-1584 | clean fn; misused caller is F-SB2-2 |
| `irq_ack_allowed` (claim/None regimes, CDT liveness) | :1604-1630 | clean |
| `SyscallFrame`/`RecvOutput` ABIs | ~:1630-1660 | clean |

### helpers.rs per-function inventory (all walked)

cspace/vspace root consults; cptr lookup + `lookup_typed_cptr` typed gates; `parse_cap_type` (`u8::try_from`, F-FP-1-3); user addr/entry/stack/rflags validators (`USER_RFLAGS_ALLOWED_BITS | USER_RFLAGS_REQUIRED_BITS`); `decode_frame_page_flags` (W^X); `bound_tcb_thread_idx`; `release_provisioned_user_stack`; recv-output sinks (buffered + unbuffered + vspace); `ipc_copyout_mitigate`; `resolve_send_caps{,_buffered}` (extra_words <= 7 / extra_caps <= 3); `write_fault_snapshot_output` -- all clean.

### r01b3_trace.rs / telemetry.rs / shared_abi.rs

`r01b3_trace.rs: event()` sequence (`SEQUENCE.fetch_add` Relaxed), receiver-state probe, queue_lengths -- clean (feature `r01b-runtime-ipc`, dead under default cfg). `telemetry.rs`: `TELEMETRY_PHYS_FRAME` init + `record_syscall`/`record_context_switch`/`sched_now_us` readers, `cpu < 4` bound -- clean. `shared/src/syscall_abi.rs`: selector table + typed-error band + struct ABIs, byte-identical parity vs kernel consts (diff empty) -- clean.

## Honest negatives

Verified-clean surfaces (each traced to the production callee): `drain_orphaned_msi_routes` verdict-gated free; `queue_pending_irq_delivery` coalesce carries `msi`; ISR takes only leaf locks; all four `reap` door callers run outside `CAP_SPACE`; SYS_PRINT chunking bounded; `reply_envelope_msg` extra_words <= 7 / extra_caps <= 3; `resolve_send_caps` null+bound gates; SYS_DEVICE_CLAIM reserved-zero gate; PROCESS_EXIT pending-record keyed (idx, vspace, generation) + sibling gate; SIGNAL badge-0 refusal + single-hold deliver; VCPU reg/sreg decode `id >= VCPU_REG_END -> None`.

## Census

Deep-walk: 6 files / 13,980 lines (abi 1,660, helpers 683, mod 9,872, r01b3_trace 36, telemetry 149, shared 1,580). Totals re-derived live at merged tip `a83fd6f65`: TRACK-U `| ` rows 1,255; lib.rs `pub mod` decls 1,469; `fn defect_` sites 1,583+mine(6); `kernel/src` dir_loc 175,270.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<iso> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_w25_audit_syscall_boundary2` -- 10 green (record/scope/negative/census/amendment-window pins); the four `defect_sb2_*` pins expected-red (assert the healed shapes).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021 --check` on the pin file -- clean.
- paired full `--lib` (no filter), detached worktrees head `fd143f698` vs base `a83fd6f65` (pre-R4 label: R4 is records-only, production tree byte-identical to head): base 13879 pass / 1470 fail, head 13878 pass / 1485 fail, healed 0, common 1470. Head-only delta 15 buckets: 4 own expected-reds + 8 sibling scope/census pins (records drift) + 3 `r05_vm_a1` `TEST_LOCK` PoisonError harness contamination (parent serial repro: both SHAs 5 pass / 3 fail identical set; parallel poisons a different set -- not a VM regression; full-run root cause not claimed). Raw logs + provenance + sets: `kernel/logs/w25-audit-syscall-boundary2/paired-*`.
- Evidence `kernel/logs/w25-audit-syscall-boundary2/` + sidecar `kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt`.
