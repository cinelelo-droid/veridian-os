# W21 EFER Door -- the WRMSR legality check at the exit fold

Lane `w21-efer-door` (impl, feat/w21-efer-door off
origin/wave1/integration). Task: close the upstream residual
w20-pdptr-shadow named -- the door-write model's WRMSR handling
was #GP-permissive on `IA32_EFER` writes, letting the guest
compose the architecturally-impossible state (LMA lost while
CR0.PG=1, CR4.PAE=1) that powered the w19 trampoline wedge and
forced the PDPTR stale-shadow discovery.

Verdict: **FIXED at the true layer** -- the guest `WRMSR` to
EFER now gets silicon's legality verdict in the vmxrun exit
fold, before the write is reported to the leg. An illegal
operand is refused at the door, RIP stays on the faulting
instruction, and the fold reports `VmExit::Exception { 0xd,
Some(0) }` so the proven w16/w19 reported-exception machinery
delivers a real `#GP(0)` -- vector 0xd WITH its error code --
to the guest. The named w19 wedge state -- `LMA=0` held under
`CR0.PG=1`, `CR4.PAE=1` -- cannot compose through the guest's
WRMSR path (the bound this lane proves; the residual section
names what it does not cover); legal EFER writes pass through
unchanged.

## What hardware does (the semantics named)

SDM: `WRMSR` to `IA32_EFER` raises `#GP(0)` when the operand
sets a reserved bit, and when it modifies `EFER.LME` while
`CR0.PG` holds. Both directions are illegal on real hardware --
setting LME under active paging is as forbidden as the clear
the w19 trampoline composed (LMA=0 with PG=1, PAE=1). The
writable surface is `SCE|LME|LMA|NXE` (`0xD01`); `LMA` itself is
read-only at apply time, so an operand carrying it is tolerated
and the applied value recomputes it (`sreg_effective`) --
silicon's ignore-on-write. Every other operand bit faults.

## Where the check lives (the layer decision)

The check runs in the `vmxrun.rs` exit fold -- not the leg --
for four reasons:

