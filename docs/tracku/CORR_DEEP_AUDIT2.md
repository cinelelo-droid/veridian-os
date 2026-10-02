# CORR-DEEP-AUDIT-2 -- corrective lane

Closes the last two open findings of the deep-interrupt-
delivery audit (`kernel/logs/deep-interrupt-audit/
DEEP-AUDIT-INTERRUPT-DELIVERY.md`, verdict REVISE --
0c/4M/2m/4n, merged @cb94c9f57): F-DA-3, F-DA-4. This
branch (`corr/deep-audit-2`) is based on `wave1/integration`
tip 179adc017 (the audit-merge-20 merge). Edits live in
`kernel/src/arch/x86_64/vmxrun.rs` (the consume path's
pending-latch partition + the halt-swallow mask),
`kernel/src/cap/space.rs` (the door's commit partition), and
`kernel/src/vm.rs` (the SVM + ModelOnly consume arms) --
zero `vmm_smoke`/`shared` ABI bytes, zero edits to the audit
pin file and zero edits to the report's findings (the
addendum is append-only, under `## Corrective addendum
(corr-deep-audit-2)`).

## F-DA-3 (M) -- halt-swallow preserves blocking-by-NMI

Finding: an NMI-blocked vCPU that executes HLT has its NMI
block cleared by the wake path. On real silicon blocking-by-
NMI (interruptibility bit3) survives until the NMI handler's
IRET; the halt-swallow clear lifted it together with the
stale instruction shadows, so a queued second NMI could nest
inside the first handler without any IRET.

Closure: the halted arm's clear (`vmxrun.rs`, inside
`if halted && guest_intst & 0xf != 0`) now masks with
`& !0x7` instead of `& !0xf`, on both the 0x4824 writeback
and the local deliverability copy. Bits 0 and 1 -- the stale
block-by-STI / block-by-MOV-SS shadows the halt-swallow
exists to lift -- still clear; bit 2 (the legacy SMI-block
bit) keeps clearing as before so the ext-side behavior is
unchanged there; bit 3 (blocking-by-NMI) survives the wake.
The surviving bit is architecturally meaningful only inside
an NMI handler window -- it was armed by the NMI's own
successful entry, and only that handler's IRET releases it.
A halted NMI-handler's wake therefore leaves bit3 armed,
and the NMI arm's gate (`intst & 0b1111 != 0` on the fresh
field) defers a second committed NMI unarmed -- "staged
UNARMED", the nohz park channel -- instead of nesting.

The change is deliberately narrow: the external
deliverability gate `intst & 0b0111 == 0` never consulted
bit3 (the superset mask covers bits 0..2 only), so a halted
guest's ext wake still delivers on the same inputs; the
fail-closed `u64::MAX` phantom stays blocked; and nothing
in the VMCS writeback feeds this consume's own gates, so
the fix only changes what the *next* entry sees.
`defect_da3_halt_swallow_preserves_active_nmi_block` ->
green (the model's nmi_shadow trace now runs: NMI arms on
the clean shadow, the halted ext wake delivers 48 while the
writeback keeps bit3 set, and the second NMI defers).

## F-DA-4 (M) -- delivery surfaces partition by vCPU

Finding: a #PF reflected while vCPU0 runs contaminated
vCPU1's delivery surface. The door committed the vector to
every latched vCPU, and the first sibling's consume took the
shared `pending_vector` latch -- arming a code-free copy of
the fault on an instruction stream that never faulted and
destroying the faulting vCPU's shadow before its consume.

Closure: delivery surfaces are keyed by vCPU at both ends
of the witness path.

* Door (`kernel/src/cap/space.rs`, `vm_inject_interrupt`):
  a commit of vector <32 that at least one live vCPU
  reported (`reported_exception` matches the vector) is a
  synchronous reflection -- it stages on each reporting
  vCPU only; non-reporters `continue` past the per-vCPU
  commit. Each reporter still draws its own error code
  inside `inject_interrupt_vcpu`. A <32 commit no vCPU
  reported -- a host-driven NMI/exception -- keeps the
  external broadcast policy, and every >=32 commit is a
  broadcast by definition. The shared latch still shadows
  the commit for occupancy, and the occupancy pre-pass is
  unchanged.
* Consume (`vmxrun.rs`): the pending latch is owner-keyed.
  A `<32` latch is taken only when this vCPU already
  carries the commit's copy -- a staged head equal to it,
  or a matching `reported_exception`; every other arm takes
  it verbatim as before. A bare sibling that stages nothing
  and reported nothing leaves the latch standing for its
  owner, whose own consume still coalesces it as the
  counted dup.
* SVM (`vm.rs` `svm_vcpu_run`): the same partition, keyed
  on the only copy an SVM vCPU can hold -- its own V_IRQ
  arm in the VMCB (every broadcast commit arms it on every
  live vCPU) or a matching `reported_exception`; a failed
  VMCB read stays fail-closed and takes the latch verbatim.
* ModelOnly (`vm.rs` model arm): the same
  staged-or-reported partition; the host model's frozen
  invariant (inject slots consumed, tail untouched) holds.

`defect_da4_reflection_is_local_to_faulting_vcpu` -> green
(the model's reflect_target trace now runs: cpu0 delivers 14
with its paired code 5 while cpu1 neither stages the fault
nor takes the latch -- both consume orders checked).

## Evidence

The audit's own symbolic model re-runs on the fixed source:
`rustc` compiles the verbatim consume/door/relatch slices
into the standalone transition harness, and twelve of the
thirteen scenarios exit clean -- the six defect drivers
(starvation, fifo, nmi_shadow, reflect_target, drop_log,
reset_epoch) and the six green mechanism probes (admit,
symmetry, ownership, priority_pending, age, gate_relatch).
`kernel/logs/corr-deep-audit-2/scenarios.host.txt` records
the run.

The frozen `green_reachable_symbolic_graph_closure` assert
(`seen.len() == 3518`) is expected-red on the unmodified
base as well: the corr-deep-audit merge window legitimately
changed the tail-shape state space (that lane's own
addendum records the true quotient at 3317), and the frozen
assert was written before that merge. The fix is provably
graph-neutral -- the reachable canonical-key set under this
branch is byte-identical to base at 3317 states / 8
occupancy cells / tail lengths 0..4 -- so the drift is
classified, not chased.

Serial-suite delta vs the lane base: exactly the two defect
pins flip red->green; zero previously-green pins regress.

## Bookkeeping

* pin file `kernel/tests/r01a-host/src/r_corr_deep_audit2.rs`
  (9 tests) -- `pub mod r_corr_deep_audit2;` at lib.rs END,
  sorted MODS/ROWS admits.
* TRACK-U END row `| corr-deep-audit-2 |`.
* sidecar `kernel/logs/solo-integration/corr-deep-audit-2.cmd.txt`.
* evidence `kernel/logs/corr-deep-audit-2/scenarios.host.txt`.
* audit doc: append-only `## Corrective addendum
  (corr-deep-audit-2)` with the CLOSED table and the
  defect-pins paragraph.
* US-ASCII throughout.
