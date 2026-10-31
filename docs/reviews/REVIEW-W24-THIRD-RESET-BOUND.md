# REVIEW: w24-third-reset-bound -- hostile independent re-derivation

Lane `rev-w24-third-reset-bound` (branch
`rev/w24-third-reset-bound`). Subject: `w24-third-reset-bound`
merged on `wave1/integration` at `208610375` (impl tip `b72c5bd58`
-- feature `74377cbfe` + committed-attribution `b72c5bd58`; merge
parents `f6e609bcf` + `b72c5bd58`; impl's own base `b738f8dc5`).
Doc `docs/tracku/W24_THIRD_RESET_BOUND.md`; canonical carrier
`kernel/logs/w24-third-reset-bound/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w24-third-reset-bound.cmd.txt`;
impl pin `kernel/tests/r01a-host/src/r_w24_third_reset_bound.rs`.

Basis: independent re-derivation from the committed carrier bytes
(1,089,452 lines, 72,158,531 bytes, sha256
`b81135bb49a740842431a455135fd16c7d31a27556075c2fba0906f77a3e503a`),
the merged `vmm_smoke/src/linux_leg.rs` +
`vmm_smoke/src/boot/uart16550.rs` sources, the
`shared/src/syscall_abi.rs` exit-kind table, and the lane delta at
the impl's own base `b738f8dc5..b72c5bd58` -- never the lane doc's
own narration. NOTE: the committed `.cmd.txt` does NOT attest this
log (see F-W24TR-REV-1) -- the byte-exactness claim sibling reviews
lean on is unavailable; this review re-derives from the log's
interior coherence plus the source-visible machinery instead.

## VERDICT: SOUND -- 0 critical / 0 major / 2 minor / 3 notes

Every load-bearing claim re-derives SOUND from committed bytes and
merged sources: the verbatim three-reset chain is present and
ordered (`req cf9 v=14 @exits=54099` -> `commit n=1` -> `req kbd
v=254 @exits=102834` -> `commit n=2` -> wedge dump -> `w19 dlvry
v=0xd -> triple` -> `req triple @exits=150347` -> `SYS_VM_RESET
gen=3` -> `commit n=3` -> `w19 bound: triple past reset door` ->
`w4 run done: exits=197859` -> `w17r done: reqs=3 kbd=1 cf9=1
triple=1 commit=3`); the input-FIFO reorder is mechanism-honest
(effective feed order w13 -> w15 -> w20 -> w21 door -> w17r -> w14
enforced by pointwise consumed-script gates at BOTH dispatch sites
-- the unbounded `dd`/`conv=sync,fsync`/`sync` blk pipeline rides
the tail, gated on the reboot script being fully staged); the
bounce detector only fires on real delivery faults per its
committed semantics (post-commit gate, identical-(rip,vec) streak,
CPL0 + rip<0x100000, arm body replicating the literal
`W19Dlvry::Triple` arm verbatim) and is unexercised on the run it
closed (zero `w24 dlvry`/`w24 dexc`/`w24 park:` prints -- the
composed triple arrived via the cascade's own `v=0xd` verdict, not
the belt). Five findings: two minor -- the committed carrier
`.cmd.txt` attests a DIFFERENT run (recorded sha `eb1983c3...` +
`/tmp/w24-run2` fingerprint vs the committed log's `b81135bb...`
and the sidecar's `/tmp/w24-run5`), so the canonical run carries no
committed invocation record (F-1); and the streak's progress-reset
exit set is incomplete (guest instruction-boundary exits CPUID /
EPT_VIOLATION / NPF / NPF13 / INVALID_INSTRUCTION / DEBUG do not
clear the streak; the comment's "pio/mmio/msr" cites an MMIO exit
kind the ABI does not carry) -- a latent wrong-promote path,
bounded by the post-commit/CPL0/rip<1MiB guards and unexercised in
evidence (F-2). Three notes -- `w24 door fed gen=` prints the
clamped `w21_phase`, so gen-3's (vacuous, empty-script) feed prints
`gen=2` and the doc's census names three of the log's four prints
(F-3); the doc's paired attribution carries the stale dirty-tree
head count 572 vs the committed-state 570, naming 8 of +10 (F-4);
the deeper bound's starvation census (583 bytes / pid58 st=0x102 /
exits 53480/53477) is unverifiable -- honest "surfaced while
re-running" framing, but no committed evidence (F-5).

## Per-claim re-derivation

### (1) THE THREE-RESET CHAIN -- VERIFIED verbatim + ordered

Committed carrier, byte-exact sha256
`b81135bb49a740842431a455135fd16c7d31a27556075c2fba0906f77a3e503a`,
1,089,452 lines. The verbatim chain, in order (line:exits):

```
307140   w17r reset req cf9 v=14 @exits=54099
307148   [VM] SYS_VM_RESET gen=1 total=1 ...
307149   w17r reset commit n=1 @exits=54100 gen=1
572595   w17r reset req kbd v=254 @exits=102834
572603   [VM] SYS_VM_RESET gen=2 total=1 ...
572604   w17r reset commit n=2 @exits=102835 gen=2
831068   w19 wedge: rip=0xffffffff812d0590 cr0=0x80050033
         cr3=0x48d0000 cs=0x10@0x0+0xffffffff
831069   w19 wedge: rip-walk=ok gpa=0x12d0590 insn=0xcc0xb8...
831070   w19 wedge: idt=0x0+0x0 eff=0x0 gate8=0x80:np:blim
         chain=0x8000000004766067,0x4767067,0x0,
         gate14=0xe0:np:blim chain=...
831071   w19 dlvry v=0xd -> triple
831072   w17r reset req triple @exits=150347
831074   [VM] SYS_VM_RESET gen=3 total=2 ...
831075   w17r reset commit n=3 @exits=150347 gen=3
1089406  w19 dlvry v=0xd -> triple            (gen-3 teardown)
1089407  w19 bound: triple past reset door   (reqs exhausted)
1089408  w4 run done: exits=197859 guest_bytes=43451 ...
1089436  w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3
         defer=2 refused=0 gen=3 pending=0 script=90/90
```

Cross-checks that close the census claim: each `SYS_VM_RESET
gen=N` sits strictly between its `req` and `commit` lines; the
`commit` exits counters match the req lines' @exits (54100,
102835, 150347); `w17r done` inside the verbatim block prints
`reqs=3 commit=3 gen=3` with `refused=0` and `script=90/90` (the
full 90-byte W17 script landed on the wire in the last generation
too). The gen-3 teardown composes the named bound: a second
`w19 dlvry v=0xd -> triple` at 1089406 lands on `w19 bound: triple
past reset door` exactly once -- the fourth triple candidate is
refused by the door budget, matching `commit=3`/`W17R_MAX_RESETS
= 3`.

