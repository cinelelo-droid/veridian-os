# w25-audit-syscall-boundary2 -- record-only hostile audit of the syscall door boundary

Lane `w25-audit-syscall-boundary2`, branch `devin/1791660682-w25-audit-syscall-boundary2`, frozen base `2fcdfc2094a6be8e3670163d34f7918db88260ed` (the `wave1/integration` tip at dispatch; slash and dash aliases equal).

**VERDICT: findings-filed -- 0c / 1M / 0m / 2n.**

Scope: every dispatcher arm and cfg branch of `kernel/src/syscall/mod.rs` (9,872 lines, ~94 selector arms `SYS_YIELD` .. `SYS_VM_VCPU_INIT` plus the `_` catch-all), the bound-interrupt/MSI machinery of `kernel/src/syscall/abi.rs` (1,660), the door helpers of `kernel/src/syscall/helpers.rs` (683), the r01b trace hook (36) and telemetry page (149), with `shared/src/syscall_abi.rs` (1,580) as the published selector/error mirror -- 6 files, 13,980 lines deep-walked. `cap/space.rs`, `sched/scheduler.rs`, `mm/usercopy.rs`, `iommu/mod.rs` and `vm.rs` callees were traced as read-only support to prove mechanisms.

Axes walked per arm: selector/arity decoding and reserved-register gates; saved-register/user-return invariants (which frame fields each arm writes back); checked range arithmetic on user inputs; usercopy cross-page bounds and copy sizes; rights + object-type gates (`lookup_typed_cptr`, `lookup_cptr`); generation/ABA discipline on every consult->mutate pair; mutation-before-refusal and rollback legs; lock order and execution context (ISR vs thread, `without_interrupts` vs bare `CAP_SPACE`).

Prior heals re-verified live at the frozen base (checked negatives, not re-minted): kernel/shared `SYS_*` selector tables byte-identical (104 consts each); `parse_cap_type`'s `u8::try_from` (F-FP-1-3); decode gates W^X / rights / canonical bounds / RFLAGS masks; every `copy_from_user`/`copy_to_user` in mod.rs fixed-size or bounded-chunked (SYS_PRINT <= 4,096 B); IPC wake-flag consumes mutually exclusive and clear all siblings (F-20-6 / F-IPC-1-10 / F-SCH-REV-1-4); timer-event replay keyed on (deadline, wait_seq, generation) (F-ISWR-2); `arm_ipc_timeout_from_frame` fail-closed on lapsed/refused arm (28-rev F-3, F-IPC5-REV-2); `dispatch` clears `tcb.syscall_frame` only on real exit (F-FE-8); peer-frame raw reads gen+state pinned (F-IPC-1-11); `handler == None` mint window unwound on door failure; `unbind_irq_lines_for_claim`'s unconditional vector free is owner-safe (entry still registered at evict); `drain_orphaned_msi_routes` verdict-gates frees; `queue_pending_irq_delivery` coalesces on `msi`; reap/drain callers run before `CAP_SPACE` holds (F-SCHED-11 ordering); SYS_DEVICE_CLAIM reserved-zero register gate; SYS_WAIT refuses `r15` (F-IPC-1-13); `sys_policy_inject` priority-before-commit ordering (F-SYS-POLICY-02).

## Findings

### F-SB2-1 (M) -- `reap_dead_bound_interrupts` evict predicate lacks route identity: re-mint race evicts a live binding

`kernel/src/syscall/abi.rs:1506-1573` vs `:1379-1386`.

The reap runs three phases outside any single hold: snapshot `BOUND_INTERRUPTS` under `without_interrupts` (:1516-1525), `cap_still_live` consult on notification + handler (:1526-1536), then a per-entry evict sweep (:1539-1563). The evict sweep's `same_entry` predicate (:1542-1546) matches only `(irq, notification.cdt_node, notification.cdt_gen)` -- while its sibling sweep inside `drain_pending_irq_deliveries` (:1379-1386) was healed class2-r3 (R-CLASS2-R2-1-1) to also compare `reg.msi == entry.msi`, with the comment there stating verbatim why: without `msi` in the predicate the sweep would evict a live re-minted entry.

