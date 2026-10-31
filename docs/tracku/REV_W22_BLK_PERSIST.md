# rev-w22-blk-persist -- lane doc

Hostile independent review of `feat/w22-blk-persist` (merged
at `wave1/integration` tip `ac2f5f631`; impl head `7e4075704`
over merge-base `90844a1de`). Every claim was re-derived
from the committed carrier log
(`kernel/logs/w22-blk-persist/carrier-release.host-smp1-m768.log`,
132,046 lines, sha256
`21bae954e3a299157c448f7898b43bf5934b7d62b39e348892e69fcac4d83b04`),
the merged source, the regenerated image, and the executed
write-back tool -- never from the lane's narration. Full
report:
`kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md`;
evidence slices:
`kernel/logs/rev-w22-blk-persist/evidence-slices.log`.

## Verdict

**REVISE -- 0c/0M/2m/4n.**

The mechanism re-derives SOUND: the 1 MiB `disk.img` newc
member is scanned out of the staged initramfs through the
flat window (`w22_newc_find`) and loaded into W11_DISK_VA
private frames before first entry; the cfg capacity becomes
the image's real 2048 sectors with serial
`veridian-w22-blkimg`; the absent-member path is the
byte-identical w21 scratch fallback inside `if w11_disk_ok`
before the tag write. Boot-1 guest work is real (ledger
pread at sector 24, `W22PRST` pwrite + `W22GEN` ledger
pwrite, REQ_FLUSH fsync, in-boot `match=1`, `cf9 ioperm`
arm, `w17r reset commit n=1`). The commit restages only the
five authored GPAs + `zero_runs` -- the private disk frames
persist -- and boot-2 reaches `stage=console` before the
named bound (`w4 ept repeat bound gpa=0x1000000c` +
`No irq handler` storm; `w22 b2 in=0`). The write-back
channel is real: `w22 img delta_sectors=9 dumped=9`, nine
verbatim `w22 img wb sec=` dumps, and
`blk-image-writeback.py` applies all 9 sectors onto the
deterministic image (sha256 `8876963b...` ->
`5b20a0c5...`), `window first8=5732325052535447` =
persist=1 host-side. The PARTIAL verdict is honestly
declared and the doc names "backing-side" everywhere that
matters. Zero `kernel/src`/`shared` bytes; impl pins 5/5
green; abi-freeze PASS; union stage_span 4008
honest-conservative (re-measured demand 116 <= 120).

## Findings

- F-W22BP-REV-1 (m): the `| w22-blk-persist |` TRACK-U row
  + lib.rs END decl present the unproven half as proven --
  `w22 b2 in=3 rsec=17` "(the second boot's REQ_INs incl.
  the persisted window read)" is fabricated under "Census
  honestly:" (the log's real line is `in=0 rsec=0 dsc=0
  chains=0`; the figure is exactly the projected would-be
  count), `boot=2 persist=1` is framed as achieved, and
  `reboot(RB_AUTOBOOT)` is claimed where the source does
  ioperm+outb(0xCF9). Pins: `defect_m_w22bp_rev1_tracku_b2_census`.
- F-W22BP-REV-2 (m): "No irq handler for 0.48 -- never/zero/
  absent in boot 1" is falsified by the committed log: 8
  boot-1 `0.48` hits :26294..29304 + `0.64` :24428 + `0.32`
  :24829, all before the :91495 commit -- the storm is
  boot-generic; the persisted-transports attribution loses
  its discriminator. Pins: `defect_m_w22bp_rev2_noirq_boot1_storm`.
- F-W22BP-REV-3 (n): undocumented authored diffs -- the
  `reboot=t` CMDLINE append and `DOMAIN_STACK_BUDGET 8->16`
  are absent from the doc scope footnote and the sidecar
  SCOPE block. Pins: `defect_n_w22bp_rev3_scope_undocumented_diffs`.
- F-W22BP-REV-4 (n): sibling-pin re-aims in
  `r_w19_second_boot.rs`/:116 + `r_audit_merge21.rs`/:309
  lack `Re-aim (w22-blk-persist)` markers. Pins:
  `defect_n_w22bp_rev4_sibling_reams_unmarked`.
- F-W22BP-REV-5 (n): "(no boot-2 blk activity)" elides the
  `w11 svc err` :91509 + `serr=1` -- a boot-2 blk
  submission errored at dispatch. Pins:
  `defect_n_w22bp_rev5_b2_svcerr_elided`.
- F-W22BP-REV-6 (n): sidecar run-root `/tmp/w22-run` vs the
  record's `/tmp/w22r10`. Pins:
  `defect_n_w22bp_rev6_sidecar_runroot_mismatch`.

## Files

- `kernel/logs/rev-w22-blk-persist/REVIEW-W22-BLK-PERSIST.md`
  -- full review.
- `kernel/logs/rev-w22-blk-persist/evidence-slices.log` --
  verbatim line-numbered evidence.
- `kernel/tests/r01a-host/src/r_rev_w22_blk_persist.rs` --
  8 re-derivation pins + 6 `defect_*` pins asserting the
  FIXED states (expected-red until corr heals them).
- `kernel/logs/solo-integration/rev-w22-blk-persist.cmd.txt`
  -- sidecar (verbatim gate tails, EXPECTED-RED classes).
