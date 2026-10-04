# CORR-W21 CF9-RESET -- corrective leg

Lane `corr-w21-cf9-reset` (corr/w21-cf9-reset off
origin/wave1/integration @949063eeb, the tip carrying the
review's merge) closing all five findings of the hostile
review `rev-w21-cf9-reset`
(`docs/reviews/REVIEW-W21-CF9-RESET.md`, verdict REVISE --
0c/0M/1m/4n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w21_cf9_reset.rs`) and
zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pins flip green via real
fixes. Four closures are doc/record-side: the impl lane doc
(`docs/tracku/W21_CF9_RESET.md`) and the impl sidecar
(`kernel/logs/solo-integration/w21-cf9-reset.cmd.txt`).
F-W21CF9-REV-2 is a real diagnostic-budget re-arm in the
reset-commit arm (`vmm_smoke/src/linux_leg.rs`, the lane's
declared test domain -- the review explicitly sanctions it:
"`tr_tbl` re-armed alongside `tr_irq`"). Zero
`kernel/src`/`shared`/`init`/`tools` bytes.

No corrective carrier re-run is owed: every finding is a
record/narration slip or a bounded diagnostic budget -- the
committed canonical carrier
(`kernel/logs/w21-cf9-reset/carrier-release.host-smp1-m768.log`)
stays the runtime evidence under the frozen pins. Each fix's
obligation is re-derived host-side by
`r_corr_w21_cf9_reset.rs` -- the carrier identity is
recomputed live, the run-tree delta and the unexercised
dump are re-censused off the committed log, the commit
cites are re-grepped verbatim, and the re-arm is re-read
off the leg source, not paraphrased.

## Finding -> fix map

**F-W21CF9-REV-1 (m) -- both recording surfaces now pair
the committed bytes.** The lane doc's canonical-log line
and the impl sidecar's CARRIER line recorded sha256
`1ad080fd...` / 324,868 lines -- the serial payload minus
the file's last line. QEMU's own stderr
`qemu-system-x86_64: terminating on signal 15 from pid
545081 ()` landed on the same redirected fd after the
teardown tail (`head -n 324868` of the committed file
re-derives `1ad080fd...` exactly). Both surfaces now record
the committed bytes -- sha256
`bdf524daa7d3325e8460a2ea0c3ad0d84401904ca84e9cdd0721cb764d218c99`
at 324,869 lines -- and name the exclusion explicitly; the
sidecar carries a `# CORRECTED by corr-w21-cf9-reset`
header on the w21-arp-resolve precedent. Re-derived live in
`corr_rev1_carrier_identity_repaired` (sha256sum + wc -l
recomputed off the committed file and asserted on both
surfaces; the last line re-derived as the QEMU stderr
byte).

**F-W21CF9-REV-2 (n) -- the `tr_tbl` print budget is
re-armed at commit.** The bound is real: `c.tr_tbl < 12`
inside `w14_poll` caps the per-device `w14 tbl` MSI-X-table
print family, and cumulative-across-generations means a
longer run could starve a later boot's table evidence. The
commit arm already re-arms every per-generation diagnostic
budget (`w10_inject_log`, `w17_ipi_gate`,
`w14_{blk,net,rng}.tr_irq`); `tr_tbl` was the one missing.
Fix in `vmm_smoke/src/linux_leg.rs`:
`w14_blk.tr_tbl = 0;` / `w14_net.tr_tbl = 0;` /
`w14_rng.tr_tbl = 0;` re-arm alongside `tr_irq`.
`w14_con` polls no MSI-X table (cfg_rd/cfg_wr only) and
carries no budget to re-arm. Re-derived in
`corr_rev2_tbl_budget_rearmed` (the cap re-read, the three
re-arms asserted inside the commit-arm window and ordered
after the `tr_irq` re-arms, `w14_con` asserted to carry no
table budget).

**F-W21CF9-REV-3 (n) -- the run-tree census delta is
named.** The lane doc's new evidence-hygiene disclosures
name it verbatim: the carrier ran on the `f474f9020`
branch-point lineage (disclosed in the impl sidecar), which
predates `7a96e1ac1` (w23-irq-storm). The merged leg prints
`w23 done:`/`w23 rte:`/`w23 pic:` unconditionally at
teardown; the committed log carries zero `w23` bytes -- its
teardown jumps `w16intx done` (324837) straight to
`w15 sys done` (324838) -- and its `vec30=66` plus 34
guest `No irq handler for 0.48` lines are the pre-fix
masked-RTE fabrication storm on all three generations,
to be read as run-tree drift rather than a merged-leg
regression. Re-derived in
`corr_rev3_run_tree_census_named` (the unconditional print
sites re-read off the leg; the carrier re-censused: zero
`w23` hits, `vec30=66` + 34x `0.48` verified; the doc
asserted to name `w23-irq-storm`).

**F-W21CF9-REV-4 (n) -- the unexercised dump is named.**
`w21_vecirq_dump` -- the ~390-line late-park diagnostic
block (the `w21 bars`/`vecirq`/`rngtbl`/`pdevres`/`msixva`
print families) -- is reachable only from the post-commit
halt-wake arm (`w15_halt_probe_pending &&
exits - w17r_gen_exits >= 12_000`, one call site) and
produced zero bytes in the committed run: 0 hits for all
five families. The doc's disclosures now name it
unexercised-in-run machinery riding the diff diegetic-only
-- the bound chosen over a carrier re-run because firing it
requires a post-reset generation to park >=12,000 exits,
which the healthy run never did and a staged stall would
only fake. Re-derived in
`corr_rev4_vecirq_dump_named_unexercised` (the singleton
call site re-read, all five families re-censused to zero
hits, the doc asserted to name `vecirq` + `unexercised`).

**F-W21CF9-REV-5 (n) -- the commit cites are verbatim.**
The doc's two cites elided the printed `@exits=` field. The
real lines on the carrier are `w17r reset commit n=1
@exits=19851 gen=1` (118799) and `w17r reset commit n=2
@exits=37165 gen=2` (210915); both cites now carry the
verbatim bytes and no elided `commit n=1 gen=1` /
`n=2 gen=2` form remains. Re-derived in
`corr_rev5_commit_cites_verbatim` (the verbatim lines
re-grepped off the carrier and off the doc; the elided
forms asserted absent).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w21_cf9_reset.rs` and zero edits to the review
  doc's findings -- the corrective addendum is append-only.
- The defect pins assert the corrected states and flip
  green by real fixes, not by re-aiming the assertions.
- Zero `kernel/src`/`shared`/`init`/`tools` production
  bytes; the only code touch is `vmm_smoke/src/
  linux_leg.rs` -- the declared test domain, and the
  review put the `tr_tbl` re-arm in scope.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; the five `defect_*_w21cf9_rev*` pins flip green on
  the committed tree; paired base-vs-head FAILED-name diff
  recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero
  kernel/src, zero shared/ touch).
- `cargo check -p vmm_smoke --target
  x86_64-unknown-none` -- clean; release build link
  clean; the built ELF's demand re-measured against the
  `stage_span` window (`init/src/loader.rs` vmm spec):
  108 PT_LOAD pages + 16 stack + 1 DDENV = 125 <= the
  3888..4014 band (126 slots) -- the F-2 re-arms did not
  grow the ELF past the re-aimed union demand. The
  `w22-virtio-console` featured union does not link at
  base or head (`w12_cfg_write` arity, pre-existing at
  linux_leg.rs:11156/11168 -- not this lane's delta);
  the unfeatured release.sh artifact is the measured one.
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file and the linux_leg.rs hunks -- own
  hunks conform; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The five defect pins were red at base by design and flip
  green on this branch -- the lane's purpose.
- `r_rev_w21_cf9_reset::zero_unowned_production_bytes` --
  the frozen review pin asserting the lane delta carries
  zero vmm_smoke bytes goes red by design: this lane's
  mandated F-2 fix touches `vmm_smoke/src/linux_leg.rs`.
  Classified, not chased (the corr-w24-http-fetch F-7
  precedent).
- Head-relative self-purity pins on prior lanes reading
  this lane's vmm_smoke/docs/record edits as a production
  touch of their own frozen scope -- classify per the
  frozen predicates, never chase.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U
  row counters, decl-count censuses,
  `successor_admits`-class last-row/last-mod pins on other
  lanes) -- integrator-owned, re-aimed at the next fuse.
