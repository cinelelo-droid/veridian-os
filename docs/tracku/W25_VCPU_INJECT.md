# w25-vcpu-inject -- the AP-HLT wake frontier, named at byte level

Lane `feat/w25-vcpu-inject` off `origin/wave1/integration` (tip
`848337d65`). Goal evidence: a BSP->AP vCPU-SCOPED delivery -- a
targeted IPI that lands only on the AP vCPU, wakes it from HLT, and
stages nothing on the BSP. Verdict: PARTIAL, bound proven. The
delivery is impossible under the frozen ABI and the lane documents
the gap instead of faking it: the one interrupt-inject door carries
no vCPU selector, and its kernel impl is broadcast-by-definition.

Canonical evidence:
`kernel/logs/w25-vcpu-inject/carrier-release.host-smp1-m768.log`
(carrier recipe in
`kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt`).

## The gap: row 56 has no vCPU field

`SYS_VM_INJECT_INTERRUPT` (row 56, `shared/src/syscall_abi.rs`) is
the only door that stages a guest-vector for later delivery. Its
frozen wire shape is exactly two arguments:

    RDI = vm_cptr   RSI = vector(u8)
    RDX = R10 = R8 = 0            -- spare registers, no selector

`libveridian::syscalls::vm_inject_interrupt(vm_cptr, vector)`
issues `syscall(SYS_VM_INJECT_INTERRUPT, vm_cptr, vector, 0, 0, 0)`
-- there is no register slot in which a vCPU cptr could ride.
`abi-freeze-1.0.manifest.txt` row 1589 pins the same shape.

The kernel's side of the contract, `kernel/src/cap/space.rs`
`vm_inject_interrupt`, latches EVERY populated non-dying vCPU and
calls `vm::VmObject::inject_interrupt_vcpu(vcpu, vector)` on each.
The comment carries the contract verbatim:

    "every >=32 commit is a broadcast by definition"

The single scoped carve-out is `reflection_targeted`: a commit
with `vector < 32` stages only on vCPUs whose `reported_exception`
matches -- a synchronous reflection, not a selectable target. No
combination of the row's arguments can express "the AP alone"; the
ABI has no field for it.

`SYS_VCPU_KICK` (row 76) is the only vCPU-addressed *event* door
on the surface and it is vectorless -- `pub fn
vcpu_kick(vcpu_cptr: u64)`, one argument, no vector, reported to
the consumer as `VCPU_RUN_EXIT_KICK`. The full `vcpu_cptr` door
set is RUN (52), PAUSE (53), REGS (71), SREGS (72), KICK (76) --
the four state doors move control state, not interrupt vectors.
Scoped-but-vectorless cannot deliver a
call-function IPI at all (named in W24_CPUHP_ONLINE.md's bound
text; the no-op arm `VCPU_RUN_EXIT_KICK => {}` stands verbatim).

`vm::VmObject::inject_interrupt_vcpu` itself is per-vCPU -- but it
is reachable ONLY from the broadcast loop above. No
`SYS_VCPU_INJECT_*` constant exists among the 130 rows.

## What this lane built (the route half, model-side only)

The leg proves the bound at byte level rather than asserting it:

- `Lapic` gains raw pending-set reads `ipi_latched()` /
  `nmi_latched()` (vmm_smoke/src/boot/consumer.rs). The existing
  `pending_ipi`/`pending_nmi` answer the delivery question
  (`icr_enabled`-gated); the census asks the latch question --
  a unit the guest disabled mid-run still shows the
  demonstration. Raw reads, peek-form, no clear.
- `smp_entry::Ap` gains the reverse direction of the xipi
  bridge, `xipi_to_ap`: Remote-resolved sends on the BSP's
  outbound mailbox (`remote_ipi`/`remote_ipi_q`, the w24 FIFO)
  drain onto the AP lapic's `ipi` pending set via
  `latch_remote_ipi` -- IRR semantics (highest vector front,
  distinct queued, repeats coalesce, overflow counts
  `ipi_drop`). The drain runs on every AP step and prints
  `w25inj xipi-to-ap dm=<d> vec=0x<v> n=<entries>` per send.
- `Ap::w25inj_probe(&mut bsp_lapic)` is the leg's teardown
  probe, called once from linux_leg.rs at census time (after
  `step`/`observe` have retired, so the frozen `icr=` count and
  the `bound=` name are untouched). It issues the send the
  guest's linux never makes -- a fixed-vector ICR write,
  destination = AP's APIC id 1, encoding chosen by the BSP's
  live mode (x2APIC 32-bit dest / xAPIC top-byte dest) -- through
  `bsp_lapic.write(LAPIC_ICR)`, the REAL decode path a guest
  write would take. The send resolves Remote, rides the
  outbound mailbox, and latches on the AP.
