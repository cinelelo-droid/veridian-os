# fix-w25-irq-kick-wedge -- the F-IRQ-7 designation-kick wedge fix

Lane: `fix/w25-irq-kick-wedge` off `origin/wave1/integration`
tip `d866f50de`. Fixes the tip regression the
w25-irq-delivery-fixes merge `3ae9b7d35` introduced (its own
F-IRQ-7 closure stands -- this lane corrects a defect in the
designation's *kick transport*, not its semantics). Disclosed
by the w25-sched-affinity lane's PR #596 bisection; the
w25-copy-file-range lane's independent bisect (`46c8e0597` ->
tip via `3ae9b7d35`/`4d45dd1ae`) gave the same mechanism.
Host pins: `kernel/tests/r01a-host/src/r_fix_w25_irq_kick_wedge.rs`.
Sidecar: `kernel/logs/solo-integration/fix-w25-irq-kick-wedge.cmd.txt`;
logs: `kernel/logs/irq-kick-wedge/`.

## The defect

At merged tip, the w22-virtio-console carrier's guest stalls
before its first marks: no `w15 userspace` line, the leg
times out at `w4 run done` with `exits=4930` (vs 18198
fixed), and the teardown census reports `w25sa done: ... all=0`.

**Bisection** (`carrier-bisect-nokick1.log`,
`carrier-bisect-nokick2.log`): neutering EITHER F-IRQ-7
designation `vcpu_kick` alone sustains the wedge -- the two
kicks are both load-bearing, with two distinct signatures.
Neutering BOTH unblocks the guest.

## Root cause -- two layers

**Layer 1 (kick-exit storm).** The F-IRQ-7 designation rides
`vcpu_kick` -- `space.rs:11896` stores the kicker's
`table_slot` into `irq_injection.inject_dest`, the leg calls
it immediately ahead of every `vm_inject_interrupt` commit
(:16289) and inside the IOAPIC drain (:16407). In
`VcpuObject::run`, the `kick_pending` consume drained
`inject_dest` and returned `Ok(VmExit::Kick)`
*unconditionally* -- before the backend dispatch reached the
`staged_inject`/`pending_vector` consume. Each Kick exit
re-entered the leg's drain, whose designate-kick (refused
`InjectOccupied` commits included) re-latched `kick_pending`,
so the next entry consumed the fresh kick and exited Kick
again -- a storm that starved the guest with its vector
permanently staged. `kick_pending` is arm-side bookkeeping
that `interrupt_projection.py`'s `door_bound::kick`
deliberately does not model, and the wedge lives in
`VcpuObject::run` entry code outside the extracted surface --
the extractor needed no update.

**Layer 2 (resident park starvation).** Even with the storm
closed, a *deferred* delivery -- a `staged_inject` head or a
`staged_inject_tail` element (the LVTT tick demoted behind
the guest's #PF exception storm by the ext-demote rule) --
can survive vCPU-resident behind a `hlt`. The leg's park
loop latches only on fresh door commits; no source names a
vCPU-resident vector, so the guest parked permanently for
the tick the tail already held -- the W17 producer-absence
bound one layer down.

## The fix (kernel/src delta: `vm.rs` only)

**Consume-through kick gate** (`vm.rs`, both consume sites --
the generic consume and the `guest-apic-bus` ModelOnly arm):
after draining `inject_dest`, return `Ok(VmExit::Kick)` only
when nothing is staged:

```rust
let delivery_staged = unsafe {
    (*vcpu).staged_inject.is_some()
        || !(*vcpu).staged_inject_tail.is_empty()
        || (*vm).irq_injection.pending_vector.is_some()
};
if !delivery_staged {
    return Ok(VmExit::Kick);
}
```

A staged entry falls through into the backend, whose own
consume drains the vector and delivers it. A naked wake kick
-- nothing staged -- keeps the row-76 `Kick` report the w9
sampler consumes. The designation drain itself is unchanged
(F-IRQ-7 isolation stands verbatim).

**`VmExit::HaltResident`** (same kind, payload-in-zero-slot
-- the `VmExit::Eoi` precedent): the shared exit tail
converts `Ok(VmExit::Halt)` into `Ok(VmExit::HaltResident)`
only while a resident still waits (`staged_inject` or
`staged_inject_tail` non-empty); `encode()` maps it to
`(VCPU_RUN_EXIT_HALT, 1, 0)` -- wire-kind unchanged,
frozen-surface safe. `last_exit_hlt` latches on the
pre-transform `Halt`, so the resumed entry's halted-path
consume delivers the resident verbatim. In
`vmm_smoke/src/linux_leg.rs` (test domain), the
`exit == VCPU_RUN_EXIT_HALT` arm gains:

```rust
if p0 != 0 {
    w15_inj_in_flight = true;
    w15_resume_pending = true;
    w15_slot_drains += 1;
}
if p0 == 0 { /* park block, verbatim */ }
```

so a resident-staged halt resumes into the next entry
instead of polling producers that cannot name it.

## What is NOT touched

- `cap/space.rs`: the `vcpu_kick` designation store, the
  `InjectOccupied` refusal, `pending_demotable` -- zero
  lane-window bytes (pinned).
- `vmxrun.rs`: the consume gates and the tail-full
  designation re-latch -- zero lane-window bytes (pinned).
- `docs/verification/interrupt_projection.py`: no model
  change -- the wedge was in non-extracted entry code.
- `r_ext_interrupt_correctness.rs`,
  `r_w25_irq_delivery_fixes.rs`: defect pins + healed
  closures stand verbatim.

## Witness before/after

- **Before** (`carrier-tip-wedged.host-smp1-m768.log`):
  stall -- no `w15 userspace`, `w4 run done: exits=4930`,
  census `w25sa done: ... all=0`.
- **After** (`carrier-fixed4-persona.log`, `--timeout 600`,
  `VMM_SMOKE_FEATURES=w22-virtio-console --cpu host --smp 1
  --memory 768 --release`): `w15 userspace` at exit 4759,
  all 18 `w25sa` marks, `w25sa all ini=1 boo=1 pid=1 wrt=1
  nrm=1 zro=1 set=1 emt=1 off=1 mix=1 hib=1 szz=1 kid=1
  xst=1 epm=1 esr=1 eft=1 eq0=1 cls=1 ok=1`, `w4 guest halt
  after exits=10008`, `w15 post-userspace bound: 8192 kernel
  exits`, `w4 run done: exits=18198`, leg census `w25sa
  done: ini=1 ... cnt=1 all=1 sa=11 ga=16 fx=13`, and the
  `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`
  terminal marker -- the full w25-sched-affinity carrier
  contract.

## Gates

- Carrier to terminal marks: above (`kernel/logs/irq-kick-
  wedge/carrier-fixed4-persona.log` + `.cmd.txt`).
- Scoped pin suite: `r_fix_w25_irq_kick_wedge` (8 tests) +
  `r_ext_interrupt_correctness` defect pins +
  `r_w25_irq_delivery_fixes` + `r_w25_sched_affinity` green
  (verbatim tails in the sidecar).
- `bash tools/check-abi-freeze.sh`: PASS (sidecar tail).
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none --features w22-virtio-console`: clean.
