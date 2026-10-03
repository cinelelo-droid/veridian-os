# rev-w21-efer-door -- lane doc

Hostile independent review of `feat/w21-efer-door` (impl PR
#286 -> `wave1/integration`, head `82455cbe0` over merge-base
`970158236`), verified at the fused rev tip against
`origin/wave1/integration` `49fcee820`. Every load-bearing
claim was re-derived from the committed carrier log and the
source diff -- never from the impl lane's narration.

## Verdict

**REVISE -- 0c/0M/2m/3n.**

The mechanism is SOUND. `vmx::efer_wrmsr_illegal` is the exact
SDM verdict for `WRMSR`->`IA32_EFER`: reserved operand bits
(everything outside `SCE|LME|LMA|NXE` = `!0xD01`) fault, and
any `EFER.LME` change while `CR0.PG` holds faults in both
directions -- the set and the clear are equally illegal on
silicon. `LMA` in the operand is tolerated and recomputed by
`sreg_effective` (`LMA = LME && PG`), matching ignore-on-write.
Refused writes provably hold RIP on the faulting `wrmsr` (the
guest's own #GP frames name `RIP: 0008:0x9a099`, the refused
site), and reporting `VmExit::Exception {0xd, Some(0)}` arms
the w16/w19 reported-exception path so the guest receives
vector 0xd WITH error code 0 (`general protection fault: 0000`
x2) -- the pairing the inject door cannot express. Layer
decision is right: the fold owns instruction legality
(cr-emulation precedent); the sreg door keeps verbatim
authoring. The named w19 wedge (LMA=0/PG=1/PAE=1) is
unreachable at every composeable source: WRMSR is the only
LME write path and it is gated; `emulate_cr0_write` only
drives LMA toward 1 under PG.

Report: `kernel/logs/rev-w21-efer-door/REVIEW-W21-EFER-DOOR.md`
Pin file: `kernel/tests/r01a-host/src/r_rev_w21_efer_door.rs`
Sidecar: `kernel/logs/solo-integration/rev-w21-efer-door.cmd.txt`

## What re-derives SOUND

- Legality predicate exact (`vmx.rs:2468`, mask `:119`,
  `IA32_EFER` `:50` = 0xc0000080). LME toggle under PG fires
  both directions; LME change under PG=0 is legal.
- Fold placement + RIP hold + remap
  (`vmxrun.rs:1108-1122` gate on `!w21_efer_gp`; `:1294` remap
  to `Exception{0xd, Some(0)}`; `entry_failed` excluded).
- Delivery end-to-end: `reported_exception` armed ->
  `inject_interrupt_vcpu` pairs the code -> intr-info
  `0x80000b0d` -> guest `0000` frames x2.
- Log needles all verbatim (sha256 `e9a803ce...`, 114,667
  lines): legal writes `0x100`/`0x901`, image `efer=0x500 ->
  0xd01` (LMA recomputed), refusals x2 + deliveries x2 at
  `rip=0x9a099`, `w21 done: gp=2 efer_ok=2`, no `0x0` apply.
- Paired FAILED diff vs `49fcee820`: +9 reds, 0 healed, all
  recount-class (kernel/src byte recounts x6, unsafe-docs
  reviewed-lane byte, audit-merge22 row census 698->699,
  w4bz fold needle). Impl pins 4/4 green; abi-freeze PASS;
  cargo check PASS; fmt drift identical base-vs-head; authored
  lines US-ASCII.

## Findings (charged)

- F-W21ED-REV-1 (m): "delivered ... on BOTH boots" / doc :108
  "drives a second boot" / doc :124 "the machine still reboots
  through the guest's own machinery". The log carries ONE boot
  -- `w17r gen=0` (no reset commit through any door), monotonic
  guest timestamps (72.57s/154.02s/158.35s/239.88s), exactly
  one clean `0.000000` banner, terminal `Fixing recursive
  fault but reboot is needed!`, then `SYS_PROCESS_EXIT`. The
  two refusals are two machine_restart traversals of the same
  boot at the same rip -- honest permanent-illegal looping --
  not a completed second boot.
- F-W21ED-REV-2 (m): impl sidecar EXPECTED-RED names eight
  `r_rev_w18_*`/`r_rev_w19_*::review_bookkeeping` pins that
  never fired at either tip (they assert their own lanes'
  artifacts, which these bytes cannot trip). The observed +9
  set is the kernel/src recount family + unsafe-docs +
  audit-merge22 census + w4bz. Count right (9) by coincidence;
  the enumeration is wrong.
- F-W21ED-REV-3 (n): `emulate_cr0_write` (`vmx.rs:2432`) sets
  `EFER.LMA=1` on any CR0 write with PG=1 regardless of LME --
  a legal sequence (PG=0,LME=0 -> PG=1) composes `LMA=1/LME=0`,
  a silicon-impossible EFER. The named wedge is unreachable,
  but the doc's "impossible state cannot compose" (:18) is
  broader than proven; the residual bound (:131) does not name
  this path.
- F-W21ED-REV-4 (n): fold gate `.unwrap_or(false)`
  (`vmxrun.rs:1111`) fails open on vmread error -- an illegal
  write would pass. Dead-defensive today (VMCS guaranteed
  current in the fold); the legality gate should fail closed.
- F-W21ED-REV-5 (n): `pub mod r_w21_efer_door;` END decl in
  lib.rs carries no lane comment block -- cosmetic convention
  drift vs sibling decls.