- The census line follows `ext-smp done:` verbatim:

    [vmm_smoke] w25inj done: probe=1 to_ap=1 pend=1 nmi=0
        ap_ipi_drop=0 delivered=0 bsp_staged=0 door=row56

`delivered` (scoped commits onto the AP) and `bsp_staged`
(vectors knowingly staged on the BSP for AP sends) are the
bound's counters: both are zero BY CONSTRUCTION -- no scoped
commit was ever attempted (the ABI carries no vector-bearing
vCPU-scoped door), and no AP-bound send ever rode the broadcast
door, so nothing spurious landed on the BSP's
pending/staged/tail. The counters never observe row 56's
commits: the broadcasts that did run on this carrier (the `w23`
census records 21 of them -- BSP-bound deliveries and exception
reflections, none an AP-bound send) staged on every populated
non-dying vCPU symmetrically, and they cannot move these
fields.

## What the carrier shows

The AP repeats the w24 trajectory unchanged: `w24 sync v=5 n=214`
(CPU_ONLINE), three `w24 xipi dm=0 vec=0x0xfb` AP->BSP
call-function IPIs, `ext-smp AP bound: AP-HLT-frontier` (the AP
in cpu_idle's HLT). The guest itself issues zero BSP->AP sends on
this carrier (`icr=4` -- INIT/SIPI only), which is why the
probe is leg-issued and labeled as such. Then, verbatim:

    [vmm_smoke] w25inj probe vec=0x0x42 icrh=0x0x1000000 xapic
    [vmm_smoke] w25inj xipi-to-ap dm=0 vec=0x0x42 n=236
    [vmm_smoke] ext-smp done: ... bound=AP-HLT-frontier
    [vmm_smoke] w25inj done: probe=1 to_ap=1 pend=1 nmi=0
        ap_ipi_drop=0 delivered=0 bsp_staged=0 door=row56

`pend=1` beside `bound=AP-HLT-frontier` is the proof shape: the
route half exists end to end (ICR write -> Remote resolve ->
mailbox -> latch), and the door half does not (no selector; the
vector can be latched but never delivered to the AP alone).
`bsp_staged=0` is the zero-spurious assertion, by construction.

## [DECISAO]: the selective-inject contract (F-SMP-1 shape)

An F-SMP-1-style contract for a scoped inject door would need at
least:

- Wire: a new row (or a row-56 extension using a spare register)
  carrying `vcpu_cptr` alongside `vm_cptr`+`vector` -- e.g.
  `SYS_VCPU_INJECT_INTERRUPT` with RDI=vcpu_cptr RSI=vector, the
  door the `vbridge`/`vmm_smoke` split needs to aim a vector at
  one vCPU.
- Semantics: stage on the addressed vCPU only; never touch the
  Vm-level `irq_injection.pending_vector` shadow (which the
  broadcast door and every run arm currently consult -- its
  ownership under a scoped door needs a rule, the same hole
  F-SMP-1 named for broadcast-shadow vs target vCPU state).
- Occupancy: the F-W16NB-REV-1 refusal contract
  (`InjectOccupied`, exception-priority demote) collapses to a
  single-vCPU latch -- no cross-latch serialization is needed,
  which is the strongest argument a scoped door is cleaner than
  the broadcast.
- Delivery policy to decide: whether a staged vector wakes a
  HLT'd target (the AP-HLT wake this lane is the frontier for)
  or waits for the next run entry like a KICK-flag consume.
- Refusals: wrong cap type / missing WRITE / unknown or dying
  vCPU -> `SYS_ERR_VM_DENIED`/`SYS_ERR_VM_INVALID`, matching the
  kick door's refusal table.

This is ABI territory -- frozen manifest, [DECISAO]-grade, not
authored here. The lane names the missing field (row 56 carries
`vm+vector`, no vCPU slot on the wire) and proves the bound
rather than committing a broadcast and calling it scoped.

## Scope

`vmm_smoke/src/boot/consumer.rs` (raw latch reads),
`vmm_smoke/src/linux_leg/smp_entry.rs` (reverse bridge + probe +
census), `vmm_smoke/src/linux_leg.rs` (one callsite inside the
`ext-smp-ipi` cfg gate). ZERO kernel/src/shared/libveridian/init
bytes -- model-side only, per lane scope.

Evidence: canonical carrier log + `payload-build.log` under
`kernel/logs/w25-vcpu-inject/`; pin file
`kernel/tests/r01a-host/src/r_w25_vcpu_inject.rs`; sidecar
`kernel/logs/solo-integration/w25-vcpu-inject.cmd.txt`; TRACK-U
END row `| w25-vcpu-inject |`.