Editing-canary sweeps: every `@exits=` line in the log is
monotone non-decreasing except ONE (line 1089425, `@exit=155514`
inside the `w15 done` frozen census snapshot -- a ledger quoting
the exit counter at userspace-entry time, not the loop ordinal);
352 exit-tagged lines, 1 explained violation. The guest's own
`reboot: Restarting system` lines (829606, 1087944) bracket the
teardown verdicts; the `w19 wedge` dumps at 831068-831070 precede
the verdict they feed (`idt=0x0+0x0` torn table, `np:blim` gates
8 and 14 -- the cascade's triple inputs verbatim in the log
before the verdict line). A pasted log would have to manufacture
all of this consistently; the simplest explanation is the run
happened.

### (2) THE BOUNCE DETECTOR -- VERIFIED mechanism-honest; one
###     latent gap (F-2)

Hostile question: could the belt promote a legitimate exception to
triple wrongly? The committed semantics at
`vmm_smoke/src/linux_leg.rs`:

- Streak bookkeeping (:13533-13540): only under `w17r_commit !=
  0` (post-commit only -- a fresh generation's own refault storm
  can never accumulate); identical `(w24_arm_rip, vec8)` to the
  previous exception exit -> `w24_dlv_streak += 1`; ANY differing
  exception -> `w24_dlv_streak = 0` + re-baseline.
- Progress reset (:10923-10929): `matches!(exit,
  VCPU_RUN_EXIT_IO | VCPU_RUN_EXIT_MSR | VCPU_RUN_EXIT_UNKNOWN)`
  clears the streak -- a guest-instruction exit between refaults
  proves the staged inject landed.
