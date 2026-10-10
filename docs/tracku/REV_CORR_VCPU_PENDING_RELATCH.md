# REV_CORR_VCPU_PENDING_RELATCH -- hostile re-verification of corr-w25-vcpu-pending-relatch (PR #815)

Lane: `rev-corr-vcpu-pending-relatch` (record-only). Reviewed merge
`aa2e667dc58d90c185a9b1c699b0d925f86252dc` onto `wave1/integration`
(parents `48e7b79aca0dbeec3974978f5a13b2b393089f5e` integration-side,
`8d1e0a3288f6c3952d692b26f89f6a39d40302e1` corr lane tip; merge-base
= the first parent `48e7b79aca` itself -- the lane branched off the
integration tip carrying the audit merge, so the fork is trivial).
Subject: the corr lane's heals of three findings of
`docs/tracku/AUDIT_VM_RUNLOOP.md` -- F-VR-2 (n, the SVM `VINTR`
bookkeeping swallows `Vmcb` write errors via `let _ =`), F-VR-3 (n,
the SVM arm consumes `init_pending`/`pause_pending` before entry and
never relatches them on a refused entry), F-VR-4 (n, the ModelOnly
arm consumes the staged machinery then discards it via
`let _ = (...)`; `staged_inject_tail` never consumed). Reviewed at
merged tip `038c3c489b64c362a1adb74768ade7386989d702` (= this lane's
base; `origin/wave1/integration` and `origin/wave1-integration`
agree). Subject review doc `docs/tracku/AUDIT_VM_RUNLOOP.md`; corr
doc `docs/tracku/CORR_W25_VCPU_PENDING_RELATCH.md`. Review pin
`r_rev_corr_vcpu_pending_relatch`; sidecar
`kernel/logs/solo-integration/rev-corr-vcpu-pending-relatch.cmd.txt`;
evidence `kernel/logs/rev-corr-vcpu-pending-relatch/`.

## VERDICT: SOUND -- 0c/0M/0m/0n

All three claimed heals re-derive clean at the merged tip. The merge
is a real two-parent merge whose second-parent-side kernel/src delta
is EMPTY -- `vm.rs` lands byte-verbatim (lane-tip blob == merge blob
== tip blob `79e0980acc`); the first-parent-side kernel/src delta is
exactly `vm.rs` (+108/-4 = net +104, the disclosed figure). Every
other merge delta file is a records surface or a disclosed
integrator re-aim; the junctions are union byte-honest with only the
three disclosed finding-row re-resolutions in the ledger. The audit
pin's three defect asserts stand verbatim and flip green on real
healed literals; the corr pin stands 9/9 at tip. The merge->tip
kernel/src window is fully attributable to subsequent documented
lanes. The heal machinery survives the same hostile lens that minted
the findings: no new defects filed.

## Per-attack re-verification

### 1. Merge identity -- CLEAN

`aa2e667dc` is a two-parent merge: first parent `48e7b79aca` (the
integration tip), second `8d1e0a328` (the corr lane tip). The
merge-base resolves to `48e7b79aca` itself -- the lane carried no
fork divergence, so the frozen-window endpoint is the cleanest shape.
The production delta shape is also clean:

- The lane-tip->merge `kernel/src` delta is EMPTY -- `vm.rs` lands
  byte-verbatim (blob `79e0980acc` at P2, merge, and tip alike).
- The first-parent->merge `kernel/src` delta is exactly `vm.rs`:
  +108 insertions / -4 deletions = net +104, matching the disclosed
  "+104 kernel/src/vm.rs".
