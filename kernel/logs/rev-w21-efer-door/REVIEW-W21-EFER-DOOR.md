# REVIEW: w21-efer-door (hostile independent verification)

Lane `rev-w21-efer-door`. Subject: `feat/w21-efer-door` (impl
PR #286 -> `wave1/integration`, head `82455cbe0`, merge-base
`970158236`). Reviewed at the fused rev tip `f52013072`
(`origin/wave1/integration` `49fcee820` + `feat/w21-efer-door`).
Every load-bearing claim was re-derived from the committed
carrier log and the source diff -- never from the impl lane's
narration.

## Verdict

**REVISE -- 0c / 0M / 2m / 3n.**

The fix itself is SOUND: the fold-side legality predicate is the
exact SDM verdict (reserved operand bits = everything outside
`SCE|LME|LMA|NXE` = `!0xD01`; any `EFER.LME` change while
`CR0.PG` holds, both directions; `LMA` tolerated and recomputed
by `sreg_effective` = silicon's ignore-on-write), refused writes
provably hold RIP on the faulting `wrmsr` (the guest's own #GP
frames name `RIP: 0008:0x9a099`), and the `VmExit::Exception
{0xd, Some(0)}` report arms the w16/w19 reported-exception path
that delivers vector 0xd WITH error code 0 -- the pairing the
inject door cannot express. The w19 wedge state (LMA=0 with
PG=1/PAE=1) is verifiably unreachable now: the only EFER.LME
write path is WRMSR and it is gated, while `emulate_cr0_write`
only ever drives LMA toward 1 under PG. Charges are narration
and bookkeeping defects only; no production logic defect found.

## Claim-by-claim re-derivation

### 1. SDM legality predicate (`vmx.rs:2468`)

```rust
pub(crate) fn efer_wrmsr_illegal(value: u64) -> Result<bool, VmxError> {
    if value & !EFER_WRITE_MASK != 0 { return Ok(true); }
    let cr0  = vmread(VMCS_GUEST_CR0)?;   // SAFETY per callee contract
    let efer = vmread(VMCS_GUEST_EFER)?;
    Ok(cr0 & CR0_PG != 0 && (efer ^ value) & EFER_LME != 0)
}
```

- `EFER_WRITE_MASK` (`vmx.rs:119`) = `EFER_SCE|EFER_LME|EFER_LMA|
  EFER_NXE` = `0xD01` -- exactly Intel's architected EFER surface.
  Every other operand bit faults. VERIFIED.
- `(efer ^ value) & EFER_LME` fires on an LME toggle in EITHER
  direction while `CR0.PG` holds -- set-under-PG and
  clear-under-PG are both illegal on silicon. VERIFIED.
- An operand carrying `LMA` is tolerated (`0xD01` includes it)
  and `sreg_effective` (`vmx.rs:~2511`) recomputes `LMA =
  LME && PG` at apply time -- silicon's ignore-on-write.
  VERIFIED.
- An LME change while `CR0.PG=0` is legal (e.g. the boot-time
  `EFER <- 0x100`); the predicate correctly does not fire.
  VERIFIED.
- `SCE`/`NXE` writes pass the mask; `IA32_EFER` const
  (`vmx.rs:50`, `0xc000_0080`) matches the MSR index. VERIFIED.

### 2. Fold placement, RIP hold, exit remap (`vmxrun.rs`)

- The check runs in the exit fold before the write is reported
  to the leg (`vmxrun.rs:1108-1111`): `!entry_failed &&
  reason==WRMSR && frame.rcx as u32 == vmx::IA32_EFER &&
  efer_wrmsr_illegal((rdx<<32)|(rax&0xffff_ffff))` -- rcx
  truncation to u32 is correct (MSR index is 32-bit); the
  operand is EDX:EAX per WRMSR encoding. VERIFIED.
- RIP hold: `advance_guest_rip` is gated by `!w21_efer_gp`
  (`vmxrun.rs:1122`), so a refused write leaves guest RIP on
  the `wrmsr`. Verified end-to-end: the guest's #GP frame names
  `RIP: 0008:0x9a099`, the refused-write site's own address.
- Exit remap (`vmxrun.rs:1294`): refused writes report
  `VmExit::Exception { vector: 0x0d, error_code: Some(0) }`.
  `vm.rs` arms `reported_exception = Some((0x0d, Some(0)))`;
  the leg's reflect via `inject_interrupt_vcpu` pairs the code
  (`v == head` match), and the VM-entry-interruption word
  carries `0x0d | 3<<8 | 1<<11 | 1<<31` (vector 0xd, type 3
  hw-exception, EC-present, valid). Guest prints
  `general protection fault: 0000 [#1]` / `[#2]` -- EC=0
  delivered. VERIFIED end-to-end.
- `entry_failed` exclusion is correct -- on an entry-failure
  exit no instruction executed.

### 3. Committed carrier log needles (all verbatim)

`kernel/logs/w21-efer-door/carrier-release.host-smp1-m768.log`,
114,667 lines, sha256 `e9a803ce549a51741226be6b9e2745eb45b4
adf6e1158d0b4b54898560497215` -- matches the claim exactly.

- `w8 msr w0xc0000080=0x100` (L4533) -- LME set pre-paging, legal.
- `w7 entry image: efer=0x500` (L4540) then `efer=0xd01`
  (L4623) after the legal `0x901` write (L4615) -- LMA
  recomputed by `sreg_effective`. Legal-flow passthrough
  VERIFIED.
- Refusals: `w21 efer wrmsr #GP val=0x0 rip=0x9a099` at L47666
  and L73375 (exactly 2).
- Delivery: `w4 exception vector=0xd rip=0x9a099` (L47669,
  L73377) + `w16 del vec=0xd ty=3 rip=0x9a099` (L47671, L73379)
  -- exactly 2 each.
- Guest frames: `general protection fault: 0000 [#1]` (L48360)
  and `[#2]` (L74068) naming `RIP: 0008:0x9a099`,
  `RCX: 0xc0000080`, `CR0: 0x50033`.
- Guest convergence: `sysrq: Trigger a crash` (L31894),
  `Kernel panic - not syncing: sysrq triggered crash` (L32593),
  `Attempted to kill init! exitcode=0x0000000b` (L72487),
  `Fixing recursive fault but reboot is needed!` (L98095),
  terminal `exiting; teardown via SYS_PROCESS_EXIT` (L114667).
- Censuses: `w17r done: reqs=0 kbd=0 cf9=0 triple=0 commit=0
  defer=0 refused=0 gen=0 pending=0 script=0/90` (L114657),
  `w21 done: gp=2 efer_ok=2` (L114659).
- No `w8 msr w0xc0000080=0x0` apply line exists -- the refused
  operand never reaches the door's write path (impl pin asserts
  the same absence).

