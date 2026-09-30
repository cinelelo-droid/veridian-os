# CORR lane: native-halt-console corrective (rev-w9-native-halt-console)

Lane `corr/w9-native-halt-console`, base `rev/w9-native-halt-console`
merged on top of `wave1/integration` (the w9 chain fused with
wave1's exp-irq chain by union arbitration — both sides' features
kept; merged-tip census re-derived: kernel/src **159,621**,
`arch/` **18,150**, TRACK-U `| ` rows **538**), PR into
`wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W9_NATIVE_HALT_CONSOLE.md` (**REVISE —
0c/1M/3m/0n**).

## What landed

- **F-NHC-REV-1 (M)** — the canonical evidence log the sidecar and
  three lane pins `read_anchor` was never committed (`*.log`
  gitignored, no lane `!` block): at a clean checkout the three log
  pins panic `[R01A-HARNESS-ENV]`. Re-ran
  `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
  --smp 1 --memory 512 --release` at the merged tip and committed
  `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log`
  under a new `.gitignore` lane block
  (`!kernel/logs/w9-native-halt-console/**/*.log`;
  `build-stage/`/`esp/`/`ovmf/`/`disks/`/`logs/`/`target/` run-root
  outputs stay ignored — staging artifacts are not evidence). The
  re-run reproduces the pinned bound end-to-end: `[HYP] VMXON ok` →
  `w4 plan` → `w9 watch g[0]` `0x0`→`0x40` (the setter-vs-overwrite
  proof) → `efer=0xd01` → `Linux version 6.6.14-0-virt` →
  `printk: console [ttyS0] enabled` → `Calibrating delay loop...` →
  `w9 timer park census` → `w9 idt vectors_present=144` →
  `w9 g[0]0xffffffff825ab7bc=0x40`. Every defect class stays absent
  (no fortify/panic/NULL-deref) and the `/init` marker stays absent
  — the honest bound is unchanged. The impl sidecar notes the
  canonical v30 run was never committed and that this corr leg
  re-produced the log.

- **F-NHC-REV-2 (m)** — attribution misclaims in both directions,
  corrected in the impl sidecar
  (`kernel/logs/solo-integration/w9-native-halt-console.cmd.txt`)
  and the lane doc (`docs/tracku/W9_NATIVE_HALT_CONSOLE.md`):
  - the vm.rs inject *doors* — `vm_inject_interrupt` /
    `inject_interrupt_vcpu`, `irq_injection.pending_vector`,
    per-vcpu `staged_inject`, `VmExit::Timer` — are
    **pre-existing**, byte-identical at merge-base `9346a6487`;
    the "built"/"full injection path was added" claims are gone.
  - the legs this lane **authored** — the `exit_advances_rip`
    whitelist, `W9_DEADLY_EXCEPTION_BITMAP`, the
    `PIN_BASED_VMX_PREEMPTION_TIMER`/`W9_PREEMPTION_TIMER_TSC`
    arm, `VM_VMX_EXIT_REASON_PREEMPTION_TIMER` + the
    `VmExit::Timer` arm, the per-entry `0x4016` consume in
    `vcpu_run`, and the `init/src/loader.rs` `stage_span`
    3952→3954 bump — are now named authored, not "carried w7/w8".
  - EFER.LMA compose stays the true carried w8 leg.

- **F-NHC-REV-3 (m)** — the branch-global VMX posture is now
  disclosed in the lane doc (§5 *Branch-global VMX posture —
  disclosure*): the w9 legs live in shared
  `configure_vmcs_execution_controls`/`vcpu_run` and therefore
  apply to **every VMX guest this kernel hosts** —
  `W9_DEADLY_EXCEPTION_BITMAP` (11 vectors
  #UD/#DF/#TS/#NP/#SS/#GP/#AC/#MC/#XM/#VE/#CP, census-only swallow,
  not re-delivered to the guest), the
  `PIN_BASED_VMX_PREEMPTION_TIMER` arm at
  `W9_PREEMPTION_TIMER_TSC = 30_000_000`, and the unconditional
  `vmwrite_field(0x4016, intr_info)` on every entry (consume or
  clear). The "Boundary check: none" understatements are resolved.

- **F-NHC-REV-4 (m)** — bookkeeping says 9: impl sidecar `(new, 8
  pins)` → `(new, 9 pins)`; TRACK-U `| w9-native-halt-console |`
  row `8 tests)` → `9 tests)` (the committed pin module carries
  9 `#[test]` fns); impl/rev Evidence cells amended
  `correction landed via corr-w9-native-halt-console`.

## Zero edits to the review pin file

All four `defect_*_nhc_rev*` pins flip green by making the asserted
state true — `r_rev_w9_native_halt_console.rs` is byte-identical.
Drift classified (integrator-owned expected-red, not chased):

- `r_rev_w9_native_halt_console`: `rows == 534` (now 538), the
  lib.rs END-decl assertion (now `r_corr_w9_native_halt_console`),
  `rev_lane_pins_reference_absent_log` (the log exists — the pin
  self-retires by design).
- `r_w9_native_halt_console::evidence_and_bookkeeping`: `rows ==
  534` (now 538). The END-reaching halves survive through
  `successor_admits` — `r_corr_w9_native_halt_console` /
  `| corr-w9-native-halt-console |` are admitted sorted.
- Every prior lane's batch census literal asserting a pre-merge
  count drifts the same way (the merge's own class, recorded in
  the rev sidecar convention).

## Conventions landed

`kernel/tests/r01a-host/src/r_corr_w9_native_halt_console.rs` (8
tests) + `pub mod r_corr_w9_native_halt_console;` at lib.rs END +
sorted MODS/ROWS inserts + TRACK-U END row (537→538) + impl/rev
Evidence amendments + `.gitignore` lane block + this doc + sidecar
`kernel/logs/solo-integration/corr-w9-native-halt-console.cmd.txt`
(verbatim gate tails). Zero kernel/src bytes — all four findings
were doc/evidence/bookkeeping-class; ABI surface untouched, no §8
amendment, no rebake.

**Verdict: CLOSED** — F-NHC-REV-1..4 all fixed at the merged
head; the four defect pins flip green with zero edits to the rev
pin file; gates green where the lane's own cells are read.