That exact race is live in the reap. Window: CPU-A snapshots binding B (dead handler, live notification N); between the snapshot and the evict sweep, claim teardown evicts B via `unbind_irq_lines_for_claim` (releases the band slot by owner verdict, then frees the vector unconditionally at :1470); a rebind mints B' carrying the same `irq` and the same live notification cap -- the same `(cdt_node, cdt_gen)` pair -- plausibly recycling the same band slot and vector (lowest-free allocators). The evict sweep's 3-field predicate matches B', evicts a LIVE binding, and pushes its irq to the caller's mask list. The comment at :1553-1555 -- "the band slot still carries this route's tag, so the owner verdict is true" -- is false in this window: `release_msi_route` on the snapshot's stale route verdicts `false` (slot re-minted), so nothing is unprogrammed, while the unconditional `MSI_VECTORS.free(route.vector)` frees a vector that has very plausibly been recycled into B' itself. Net: silent IRQ loss, an armed IRTE left delivering on a freed vector, and the freed vector re-mintable into a third binding that then receives misattributed deliveries.

Same defect class the class2-r3 heal closed on the drain sweep; the reap sweep was left with the weaker predicate. Fix shape: carry `entry.msi` (and the handler identity where applicable) into the reap's `same_entry`, and gate the release/free on the evicted entry's own route like the drain does.

### F-SB2-2 (n) -- SYS_IRQ_ACK consult->act TOCTOU

`kernel/src/syscall/mod.rs:6767-6795` (MSI arm) and `:6797-6839` (INTx arm).

Both arms snapshot the binding under one `without_interrupts` consult, drop the hold, run `abi::irq_ack_allowed(&bound, &interrupt_cap)` on the snapshot, then act (`abi::msi_rearm(irq)` / `ioapic::unmask(irq)`) outside the hold. A teardown + rebind landing in the gap means: for MSI, `msi_rearm` tests only "vector still allocated" -- a vector recycled to a foreign binding verdicts true and the door reports success for a route the acking cap no longer governs; for INTx, `ioapic::unmask` re-arms an RTE for a now-unbound line, which stays unmasked until the next bind programs it masked. Bounded consequence: no misdelivery (`trigger_hardware_interrupt` drops lines with no registry entry), only a spurious success return and masked-line ISR trips. The stale-consult direction fails closed (`irq_ack_allowed` re-checks claim generation + cap liveness). Fix shape: run the authority check and the act inside the same IRQ-atomic consult, or re-validate the entry's identity before acting.

### F-SB2-3 (n) -- `ORPHANED_MSI_ROUTES` documentation describes an ISR producer that no longer exists

`kernel/src/syscall/abi.rs:1108-1126`.

The doc block claims "the ISR pushes to this queue bare" and derives the `without_interrupts` take discipline from an ISR<->syscall deadlock edge. Post-F-EXPIRQ-REV-3 the ISR (`trigger_hardware_interrupt`, mod.rs:9763) only queues `PendingIrqDelivery`; `orphan_msi_route` (:1131) has exactly one caller, the thread-side evict leg of `drain_pending_irq_deliveries` (:1406). No ISR-reachable producer exists today, so the bare push is safe but the documented contract is stale -- a future reader could either "fix" a non-problem or wrongly assume the queue already tolerates an ISR producer. Fix shape: correct the comment, or move `orphan_msi_route`'s take inside `without_interrupts` to match the documented contract.

## Ledger rows appended

`docs/tracku/AUDIT_FINDINGS.md` section `### w25-audit-syscall-boundary2 findings`: F-SB2-1 (M), F-SB2-2 (n), F-SB2-3 (n), all `fix lane pending` / OPEN.

## Residuals / boundaries

- The audit is static: the F-SB2-1 race window is proven by interleaving analysis against the allocator's lowest-free shape, not by a runtime repro; the pin asserts the healed predicate shape, so a fix that closes the window differently re-aims the pin.
- `shared/src/syscall_abi.rs` mirrors the kernel selector/error table byte-for-byte at the base; a future ABI addition must edit both.
- The 94 selector arms were walked as a group; per-arm notes beyond the findings live in the coverage matrix below and the evidence `census.txt`.