### 4. "BOTH boots" -- REFUTED (see F-W21ED-REV-1)

The log carries ONE boot. `w17r done: ... gen=0` -- zero
machine-generation commits through every reset door. Guest
timestamps are monotonic across both refusals (72.57s,
154.02s, 158.35s, 160.85s, 239.88s); a real reboot re-arms the
clock and prints a clean `[    0.000000] Linux version` banner
-- exactly one exists (L7247). The `||||X|||` lines near
L98144-98263 are the w9 logbuf replay of the SAME boot's ring
buffer (dump artifacts, ending `w9 logbuf end`), not a second
boot. What actually happened: sysrq panic -> machine_restart
traversal #1 -> trampoline `wrmsr` refused -> delivered #GP ->
guest oops -> kill-init panic -> panic_timeout -> restart
traversal #2 -> identical refusal at the identical rip ->
recursive fault -> "reboot is needed" -> harness exits. The
guest never completes a reboot; the permanent-illegal semantics
(looping restart attempts that re-fault) is itself the honest
verdict the doc also names -- but "delivered ... on BOTH
boots" (impl message), "drives a second boot" (doc :108), and
"the machine still reboots through the guest's own machinery"
(doc :124) misstate the evidence.

### 5. Impossible-state reachability

The named w19 wedge (LMA=0, PG=1, PAE=1) is now unreachable at
EVERY composeable source, not just the named one: WRMSR is the
only `EFER.LME` write path and it is gated both directions;
`emulate_cr0_write` only forces LMA toward 1 under PG (never
produces LMA=0/PG=1); `sreg_effective` recomputes `LMA=LME&&PG`
on every authored write. Claim holds -- VERIFIED. (Residual:
a different impossible state still composes -- see
F-W21ED-REV-3.)

### 6. sreg-door authoring semantics preserved

`linux_leg.rs` keeps the verbatim arm `efer = p1;` +
`vcpu_sreg_write(vcpu_cptr, VCPU_SREG_EFER, p1)` (L8249-8251);
image authoring is not instruction execution, and the doc
carries the layer decision. Refused writes never reach the leg
(fold refuses before reporting) -- no double-application, no
double-fault between fold and door. The leg's
`w19_deliver_verdict` early-returns `Inject(vec)` under the
LMA guest so reflect injects the armed exception once.
VERIFIED.

### 7. Legal flows unaffected

