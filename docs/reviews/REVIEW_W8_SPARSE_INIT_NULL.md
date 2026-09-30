# REVIEW-W8-SPARSE-INIT-NULL — hostile independent review of lane `w8-sparse-init-null`

Date: 2026-09-30. Branch `rev/w8-sparse-init-null` off
`impl/w8-sparse-init-null` (head `9346a6487`, merge-base with
`wave1/integration` = `96a39d3e5`). Review lane — findings filed, no
code fixed (pin file + this report + ledger row + sidecar only).
Read-only on production files and on the lane's own files.

Lane under review: `impl/w8-sparse-init-null` (PR #103) — the KI-2
follow-up that root-caused and closed the two VeridianOS-side defects
behind w7-linux-guest-init's guest-visible crash, plus a PIT-ch2
carrier model. **D1**: `plan_layout` leaf-aligned the initrd span
(`initrd_end_gpa`) but `commit_window` mapped only `initrd_pages` —
the pad between the staged cpio end and the 2 MiB edge stayed
unmapped inside the e820-usable span at the top of guest RAM;
memblock's top-down allocations landed on the black hole → 3,083
EPT violations → `sparse_init` NULL deref. Fix: `zero_runs` resumes
at the staged end (`initrd_gpa + initrd_pages * 4096`) in
`vmm_smoke/src/boot/consumer.rs`. **D2**: `sreg_effective` applied
the door's raw `EFER` verbatim — `EFER.LMA` is hardware-derived, so
the guest's `wrmsr EFER=0x901` clobbered LMA on the already-ia32e
guest → entry bit9 de-glued → L0 guest-state rejection storm. Fix:
`(value & !EFER_LMA) | (vmread(VMCS_GUEST_EFER) & EFER_LMA)` plus
entry-bit re-sync from the landed field at both apply/configure
sites in `kernel/src/arch/x86_64/vmx.rs`, with the carrier now
forwarding guest EFER writes through `vcpu_sreg_write`. **Plus** the
`Pit2` 8254-ch2 counting model (`11_932` ticks/serviced-exit). The
lane CARRIES the unmerged w7-linux-guest-init commits (byte-identical
to feat tip `5eeae5059` on every file they touch).

Verdict: **REVISE** — `0c/1M/3m/0n` (0 critical / 1 major / 3 minor /
0 notes).

Every claim was independently re-derived from the production diff and
every census cell independently recounted — nothing in the lane doc,
the sidecar, TRACK-U, or the PR description was trusted. The
evidence leg was re-executed first-hand on this machine's
nested-VMX (`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 512 --release`): the bound reproduces
verbatim — VM-exit `reason=0xc` at `rip=0xffffffff8107d59d`,
`exits=349`, `guest_bytes=0`, `unsupported_msrs=0`, zero
`0x80000021` exits, zero guest-run EPT violations, no panic, clean
terminal-marker teardown. The `native_halt` naming was verified at
the byte level: `objdump` of the committed `bzImage` shows
`0xffffffff8107d59d: f4 hlt` inside the halt-thunk back-edge. The
live entry images prove the compose end-to-end: `efer=0x500` after
the guest's `wrmsr EFER=0x100`, then `efer=0xd01` after
`wrmsr EFER=0x901` — authored SCE/LME/NXE preserved, hardware LMA
OR-ed in, `entry_ctls=0x13fb` (bit9 set) at both. The zero_runs
resume math is exact (abutting half-open spans — no double-map, no
pad hole; the `map_range gpa=0x3309000` log line is the staged end
plus pad to `ram_size=0x3400000`). Both sync sites re-derive the
entry bit from the landed `VMCS_GUEST_EFER` field, not the stash.
The carried w7 legs are byte-identical to `5eeae5059`
(`vmxrun.rs` zero diff; `vmx.rs` only the w8 EFER arm + the two
sync-site calls), so the corr-w7-linux-guest-init overlap is a
hard same-hunk conflict, not a double-apply. The bound is real and
reproduces from the committed tip — but the serial log the lane's
commit message, sidecar, and three of its own pins name is not in
the tree, so a third of the lane's committed pin module is
un-runnable. The remaining findings are a Pit2 wrap-underflow on
small reload latches, an EFER compose that is field-sticky rather
than architecturally re-derived on admitted door inputs (with a
guaranteed merge fork against the corr lane's fix for the same
defect), and a pin-count bookkeeping miscount.

| id | class | file:line | summary — reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W8SIN-REV-1 | major | `kernel/tests/r01a-host/src/r_w8_sparse_init_null.rs:56` (`LOG` const) / `kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt` FIX SECTIONS | The evidence log the lane's pins, commit message, and sidecar name — `kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log` — is **not committed**: `git ls-files kernel/logs/w8-sparse-init-null/` is empty at `9346a6487` (only `kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt` landed). Three of the lane's nine committed pins (`leg_serial_chain_ordered`, `defect_classes_absent`, `init_marker_honestly_absent`) `read_anchor` the absent file and panic `[R01A-HARNESS-ENV] ... is not readable` — the lane's own pin module is un-runnable at the committed tip, and the sidecar's "kernel/logs/w8-sparse-init-null/: committed serial + runner sidecar" claim is false. The F-W7LGI-REV-1 class in miniature: artifact absent rather than fix code — the fix IS committed and the bound re-executes verbatim first-hand, so the defect is commit completeness + a false claim, not a fabricated bound. | Commit the evidence log (or the conventional verbatim-tail artifact) under `kernel/logs/w8-sparse-init-null/` so the lane's pins run; amend the sidecar claim. Expected-red pin `defect_n_w8sin_rev1_evidence_log_committed`. |
| F-W8SIN-REV-2 | minor | `vmm_smoke/src/boot/consumer.rs:369` (`Pit2::tick` else arm `self.reload - (PIT2_TICKS_PER_EXIT - self.count)`) | The single-wrap reload math underflows `u64` whenever `reload + count < PIT2_TICKS_PER_EXIT` — i.e. any guest-authored latch below ~11,932. A legal 8254 input (16-bit latch is arbitrary; e.g. `out 0x42` ×2 → latch `0x0800`) takes the else arm once `count` decays, computing `2048 - (11932 - 2048)` → release-build wrap to a huge count (subsequent `in 0x42` reads garbage) or a debug-build panic. Corner-reachable in committed carrier code; the observed guest always latches `0xFFFF`/`0x10000` so it never bites on this leg. | Wrap modulo the reload (`count = (count + k*reload - TICKS) % reload`, or a `while` loop), so arbitrary latches and multi-period ticks model correctly. Expected-red pin `defect_n_w8sin_rev2_pit2_tick_wraps_at_reload`. |
| F-W8SIN-REV-3 | minor | `kernel/src/arch/x86_64/vmx.rs:2137` (`sreg_effective` EFER arm `(value & !EFER_LMA) \| (vmread(VMCS_GUEST_EFER) & EFER_LMA)`) | The compose is field-sticky, not re-derived: it OR-s the *pre-write* field LMA instead of the architectural `LMA = LME && CR0.PG`. Diverges on admitted (unexercised) door inputs: (a) `configure_vmcs_guest_state` authoring a fresh long-mode image (EFER.LME=1, CR0.PG=1) on a VMCS whose field LMA is 0 lands `LMA=0` — entry bit9 then syncs clear and the authored ia32e image cannot enter, where the SVM twin honors the authored EFER verbatim and enters; (b) a full-image re-write to a non-ia32e profile after an ia32e run lands `EFER.LMA=1 && LME=0` — a reserved combination the L0 guest-state check rejects. The sibling `corr-w7-linux-guest-init` lane fixed the same defect at the same base by *re-deriving* (`vmread(VMCS_GUEST_CR0)`, `LME && PG → LMA`) — strictly more correct on this axis — but it *swallows* the door write entirely (carrier-local `efer = p1`, no `vcpu_sreg_write`), so guest-authored NXE/SCE never reach the VMCS — an axis where w8's forward is strictly more correct. First-hand merge check (`git merge --no-commit` corr tip `ae3e6c35b` × `9346a6487`): 215 conflicts — ~212 integrator-owned census literals PLUS `kernel/src/arch/x86_64/vmx.rs` (the EFER arm), `vmm_smoke/src/linux_leg.rs` (the carrier arms), and the w4 zero_runs pin files; `consumer.rs` merges clean. Not double-apply — the same hunks collide, so merge forces an arbitration the lane never documents. | Re-derive LMA from authored `LME &&` landed `CR0.PG` (the corr compose) while keeping w8's door forward — the union is strictly stronger on both axes; integrator takes vmx.rs/linux_leg.rs consciously, not by hunk accident. Expected-red pin `defect_n_w8sin_rev3_efer_lma_rederived_from_lme_and_pg`. |
| F-W8SIN-REV-4 | minor | `kernel/logs/solo-integration/w8-sparse-init-null.cmd.txt:41` + `TRACK-U-NATIVE-USERLAND.md:883` ("8 pins" / "8 tests") | Bookkeeping miscount: the committed pin module `r_w8_sparse_init_null.rs` carries **9** `#[test]` functions (`runner_shape_and_env_probe`, `leg_serial_chain_ordered`, `defect_classes_absent`, `init_marker_honestly_absent`, `vmx_efer_compose_fix_present`, `consumer_pad_coverage_fix_present`, `leg_pit2_wiring_present`, `lane_doc_names_defects_and_bound`, `evidence_and_bookkeeping`), not 8 — the same class as F-W7LGI-REV-5. | Amend the two cells to 9. Pinned fact in `rev_lane_pin_count_is_nine`. |

## Axis dispositions (verified, not findings)

1. **Bound reproduced first-hand, verbatim.** Re-run on this
   machine's nested-VMX at the committed tip: terminal marker
   observed, 0 misses; `rip=0xffffffff8107d59d` (`reason=0xc` HLT),
   `exits=349`, `guest_bytes=0`, `unsupported_msrs=0`, teardown via
   `SYS_PROCESS_EXIT`. The rip's `native_halt` naming is true at the
   byte level — `f4 hlt` at `0xffffffff8107d59d` in the committed
   bzImage's halt thunk (`jmp` back-edge into it, `jmp` out to
   `0xffffffff819ef850`). Deterministic across runs.
