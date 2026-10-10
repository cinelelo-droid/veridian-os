# CORR-W25-VCPU-PENDING-RELATCH -- corrective leg for audit-vm-runloop

Lane `corr-w25-vcpu-pending-relatch`, branch
`feat/corr-w25-vcpu-pending-relatch`, PR base `wave1-integration`.
Branched off the wave1-integration tip `48e7b79ac` (which already
carries the audit merge -- PR #812, `w25-audit-vm-runloop`).

Audit doc: `docs/tracku/AUDIT_VM_RUNLOOP.md` (seven findings
F-VR-1..7 opened `| OPEN |`). This lane heals the three
consumed-pending/not-relatched findings F-VR-2/3/4 -- the dispatch's
named trio, all inside `kernel/src/vm.rs`. The ledger rows in
`docs/tracku/AUDIT_FINDINGS.md` are updated in place (assignee
`corr-w25-vcpu-pending-relatch`, status stays OPEN for the
integrator flip). Exactly one kernel/src surface touched:
`kernel/src/vm.rs` (+104 lines net; the three heals are
independently readable).

Corr pin module:
`kernel/tests/r01a-host/src/r_corr_w25_vcpu_pending_relatch.rs`
(9 tests). Sidecar:
`kernel/logs/solo-integration/corr-w25-vcpu-pending-relatch.cmd.txt`;
gate logs `kernel/logs/corr-w25-vcpu-pending-relatch/`.

## F-VR-2 (n) -- SVM VINTR clears swallowed Vmcb write errors

The `VM_SVM_EXIT_VINTR` bookkeeping ran
`let _ = vmcb.set_int_vector(0);` / `let _ = vmcb.set_int_control(0);`
-- a refused VMCB write left the delivered V_IRQ armed, so the next
entry re-injected the already-consumed vector. The clears now map
through `svm_err_to_vmm` like every neighboring VMCB write in the
arm; the site stays inside the VINTR leg ahead of the mid-flight
kick consume (the F-VXD-3 ordering the healed dispatch pin asserts
is untouched). The defect pin
`defect_vr2_svm_vintr_bookkeeping_checked` asserts both `let _ =`
literals are gone file-wide -- green via the real healed literals.

## F-VR-3 (n) -- SVM arm never relatched entry pendings

The arm consumed `init_pending`/`pause_pending` before entry and
never relatched them on a refused entry: any post-consume `?` Err
(VMCB read/write, the APIC-claim early return, the NMI refusal) or
`VM_SVM_EXIT_INVALID` dropped the door-committed INIT delivery and
the pause fold silently. The VMX arm relatches both verbatim on its
entry-fail leg (F-VWS-8 heal, `vmxrun.rs:1179-1191`).

The heal carries `SvmEntryRelatch`, a `Drop` guard armed at the
first consume: `relatch.init`/`relatch.pause` record which pendings
were consumed, and `Drop` writes `init_pending`/`pause_pending`
back to `true` while `armed` holds. `Drop` covers the whole
post-consume `?` fan-out with no per-site edit. The guard disarms
only when `raw_exitcode != VM_SVM_EXIT_INVALID` -- a real entry
committed the delivery, so the consume is honest; `INVALID` (and
every Err leg before the exit code is known) keeps the guard armed
and the pendings relatch. The defect pin
`defect_vr3_svm_relatches_entry_pendings` asserts
`init_pending = true` + `pause_pending = true` inside
`fn svm_vcpu_run` -- green via the guard's relatch writes.

## F-VR-4 (n) -- ModelOnly arm discarded consumed staged slots

The arm consumed `staged_inject`/`staged_msr`/`staged_io` + the
shared pending latch via `ptr::read`/`ptr::write`, then discarded
them through `let _ = (staged_inject, staged_msr, staged_io,
pending_vector);` -- a door-committed delivery vanished uncounted,
and `staged_inject_tail` was never consumed at all.

The model backend has no delivery path for the staged machinery, so
the honest shape is consume + census (the same W17 contract the
hardware arms write through their defer/age paths): the arm now
also drains `staged_inject_tail` plus the head's
`staged_inject_code`/`staged_inject_age` (a demoted ext-int can no
longer park forever), sums the occupied slots, and lands the count
in the new `W17_MODEL_DROP` census with a bounded `serial_println!`
trace. The defect pin `defect_vr4_model_arm_accounts_consumed_inject`
asserts the `let _ = (...)` discard is gone file-wide -- green via
the real healed literal.

## Discipline kept

- The audit pin `r_audit_vm_runloop.rs` is byte-frozen inside the
  lane window `LANE_FORK..LANE_HEAD`; the live-census cells it
  re-measures (TRACK-U `| ` rows, `pub mod ` decls, `fn defect_`
  sites, `dir_loc kernel/src`) drift by exactly this lane's records
  and go ambient head-only red until the integrator re-aims them at
  merge -- the sanctioned verbatim-admit-drift class. The defect
  pins themselves stay zero-edit.
- The audit doc delta is append-only: `## Corrective addendum
  (corr-w25-vcpu-pending-relatch)` at file end with the
  `F-VR-2/3/4 | CLOSED` rows naming the defect pins; the findings
  stay verbatim.
- The ledger delta is the three F-VR-2/3/4 rows' assignee cells;
  status stays OPEN and the family's other rows (F-VR-1/5/6/7)
  keep `fix lane pending`.
- kernel/src delta is exactly `kernel/src/vm.rs` (+104 lines): the
  three heals are independently readable, each tagged
  `corr-w25-vcpu-pending-relatch (F-VR-N)`, and no unrelated line
  moved.

## Gates

- `cargo test --lib r_corr_w25_vcpu_pending_relatch` -- own pins all
  green (post-evidence run; verbatim tail in the sidecar).
- `cargo test --lib r_audit_vm_runloop` -- the three lane defect
  pins `defect_vr_2/3/4` flip green on real literals; the ambient
  armed reds (defect_vr_1/5/6/7, defect_sd*, the verbatim/census
  projections the lane's records drift) stay red.
- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- full suite, same expected-red set.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel --target x86_64-unknown-none
  [--features guest-apic-bus]` -- clean on both feature sets.
- `rustfmt --edition 2021` own pin file; US-ASCII on all authored
  files.