## Coverage matrix (per file / surface)

- `abi.rs`: SYS_*/error/GMAP/VCPU consts, `BoundInterrupt`/`MsiRoute`/`MsiVectorSet`, `BOUND_INTERRUPTS`, `ORPHANED_MSI_ROUTES`(+DROPPED), `PENDING_IRQ_DELIVERIES`(+flag), `drain_pending_irq_deliveries`, `unbind_irq_lines_for_claim`, `reap_dead_bound_interrupts` (-> F-SB2-1), `drain_orphaned_msi_routes`, `msi_rearm`, `irq_ack_allowed`, `SyscallFrame`/`RecvOutput`.
- `helpers.rs`: cspace/vspace root consults, cptr lookup + typed gates, `parse_cap_type`, user addr/entry/stack/rflags validators, `decode_frame_page_flags`, `bound_tcb_thread_idx`, `release_provisioned_user_stack`, recv-output sinks (buffered + unbuffered + vspace), `ipc_copyout_mitigate`, `resolve_send_caps{,_buffered}`, `write_fault_snapshot_output`.
- `mod.rs`: `dispatch`/`dispatch_inner` prologue (drain -> record -> vspace-sync -> frame arm), `arm_ipc_timeout_from_frame`, IPC consume legs, `pair_pending_call`/`gate_reply_owed`, ~94 selector arms incl. SYS_SEND/RECV/CALL/REPLY/REPLY_RECV block+resume paths (-> checked), SYS_SIGNAL/WAIT, SYS_PROCESS_EXIT/T_CB_DELETE, CNODE_*/RETYPE, SYS_INTERRUPT_BIND/MSI_BIND/IRQ_ACK (-> F-SB2-2), SYS_POLICY_INJECT, DMA/virtio/VM door group, catch-all.
- `r01b3_trace.rs`: `event()` sequence + receiver-state probe (feature `r01b-runtime-ipc`).
- `telemetry.rs`: `TELEMETRY_PHYS_FRAME` init + readers (`record_syscall`, `record_context_switch`, `sched_now_us`, bounds `cpu < 4`).
- `shared/src/syscall_abi.rs`: selector table + typed-error band + struct ABIs (parity checked negative).

## Honest negatives

Verified-clean surfaces (each traced to the production callee): `unbind_irq_lines_for_claim`'s unconditional `MSI_VECTORS.free` (entry still registered at evict -> route is ours); `drain_orphaned_msi_routes` verdict-gated free; `queue_pending_irq_delivery` coalesce carries `msi`; ISR takes only leaf locks; all four `reap` door callers run outside `CAP_SPACE`; SYS_PRINT chunking bounded; `reply_envelope_msg` extra_words <= 7 / extra_caps <= 3; `resolve_send_caps` null+bound gates; SYS_DEVICE_CLAIM reserved-zero gate; PROCESS_EXIT pending-record keyed (idx, vspace, generation) + sibling gate; SIGNAL badge-0 refusal + single-hold deliver; VCPU reg/sreg decode `id >= VCPU_REG_END -> None`.

## Census

Deep-walk: 6 files / 13,980 lines (abi 1,660, helpers 683, mod 9,872, r01b3_trace 36, telemetry 149, shared 1,580). Pin-time totals re-derived live: TRACK-U `| ` rows 1,253; lib.rs `pub mod` decls 1,467; `kernel/src` dir_loc 175,270; `kernel/src/sched` 9,242.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<iso> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib r_w25_audit_syscall_boundary2` -- record/scope/negative pins green; the three `defect_sb2_*` pins expected-red (assert the healed shape).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021 --check` on the pin file -- clean.
- Evidence `kernel/logs/w25-audit-syscall-boundary2/` + sidecar `kernel/logs/solo-integration/w25-audit-syscall-boundary2.cmd.txt`.