- Promotion arm (:13694-13748): `W19Dlvry::Inject(_) |
  W19Dlvry::BoundDf` guarded `w24_dlv_streak >=
  W24_DLVRY_BOUNCE_BOUND (8) && w24_arm_rip < 0x10_0000 && CPL0`
  (CS_AR bits 6:5 == 0 via `vcpu_sreg_read`). Body replicates the
  literal `W19Dlvry::Triple` arm (:13753) verbatim: `w19_esc_dumped`
  census + `w19_esc_lines < 16` `w24 dlvry: stale-delivery` print +
  `w17r_commit < W17R_MAX_RESETS` -> `w17r_reqs += 1;
  w17r_triple += 1; w17r_pending = true;` + req-log `<8` print +
  `continue`; else `w19 bound: triple past reset door` + break.
  Guard-first in match order, ahead of `Inject(vv)` and `Triple`.
- Commit-block reset (:9530-9532): the streak re-zeros with the
  device/script resets -- per-boot evidence, no carry-over.

Wrong-promote analysis (the hostile check): a promotion requires 9
consecutive identical (rip,vec) exception exits with zero
counted-progress exits between, post-commit, at CPL0, below 1MiB.
The reset set covers pio/msr/unknown -- but NOT the
instruction-boundary exits CPUID (5), EPT_VIOLATION (7), NPF (8),
NESTED_PAGING_FAILURE (13), INVALID_INSTRUCTION (10), DEBUG (14).
A delivered-then-refault loop whose only in-between progress is an
unmonitored kind (e.g. an MMIO touch surfacing as EPT_VIOLATION --
the comment at :10917 claims "pio/mmio/msr" but the ABI carries no
MMIO kind; mmio progress arrives as EPT/NPF) would keep the streak
alive and promote wrongly. This is latent, not observed: the belt
never fired on the canonical run (zero `w24 dlvry` prints), and
the guards confine the exposure to the post-commit <1MiB regime
(flat-32 re-authored entry keeps fresh boots >=0x100000; <1MiB
post-commit is teardown code). Still a real gap in lane-new
machinery -- F-W24TR-REV-2.

Was the promotion used to manufacture the verdict? No -- the
gen-3 triple arrived through the cascade's own `v=0xd -> triple`
verdict (831071), which the belt only *would have* promoted had
the streak proven out; the promotion arm contributes zero prints
on this run. The claim "the belt stayed unexercised" is verbatim
true.

### (3) THE FIFO REORDER -- VERIFIED mechanism-honest

Hostile question: are the probes actually staged before the blk
stall, or did the lane just shape the evidence? The committed feed
gates at the main dispatch site (:10256-10355) and the park site
(:1286-1400) enforce the same effective order, pointwise:

```
w13  : ungated beyond the paced-arm precondition
w15  : w13_script_off == W13_SCRIPT.len()
w20  : w15_script_off == W15_SCRIPT.len()
w21  : w20_script_off == W20_SCRIPT.len()   (door probe)
w17r : w20 done && w21_script_off == w21_script.len()
w14  : w17r_script_off == W17_SCRIPT.len()  (TAIL -- moved last)
```

w14 is the only pipeline carrying unbounded blk work
(`dd if=/dev/vda ... | od`, `dd of=/dev/vda ... conv=sync,fsync`,
`sync` -- W14_SCRIPT :9153); the reorder pins it behind the
reboot driver's full staging, so its guest-side bio-wait can never
starve the door/reboot bytes again. The park site carries the
identical chain (`*p.w14_script_off < p.w14_script.len() &&
*p.w17_script_off == p.w17_script.len()` etc.) -- the reorder
holds during parked drains too, not just the main loop. This is
mechanism, not evidence-shaping: the gates are state predicates on
script offsets, evaluated every feed step, and the log's own
census corroborates (see below).

Corollary honesty: the door/s17 markers land in FIFO order on the
committed run -- `w24 door fed gen=0 @exits=12169` before `w24
s17 fed gen=0 @exits=14420`, `gen=1` door @61040 before s17
@63297 -- the door script reaching the wire before the reboot
script in each generation, exactly what the gate chain enforces.

### (4) THE DEEPER BOUND (starvation) -- mechanism plausible,
###     evidence unverifiable (F-5)