`w21_efer_gp` is false for legal writes, so the advance gate
and exit map are untouched on the passthrough path; the two
legal writes applied and counted (`efer_ok=2`). The 0x901
write (LME unchanged, +NXE,+SCE under the authored image)
recomputed to `efer=0xd01` -- correct. VERIFIED.

### 8. Bookkeeping

- Paired FAILED-name diff at the fused head vs base
  `49fcee820`: 506 vs 497 = +9 new, 0 healed. All nine are
  recount-class pins tripping on the lane's sanctioned bytes
  (kernel/src fix text, the new tracku doc, the +1 TRACK-U
  row): `r_rev_w15_blk_mount::zero_production_bytes`,
  `r_rev_w15_exception_delivery::zero_production_bytes_
  rederived`, `r_rev_w15_init_runs::zero_production_bytes_
  rederived`, `r_rev_w15_net_bind::zero_production_bytes_
  rederived`, `r_rev_w16_nohz_broadcast::zero_production_bytes`,
  `r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`
  (kernel/src byte recounts), `r_rev_w16_unsafe_docs::
  bookkeeping` ("reviewed-lane byte touched:
  docs/tracku/W21_EFER_DOOR.md"), `r_audit_merge22::
  merge_unions_verified` (TRACK-U |-row census 698->699), and
  `r_rev_w4_bzimage_consumer::exit_evidence_honesty` (verbatim
  fold-advance needle, now carrying `!w21_efer_gp`). The
  top-line claim "+9 reds all one sanctioned class" is TRUE in
  count and class-family -- but the sidecar's pin list is
  wrong (see F-W21ED-REV-2).
- Impl pins: 4/4 `r_w21_efer_door` green at the fused tip.
- abi-freeze PASS; `cargo check -p veridian-kernel -p
  vmm_smoke --target x86_64-unknown-none` PASS; rustfmt hunk
  counts identical base vs head on all four impl-touched files
  (impl-authored regions clean; all drift pre-existing);
  authored lines US-ASCII.
- Scope: merge-range diff on production roots = exactly
  `kernel/src/arch/x86_64/vmx.rs`, `kernel/src/arch/x86_64/
  vmxrun.rs`, `vmm_smoke/src/linux_leg.rs`. Zero `shared/`
  bytes, zero unsanctioned production drift.

## Findings

- F-W21ED-REV-1 (m): "delivered ... on BOTH boots" (impl
  claim), doc :108 "drives a second boot, which refuses the
  identical write at the identical rip", doc :124 "the machine
  still reboots through the guest's own machinery". The
  committed log shows ONE boot: `w17r ... gen=0`, monotonic
  guest timestamps, exactly one clean `0.000000` banner, and a
  terminal `Fixing recursive fault but reboot is needed!` --
  the guest loops machine_restart (re-faulting the trampoline
  write each traversal) and never reboots within the run. The
  two delivered #GPs are two traversals of one boot, not two
  boots. Corrected state: the doc names one boot + two restart
  traversals + no completed reboot (gen=0).
- F-W21ED-REV-2 (m): sidecar EXPECTED-RED enumerates eight
  `r_rev_w18_*`/`r_rev_w19_*::review_bookkeeping` pins that
  never fired at either tip -- they assert their own lane
  artifacts (doc needles, lib admits, gitignore negation,
  recorded-pair diff) which this lane's bytes cannot trip.
  The actual +9 set is the kernel/src recount family +
  unsafe-docs reviewed-lane + audit-merge22 census + w4bz
  (listed above). The "+9" count is right by coincidence.
  Corrected state: the sidecar names the observed set.
- F-W21ED-REV-3 (n): `emulate_cr0_write` (`vmx.rs:2432`)
  synthesizes `EFER.LMA=1` on ANY CR0 write with PG=1,
  ignoring LME -- a legal CR0 sequence (PG=0,LME=0 -> PG=1)
  composes `LMA=1/LME=0`, a different silicon-impossible EFER
  (`LMA` reads `LME&&PG` on hardware). The named w19 wedge
  stays unreachable, but the doc's "impossible state cannot
  compose" (:18) is broader than proven and the residual
  bound (:131) does not name this path. Corrected state: the
  doc names the residual (or bounds the claim to the wedge).
- F-W21ED-REV-4 (n): the fold gate's `.unwrap_or(false)`
  (`vmxrun.rs:1111`) fails OPEN on a vmread error -- an illegal
  write would pass. Dead-defensive today (VMCS is guaranteed
  current in the fold), but the legality polarity should fail
  closed. Corrected state: `.unwrap_or(true)` (or an explicit
  Err-to-#GP arm).
- F-W21ED-REV-5 (n): `pub mod r_w21_efer_door;` END decl in
  lib.rs carries no lane comment block, drifting the sibling
  convention. Cosmetic; noted for the corr lane's sweeper.

## What survives hostile review

Every mechanism claim: SDM predicate exact (mask 0xD01,
both-direction LME, LMA tolerated+recomputed), RIP held on the
faulting insn (guest frame names it), EC-0 delivered
end-to-end (`ty=3`, intr-info `0x80000b0d`, guest prints
`0000`), layer decision sound (fold owns instruction legality
per cr-emulation precedent; sreg door verbatim authoring),
legal flows pass and recompute LMA, both refusal+delivery
pairs verbatim in the log, `w19` wedge state unreachable at
every composeable source, impl pins green, abi/check/fmt/ascii
clean, zero unsanctioned production bytes.

Charges are confined to narration/bookkeeping (2m) and three
notes. The corr lane's sweep fixes doc/sidecar bytes and may
flip the fail-open polarity.

## Corrective addendum (corr-w21-efer-door)

All five findings are addressed on `corr/w21-efer-door`
(branched off the wave1/integration tip carrying this
review's merge, `4f029f06b`). Finding text above is
unchanged; each row names where the correction landed.
corr (w21-efer-door): the leg lands on the efer-door lane's
own narration surfaces -- `docs/tracku/W21_EFER_DOOR.md`,
the impl sidecar `kernel/logs/solo-integration/
w21-efer-door.cmd.txt`, the TRACK-U impl row, the lib.rs
decl blocks -- plus ONE review-sanctioned production token
in `kernel/src/arch/x86_64/vmxrun.rs`
(`.unwrap_or(false)` -> `.unwrap_or(true)`, the
fail-closed polarity this review named). The verified SDM
predicate, fold placement, RIP hold, and exit remap are
untouched; zero `shared/`/`init/`/`tools`/`vmm_smoke` bytes.
No corrective carrier re-run is owed: REV-1/2/3/5 are
narration/bookkeeping defects and REV-4 is dead-defensive
(the VMCS is guaranteed current in the fold), so the
committed canonical log stays the runtime evidence.

| id | status | closure |
| --- | --- | --- |
| F-W21ED-REV-1 | CLOSED | the doc now names ONE boot with two `machine_restart` traversals -- `w17r gen=0`, monotonic guest stamps, a single clean `0.000000` banner, terminal "reboot is needed", and the `||||X|||` block classified as w9 logbuf replay; the impl sidecar, TRACK-U row, and impl pin-file comments carry the same corrected framing. Re-derived in `corr_rev1`. |
| F-W21ED-REV-2 | CLOSED | the impl sidecar's EXPECTED-RED names the observed +9 -- the kernel/src recount family x6 (`r_rev_w15_blk_mount` / `r_rev_w15_exception_delivery` / `r_rev_w15_init_runs` / `r_rev_w15_net_bind` / `r_rev_w16_nohz_broadcast` / `r_rev_w20_pdptr_shadow`), `r_rev_w16_unsafe_docs::bookkeeping`, `r_audit_merge22::merge_unions_verified`, `r_rev_w4_bzimage_consumer::exit_evidence_honesty`; the eight phantom `r_rev_w18_*`/`r_rev_w19_*` names are gone. Re-derived in `corr_rev2`. |
| F-W21ED-REV-3 | CLOSED | the doc bounds the impossible-state claim to the named wedge and names the residual: `emulate_cr0_write` forces `EFER.LMA=1` on any CR0 write landing PG=1 regardless of LME -- `LMA=1`/`LME=0` composes. Re-derived in `corr_rev3`. |
| F-W21ED-REV-4 | CLOSED | `vmxrun.rs`'s fold gate now fails closed: `.unwrap_or(true)` at the `efer_wrmsr_illegal` call -- a vmread error refuses (#GP) instead of passing. Re-derived in `corr_rev4`. |
| F-W21ED-REV-5 | CLOSED | `pub mod r_w21_efer_door;` carries the sibling END-decl comment block (description + refs + hatch closer); the truncated `r_rev_w21_efer_door` decl head is completed in the same pass. Re-derived in `corr_rev5`. |

Defect pins: `defect_m_w21ed_rev1_one_boot_two_traversals`,
`defect_m_w21ed_rev2_sidecar_names_observed_reds`,
`defect_n_w21ed_rev3_residual_names_cr0_lma`, and
`defect_n_w21ed_rev4_legality_fails_closed` assert the
corrected state and flip green on this branch with zero
edits to `r_rev_w21_efer_door.rs`. Addendum edits are marked
`corr (w21-efer-door):`.