- A synthesized exception carrying an error code can only
  reach the guest through the reported-exception arm: the
  inject door (`SYS_VM_INJECT_INTERRUPT`) cannot pair a code
  for a leg-synthesized fault (w19's documented bound), while
  returning `VmExit::Exception` from `vcpu_run` arms
  `reported_exception` post-run and the leg's reflect then
  injects vector 0xd WITH code 0 (`ii=13|0x300|0x800|0x80000000`).
- The fold already owns instruction legality for the same
  reason (`emulate_cr0_write` / `emulate_cr4_write` precedent):
  a `WRMSR` is an instruction, and its legality is a fold-side
  verdict.
- Refusing the write in the fold preserves fault semantics for
  free: skipping `exit_advances_rip` keeps guest RIP on the
  `wrmsr`, so the delivered #GP frame names the faulting
  instruction and a guest `iret` re-executes and re-faults --
  honest permanent-illegal behavior. A leg-side refusal would
  need a fragile RIP rewind (the kernel has already advanced
  past the instruction).
- The sreg door keeps verbatim authoring semantics on purpose:
  authoring a vCPU image (`VCPU_SREG_EFER` write) is not
  executing an instruction, and the image author may need to
  load states a running guest could never reach.

`vmx.rs` gains `efer_wrmsr_illegal(value) -> Result<bool>` --
reserved-bit probe first, then the `CR0.PG && LME-changes`
predicate read off the live VMCS (`VMCS_GUEST_CR0`,
`VMCS_GUEST_EFER`) -- plus `EFER_WRITE_MASK` and a `pub(crate)`
`IA32_EFER`. `vmxrun.rs` runs it in the exit fold on every
`WRMSR` with `rcx == IA32_EFER`: refused writes bump
`W21_EFER_GP` (bounded print `[HYP] w21 efer wrmsr #GP
val=.. rip=..`), skip the advance, and remap the reported
exit to `VmExit::Exception { 0xd, Some(0) }`.

## The leg's side

`vmm_smoke/src/linux_leg.rs`: the EFER arm counts every write
it applies (`w21_efer_writes`) -- post-fix it only ever sees
legal writes, so this is the legal-passthrough census -- and
the exception arm counts delivered vector-0xd events
(`w21_gp`). The tail prints `w21 done: gp=.. efer_ok=..`.

## The carrier run (e2e)

`kernel/logs/w21-efer-door/carrier-release.host-smp1-m768.log`
-- same Alpine-6.6.14 payload + sysrq-c panic -> panic_timeout
-> machine_restart path as w19/w20 (the reboot blob at ~0x9a000
writes EFER=0 via `wrmsr` while CR0.PG=1).

Legal writes first (the boot's long-mode bring-up):

```
[vmm_smoke] w8 msr w0xc0000080=0x100     # LME set, pre-paging -- legal
[vmm_smoke] w8 msr w0xc0000080=0x901     # LME|NXE|SCE, LME unchanged -- legal
[HYP] w7 entry image: efer=0x500 ...     # LME|LMA authored consistent
[HYP] w7 entry image: efer=0xd01 ...     # LMA recomputed by sreg_effective
```

Then the sysrq-c panic path reaches the trampoline wrmsr:

```
[guest] sysrq: Trigger a crash
[guest] Kernel panic - not syncing: sysrq triggered crash
[HYP] w21 efer wrmsr #GP val=0x0 rip=0x9a099      # fold refuses, RIP held
[vmm_smoke] w4 exception vector=0xd rip=0x9a099   # leg sees the fault
[HYP] w16 del vec=0xd ty=3 rip=0x9a099            # w16 machinery injects
```

The guest's #GP handler takes it; the kill-init panic
(`Attempted to kill init! exitcode=0x0000000b` -- the guest's
own convergence on an unrecoverable #GP in the reboot path)
times out into a second `machine_restart` traversal of the
same boot, which re-faults the identical write at the
identical rip:

```
[HYP] w21 efer wrmsr #GP val=0x0 rip=0x9a099
[HYP] w16 del vec=0xd ty=3 rip=0x9a099
```

Census tail: `w21 done: gp=2 efer_ok=2` -- two delivered #GPs,
two applied legal writes, zero wedge-state compositions.

The committed log carries ONE boot: `w17r done: ... gen=0` (no
machine generation ever commits through the reset door),
monotonic guest timestamps (72.57s, 154.02s, 158.35s, 160.85s,
239.88s), exactly one clean `[    0.000000] Linux version`
banner, and a terminal `Fixing recursive fault but reboot is
needed!` before the harness exits. The `||||X|||` block near
the tail is the w9 logbuf replay of that same boot's ring
buffer -- a dump artifact, not a further boot. The two
delivered #GPs are two restart traversals of one boot.

## The w19 trampoline path named

The guest's real reboot sequence gets the **honest #GP** -- the
LME-clearing WRMSR faults at the door, the guest kernel's #GP
path runs (oops -> init-kill panic -> panic_timeout ->
machine_restart), and the guest's own machinery keeps
re-entering the restart path: each traversal re-executes the
identical trampoline write, faults at the identical rip, and
loops until the recursive-fault verdict ends the run. The
guest never finishes a reboot inside the window (`w17r ...
gen=0` -- no generation commit); the honest verdict is
permanent-illegal looping. Nothing composes LMA=0 under PG=1:
the w19 wedge state is now unreachable at its source, which is
the upstream cause the w20 lane named. The w20 PDPTR reload
stays in place as the faithful shadow for states that are
legal to compose; it simply never sees this one.

## Residual bound (named, honest)

The w19sb post-commit LTR-scrub interception could spuriously
fire if a refused WRMSR carried a low-half-RAX value that
decodes as a selector into a present busy-TSS GDT slot -- the
scrub arm runs before the cascade verdict. The observed
operand (`val=0x0`) decodes `sel=0` and falls through cleanly;
the bound is named, not exercised. The fold-side #GP is also
the guest's last word: the leg's `w9_halt_census`/bound
machinery would still fire if the guest retried the write in
a loop -- the census bound is the tight-loop guard, unchanged.

A second residual is also named, not chased: `emulate_cr0_write`
(`vmx.rs`) forces `EFER.LMA=1` on any CR0 write that lands
PG=1, regardless of `EFER.LME` -- so a legal sequence (guest
holds `LME=0` under PG=0, then a CR0 write raises PG=1)
composes `LMA=1` with `LME=0`, a silicon-impossible EFER
(`LMA` reads `LME && PG` on hardware). The w21 fold closes
only the WRMSR composition path, so the impossible-state
bound above is scoped to the named wedge; this path is the
review's own note (F-W21ED-REV-3).

## Scope

`kernel/src/arch/x86_64/vmx.rs` (IA32_EFER visibility +
EFER_WRITE_MASK + `efer_wrmsr_illegal`, one predicate) +
`kernel/src/arch/x86_64/vmxrun.rs` (the fold check + refusal
remap + bounded census, one site, on the proven defect) +
`vmm_smoke/src/linux_leg.rs` (two counters + tail print, no
behavioral change to the EFER arm itself) +
tests/docs/bookkeeping. Zero `shared/` bytes, zero ABI drift.

Evidence files:

- `kernel/logs/w21-efer-door/carrier-release.host-smp1-m768.log`
  -- the fold refusal x2, the delivered `vec=0xd` x2, the
  legal-write passthrough, the `w21 done: gp=2 efer_ok=2`
  census, and the guest's own panic->restart convergence.
- `kernel/logs/solo-integration/w21-efer-door.cmd.txt` --
  sidecar.
- `kernel/tests/r01a-host/src/r_w21_efer_door.rs` -- pins.