2. **Defect classes absent, honestly scoped.** In my first-hand log:
   zero `0x80000021`, zero panic/BUG/Oops. The only `EPT_VIOLATION`
   prints are the fixture's own door-authored `ds.base` probes on
   `vcpu_run[4]`/`post-kick` (gpas `0x6000`/`0xc000`) — before the
   `w4 plan` line; zero violations inside the guest-run window. The
   `/init` marker is honestly absent (guest_bytes=0 — silent
   pre-console park; the bound is a bound, not a pass-through).
   (The lane's own negative pins are un-runnable at tip — F-1.)
3. **zero_runs resume math — exact coverage.** `push(kernel_end_gpa,
   initrd_gpa)` then `push(initrd_gpa + initrd_pages*4096, ram_size)`:
   the second run starts exactly at the staged end (abutting
   half-open spans — disjoint, so no double-map) and covers the pad
   through `ram_size`, so no pad is left unmapped. The initrd's own
   staged span is mapped by `commit_window`; the whole
   `[0, ram_size)` e820 span is EPT-backed. Log corroborates:
   `map_range gpa=0x3309000` = staged end (`0x3200000 +
   265*4096`) → `0x3400000` = ram_size.
4. **EFER compose correct on the exercised path.** `wrmsr
   EFER=0x100` → landed `efer=0x500` (authored LME + hardware LMA
   after the CR0.PG arm); `wrmsr EFER=0x901` → landed `efer=0xd01`
   (SCE|LME|LMA|NXE) — guest-authored NXE/SCE preserved, LMA OR-ed
   from the field, `entry_ctls=0x13fb` (bit9 = `1<<9`) at both
   images. `sync_ia32e_entry_bit` re-derives bit9 from the *landed*
   `VMCS_GUEST_EFER` at the apply EFER arm AND at the configure tail
   (a third re-glue site exists at the controls tail — the claim of
   "both sites" refers to the two sreg writers). `emulate_cr0_write`
   remains the sole LMA mutator (`PG → LMA=1`, `!PG → LMA=0`).
5. **Carried w7 legs — byte-identical, no double-apply.**
   `git diff 5eeae5059 9346a6487`: `vmxrun.rs` zero lines (the
   qual[11:8] GPR decode, CR4 arm, mov-from-CR shadow serve, w7
   image print identical); `vmx.rs` only the w8 EFER arm + two
   sync-site lines (the carried CR4_SMXE/cr4_mask/emulate_cr4_write/
   sreg_shadow_field legs identical). Merge-base(corr, w8) =
   `96a39d3e5`. The corr overlap is a textual collision of the same
   hunks (F-3), not semantic double-application.
6. **Flap-skip absent — moot, bound honest.** w8 drops corr's
   `0x8000_0021` flap-skip, so an UNKNOWN flap would count as an
   exit; zero flaps were observed, so `exits=349` counts real
   serviced exits exactly. If flaps return the count inflates —
   honest under the disclosed evidence.
7. **`[vmm_smoke] w8 msr` per-exit census print** — serial noise on
   every MSR exit, disclosed; harmless.
8. **PIT2 model shape — honest otherwise.** Gate (0x61 bit0),
   lobyte/hibyte latch with `reload=0 → 0x10000`, read-back
   flip-flop, and `11_932` ticks/serviced-exit (≈10 ms × 1.19318 MHz)
   are all correct; `tick` runs per serviced exit so
   `pit_calibrate_tsc`'s poll sees hardware-true movement. The
   underflow is the only arithmetic defect (F-2).
9. **Census cells — recounted first-hand at `9346a6487`.**
   kernel/src: **247 files / 156,107 LoC / 628 lexical unsafe**
   (`unsafe fn|unsafe {|unsafe impl`), arch/ **17,805 / 328**,
   `vmx.rs` **2,353**, `vmxrun.rs` **451**, cap/ **16,660**,
   `space.rs` **14,788**, TRACK-U `| ` rows **517** — all exact
   against this head. The lane's +172 delta over base 155,935 is the
   carried w7 legs + the w8 arm; `expect_unsafe = 628` cells and the
   `["571;","574;","610;","613","628"]` disjunct carry it.
10. **Review-lane census drift is the expected +1.** My END row
    takes TRACK-U 517→518; prior lanes' `rows, 517` literals (incl.
    the lane's own `evidence_and_bookkeeping` count cell) drift red —
    integrator-owned per convention, not re-aimed on a review lane.
    The lane's `last_row`/`last_mod` asserts stay green through
    `successor_admits` once the review admits land in MODS/ROWS.
11. **Suite classification.** Host suite failures on the review
    head decompose as: 3 expected-red `defect_n_w8sin_rev*` pins
    (mine, until a corr lands them), the lane's 3 log-reading pins
    panicking on the absent evidence anchor (F-1), the lane's own
    `evidence_and_bookkeeping` census cell (+1 drift, expected), and
    the standing population of integrator-owned census/literal cells
    from prior lanes — verbatim counts in the sidecar; zero
    `r_rev_w8_sparse_init_null::rev_*` failures.
12. **Zero wire drift.** `check-abi-freeze.sh` PASS on this head;
    the VMCS const widenings are `pub(crate)`-internal; no §8
    amendment needed (door semantics unchanged — the compose is an
    implementation fix, the door contract already promised authored
    EFER honoring).
13. **Runner unchanged + payload provenance.** The lane ran
    `tools/run-w3-linux-guest-r2.sh` verbatim; the Alpine
    `bzImage`/`initramfs.cpio` pair is committed under
    `kernel/payloads/linux/` (my run consumed the same bytes via the
    `target/linux-guest/` staging the runner requires — locally
    symlinked, not committed).

## Gates (re-run first-hand on this head)

```
cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=$HOME/repos/w8sin-rev \
  cargo test --manifest-path $HOME/repos/w8sin-rev/kernel/tests/r01a-host/Cargo.toml --lib
  → FAILED. 7412 passed; 170 failed; 19 ignored — every failure
    classifies: 3 expected-red defect_n_w8sin_rev*, 4 lane-own
    r_w8_sparse_init_null pins (3 absent-anchor F-1 + 1 expected
    +1 TRACK-U drift), and the standing integrator-owned census/
    literal population; zero r_rev_w8_sparse_init_null::rev_*

cargo test --lib r_rev_w8_sparse_init_null
  → FAILED. 7 passed; 3 failed — all three the expected-red defect
    pins (defect_n_w8sin_rev1/2/3)

cargo test --lib r_w8_sparse_init_null   (lane's own module)
  → FAILED. 5 passed; 4 failed — 3 harness-env panics on the absent
    log anchor (F-1) + 1 expected +1 census drift

bash tools/check-abi-freeze.sh
  → PASS: all 30 manifest-touching transition(s) amendment-covered;
    frozen surface identical to committed manifest

cargo check -p veridian-kernel --target x86_64-unknown-none
  → Finished `dev` profile (545 preexisting warnings)

timeout bash tools/run-w3-linux-guest-r2.sh --linux-guest-carrier \
    --cpu host --smp 1 --memory 512 --release \
    --run-root /home/ubuntu/rev-evidence/w8sin --log <log>
  → terminal marker observed, misses=0
    [HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff8107d59d -> stop
    [vmm_smoke] w4 guest halt after exits=349
    [vmm_smoke] w4 run done: exits=349 guest_bytes=0 unsupported_msrs=0
    (0x80000021: 0 · guest-window EPT_VIOLATION: 0 · panic: 0)
    plus live compose proof: efer=0x500 → efer=0xd01, entry_ctls=0x13fb
```

## Corrective addendum — `corr/w8-sparse-init-null`

Per-finding closure on this corrective head (`corr/w8-sparse-init-null`
carries `rev/w8-sparse-init-null` merged on top of
`wave1/integration` — the corr-w7-linux-guest-init carrier legs
fused in by union arbitration at the exact vmx.rs/linux_leg.rs
fix hunks, both sides' features kept; census figures in the
original findings are the rev head's — the corr re-derives at the
merged head: kernel/src **156,440**, `arch/` **17,825**, TRACK-U
`| ` rows **525**):

| Finding | Closure |
|---|---|
| F-W8SIN-REV-1 (M) | **Closed — the evidence log is committed.** `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host --smp 1 --memory 512 --release` re-run verbatim at the merged tip; `kernel/logs/w8-sparse-init-null/carrier-release.host-smp1-m512.log` committed under a `.gitignore` lane block (`.log` whitelisted, esp/ovmf/disks/target run-root dirs stay ignored). The overclaiming sidecar text was rewritten — the impl-side "committed serial" claim now names this corr leg as the committer. The unioned bound is honest and strictly later than the lane's silent `native_halt` park: the unioned carrier legs bring the guest console live (`[guest]` bytes from the banner through earlycon), the guest clears e820/zonelists/SLUB/PTI bring-up, and dies at `detected buffer overflow in memset` → `fortify_panic` → `Attempted to kill the idle task` — the named sparse_init NULL-deref class never fires (zero `sparse_init+`, zero `w4 ept violation`, zero `0x80000021`; `efer=0xd01`/`entry_ctls=0x13fb` entry image intact). The bound pins re-aimed in place at equal-or-greater strength. |
| F-W8SIN-REV-2 (m) | **Closed — `Pit2::tick` wraps modulo the reload period.** `vmm_smoke/src/boot/consumer.rs`: the `reload - (TICKS - count)` arm is gone; the armed-gated branch now `while ticks >= count { ticks -= count; count = reload }` then `count -= ticks` — latches smaller than a whole exit's debit (or debits spanning several periods) wrap instead of u64-underflowing. The forbidden subtraction form is pinned absent. |
| F-W8SIN-REV-3 (m) | **Closed — the EFER compose is the union.** `sreg_effective`'s EFER arm forwards the authored door word AND re-derives LMA architecturally from authored LME && landed CR0.PG: `let cr0 = unsafe { vmread(VMCS_GUEST_CR0).unwrap_or(0) }; let lma = if value & EFER_LME != 0 && cr0 & CR0_PG != 0 { EFER_LMA } else { 0 }; (value & !EFER_LMA) \| lma` — strictly stronger than either parent (the door's authored bits land AND the architectural bit is derived, covering the non-ia32e re-write case the field-sticky form missed). Both landed-field sync sites kept: apply arm `let landed = unsafe { vmread(VMCS_GUEST_EFER) }?; sync_ia32e_entry_bit(landed)?;`, configure tail `sync_ia32e_entry_bit(unsafe { vmread(VMCS_GUEST_EFER) }?)?;`. The sibling's carrier legs unioned at the same hunks: EFER MSR door-forward kept with the `efer = p1` shadow (their swallow classified against w8's forward — forward wins by the review's own verdict), the rolling-byte `0x42` read arm folded into `Pit2::read` (strictly stronger model), `SERIAL_PORT + 7` scratch arm kept theirs-first. |
| F-W8SIN-REV-4 (m) | **Closed — bookkeeping says 9.** Sidecar `(new, 8 pins)` → `(new, 9 pins)` and the overclaim rewritten to name F-W8SIN-REV-1 + this corr leg; TRACK-U impl row `8 tests)` → `9 tests)`; impl/rev Evidence cells carry `correction landed via corr-w8-sparse-init-null`. |

