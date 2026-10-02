# REVIEW: W17-PRODUCER-ABSENCE -- hostile independent review

Lane reviewed: `feat/w17-producer-absence` (PR #226) --
root-causes the "producer-absence park" and drives guest boot
past it. Claims audited: (1) stale-RDX rdmsr replies --
unmodeled MSR reads wrote `VCPU_REG_RAX=0` but cleared RDX only
on APIC-kind reads, so `rdmsrq_safe` callers saw
`stale_rdx<<32` and `intel_uncore_init` handed
`__ioremap_caller` a garbage phys (`ioremap: invalid physical
address 83828e1900000000`) ahead of an invisible WARN loop;
fix = unconditional `VCPU_REG_RDX=0` on every RAX rdmsr reply.
(2) The parked poll loop never resumed the vCPU, so a
committed-but-undelivered inject filled the door's one slot
forever -- 2,002 `interrupt inject slot occupied` refusals
inside the 2048-poll bound; fix = `w15_slot_drains` census +
resume+break inside the park loop on `w15_inj_in_flight`.
(3) Drive-past: the guest reaches `x86/mm: Checking user space
page tables`, the ptdump rodata-check WARN storm bounds at
`W17_RODATA_WARN_BOUND=2048`, and the run closes through the
normal census tail with `halt_entries=249
wake_deliveries=0 resumed_exits=249 park_polls=249
slot_drains=249`. (4) Overlap with the w17-inject-starvation
lane fixing the same door machinery. Reviewed at merged truth
`db3121b0e` (the wave tip this branch bases on); lane commit
`077a21112` over base `a3c05eddd`, merged at the END-admit
union `6a44692ff`. Read-only on production + lane files; this
lane adds review files only.

## Verdict: REVISE -- 0c / 0M / 2m / 2n

The headline claims re-derive SOUND: the canonical carrier log
`kernel/logs/w17-producer-absence/carrier-release.host-smp1
-m768.log` verifies sha256
`10e9f44862a17fbd9d47331a7a1850ff119389a71481f749f6e473cfb65b
776f` (222,209 lines -- both recorded verbatim in the lane
sidecar), the drive-past chain is verbatim and in order
(`x86/mm: Checking user space page tables` :194816 ->
`w17 rodata bound: 2048 ptdump warns -- rodata=off storm`
:221897 -> `w4 run done: exits=40925` :222188 -> `w15 done:
halt_entries=249 wake_deliveries=0 resumed_exits=249
park_polls=249 slot_drains=249` :222202 -> `exiting; teardown
via SYS_PROCESS_EXIT` :222209), and the pre-fix evidence
behind both root causes is verbatim in the probe logs
(`ioremap: invalid physical address 83828e1900000000` in
`probe.carrier-release.host-smp1-m768.log` :149332 inside a
`rip=0xffffffff81205f43` #UD retry storm; exactly 2,002
`interrupt inject slot occupied` refusals then `w15 park
bound: 2048 polls without a deliverable vector if=1` then
`park_polls=2048` on a `halt_entries=1` census in
`probe3.carrier-release.host-smp1-m768.log`). Both root-cause
mechanisms exist in code as described and the falsification
sweep mostly FAILED to break them -- but it surfaced two
m-grade defects: the rdmsr reply shape is overbroad (it
truncates the model's own 64-bit replies), and the lane's own
park-drain arm is unreachable dead code at merged truth
(shadowed by w16-pf-delivery's older, identical top-of-loop
arm -- semantics preserved, census and progress-reset dead).

- **F-W17PA-REV-1 (m)**: the reply shape is wrong, not just over-cleared
  -- `VCPU_REG_RDX` should take `v >> 32`, not `0`. The door
  model deliberately carries 64-bit replies on this very path:
  `Lapic::read` (`vmm_smoke/src/boot/consumer.rs` :1177-1191)
  returns `(icr_hi << 32) | low` for `LAPIC_ICR` (0x830 -- the
  model keeps `icr_hi` expressly "so an x2APIC read of 0x830
  restores the pair"), `tsc_deadline` (u64) for `LAPIC_TSCD`
  (0x6e0), `apic_base` (u64) for `APIC_BASE` (0x1b); and
  `msr_read_kind` maps `FS_BASE`/`GS_BASE` (0xC000_0100/0101)
  onto u64 shadows. A guest `rdmsr` of any of these now reads
  EDX=0. For the APIC kind this truncation is pre-existing
  (the old comment claimed "x2APIC MSRs are 32-bit" -- wrong
  for ICR/TSCD); the lane extends the wrong shape to FS/GS
  (previously stale garbage -- no regression, but not a fix)
  and codifies it as doctrine: "rdmsr lands EDX:EAX -- every
  reply must also clear RDX" is a false invariant for 64-bit
  replies. RAX additionally takes the full u64 `v`, so the
  pair (RAX=v_full, RDX=0) misrepresents both halves
  (architectural rdmsr zeroes RAX[63:32]). Latent in the
  canonical run: the guest drives the MMIO APIC (x2APIC
  declined), FSGSBASE is advertised so runtime fs/gs accesses
  use instructions not MSR exits, and the boot-window reads
  all carry zero hi halves -- nothing exercises the
  truncation. Correct state: `VCPU_REG_RDX = v >> 32` (with
  RAX = `v` truncated to 32 bits if fidelity matters).

- **F-W17PA-REV-2 (m)**: the lane's drain arm is unreachable dead code
  at merged truth. `bb2c79db6` (w16-pf-delivery, merged into
  wave1 before w17's merge) put an identical check at the TOP
  of the park loop -- `if w15_inj_in_flight {
  w15_resume_pending = true; break; }` at linux_leg.rs
  :6691-6694, before `w15_park_service`. The W17 arm's only
  trigger is `w15_inj_in_flight` flipping false->true inside
  `w15_park_service`, and nothing inside the park service
  commits injects (every `vm_inject_interrupt` caller sits in
  the serviced-exit drain chain, the wake-pick commit, or the
  exception re-present -- none reachable from the service
  call). At the lane's own base `a3c05eddd` the top check did
  not exist, so the halt exit's own drain commit reached the
  W17 arm on the first poll -- that is what `slot_drains=249`
  recorded. At tip the identical occupant is intercepted one
  statement earlier. Consequences: (a) `w15_slot_drains` can
  never increment again -- a fresh run under merged truth
  prints `slot_drains=0`, and drained parks record zero polls
  (the top arm breaks before `polls += 1`), so the committed
  census cannot re-record; the lane's green pins assert
  presence, not reachability -- same class as F-W16PF-REV-1's
  inverted marker. (b) The `halt_streak = 0` progress reset
  the W17 arm carried (:6715, mirroring the wake-commit reset
  at :6871) is dropped -- the surviving arm resumes without
  declaring progress, so a drain-resume cycle with no
  intervening leg-visible exit (e.g. an exit-free NMI-handler
  loop) now feeds the 48-consecutive-halt bound; unexercised
  in the canonical run (each drain's ISR produced exits) but
  the bound class the lane explicitly closed is reopened.
  Semantics otherwise preserved: the sibling arm performs the
  identical resume -- the drive-past claim stands; the
  consume-after-commit rule and the one-per-pass door are
  untouched (the resume takes no latches and commits
  nothing); no livelock vector exists (the flag clears on the
  next counted exit at :4674 and the door's occupancy is
  consumed on the next entry; the 48-streak bounds even the
  pathological case). Correct state: one in-flight arm owns
  the park drain -- resume + `w15_slot_drains` + the progress
  reset in a single site (or the census field honestly
  retired).

- **F-W17PA-REV-3 (n)**: `w17 task pid=` prints the packed
  `(tgid << 32) | pid` pair as one u64 under the name `pid` --
  `pid=4294967297` (0x1_0000_0001) for pid1 `comm=swapper/0`,
  `8589934594` (0x2_0000_0002) for `kthreadd`. The decode is
  consistent (low word is the pid; pid1's comm correctly reads
  `swapper/0` because kernel_init carries that name until
  exec), but the field name lies and the doc never discloses
  the packing. Correct state: print `pid=%u tgid=%u` or name
  the field for what it is.

- **F-W17PA-REV-4 (n)**: starvation-lane overlap is the F-W17PA-REV-2 class
  recurring. `w17-inject-starvation` is not in tree at this
  base, so the check is against the mechanism surfaces both
  lanes touch: the shared `w15_inj_in_flight` flag and the
  idempotent `w15_resume_pending` bool mean a second
  resume-arm anywhere in the loop shadows rather than
  double-resumes (no interleaving hazard, pure reachability);
  the starvation bound's refusal census must count the
  drained-occupant class too -- under merged truth the
  canonical run prints `defer=0` while the door still refuses
  2,048x in the storm region (the refusal cadence moved off
  the park pick); pending preservation is orthogonal (the
  drain takes no latches, so latched pending work survives
  unchanged). Correct state: whichever lane lands next names
  the drain arm's single ownership in the code comment.

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: the RDX fix is unconditional on the only reply path -- SOUND

`vmm_smoke/src/linux_leg.rs` :6159-6181 is the only rdmsr
reply site (`VCPU_RUN_EXIT_MSR` arm): `v =
msr_read_kind(msr)` over Efer/FsBase/GsBase/Apic/else-0, then
`vcpu_reg_write(VCPU_REG_RAX, v)`, then -- post-fix --
`vcpu_reg_write(VCPU_REG_RDX, 0)`, unconditional on every read
kind (Swallow/Unsupported included). No second RAX-writing
rdmsr path exists (the other RAX writes are the IO-in and
CPUID arms, correctly excluded). The kernel-side SVM leg has
no guest-reply synthesis on this path -- the door handles
rdmsr uniformly, so "check the SVM leg" finds nothing
analogous to fix. The observed fault's phys is verbatim in
the probe log (`83828e1900000000` :149332), the canonical log
carries zero `invalid physical address` lines, and
`unsupported_msrs=0` stands at teardown. The mechanism claim
holds; the reply SHAPE is F-W17PA-REV-1.

### Claim 2: the park drains a committed occupant -- SOUND at lane base, DEAD at tip

At `077a21112` the arm fires exactly as described: the halt
exit's own serviced drain commits the LVTT vector (`w10 inject
vec=0xec exits=29696 ok=1` :160469 -- committed during the
HALT exit's own service pass, before `w4 guest halt after
exits=29696` :160470), the parked loop's first iteration hits
the W17 arm, resume+break. The probe3 failure shape is
verbatim (2,002 refusals -> `w15 park bound` -> `park_polls=
2048` on `halt_entries=1`); the canonical run's 249/249/249
halt/drain/resume cadence plus `wake_deliveries=0` (no
park-pick commits needed) and `defer=0` (no refused picks --
the drain broke iteration one each time) re-derive the
mechanism end to end. At merged truth the arm is dead code --
F-W17PA-REV-2 -- but the semantic claim ("the park resumes
on a committed occupant") survives through the sibling arm,
so the drive-past outcome is preserved.

### Claim 3: drive-past verbatim -- SOUND

sha256 `10e9f44862a17fbd9d47331a7a1850ff119389a71481f749f6e47
3cfb65b776f` and 222,209 lines verified against the committed
artifact; the sidecar's recorded sha matches. Ordering honest:
serial line :194816 -> rodata bound :221897 (2048 warns at
`rip=0xffffffff812f3695`, `w4 exception vector=0x6` bounded
print) -> `w4 run done` :222188 -> census tails :222202-208 ->
teardown :222209. `w17 task` walk at :160515-160618 names
pid1 (`comm=swapper/0 state=0x2` -- TASK_UNINTERRUPTIBLE in
msleep, consistent with `probe_irq_on`) plus the kthreadd/
kworker rows; `w17 ioapic: p2=v0x20/eu d0x0 pend=0x0` names
the armed pin verbatim. `w8 msr w0x6e0` arms appear 2,551x --
every arm resolves to a `peek_due` path (no TSCD inversion
markers). Census counters are counters, not print bounds:
`halt_entries=249` while `w4 guest halt` prints once
(`halt_dumped` gate) and `w10 inject vec=` prints bound 16
plus refusals -- internally consistent.

### Claim 4: no fight with the starvation lane -- HOLDS (as a shadow, not a double-resume)

`w15_resume_pending` is a bool -- a second arm setting it is
idempotent; `w15_inj_in_flight` is cleared once per counted
exit at :4674; consume-after-commit and the one-per-pass door
are untouched by both fixes. The demonstrated hazard is
reachability shadowing (F-W17PA-REV-2's lived example),
not interleaving. F-W17PA-REV-4 notes the contract to
write down.

Falsifications that did NOT hold: (a) the census cannot be
inflated -- `resumed_exits` counts post-resume counted exits,
not arm hits; (b) the resume cannot livelock -- the flag
clears on the very next counted exit and the outer
48-halt-streak bounds the worst case; (c) the fix does not
double-commit -- the drain arm adds no `vm_inject_interrupt`
call; (d) the "invisible WARN" wording is honest -- exactly
one `ioremap: invalid physical address` line escaped before
printk deferred the rest; (e) probe4's interleaved
`rip=0xffffffff812f3695` storm confirms the rodata bound
fires at the site the doc names.

## Verbatim evidence

`kernel/logs/rev-w17-producer-absence/` carries verbatim
slices: `evidence-stale-rdx.log` (the `83828e1900000000` phys
inside the EPT-churn/UD storm), `evidence-occupied-count.log`
+ `evidence-park-bound.log` (the 2,002-refusal ->
park-bound census in probe3), `evidence-drain-cadence.log`
(the halt exit's own commit -> first park -> ioapic/task
probe), `evidence-drive-past.log` (`x86/mm` -> rodata bound),
and `evidence-census-tail.log` (the full census tail through
teardown).

## Lanes' rules observed

Review files only: this doc + the evidence slices above +
`kernel/tests/r01a-host/src/r_rev_w17_producer_absence.rs`
(expected-red `defect_*` pins asserting the corrected state
for F-W17PA-REV-1/2/3, plus green re-derivation pins for the claims
that held) + `pub mod` admit at lib.rs END + sorted MODS/ROWS
inserts + TRACK-U `| w17-producer-absence-rev |` END row +
sidecar `kernel/logs/solo-integration/rev-w17-producer-absence
.cmd.txt` + `.gitignore` negation for this directory's
`*.log`. Zero production/lane bytes.

## Corrective addendum (corr-w17-producer-absence)

All four findings are addressed on `corr/w17-producer-absence`
(branched off `wave1/integration` tip `32c9bcca8`, review head
`1e82f48c8` fused in). Finding text above is unchanged; each
row names where the correction landed.

| id | status | closure |
| --- | --- | --- |
| F-W17PA-REV-1 | CLOSED | rdmsr reply writes the EDX:EAX pair -- `VCPU_REG_RAX = v & 0xffff_ffff`, `VCPU_REG_RDX = v >> 32` (linux_leg.rs rdmsr arm); unmodeled MSRs still read EDX=0, the model's 64-bit replies (ICR pair, TSCD, apic_base, fs/gs shadows) keep their high half. |
| F-W17PA-REV-2 | CLOSED | the w16-pf loop-head `w15_inj_in_flight` duplicate is deleted; the surviving post-service arm is the sole in-flight check in the park loop and owns resume + `w15_slot_drains += 1` + `halt_streak = 0`. |
| F-W17PA-REV-3 | CLOSED | `w17 task pid=` prints `pid=<low32> tgid=<high32>` decoded at print time; the `w17 t` correlation prefix prints the low word. |
| F-W17PA-REV-4 | CLOSED | the surviving arm's comment names the single-ownership contract (`w15_resume_pending` idempotent -- a second arm shadows, not double-resumes) and the refusal census's true site (the refusing `vm_inject_interrupt` callsites in the serviced-exit chain). |

Defect pins: `defect_m_w17pa_rev1_rdx_reply_shape`,
`defect_m_w17pa_rev2_park_drain_single_arm`, and
`defect_n_w17pa_rev3_task_pid_fields` assert the corrected
state and flip green on this branch with zero edits to
`r_rev_w17_producer_absence.rs`. F-W17PA-REV-4 carried no pin
-- its contract is written down in the code comment per this
finding's "correct state".
