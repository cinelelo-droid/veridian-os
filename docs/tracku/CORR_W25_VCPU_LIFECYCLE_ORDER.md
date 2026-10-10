# CORR-W25-VCPU-LIFECYCLE-ORDER -- corrective leg for w25-audit-vm-runloop

Lane `corr-w25-vcpu-lifecycle-order`, branch
`feat/corr-w25-vcpu-lifecycle-order`, PR base `wave1-integration`.
Branched off the `wave1-integration` tip `48e7b79ac` (which already
carries the audit merge -- PR #812, `w25-audit-vm-runloop`, verdict
0c/1M/2m/4n).

Audit doc: `docs/tracku/AUDIT_VM_RUNLOOP.md`. This lane heals the
lifecycle/commit-order family -- F-VR-5 (m), F-VR-6 (m), F-VR-7 (n)
-- the three findings that hand stale state across a lifecycle or
commit-order boundary. F-VR-1 (M) and F-VR-2/3/4 (n) stay OPEN to
their own sibling lanes. The three ledger rows in
`docs/tracku/AUDIT_FINDINGS.md` are updated in place (assignee
`corr-w25-vcpu-lifecycle-order`, status stays OPEN for the
integrator flip). Exactly three kernel/src surfaces touched, one
per finding.

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_vcpu_lifecycle_order.rs`.
Sidecar:
`kernel/logs/solo-integration/corr-w25-vcpu-lifecycle-order.cmd.txt`;
gate logs `kernel/logs/corr-w25-vcpu-lifecycle-order/`.

## F-VR-5 (m) -- teardown scrubs the slot-keyed inject designation

`inject_dest`/`pending_dest`/`pending_vector` key on `table_slot`,
not the `(slot, generation)` identity: a designate or committed
pending to a dying slot was inherited by a slot-reused vCPU, and a
`pending_dest` naming a dead slot wedged the shared latch into
permanent `InjectOccupied` until `SYS_VM_RESET`
(`reset_delivery_epoch` was the only scrub surface).

Heal (kernel/src/cap/space.rs `free_vcpu`): right after the
`vcpu_table[table_slot]` / guest-APIC `populated`/`reset_target`
clear, the teardown now runs the `reset_delivery_epoch` scrub
narrowed to the dying slot -- `inject_dest` is
compare-exchanged back to `INJECT_DEST_NONE` when it names
`table_slot`, and a `pending_dest == Some(table_slot)` latch drains
`pending_vector` and `pending_dest` together (a designated pending
is dropped rather than re-broadcast or mis-delivered). A reused
slot inherits nothing; the wedge leg is gone.

Defect pin `defect_vr5_teardown_scrubs_inject_designation` flips
green on real literals: the `fn free_vcpu(` body carries
`irq_injection`/`inject_dest`/`pending_dest`.

## F-VR-6 (m) -- observe retires RIP before the shadow commits

`guest_apic_runtime::observe` ran the complete arms' shadow
side-effects (`eoi()` ISR retire, `send()` IPI delivery) under the
bus lock, dropped it, and only then ran the one fallible step
`reg_write(VcpuReg::Rip, next)?` -- a SVM `set_guest_rip` Err
propagated post-commit, so the retry re-faulted on the same store
and double-delivered IPIs / double-retired the ISR.

Heal (kernel/src/vm/guest_apic_runtime.rs): a `retires` match now
decides completion BEFORE the side-effects run, still inside the
critical section -- the EOI arm always completes; the ICR-low arm
completes exactly when `send` would Deliver, which the read-only
`targets` surface plus the legality predicate decide without
mutating. `v.reg_write(VcpuReg::Rip, next)?` runs when `retires`
holds, so a refused writeback propagates with every LAPIC state
untouched -- the F-VD-2 effect-before-retire ordering the fix
direction named (the advancing Rip written inside the bus-lock
critical section before the side-effect arms).

Defect pin `defect_vr6_observe_commits_after_last_fallible` flips
green on real literals: the banned `drop(bus); if complete { if
let Some(next) = next { v.reg_write(...) }` ordering is gone.

## F-VR-7 (n) -- the ASID counter commits after provisioning

`provision_vcpu_state` bumped `*next_asid` before the fallible
`VmcbPage::new_zeroed()` -- a refused `SYS_VCPU_CREATE` consumed an
ASID with no object to retire it into (the pool is monotonic, never
recycled).

Heal (kernel/src/vm.rs): `*next_asid += 1` now runs only after
`VmcbPage::new_zeroed()`, `set_asid`, and `set_guest_boot_real_mode`
have all succeeded -- the F-CLR-REV-1 registry-preflight shape, one
level down.

Defect pin `defect_vr7_asid_commits_after_provision` flips green on
real literals: `VmcbPage::new_zeroed()` precedes `*next_asid += 1`.

## Discipline kept

- The audit pin `r_audit_vm_runloop.rs` is byte-frozen inside the
  lane window `LANE_FORK..LANE_HEAD` -- all three defect pins flip
  green on real healed literals, never edited asserts.
- The frozen pins that record the defective pin-point state go red
  at this lane's head: `lexical_recount` (the healed
  `guest_apic_runtime.rs` sits inside the deep-walk census),
  `defective_sites_verbatim_at_pin` (the F-VR-5/6/7 site literals
  it records are exactly what this lane heals), and the
  `census_re_derived_at_pin_point` live cells (rows/decls/defect
  sites/dir_loc drift by this lane's records + heal delta) -- the
  standard frozen-collateral class the integrator re-derives at
  merge, disclosed verbatim-red in the sidecar.
- The audit doc delta is append-only: `## Corrective addendum
  (corr-w25-vcpu-lifecycle-order)` at file end with `| id | status
  | closure |` CLOSED rows for F-VR-5/6/7; the frozen findings stay
  verbatim.
- The ledger delta is exactly the F-VR-5/6/7 rows' assignee cells
  (`fix lane pending` -> `corr-w25-vcpu-lifecycle-order`); status
  stays OPEN; F-VR-1..4 keep `fix lane pending` for their own
  lanes.
- kernel/src delta is exactly the three named sites
  (`cap/space.rs` teardown, `vm/guest_apic_runtime.rs` observe,
  `vm.rs` provision) -- three independently readable heals, +51
  lines net including the finding-tagged comments.

## Gates

- `cargo test --lib r_corr_w25_vcpu_lifecycle_order` -- own pins
  green.
- `cargo test --lib r_audit_vm_runloop` -- `defect_vr5`/`defect_vr6`/
  `defect_vr7` flip green via real literals; the armed sibling
  pins (`defect_vr1..4`) and the frozen pin-point records stay red
  by design.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none`
  (default + `guest-apic-bus`) -- clean.
- `rustfmt --edition 2021` on the authored pin module only;
  US-ASCII on all authored files.