All three expected-red `defect_n_w8sin_rev*` pins flip green with
ZERO edits to `r_rev_w8_sparse_init_null.rs` — the fixes land in the
tree. Its `rows == 518` census literal drifts to 525 at this head
(integrator-owned expected-red — the lane's zero-edit constraint
barred re-aiming the file; classified in the corr sidecar).

Corr conventions: pins at
`kernel/tests/r01a-host/src/r_corr_w8_sparse_init_null.rs` (8 tests —
committed-anchor + unioned-bound needles, wrap-arm shape + forbidden
form absence, union compose + both landed syncs + leg forward/shadow +
0x42-fold arbitration, nine-test census, defect-green re-derivations,
review-addendum, TRACK-U 525/END-row, lib.rs admits, R0_14 live
recounts, sidecar/lane-doc needles); `pub mod
r_corr_w8_sparse_init_null;` at lib.rs END; sorted MODS/ROWS inserts;
TRACK-U END row `| corr-w8-sparse-init-null |` (census 524→525) +
impl/rev Evidence cells amended; corr lane doc at
`docs/tracku/CORR_W8_SPARSE_INIT_NULL.md`; sidecar at
`kernel/logs/solo-integration/corr-w8-sparse-init-null.cmd.txt`
(verbatim gate tails). Verdict: **CLOSED** — all four findings fixed
at the merged head; gates green where the lane's own cells are read.