- Every other merge delta (32 files) is a records surface: the four
  junctions (`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `AUDIT_FINDINGS.md`, `lib.rs`), docs (`CORR_W25_VCPU_PENDING_RELATCH.md`,
  the audit doc's corrective addendum, `R0_14_TCB_STATEMENT.md` fused
  cells), the corr lane's evidence dir + sidecar, and pin files (the
  disclosed re-aim classes only).

### 2. F-VR-2 -- REAL (VINTR clears propagate VMCB write errors)

`kernel/src/vm.rs:3858-3859` inside the
`if raw_exitcode == VM_SVM_EXIT_VINTR` leg (:3848):
`vmcb.set_int_vector(0).map_err(svm_err_to_vmm)?;` and
`vmcb.set_int_control(0).map_err(svm_err_to_vmm)?;` -- the same
refusal path every neighboring VMCB write uses. The defective
literals `let _ = vmcb.set_int_vector(0);` /
`let _ = vmcb.set_int_control(0);` have zero hits file-wide. The
site stays inside the VINTR leg ahead of the mid-flight kick
consume, so the F-VXD-3 ordering the healed dispatch pin asserts is
untouched.

### 3. F-VR-3 -- REAL (SvmEntryRelatch Drop guard, honest leg map)

`kernel/src/vm.rs` `fn svm_vcpu_run` (:3554) carries the guard
verbatim: `struct SvmEntryRelatch` :3602 + `impl Drop` :3608 writing
`(*self.vcpu).init_pending = true;` :3614 /
`(*self.vcpu).pause_pending = true;` :3617 while `armed` holds;
`let mut relatch` :3623 created BEFORE the first consume;
`relatch.init = true` :3636 lands after the init consume
(`(*vcpu).init_pending = false;` :3634, adjacent); `relatch.pause =
pause_consumed` :3723 lands after the pause consume
(`(*vcpu).pause_pending = false;` :3722, adjacent). The only disarm
is `if raw_exitcode != VM_SVM_EXIT_INVALID { relatch.armed = false; }`
:3819-3821, after the entry ran (`svm_vmrun_stub` :3792) and the
exitcode is known. Leg map re-derived: pre-guard Errs :3575-3591
have nothing consumed; `reset_init_delivery`'s `?` inside the init
consume block errs BEFORE the false-write (nothing consumed yet,
relatch.init still false -- correct); the in-window NMI refusal
:3749 is pre-entry (armed relatch -- correct); the `?` VMCB reads
:3809/:3811 are post-entry-ambiguous -- the exitcode is unknowable,
so the conservative relatch (cannot prove the entry refused, and a
lost INIT delivery is worse than a re-presented one); under
`VM_SVM_EXIT_INVALID` the guard stays armed for every reachable
leg -- the apic_claim early return
`Err(ProbeFailed("svm invalid entry with guest APIC claim"))` :3843
AND every late leg it cannot prove ran (a latched kick's
`return Ok(VmExit::Kick)` :3877, the HLT+pause fold :3915, the
efer_gp Exception :3918, the tail `Ok(svm_exitcode_to_vmexit)`
:3923) -- the entry never ran, so relatching on all of them is the
honest edge; under any non-INVALID exitcode the disarm at :3819
covers every later `?` leg and return -- the consume is honest
exactly when the entry ran. Zero `let _ =` survives inside the fn
body; the only `init_pending`/`pause_pending` writes in the fn are
the two consumes and the guard's two relatch writes. The shape is
the F-VWS-8 heal's (`vmxrun.rs:1179-1191` relatches both pendings
verbatim on the entry-fail leg) generalized over the whole `?`
fan-out.

### 4. F-VR-4 -- REAL (ModelOnly arm drains into W17_MODEL_DROP)

`static W17_MODEL_DROP: AtomicU64` :1576 carries the doc tag. The
ModelOnly arm's consume block :2452-2503 now reads
`(staged_tail, staged_code, staged_age)` :2468 -- draining
`staged_inject_tail` plus the head's `staged_inject_code`/
`staged_inject_age` (previously never consumed, so a demoted
ext-int could park forever), clears them via `ptr::write`, sums
`let dropped =` :2486 over every occupied slot, and lands the count
via `W17_MODEL_DROP.fetch_add` :2494 with a bounded
`serial_println!` (`n < 8`). The defective literal
`let _ = (staged_inject, staged_msr, staged_io, pending_vector);`
has zero hits file-wide. Honest consume: the shared pending latch
is only cleared under the `pending_own` gate, and
`pending_vector.is_some()` counts into `dropped` only when the latch
was actually taken. `W17_MODEL_DROP` is write-only census + serial
trace -- the same contract as `W17_DEMOTED`/`W17_DEMOTE_DROP`/
`W17_TAIL_DUP` (no reader anywhere); the model backend has no
delivery path, so consume-and-count is the honest shape (parked
forever is the only alternative, and that was the defect).

### 5. Defect flips -- HONEST (real literals, verbatim asserts)

The audit pin's `defect_vr2`/`defect_vr3`/`defect_vr4` asserts are
unchanged since the audit lane (zero-edit: the merge's minus-lines
on `r_audit_vm_runloop.rs` are confined to the verbatim-sites
evidence needles + the per-row want + census cells, all tagged
`Re-aim (merge-corr-w25-vcpu-pending-relatch)`): each needles the
REAL healed literal and passes at tip -- vr2 on the absent
`let _ =` clears, vr3 on `init_pending = true`/`pause_pending = true`
inside `fn svm_vcpu_run`, vr4 on the absent `let _ = (...)` discard.
F-VR-1 (`defect_vr1`) also stands green at tip -- flipped by the
LATER corr-w25-vmx-rip-order merge `b61fea65e` (PR #817), so the
merge's disclosure ("defect_vr_1/5/6/7 armed") was time-true at
`aa2e667dc` and the pin moved ambiently with it. F-VR-5, F-VR-6, F-VR-7
(`defect_vr5`/`vr6`/`vr7`) remain armed-red (13/16 on
`r_audit_vm_runloop`, verbatim tail in evidence). The corr pin
stands 9/9 green at tip.

### 6. Union byte-honesty -- CLEAN

`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`, and `lib.rs` drop ZERO
lines tip->merge (pure-add unions). The ledger's only removals are
the three `| F-VR-2/3/4 |` finding rows re-resolved by the union
(OPEN -> MERGED with this lane's assignee). `R0_14_TCB_STATEMENT.md`
drops only the two disclosed fused cells (top-level + total). Pin
removals are the disclosed classes only: the audit pin's eleven
(per-row `| OPEN |` want + the three F-VR-2/3/4 defective-evidence
needles swapped to healed literals + four census literals); the lsr
pin's ten (census/dir_loc/R0_14 literals re-derived); sixteen live
pins at three lines each (rows/decls/dir_loc census re-aims);
`r_u31` one (dir_loc); the corr pin one (`| OPEN |` want ->
`| MERGED |`). No diff3/conflict markers anywhere in the delta.

### 7. Census arithmetic -- HONEST

Re-measured independently AT the merge commit `aa2e667dc`: TRACK-U
`| ` rows = 1,228; lib.rs `pub mod ` decls = 1,442; `fn defect_`
text sites under `kernel/tests/r01a-host/src` = 1,462 (`git grep -c`
sum); `dir_loc("kernel/src")` = 174,007 (per-file `git show` walk,
wc-style `\n`+1 edge on unterminated tails). All four cells match
the stamped literals, and the disclosed R0_14 fused cells
(top-level 8,186 -> **8,290**, total 173,903 -> **174,007**)
re-measure exactly (8,290 / 174,007). Live tip cells: 1,234 rows /
1,448 decls / 1,492 defect sites / 174,754 loc -- this lane's
records add exactly +1 row, +1 decl, and this pin's own defect-site
occurrences.

## Collateral reds at the merge (disclosed, not defects of the heal)

- `r_corr_w25_vcpu_pending_relatch`: 9/9 green at tip.
- `r_audit_vm_runloop`: 13/16 at tip -- F-VR-5, F-VR-6,
  F-VR-7 (`defect_vr5`/`vr6`/`vr7`) armed by design (OPEN, corr lane
  pending); F-VR-1 (`defect_vr1`) flipped green by the subsequent
  corr-w25-vmx-rip-order merge.
- The standing live-census drift class (`*_census*_live*` pins
  re-measure rows/decls/sites/loc on every merge -- integrator
  re-aims follow on subsequent merges, the disclosed posture).

## Findings

None. The re-verification found no defect in the merge, the heal
machinery, or the records -- the ledger section
`### rev-corr-vcpu-pending-relatch findings` records a
clean-records note instead of new finding rows.

## Honest negatives / residuals

- **Drop-guard leg map (deadlock/over-latch hypotheses --
  eliminated).** `relatch` is declared before the first consume;
  `relatch.init`/`relatch.pause` record exactly which pendings were
  taken, with no `?` leg between each consume and its flag set
  (:3634->:3636, :3722->:3723 adjacent). Under a non-INVALID
  exitcode every post-entry `?` leg and return is disarmed -- the
  entry ran, so Kick/Pause/Exception/Halt/tail consume honestly and
  never relatch. Under INVALID the guard stays armed for every
  reachable leg -- the :3843 early return AND the late legs it can
  still reach (a latched kick's Kick return, the tail
  `Ok(svm_exitcode_to_vmexit)` fold for INVALID under
  feature-off/no-claim paths) -- the entry never ran, so relatching
  on all of them is the honest edge. The pre-disarm `?` read legs
  (:3809/:3811, exitcode unknowable) relatch conservatively: a
  re-presented pending is the fail-safe direction over losing a
  door-committed delivery. No `Ok` or `Err` return exists that
  could leave the guard armed after a proven-committed entry.
- **Double-consume sweep -- eliminated.** The only
  `init_pending`/`pause_pending` writes inside `fn svm_vcpu_run`
  are the two pre-entry consumes and the guard's two relatch
  writes; no second consume exists for the relatched values to
  double-fire within one run.
- **`pending_own` partition -- honest.** The ModelOnly arm clears
  the shared latch only when the pending interrupt belongs to this
  vcpu (the F-DA-4/F-IRQ-7 partition the VMX arm mirrors);
  `dropped` counts it only when actually taken.
- **Write-only census -- by design.** `W17_MODEL_DROP` has no
  reader, same contract as `W17_DEMOTED`/`W17_DEMOTE_DROP`/
  `W17_TAIL_DUP`: the census cell + bounded serial trace are the
  observability surface; the model backend has no delivery path to
  report through anyway.
- **Tail-dup `let _ =` remnants -- counted, not defects.** The two
  `let _ = vcpu.staged_inject_tail.remove(pos);` sites (:1818,
  :1954) discard the REMOVED duplicate, which is the dedup action
  itself counted via `W17_TAIL_DUP` + serial trace immediately
  after -- not the uncounted-discard shape F-VR-4 minted.

## Limitations

Record-only lane: zero kernel/src bytes authored, no kernel build
or runtime exercise -- the heals are verified by source
re-derivation and the host pin suites, not by executing the SVM or
model arms on hardware or under the vmm_smoke suite. The relatch
guard is asserted on its leg map (arm/consume/disarm positions and
the absence of hostile return paths) -- a live refused-entry trace
needs the SVM harness outside this lane's scope. Census cells were
re-measured exactly but only at the disclosed conventions (wc-style
loc, `fn defect_` text sites, `pub mod `/`| ` prefixes).