The doc's section 3 numbers -- `rx_in=583` drained, pid58 `dd` in
`st=0x102` bio-wait, exits 53480/53477 across two identical runs
-- come from pre-fix re-runs that were never committed. The lane
dir carries only the canonical cmd.txt + log pair (2 entries);
nothing under `kernel/logs/` evidences the starved runs. The
doc's framing ("surfaced while re-running the carrier for this
lane's fix") is honest -- it does not attribute the numbers to
the committed log -- but a hostile re-derivation cannot verify
them from the tree. Mechanism-plausible (the reorder's necessity
is independently motivated by w14's unbounded `dd`/`sync`), so
this grades as evidence hygiene, not misreporting.

### (5) FORENSIC INSTRUMENTS -- VERIFIED at source; one census
###     label defect (F-3)

Committed at merged source: `w24_dexc_probe` (:2417, gated
`w17r_commit != 0 && w24_dlv_streak == 1 && w24_dexc_n <
W24_DEXC_BUDGET (12) && w24_arm_rip < 0x10_0000` -- first
confirmed bounce per storm site, bounded); `w24 door fed` /
`w24 s17 fed` markers (:10324-10339); `w24 park: ier=` dump inside
the `w15 park bound` arm (:13259); the `Uart16550` accessor.

The label defect: `w24 door fed gen=` prints `w21_phase` -- the
CLAMPED door-script index (`w21_phase.min(W21_DOOR_SCRIPTS.len()-1)`),
not the boot generation. `W21_DOOR_SCRIPTS` = `[cf9, kbd, b""]` --
phase 2 is empty by design, so gen-3's door feed is vacuous
(zero bytes to stage -> `w21_script_off == len` trivially true)
AND mislabeled: the log's fourth `w24 door fed` line reads
`gen=2 @exits=150348` -- printed one exit after `SYS_VM_RESET
gen=3`/`commit n=3`, i.e. ON generation 3. The sibling marker
`w24 s17 fed gen=` prints `w17r_commit` (true generation) -- the
two markers disagree on the same boot. The doc's per-gen census
(3 door-fed lines for gens 0-2, gen-3 entry silent) names three
of the log's four prints. F-W24TR-REV-3.

### (6) BOOKKEEPING + SCOPE -- VERIFIED; two attribution breaks
###     (F-1, F-4)

Impl delta `b738f8dc5..b72c5bd58` = 11 files exactly:
`.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
`docs/tracku/W24_THIRD_RESET_BOUND.md`, `init/src/loader.rs`
(the `limit: 4015` re-aim alone), `kernel/logs/
solo-integration/w24-third-reset-bound.cmd.txt`, the carrier
`cmd.txt` + `log`, `lib.rs`, `r_w24_third_reset_bound.rs`,
`vmm_smoke/src/boot/uart16550.rs`, `vmm_smoke/src/linux_leg.rs`.
Zero `kernel/src`/`shared`/`libveridian`/`tools` bytes; impl tip
`b72c5bd58` is ancestry of the merge tip `208610375`.

The attestation break: `carrier-release.host-smp1-m768.cmd.txt`
records `iter1_log_sha256=eb1983c3...` (not the committed log's
`b81135bb...`) and `command=qemu ... fat:rw:/tmp/w24-run2/esp` +
`/tmp/w24-run2/ovmf/...` -- while the sidecar's RUNNER claims
`--run-root /tmp/w24-run5`. The committed cmd.txt is a leftover
from run2 committed beside run5's log. Every sibling lane's pair
matches byte-exact (w13-guest-oom, corr-w19-reset-trampoline,
w23-second-pass, w14-virtio-blk-e2e all verified MATCH). The
canonical run therefore carries NO committed attestation -- the
review instead leans on interior coherence (monotone exits, wedge
dumps preceding their verdicts, restart lines bracketing
teardowns, census fields cross-checking) which holds throughout.
F-W24TR-REV-1.

The stale attribution: the doc reads "base suite on a clean
`b738f8dc5` worktree: 562 failures; head: 572" while the
committed sidecar's committed-state pairing is 562->570 and names
8 of +10 -- the `b72c5bd58` attribution commit updated the
bullet list but left the head figure at the dirty-tree measure.
F-W24TR-REV-4.

## Findings

- **F-W24TR-REV-1 (m)** -- the committed carrier
  `carrier-release.host-smp1-m768.cmd.txt` attests a DIFFERENT
  run: `iter1_log_sha256=eb1983c3515efa...` does not equal the
  committed log's `b81135bb49a740...`, and its `command=` line
  fingerprints `--run-root /tmp/w24-run2` (esp dir + OVMF_VARS
  path) while the lane sidecar's RUNNER claims
  `--run-root /tmp/w24-run5`. Every sibling lane's cmd.txt/log
  pair matches byte-exact, so this is a lane-local bookkeeping
  break: the canonical run carries no committed invocation
  record. Not fabrication -- the log's interior coherence is
  intact -- but the byte-exact attestation the convention
  assumes does not exist for this carrier. FIXED: a committed
  cmd.txt whose recorded sha matches the committed log AND whose
  command fingerprints the run-root the sidecar names (or a
  corrected sidecar naming the attested root).
- **F-W24TR-REV-2 (m)** -- the stale-(rip,vec) streak's progress
  reset enumerates only `VCPU_RUN_EXIT_IO | MSR | UNKNOWN`; the
  guest instruction-boundary exits CPUID, EPT_VIOLATION, NPF,
  NESTED_PAGING_FAILURE, INVALID_INSTRUCTION, and DEBUG do NOT
  clear `w24_dlv_streak`, and the comment's "pio/mmio/msr" cites
  an MMIO kind the ABI does not carry (MMIO progress arrives as
  an EPT/NPF exit). Latent wrong-promote: a
  delivered-then-refault loop whose only progress exits are
  unmonitored kinds promotes to triple. Bounded by post-commit +
  CPL0 + rip<1MiB and unexercised in evidence. FIXED: the reset
  arm enumerates every instruction-boundary exit kind (or a
  named census proves the gap cannot promote).
- **F-W24TR-REV-3 (n)** -- `w24 door fed gen=` prints the clamped
  `w21_phase`, not the boot generation: gen-3's feed prints
  `gen=2` (`@exits=150348`, one exit after `SYS_VM_RESET gen=3`),
  the marker is vacuous on phase 2 (`W21_DOOR_SCRIPTS[2] = b""`),
  and the doc's per-gen census names three of the log's four
  prints. FIXED: print the true generation (`w17r_commit`, as the
  sibling `w24 s17 fed` marker already does) or document all
  four.
- **F-W24TR-REV-4 (n)** -- the lane doc's paired attribution is
  stale: "562 failures; head: 572" is the dirty-tree figure; the
  committed-state pairing per the sidecar is 562->570 and the
  doc names 8 of +10. FIXED: the stale head count corrected or
  removed.
- **F-W24TR-REV-5 (n)** -- the deeper bound's starvation census
  (583 bytes, pid58 st=0x102, exits 53480/53477) is unverifiable
  from committed bytes -- honest framing, no committed evidence.
  FIXED: a committed artifact evidencing the starved runs, or
  the doc explicitly marks the census as not-committed
  observation.

## Checked and waived

- **The belt never fired, so its correctness is
  source-analytical.** Zero `w24 dlvry`/`w24 dexc` prints on the
  committed run; the gen-3 triple arrived via the cascade's own
  `v=0xd` verdict. The promotion semantics were audited at
  source (arm parity, guards, bookkeeping) and the exit-kind gap
  is pinned as F-2. Waived as unexercised-beyond-source.
- **The `w17r pending` commit path is single-latch** -- the
  commit arm services `w17r_pending` at loop top before the next
  exit dispatch, so the promotion's `continue` cannot
  double-latch. Verified at source.
- **`w19 dlvry v=0xd -> triple` prints twice** (831071 gen-2
  teardown -> req triple; 1089406 gen-3 teardown -> bound).
  Consistent with `reqs=3`/`commit=3` + door-exhausted bound --
  the fourth candidate verdict refused by budget. Waived.
- **cmd.txt `timestamp_start == timestamp_end`** -- the runner
  writes both post-iteration; normal for this script family
  (verified `tools/run-w3-linux-guest-r2.sh` writes the block
  after the iteration completes). Waived.
- **CRLF carrier + zero ESC bytes** -- consistent with siblings
  (only w21's carrier carries 5 ESC); native format. Waived.
- **`defer=2` in `w17r done`** -- the two non-commit generations'
  req paths; consistent with the census. Waived.

## Defect pins

`defect_m_w24tr_rev1_carrier_cmd_attests_wrong_run`,
`defect_m_w24tr_rev2_streak_reset_set_incomplete`,
`defect_n_w24tr_rev3_door_fed_gen_label`,
`defect_n_w24tr_rev4_attribution_stale`,
`defect_n_w24tr_rev5_starvation_evidence_uncommitted` -- assert
the FIXED state of each finding (expected-red until a corr lane
heals them; corr leaves this pin file byte-identical).

## This lane's pins

`kernel/tests/r01a-host/src/r_rev_w24_third_reset_bound.rs` --
green re-derivation pins (carrier sha/lines recompute, ordered
three-reset chain + census cross-checks, reorder gate chain at
both sites, streak machinery + arm parity, forensic instruments,
belt-unexercised census, impl delta = 11 files + zero production
bytes + rev-lane purity, docs/sidecar records, rev bookkeeping +
US-ASCII) + the five defect_* pins above. Evidence:
`kernel/logs/rev-w24-third-reset-bound/` (`evidence-slices.log`,
`source-audit.log`, `suite-failed-diff.txt`); sidecar
`kernel/logs/solo-integration/rev-w24-third-reset-bound.cmd.txt`;
TRACK-U row `| w24-third-reset-bound-rev |`.

## Corrective addendum (corr-w24-third-reset-bound)

| id | status | closure |
| --- | --- | --- |
| F-W24TR-REV-1 | CLOSED | the committed carrier `carrier-release.host-smp1-m768.cmd.txt` is regenerated honestly (the w13-oom precedent): its `iter1_log_sha256=` now equals the committed log's live sha256 `b81135bb...`, its `command=` fingerprints `/tmp/w24-run5/esp` + `/tmp/w24-run5/ovmf` -- the run-root the lane sidecar's RUNNER names -- and every wall-clock field the live session never recorded is declared `-- bound:` instead of fabricated. The canonical run carries a committed invocation record that pairs with the artifact it sits beside. |
| F-W24TR-REV-2 | CLOSED | the streak's progress-reset arm at `vmm_smoke/src/linux_leg.rs` now enumerates every instruction-boundary exit kind the ABI carries -- `VCPU_RUN_EXIT_IO`, `MSR`, `UNKNOWN`, `CPUID`, `EPT_VIOLATION`, `NPF`, `NESTED_PAGING_FAILURE`, `INVALID_INSTRUCTION`, `DEBUG` (nine kinds, the pinned three-kind prefix preserved verbatim) -- so an MMIO/CPUID/debug-class progress exit between identical refaults clears the streak and the latent wrong-promote path is closed; the comment's "pio/mmio/msr" is corrected to name the real set (the ABI carries no MMIO kind -- MMIO progress surfaces as EPT/NPF). EXCEPTION refaults, SHUTDOWN teardowns, HALT/PAUSE parks, EXTERNAL_INTERRUPT deliveries and KICK/TIMER wakeups stay non-progress by design. |
| F-W24TR-REV-3 | CLOSED | `w24 door fed gen=` now prints `w17r_commit` -- the boot generation the `w24 s17 fed` sibling marker already prints -- so gen-3's vacuous phase-2 feed (`W21_DOOR_SCRIPTS[2] = b""`) labels itself `gen=3` instead of the clamped script index `gen=2`; the two markers now agree on the same boot. |
| F-W24TR-REV-4 | CLOSED | the lane doc's paired attribution now reads the committed-state figure `562 failures; head: 570` (the stale dirty-tree `head: 572` is corrected and its provenance named). |
| F-W24TR-REV-5 | CLOSED | the lane doc's section-3 starvation census is explicitly marked a not-committed observation -- the numbers come from the pre-fix re-runs and no committed log under `kernel/logs/w24-third-reset-bound/` carries them. |

Defect pins: `defect_m_w24tr_rev1_carrier_cmd_attests_wrong_run`,
`defect_m_w24tr_rev2_streak_reset_set_incomplete`,
`defect_n_w24tr_rev3_door_fed_gen_label`,
`defect_n_w24tr_rev4_attribution_stale` and
`defect_n_w24tr_rev5_starvation_evidence_uncommitted` flip green
on the real fixes above. The review pin file and this doc's
findings sections are byte-identical -- this addendum is
append-only.
