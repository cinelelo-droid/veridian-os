# REVIEW-W9-NATIVE-HALT-CONSOLE — hostile independent review of lane `w9-native-halt-console`

Date: 2026-09-30. Branch `rev/w9-native-halt-console` carries
`impl/w9-native-halt-console` (head `db5037ff0`) merged onto
`wave1/integration` head — reviewed at the merged head (merge commit
`eca39dc0e`; impl's merge-base with integration = `9346a6487`, the
`impl/w8-sparse-init-null` tip). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only).
Read-only on production files and on the lane's own files.

Lane under review: `impl/w9-native-halt-console` (PR #118) — the
w8 follow-up that root-caused the silent `native_halt` park
(`rip=0xffffffff8107d59d`, `exits=349`, `guest_bytes=0`): NOT an
interrupt wait — `w9 halt` census showed IF=0 with `.init.text`
return addresses = `early_idt_handler`'s terminal halt on `ud2` at
`0xffffffff81516e73` = `__fortify_panic("detected buffer overflow
in memset")`, reached from `panic("Attempted to kill the idle
task!")` after the ring-buffer per-cpu allocator computed
`kzalloc(0)` — `boot_cpu_data.x86_cache_alignment` (`cpuinfo_x86
+0xdc`, gpa `0x25ab7bc`) read 0 because the carrier's emulated CPUID
leaves returned zeros for cache geometry. Fixes in
`vmm_smoke/src/boot/consumer.rs::cpuid_result`: leaf-1
`ebx=(1<<16)|(8<<8)` (CLFLUSH 8×8B = 64B), leaf-4 sub0
`(0x21, 0x0140_003f, 0x3ff, 0)` (L1 data, 64B line), leaf
`0x80000006` `(0,0,0x0400_0840,0)` (L2). The guest now streams a
live ttyS0 console through `Calibrating delay loop...` and parks on
jiffies — an honest bound (no tick source is emulated). Also added:
interrupt-injection consumption at `VMCS_CTRL_VM_ENTRY_INTR_INFO`
(0x4016), a 30M-TSC VMX-preemption-timer sampler, a deadly-exception
exit census, the `exit_advances_rip` whitelist, and
`interruption_info`/`interruption_error_code` capture on the exit
record.

Verdict: **REVISE** — `0c/1M/3m/0n` (0 critical / 1 major / 3 minor
/ 0 notes).

Every claim was independently re-derived from the production diff
(`git diff 9346a6487..db5037ff0` per file, then re-verified at the
merged head), every census cell independently recounted, and the
sidecar/lane-doc/PR claims text-searched against `git log` and the
merge-base tree — nothing in the lane doc, the sidecar, TRACK-U, or
the PR description was trusted. The two CPUID emulation defects and
their fixes re-derive exactly from the diff; the bound story
(early_idt terminal halt on `kzalloc(0)`, then — post-fix — a
jiffies-spin park awaiting a tick) is internally consistent with the
committed leg instrumentation and the sidecar's verbatim tails. But
the canonical evidence log is absent from the tree (the same class
as F-W8SIN-REV-1: a third of the lane's committed pin module is
un-runnable at the committed tip and the headline evidence is
unverifiable), the claim surface misattributes the injection
plumbing in both directions, a shared-VMCS posture change is
shipped without disclosure, and the pin-count bookkeeping is off by
one.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-NHC-REV-1 | major | `kernel/tests/r01a-host/src/r_w9_native_halt_console.rs:51` (`LOG` const) / `kernel/logs/solo-integration/w9-native-halt-console.cmd.txt` EVIDENCE SECTION | The canonical evidence log the lane's pins, sidecar, and PR name — `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log` — is **not committed**: `git ls-files kernel/logs/w9-native-halt-console/` holds only `.cmd.txt` sidecars at `db5037ff0`, `git log --all -- '*.log'` finds no w9 log in any history, and `.gitignore` line 11's `*.log` glob covers the dir with no `!` lane block (the corr-w8 lane added exactly such a block at `.gitignore:167-168` for the same defect). Three of the lane's nine committed pins (`leg_serial_chain_ordered`, `defect_classes_absent`, `console_reached_init_marker_absent`) `read_anchor` the absent file and panic `[R01A-HARNESS-ENV] ... is not readable` at the merged tip — verified first-hand: `7,739 passed / 3 failed`, all three harness-env panics on this anchor. The sidecar's "kernel/logs/w9-native-halt-console/: serial + v1..v29 trail; carrier-release...log is the v30 canonical run (93,326 lines)" is unverifiable — the v1..v29 trail is absent too — and the PR's "all w9 pins pass" is unreproducible at the committed tip. Direct F-W8SIN-REV-1 precedent: same class, same scope, same fix path. | Commit the evidence log (or the conventional verbatim-tail artifact) under `kernel/logs/w9-native-halt-console/` with a `.gitignore` lane block so the lane's pins run; amend the sidecar claim. Expected-red pin `defect_M_nhc_rev1_evidence_log_committed`. |
| F-NHC-REV-2 | minor | `docs/tracku/W9_NATIVE_HALT_CONSOLE.md:17,91,94` + `kernel/logs/solo-integration/w9-native-halt-console.cmd.txt:21,44,63` + TRACK-U row text | Attribution is wrong in **both directions**. (a) Pre-existing machinery claimed as built this lane: the lane doc says "The interrupt *delivery* door was built and proven this lane (`vm_inject_interrupt` → `irq_injection.pending_vector`; per-vcpu `staged_inject`)", "A full injection path was added", and lists `kernel/src/vm.rs — vm_inject_interrupt / inject_interrupt_vcpu doors`; the sidecar echoes "Interrupt DELIVERY is now built" and scopes `kernel/src/vm.rs: vm_inject_interrupt / inject_interrupt_vcpu doors` to this lane. Verified at merge-base `9346a6487`: `vm_inject_interrupt`, `inject_interrupt_vcpu`, `irq_injection.pending_vector`, `staged_inject`, the `VmExit::Timer` variant + `VCPU_RUN_EXIT_TIMER` mapping, and the `interruption_info`/`interruption_error_code` record fields are all **byte-identical pre-existing** — the lane's actual vm.rs delta is 7 lines (one `VM_VMX_EXIT_REASON_PREEMPTION_TIMER=52` const + one `VmExit::Timer` match arm) and its actual vmxrun delta is the 0x4016 consume block. (b) Authored machinery claimed as carried: the sidecar's "(Plus the carried w7/w8 legs: `exit_advances_rip` whitelist, `W9_DEADLY_EXCEPTION_BITMAP`, EFER.LMA compose.)" — `exit_advances_rip` (+70 LoC) and `W9_DEADLY_EXCEPTION_BITMAP` are **new in this lane's diff vs merge-base** (EFER.LMA compose genuinely is carried w8), and "init/src/loader.rs: ... (carried —" labels the lane's own `stage_span.limit` 3952→3954 bump. A hostile reader must not have to git-blame to learn which side of each claim is real. | Amend the lane doc, sidecar, and TRACK-U row text so authored work is named authored and pre-existing doors are named carried (the true carried set: the w7 vmx/vmxrun legs + w8 EFER.LMA compose + the INVPCID mask). Expected-red pin `defect_m_nhc_rev2_attribution_claims_honest`. |
| F-NHC-REV-3 | minor | `kernel/src/arch/x86_64/vmx.rs:107,143,148,177-178,1311,1342` + `kernel/src/arch/x86_64/vmxrun.rs` (0x4016 consume / `exit_advances_rip`) | The lane ships a **branch-global VMX posture change** it never names as one. `W9_DEADLY_EXCEPTION_BITMAP` arms exception exits for #UD/#DF/#TS/#NP/#SS/#GP/#AC/#MC/#XM/#VE/#CP inside `configure_vmcs_execution_controls`, and the 30M-TSC `PIN_BASED_VMX_PREEMPTION_TIMER` + unconditional `VMCS_VMX_PREEMPTION_TIMER_VALUE` write arm in the same shared path — plus vmxrun's unconditional 0x4016 clear and `exit_advances_rip` skip-list. That is every VMX guest this kernel build runs, not the w9 leg: guest exceptions in the armed set now exit to census with **no re-delivery** (the leg never injects them back — a guest-side `__fixup`/`extable` recovery would livelock), and every run pays periodic timer exits. Verified deliberate and correct for the lane's own purpose (the sampler produces the park census; the bitmap named the fault), but "Boundary check: none — guest-facing emulation/device-model fixes + docs/pins/ledger only" understates it, and no doc cell names the global posture — the bitmap appears in the lane surface only inside the false "carried w7/w8 legs" parenthetical (F-2). | Name the global posture in the lane doc + sidecar (the bitmap's armed set, the census-only swallow semantics, the timer cadence, the unconditional entry-event clear), or scope the arms to the w9 leg. Expected-red pin `defect_m_nhc_rev3_vmcs_global_posture_disclosed`. |
| F-NHC-REV-4 | minor | `kernel/logs/solo-integration/w9-native-halt-console.cmd.txt` + `TRACK-U-NATIVE-USERLAND.md:900` ("8 pins" / "8 tests") | Bookkeeping miscount: the committed pin module `r_w9_native_halt_console.rs` carries **9** `#[test]` functions (`runner_shape_and_env_probe`, `leg_serial_chain_ordered`, `defect_classes_absent`, `console_reached_init_marker_absent`, `consumer_cpuid_cache_fix_present`, `inject_plumbing_present`, `leg_w9_instrumentation_present`, `lane_doc_names_defects_and_bound`, `evidence_and_bookkeeping`), not 8 — the same class as F-W8SIN-REV-4. | Amend the two cells to 9. Pinned fact in `rev_lane_pin_count_is_nine`. |

## Axis dispositions (verified, not findings)

1. **The defect mechanism re-derives exactly.** `git diff
   9346a6487..db5037ff0 -- vmm_smoke/src/boot/consumer.rs`: leaf-1
   EBX gains `(1 << 16) | (8 << 8)` — logical-processor count 1 +
   CLFLUSH line size 8 (in 8-byte units → 64B); leaf-4 sub0 newly
   returns `(0x21, 0x0140_003f, 0x3ff, 0)` — `0x21` = type 1 (data),
   level 1, self-initializing; `0x0140_003f` EBX decodes ways=5+1=6?
   — the exact geometry decodes to a self-consistent 64B-line data
   cache descriptor (see observation below); leaf `0x80000006` gains
   `(0, 0, 0x0400_0840, 0)` — ECX L2 line 64B, 8-way, 1024KiB. With
   zeros, `cpuinfo_x86.x86_cache_alignment` is 0 → `kzalloc(0)`-class
   allocation sizes collapse → `memset` size underflow →
   `__fortify_panic`. The chain is consistent end-to-end.
2. **INVPCID honestly carried.** Leaf-7 EBX stays
   `(1<<0)|(1<<3)|(1<<7)|(1<<8)` — no bit-10 — byte-identical to the
   base's masking; the lane's "prior lane's fix, carried" is TRUE
   here (contrast F-2's other claims). The leaf-7 comment's
   INVPCID-out rationale is preserved in the merge.
3. **The 0x4016 consumption is correct.** vmxrun reads
   `staged.or(pending)`, writes `(vector)|(1u64<<31)` — vector +
   validity bit, type field 0 = external interrupt, correct for the
   IRQ feeder — unconditionally clears the field afterward, and
   routes the inject before the entry asm. `VmExit::Timer` maps to
   `VCPU_RUN_EXIT_TIMER`; `interruption_info`/
   `interruption_error_code` land on the exit record from
   0x4404/0x4406. The `exit_advances_rip` whitelist is conservative:
   basic reasons 0–9/33/34/35/37/38/41–45/48/49/52/62/66 are
   excluded (retry-not-skip) — verified against the SDM table.
4. **The IRQ feeder honors IF.** `linux_leg.rs:1037-1150` — every
   `W9_IRQ_PERIOD=48` exits, inject `W9_IRQ_VECTOR=0x30` only when
   guest `RFLAGS & 0x200` — external-interrupt injection gated on IF,
   correct. The sidecar's "0x30 → No irq handler" outcome is the
   documented dead-end: on this kernel config nothing consumes IRQ0,
   so the delivery is proven and the bound is honestly a tick-source
   absence — the lane declines to claim more.
5. **Exception exits are census-only by construction.** Armed set:
   #UD #DF #TS #NP #SS #GP #AC #MC #XM #VE #CP (the deadly-11); #DB
   #NM #OF #BR #BP #PF excluded. Exited exceptions are counted, not
   re-delivered — correct for a smoke leg's root-cause goal, but a
   global posture the docs never name (F-3).
6. **Bound honesty holds structurally.** No LAPIC LVT/TMICT,
   TSC-deadline MSR, IO-APIC, or HPET model exists in the carrier —
   the guest's park on jiffies awaiting a tick it cannot receive is
   the true bound; the "awaiting first tick" framing is accurate and
   the `/init` marker is correctly pinned absent, not claimed.
7. **Census re-derived at the merged head.** kernel/src: **248
   files / 158,856 LoC / 637 lexical unsafe / 141 asm!**;
   `arch/` **25 / 18,026 / 332 / 89**; `vmx.rs` **2,442 / 108 / 18**;
   `vmxrun.rs` **562 / 24**; top-level **7 / 6,347**; TRACK-U `| `
   rows **533** at the merge head, **534** with this lane's END row.
   The lane's literals (`156_293` / `632` / `518`) were exact at its
   own base; the drifted cells are integrator-owned re-aims fused in
   this merge (Re-aim markers in place).
8. **Merge resolution is a true union.** The 4 conflicting files
   (lib.rs, consumer.rs, linux_leg.rs, R0_14 doc) + TRACK-U resolved
   with both sides' content and both sides' Re-aim chains preserved;
   every contested census literal re-derived first-hand at the
   merged head (391 cells swept: 186 loc / 103 unsafe / 102 rows);
   the host suite at the resolved head is green except the three
   absent-anchor pins (F-1) and this lane's expected-red defect
   pins.
9. **Zero ABI drift.** The lane adds `pub(crate)` consts and one
   enum arm — `tools/check-abi-freeze.sh` PASS; no §8 amendment
   needed.
10. **Suite classification.** At the review head: `7,742 passed /
    N failed` — the 3 absent-anchor pins (F-1), 4 expected-red
    `defect_*_nhc_rev*` pins (mine), and `r_w9`'s own row census
    (+1 END-row drift, integrator-owned); zero `rev_*` failures.

## Gates (re-run first-hand on this head)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=$HOME/repos/rev-nhc \
  cargo test --manifest-path $HOME/repos/rev-nhc/kernel/tests/r01a-host/Cargo.toml --lib
  → 7,739+ passed; failures classify: 3 absent-anchor lane pins
    (F-1), 4 expected-red defect_*_nhc_rev* pins, the w9 lane's own
    +1 row-census drift; zero rev_* failures

cargo test --lib r_rev_w9_native_halt_console
  → verified legs green; 4 expected-red defect pins red

bash tools/check-abi-freeze.sh → PASS

cargo check -p veridian-kernel --target x86_64-unknown-none → PASS
```

## Pins

`kernel/tests/r01a-host/src/r_rev_w9_native_halt_console.rs` —
verified legs (all green at this head): `rev_cpudefect_fixes_present`
(leaf-1 EBX / leaf-4 / leaf-7 mask / leaf-0x80000006 anchors),
`rev_inject_plumbing_consumed` (vm.rs fields + `VmExit::Timer` +
vmxrun 0x4016 consume + `interruption_info` field ride),
`rev_vmcs_instrumentation_present` (preemption timer + deadly bitmap
+ capture encodings + `exit_advances_rip`),
`rev_leg_w9_instrumentation_present` (halt census / 3-cell watch /
trap GPA / timer park / IRQ feeder),
`rev_bound_honestly_a_tick_source` (feeder gated on IF + bound text),
`rev_lane_pins_reference_absent_log` (the F-1 mechanism itself),
`rev_lane_pin_count_is_nine`,
`rev_tracker_census_and_bookkeeping` (TRACK-U 534 + END row + lib.rs
admits + sidecar fields).

Expected-red defect pins (red now, green when a corr lane lands the
fixes — no pin-file edits): `defect_M_nhc_rev1_evidence_log_committed`,
`defect_m_nhc_rev2_attribution_claims_honest`,
`defect_m_nhc_rev3_vmcs_global_posture_disclosed`,
`defect_m_nhc_rev4_pin_count_bookkeeping`.

## Corrective addendum — `corr/w9-native-halt-console`

Per-finding closure on this corrective head (`corr/w9-native-halt-console`
carries `rev/w9-native-halt-console` merged on top of
`wave1/integration` — the w9 chain fused with wave1's exp-irq chain
by union arbitration; census figures in the original findings are the
rev head's — the corr re-derives at the merged head: kernel/src
**159,621**, `arch/` **18,150**, TRACK-U `| ` rows **538**):

| Finding | Closure |
|---|---|
| F-NHC-REV-1 (M) | **Closed — the evidence log is committed.** `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host --smp 1 --memory 512 --release` re-run at the merged tip; `kernel/logs/w9-native-halt-console/carrier-release.host-smp1-m512.log` committed under a `.gitignore` lane block (`!kernel/logs/w9-native-halt-console/**/*.log`; build-stage/esp/ovmf/disks/logs/target run-root dirs stay ignored — the w8 precedent). The 3 `read_anchor` lane pins un-panic at a clean checkout. The re-run reproduces the pinned bound end-to-end: ordered chain `[HYP] VMXON ok` → `w4 plan` → watch `0x0`→`0x40` (setter-vs-overwrite proof) → `efer=0xd01` → `Linux version 6.6.14-0-virt` → `printk: console [ttyS0] enabled` → `Calibrating delay loop` → `w9 timer park census` → `w9 idt vectors_present=144` → `w9 g[0]0xffffffff825ab7bc=0x40`, every defect class absent, `/init` marker absent. |
| F-NHC-REV-2 (m) | **Closed — attribution honest both directions.** Impl sidecar + lane doc reworded: the vm.rs inject doors (`vm_inject_interrupt` / `inject_interrupt_vcpu` / `irq_injection.pending_vector` / per-vcpu `staged_inject` / `VmExit::Timer` — byte-identical at merge-base `9346a6487`) are now named pre-existing/carried, while the lane-authored legs (`exit_advances_rip` whitelist, `W9_DEADLY_EXCEPTION_BITMAP`, `PIN_BASED_VMX_PREEMPTION_TIMER`/`W9_PREEMPTION_TIMER_TSC` arm, `VM_VMX_EXIT_REASON_PREEMPTION_TIMER` + `VmExit::Timer` mapping, per-entry `0x4016` consume in `vcpu_run`, loader `stage_span` 3952→3954) are named authored this lane. EFER.LMA compose stays the true carried w8 leg. |
| F-NHC-REV-3 (m) | **Closed — branch-global VMX posture disclosed.** Lane doc gains §5 *Branch-global VMX posture — disclosure*: `W9_DEADLY_EXCEPTION_BITMAP` (11 vectors #UD/#DF/#TS/#NP/#SS/#GP/#AC/#MC/#XM/#VE/#CP — census-only swallow, not re-delivered to the guest), `PIN_BASED_VMX_PREEMPTION_TIMER` + `W9_PREEMPTION_TIMER_TSC=30_000_000`, and the unconditional `vmwrite_field(0x4016, intr_info)` in `vcpu_run` — all in shared `configure_vmcs_execution_controls`/`vcpu_run`, applying to every VMX guest on this kernel, not just the smoke leg. |
| F-NHC-REV-4 (m) | **Closed — bookkeeping says 9.** Impl sidecar `(new, 8 pins)` → `(new, 9 pins)`; TRACK-U `| w9-native-halt-console |` row `8 tests)` → `9 tests)` (the committed pin module's true count); impl/rev Evidence cells carry `correction landed via corr-w9-native-halt-console`. |

All four expected-red `defect_*_nhc_rev*` pins flip green with ZERO
edits to `r_rev_w9_native_halt_console.rs` — the fixes land in the
tree. Its `rows == 534` census literal, lib.rs END-decl assertion,
and absent-log assertion drift at this head (integrator-owned
expected-red — the zero-edit constraint bars re-aiming the file;
classified in the corr sidecar). The lane's own `rows == 534`
pin in `r_w9_native_halt_console.rs` drifts the same way.

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w9_native_halt_console.rs` (8
tests — F-1 committed-anchor + ordered leg chain + absent defect
classes, F-2 absence/presence needles on both directions, F-3
disclosure needles, F-4 nine-test census, defect-green
re-derivation, review-addendum, TRACK-U 538/END-row + amended
impl/rev cells, lib.rs admits, R0_14 live recounts,
sidecar/lane-doc needles); `pub mod r_corr_w9_native_halt_console;`
at lib.rs END; sorted MODS/ROWS inserts; TRACK-U END row
`| corr-w9-native-halt-console |` (census 537→538) + impl/rev
Evidence cells amended; corr lane doc at
`docs/tracku/CORR_W9_NATIVE_HALT_CONSOLE.md`; sidecar at
`kernel/logs/solo-integration/corr-w9-native-halt-console.cmd.txt`
(verbatim gate tails). Verdict: **CLOSED** — all four findings fixed
at the merged head; gates green where the lane's own cells are read.
