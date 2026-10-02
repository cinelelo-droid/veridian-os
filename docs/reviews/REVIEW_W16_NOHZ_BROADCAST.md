# REVIEW: W16-NOHZ-BROADCAST -- hostile independent review

Lane reviewed: `feat/w16-nohz-broadcast` (PR #214) -- the
nohz/eat-a-wake lane: the parked `sti; hlt` guest's committed
wake died in VM-entry (`reason=0x80000021`, interruptibility
`blocked-by-STI`), and the lane's fix is the canonical VMX
mechanism -- pre-check deliverability in `vcpu_run`, re-latch
an undeliverable inject on `staged_inject`, arm CPU_BASED bit 2
(interrupt-window exiting) per entry gated on
`VmxCapabilities.int_window`, and let the next entry carry the
vector through the same single inject path. Reviewed at the
merge commit `7a6d7aa29` (impl head `d4f26eda0` over lane
merge-base `f252f4e15`; the merge is the current
`wave1/integration` tip and this branch's direct base).
Read-only on production + lane files; this lane adds review
files only.

## Verdict: REVISE -- 0c / 1M / 1m / 4n

Every load-bearing claim re-derives SOUND from committed
artifacts: the bound tail verbatim (`w15 wake vec=0x20 src=4
entry=1 polls=1` -> `reason=0x80000021` at
`rip=0xffffffff822b56cf` -> `entry-fail image: ... intst=0x1`
-> `w4 exit 15 p0=0x80000021` -> re-hlt `reason=0xc` at
`...56ce` -> `w15 park bound: 2048 polls` -> `w15 done:
halt_entries=2 wake_deliveries=1 resumed_exits=1
park_polls=2049`), the deliverability pre-check + deferred
re-latch + per-entry RMW arm gated on the proc allowed-1 mask
capability bit (all in `vmxrun.rs`/`vmx.rs` verbatim), the
post-fix tail verbatim (same commit -> `reason=0x7` window
exit at `rip=0xffffffff822b7249` -> `w16 irq-window exit
@exits=34057` -> three EPT exits at handler text
`0xffffffff812d885b/5e/88d` -> re-hlt -> `w16 done:
window_exits=2`; zero `0x80000021` anywhere in the post-fix
log), the producer-absence park (5 `w8 msr w0x6e0` arms
alternating 1:1 with 5 `w10 inject vec=0xec ... ok=1`
deliveries, `w10 lapic lvtt=0x400ec ... pending=0`, `pit2
ch0_armed=0`, `hpet_fired=0`, `rtc_fires=0`,
`ioapic_delivered=1`), both committed logs sha256-paired to
their run records, zero `shared/` bytes (no ABI door -- the
abi-freeze bound re-ran clean), the exact-one net-new red
(`r41_1::interrupt_window_is_svm_shaped`, verified by sorted
FAILED-list diff between the wave base `3aa31a2de` and the
merge head `7a6d7aa29` -- 450 -> 451, no healed, no
collateral), and the census/latch write-ordering that makes a
fallible `vmwrite` retry-safe. Six findings: a committed
`vm_inject_interrupt` silently overwrites the deferred
`staged_inject` latch -- the eat-a-wake class recreated at the
commit door (M); the arm is keyed to ext-int window
semantics, so a deferred non-ext-int event (an NMI under
blocked-by-NMI is the reachable case) produces a
zero-progress exit loop until the leg's park bound (m); both
new `vmread_field` reads `unwrap_or(0)` fail open (n); the
docs pin the entry refusal to SDM 26.6.1, which is the
interruptibility-semantics section -- the check lives in
26.3.1.5 (n); the mask `intst & 0b0111 == 0` is applied to
every event type while the SDM exempts exceptions and needs
bit0 for neither NMI -- a safe superset, but the comment's
"reject every injected event" over-covers (n); and the ADR's
"it retires the boundary instruction the shadow covered"
conflates the shadowed `hlt` (which exits unretired -- that
is why bit 0 survived) with the boundary instruction the exit
reports (unexecuted) (n).

## Re-derivations (zero trust, against committed artifacts)

### Claim 1: the bound defect is verbatim -- SOUND

Bound log `kernel/logs/w16-nohz-broadcast/
carrier-bound-quiet-halt.log` (182,432 lines, sha256
`98e2d51c...` paired to its cmd.txt), tail checked
line-by-line:

- `w15 wake vec=0x20 src=4 entry=1 polls=1` (:182399) -- the
  commit (`src=4` = the ioapic pick in the park order).
- `VM-entry vmresume phys=0x2c38000` (:182402) ->
  `VM-exit reason=0x80000021 qual=0x0
  rip=0xffffffff822b56cf -> stop` (:182403) -> `entry-fail
  image: efer=0xd01 entry=0x13fb intst=0x1 act=0x0`
  (:182404) -- bit 0 set: blocked-by-STI, the mechanism.
- `w4 exit 15 p0=0x80000021` (:182406) -- the entry-fail
  surfacing as an unknown exit.
- re-entry -> `VM-exit reason=0xc ... rip=0xffffffff822b56ce`
  (:182410) -- the re-hlt lands back on the same `hlt`.
- `w15 park bound: 2048 polls without a deliverable vector
  if=1` (:182412), `w4 run done: exits=34060` (:182413),
  `w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1
  park_polls=2049` (:182427), `kernel_hi=1 user_exits=0`
  (:182428).

The park context is verbatim too: `w9 halt:
rip=0xffffffff822b56cf ... rflags=0x206 if=1` (:182314) --
mid-initcall, IF=1, the `pv_native_safe_halt` site; `Serial:
8250` prints at :182112, and the guest never reached
userspace (`user_exits=0`). The `sti; hlt` disasm the ADR
quotes (`...56cd: sti`, `...56ce: hlt`, `...56cf: jmp
__x86_return_thunk`) is the lane's offline evidence against
the running 7.1.13 buildroot vmlinux (not committed -- the
payload on disk is the sibling lanes' Alpine 6.6.14 bzImage);
the committed exits corroborate it byte-level: hlt exit
reports `rip=...56ce`, the resumed entry shows
`rip=...56cf`, and `intst=0x1` persists past the hlt exit --
the shadow covered an instruction that exited without
retiring. Consistent.

Honest-context note: the same bound log carries an unrelated
earlier entry-fail at :12068 (`rip=0x1000`, `efer=0x0`,
`intst=0x0`, `entry=0x11fb` -- a kick-phase artifact on the
reset image, a different failure class, not the
interruptibility defect). The lane's claim names the
`intst=0x1` one at :182403; the bound log is honest evidence
either way.

### Claim 2: the fix shape is real and wired -- SOUND, with F-1/F-2 gaps

`kernel/src/arch/x86_64/vmxrun.rs:271-367` re-read against
the claim: the take pair `staged_inject.take()` /
`irq_injection.pending_vector.take()` -> `staged.or(pending)`
(:272-274), the type table `ty = 2 if vector==2, 3 if <32,
else 0` (:303), the deliverability check `vmread 0x4824` +
`intst & 0b0111 == 0 && (ty != 2 || intst & 0b1000 == 0) &&
(ty != 0 || rflags & 0x200 != 0)` (:308-311), the defer arm
`deferred_vector = Some(vector)` with `intr_info=0` written
(:321-322), the re-latch `staged_inject = deferred_vector` +
conditional `reported_exception` restore (:329-332) BEFORE
any fallible vmwrite (a failed arm leaves the latch intact ->
retry-safe), the bounded `w16 inject defer vec=.. window=..`
marker (:334-341, `W16_DEFER_SEEN` capped at 8), and the
per-entry RMW `vmread 0x4002; want = deferred ? proc|0b100 :
proc&!0b100; vmwrite if changed` gated on `caps.int_window`
(:348-358). `vmx.rs` carries
`CPU_BASED_INTERRUPT_WINDOW_EXITING: u32 = 1 << 2` and
`pub int_window: bool` read off the proc allowed-1 mask.
Re-latch can't livelock for an ext-int (the exit that fires
certifies the check the entry re-runs); no second inject door
was added. All claimed and present. The two holes are the
findings: a commit clobbers the deferred latch (F-1) and the
arm's readiness key is ext-int-only (F-2).

### Claim 3: the post-fix tail is verbatim -- SOUND

`carrier-release.host-smp1-m768.log` (182,432 lines, sha256
`9cb716e9...` paired): `w15 wake vec=0x20 src=4 entry=1
polls=1` (:182383, the same commit) -> `VM-exit reason=0x7
qual=0x0 rip=0xffffffff822b7249` (:182387) -> `w16
irq-window exit @exits=34057` (:182389) -> `w4 exit 15
p0=0x7` -> three EPT exits `reason=0x30` at handler text
`0xffffffff812d885b` / `...885e` / `...888d` (:182394,
:182399, :182404) -> re-hlt `reason=0xc` at `...56ce`
(:182409) -> `w15 park bound: 2048 polls` (:182411) ->
`w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1
park_polls=2049` (:182426) -> `w16 done: window_exits=2`
(:182428). The earlier window exit is at :76541
(`rip=0xffffffff83515ef0`, `@exits=12951`) behind the eight
bounded `w16 inject defer vec=0x40 window=true` markers
(:12067-:12272 -- the early probe wakes; the wake's own defer
ran with the marker budget spent, correctly silent). Zero
`0x80000021` anywhere in the log. `w4 run done:
exits=34061` vs the bound's 34060 -- one extra exit, the
window exit counted like any real exit, exactly as the census
claim reads.

### Claim 4: the re-named bound (producer-absence park) is supported -- SOUND

Five `w8 msr w0x6e0` TSCD arms (:99934, :102069, :102582,
:147737, :148632) alternate 1:1 with five `w10 inject
vec=0xec exits=.. ok=1` deliveries (:102062, :102576,
:147730, :148625, :149335) -- every armed deadline delivered,
none armed after the fifth. At the bound: `w10 lapic
lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0` (:182370)
-- `lvtt=0x400ec` is TSC-deadline mode + vector 0xec, and
`pending` is the model's own latched-delivery flag
(`consumer.rs` `state()`); `w10 pit2 ch0_armed=0` (:182382),
`w11 done: ... hpet_fired=0 ioapic_delivered=1` (:182413),
`w12 done: pit_edges=0 rtc_fires=0` (:182414). "No pending
deadline" is supported by the model latch + the closed pair
census, not merely asserted. (Caveat for the record: in TSCD
mode `tmict`/`tmcct` are architecturally zero, so they carry
no weight in the claim; `pending=0` is the load-bearing
field.)

### Claim 5: exactly one net-new red, and it is that pin -- SOUND

Base-diff method executed in this review's worktrees, not
trusted: `/tmp/w16nb-base` at `3aa31a2de` (the wave tip the
merge landed on) vs the merge head `7a6d7aa29`; the sorted
`FAILED` lists differ by exactly
`test r41_1::tests::interrupt_window_is_svm_shaped` -- zero
healed, zero collateral. (Base 450 failed / head 451 failed
in this measurement; the impl sidecar's "459 -> 460" was
taken at the lane's own pre-merge base -- the delta is the
same single pin.) The flipped assert is `!vmx.contains
("INTERRUPT_WINDOW")` in `r41_1.rs`'s SVM-shaped absent set
-- the const legitimately exists now, so the pin is red by
design, integrator-owned.

### Claim 6: zero ABI surface -- SOUND

The lane delta (`f252f4e15..d4f26eda0`, the lane's true
merge-base) touches `kernel/src/arch/x86_64/vmx.rs`,
`vmxrun.rs`, and `vmm_smoke/src/linux_leg.rs` (test-domain
census only) plus docs/logs/pins/bookkeeping -- no `shared/`
or `syscall/mod.rs` door surface. `VmxCapabilities.int_window`
is kernel-internal. The review re-ran the abi-freeze gate
(bound proof in `tools/check-abi-freeze.sh` unchanged) --
PASS.

### Claim 7: leg census wiring -- SOUND

`linux_leg.rs`: the window-exit arm sits at
`exit == VCPU_RUN_EXIT_UNKNOWN && p0 == 0x7` AFTER
`exits += 1` (counted) and AFTER the flap guard on
`p0 == 0x8000_0021` (the pre-fix failure can no longer
recount as a window); bounded `w16 irq-window exit @exits=`
print (16); `w16 done: window_exits=` tail census beside the
w15 `done` rows. Wake pick order `nmi/due/ipi/ioapic/pic/
pit2` with commit->debit behind `is_ok()` -- unchanged, which
is exactly what makes F-1 real (the debit fires at commit
time, before the entry that can clobber the deferred latch).

### Claim 8: bookkeeping honesty -- SOUND

Both canonical logs committed under the `.gitignore`
negation `!kernel/logs/w16-nohz-broadcast/**/*.log`; both
`cmd.txt` run records sha256-pair to their files
(recomputed), `marker_misses=0`, exit_status=0 -- the same
runner-honest shape the sibling carriers carry. The impl pin
file's `successor_admits` hatches are intact; lib.rs MODS/
ROWS admits are sorted and the END decl carries the Re-aim
marker. The lane's TRACK-U row is the ledger's END row.

## Findings

### F-W16NB-REV-1 (M): a `vm_inject_interrupt` commit silently clobbers the deferred latch

`cap/space.rs:11357-11364` commits every inject by writing
BOTH latches unconditionally: `Vm::inject_interrupt` assigns
`irq_injection.pending_vector = Some(vector)` (vm.rs:1358)
and `inject_interrupt_vcpu` assigns `vcpu.staged_inject =
Some(vector)` (vm.rs:1385) -- neither site tests occupancy.
The lane's defer parks an undeliverable vector in
`staged_inject` for as many entries as the shadow persists.
During that window any `vm_inject_interrupt` commit (a second
park producer -- the pick order carries ioapic/pic/pit2/
lapic-nmi -- or a `take_pending` drain iteration) overwrites
the slot with its own vector; the deferred vector's producer
was already debited behind the door's `is_ok()`, so it dies
silently. That is the lane's own eat-a-wake class recreated
one latch over -- moved out of VM-entry, back into the commit
door. The committed run never exercises it
(`wake_deliveries=1` -- a single-wake park), which is why the
bound looks clean; the reachability is structural, not
speculative. (The door contract was always single-deep -- the
drain loop at linux_leg.rs:4876-4909 already drops an earlier
pending vector when two land in one quantum; the defer
widens the exposure from one quantum to the whole defer
window.) Correct state: a committed inject cannot silently
destroy a latched/deferred one -- the door refuses visibly
(Err, so the leg keeps its source and retries), queues, or
the defer lives in a slot the commit cannot clobber; the
corr lane picks the form.

### F-W16NB-REV-2 (m): the arm certifies ext-int readiness only -- a deferred NMI can loop without progress

The interrupt-window exit fires when the guest is ready for
an EXTERNAL interrupt (RFLAGS.IF=1, no blocking-by-STI /
MOV-SS) -- it certifies the `ty=0` deliverability, nothing
else. A deferred event gated on a different rule still gets
the arm: an NMI deferred under blocked-by-NMI (bit 3 --
leg-reachable, the park pick's `nmi` source + the lapic NMI
latch) arms bit 2, the next entry exits at the first boundary
before executing a single guest instruction, the NMI is still
undeliverable, re-defer, re-arm -- a zero-progress exit loop
that never clears bit 3 (the IRET that clears it is exactly
the instruction the exit keeps preempting). The leg's 2048
poll park bound caps it externally, so it degrades to a named
bound rather than a hang -- but the mechanism's
"exit once, then deliver" story holds only for ext-int. (The
same reasoning reaches a deferred ext-int under
blocked-by-SMI: bit 2 is in the entry check but not the
window-exit readiness.) Correct state: arm the window bit
only when the deferred event's deliverability is the one the
exit certifies (ty==0), or keep other types latched without
the arm (the `int_window=false` posture already does this).

### F-W16NB-REV-3 (n): both new `vmread_field` reads fail open

`vmxrun.rs:308` `vmread_field(0x4824).unwrap_or(0)`: a failed
read reports `intst=0` -> `deliverable` -> the inject is
written and entry-fails -> the vector is consumed and lost,
the exact defect shape the lane fixes. Conservative default
is all-ones (defer). `vmxrun.rs:349` `vmread_field(0x4002)
.unwrap_or(0)`: a failed read builds `want` on a phantom 0
and the subsequent `vmwrite(0x4002)` zeroes every other
CPU_BASED bit -- a controls wipe, worse than a dropped
vector. Unreachable on a live loaded VMCS (the encodings are
valid), but the failure posture points the wrong way on both.
Correct state: propagate the read error, or fail closed --
defer on the intst read, skip the arm on the proc read.

### F-W16NB-REV-4 (n): the SDM cite names the semantics section for the check

The docs pin the refusal to "SDM Vol.3C 26.6.1" (lane doc,
ADR :58, the code comment at vmxrun.rs:277). 26.6.1 is the
interruptibility-state *semantics* section -- it defines the
field and the "no blocking following the VM entry" wording.
The rejection itself is the guest non-register-state check at
26.3.1.5, whose interruptibility bullets are the rule the
code implements (bits[1:0] clear for an external interrupt,
bit 1 (+bit 3 when the virtual-NMIs control is set) for an
NMI, no bits for a vectoring exception). The mechanism is
right; the cite points at the definition, not the check.
Correct state: cite 26.3.1.5 for the entry refusal (26.6.1
may stay for the field semantics).

### F-W16NB-REV-5 (n): the deliverability mask is a superset the comment over-covers

`intst & 0b0111 == 0` is required for EVERY event type; the
comment says the three bits "reject every injected event".
Per 26.3.1.5 an external interrupt needs bits[1:0] clear
(+IF), an NMI needs bits 1 and 3, and a hardware exception
needs nothing at all -- so an NMI under a bare STI block and
a reflected guest fault (leg-reachable: the w9
deadly-exception exit feeds `vec8 = p0 >> 8` back through the
same door) defer on bits the SDM never requires. The defer is
safe-direction (delayed a boundary, never lost), so this is
only an over-covering comment + a slightly wider mask than
the spec -- but a hostile review notes the difference because
F-2 shows the over-block is also what makes non-ext-int
defers armable. Correct state: type the mask per the SDM
table, or keep the superset and say it is intentional.

### F-W16NB-REV-6 (n): "it retires the boundary instruction" conflates the two instructions

ADR :113: the window exit "is counted like any real exit --
it retires the boundary instruction the shadow covered". Two
different instructions are fused: the one the STI shadow
covered (`hlt` -- which exited via HLT-exiting WITHOUT
retiring; that non-retirement is precisely why bit 0 survived
into the `intst=0x1` entry-fail) and the boundary instruction
the window exit reports at (the guest RIP at the exit is the
instruction that has NOT run -- the exit is taken at the
boundary). What actually cleared the block is the retirement
of the `jmp __x86_return_thunk` on an intervening entry --
the ADR's own next sentence gets this right. Correct state:
the sentence names the two instructions separately.

## What this review adds

Review files only -- zero production/lane bytes:
`docs/reviews/REVIEW_W16_NOHZ_BROADCAST.md` (this file),
`kernel/tests/r01a-host/src/r_rev_w16_nohz_broadcast.rs`
(green re-derivation pins + 6 expected-red `defect_*` pins
asserting the correct state), TRACK-U `|
w16-nohz-broadcast-rev |` END row, lib.rs x3 admits (sorted
MODS insert after `r_rev_w15_syscall_delivery`, ROWS insert
after the `| w16-nohz-broadcast |` impl row, END decl with
the successor_admits hatch), sidecar
`kernel/logs/solo-integration/rev-w16-nohz-broadcast.cmd.txt`.

## Corrective addendum (corr-w16-nohz-broadcast)

The corrective lane `corr/w16-nohz-broadcast` (branched off the
review merge `07dbf3ab8`, the `wave1/integration` tip carrying
this review) lands the fix each defect pin names -- all six
`defect_*_w16nb_rev*` pins assert the correct state and flip
green with zero edits to this file's findings or the review pin
file.

| id | status | closure |
| --- | --- | --- |
| F-W16NB-REV-1 | CLOSED | `cap::space::vm_inject_interrupt` runs a pure occupancy pre-pass under the held latches before any write (`irq_injection.pending_vector.is_some()` at the Vm plus `VmObject::inject_occupied` per latched vCPU -- `staged_inject.is_some()` on VMX/ModelOnly, `V_IRQ` armed in the VMCB on SVM via new `VmcbPage::read_int_control`); an occupied slot anywhere refuses the whole door `Err(VmmError::InjectOccupied)` -> `SYS_ERR_VM_INVALID`, and every arm (`inject_interrupt`, `inject_interrupt_vcpu` x3 backends) refuses on occupancy as the second line -- the commit stays atomic, no partial write, and the leg keeps its source (both drains converted pop-then-commit to peek/commit/`take_pending`) |
| F-W16NB-REV-2 | CLOSED | the CPU_BASED bit-2 arm keys on `deferred_ext = ty == 0 && intst & 0b0100 == 0` -- only a deferred external interrupt not blocked-by-SMI arms the window (the exit certifies exactly that readiness); a deferred NMI under blocked-by-NMI, an exception, or an ext-int under blocked-by-SMI stays latched unarmed and retries on the next natural exit; the RMW now also clears the bit when no qualifying defer waits |
| F-W16NB-REV-3 | CLOSED | both reads fail closed: `vmread_field(0x4824)` defaults `u64::MAX` (every block bit set -> the superset mask defers, never injects into a possibly-blocked guest), and the `0x4002` read is `if let Ok(proc)` -- a failed controls read skips the RMW instead of writing a phantom-zero `want` |
| F-W16NB-REV-4 | CLOSED | the lane doc, the ADR, and the vmxrun comment now cite the guest non-register-state checks at SDM Vol.3C 26.3.1.5 for the entry refusal; 26.6.1 stays for the interruptibility-state field's semantics |
| F-W16NB-REV-5 | CLOSED | `intst & 0b0111 == 0` kept and now named the intentional superset of the 26.3.1.5 table that it is (an over-block defers a boundary, never loses); the "reject every injected event" over-claim is gone and the per-type bullets are stated at the site |
| F-W16NB-REV-6 | CLOSED | the ADR separates the two instructions: the shadowed `hlt` exited UNRETIRED (why bit 0 persisted into the `intst=0x1` image) while the boundary instruction the window exit reports at has not executed (the exit is taken at the boundary); the block cleared on the intervening `jmp __x86_return_thunk`'s retirement |

Defect pins: `defect_m_w16nb_rev1_commit_clobbers_deferred`,
`defect_m_w16nb_rev2_window_arm_ext_int_only`,
`defect_n_w16nb_rev3_vmread_defaults_fail_closed`,
`defect_n_w16nb_rev4_sdm_cite_checks_section`,
`defect_n_w16nb_rev5_mask_typed_or_scoped`,
`defect_n_w16nb_rev6_boundary_instruction_wording` -- green on
the corr tree via the artifact fixes above.
