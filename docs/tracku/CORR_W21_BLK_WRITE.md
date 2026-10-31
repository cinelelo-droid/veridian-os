# CORR-W21 Blk Write -- corrective leg

Lane `corr-w21-blk-write` (corr/w21-blk-write off
origin/wave1/integration @6191fb99c, the tip carrying the
review's merge) closing both findings of the hostile review
`rev-w21-blk-write`
(`kernel/logs/rev-w21-blk-write/REVIEW-W21-BLK-WRITE.md`,
verdict SOUND -- 0c/0M/0m/2n, merged via PR #290). Zero edits
to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w21_blk_write.rs`) and zero
edits to the review doc's findings (append-only corrective
addendum) -- the defect pins flip green via narration
corrections only: the impl doc
`docs/tracku/W21_BLK_WRITE.md` and the `| w21-blk-write |`
TRACK-U row. Zero `kernel/src`/`shared`/`vmm_smoke`/`init`/
`tools` bytes.

No corrective carrier re-run is owed: both findings are
narration defects. The reviewed canonical log at
`kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log`
stays byte-identical -- the frozen review pins verify it
verbatim (sha256 `086432891e59dd4c...`, 118,449 lines).

## Finding -> fix map

**F-W21BW-REV-1 (n) -- the /sys/block roster cite carried a
wrong window and a wrong endpoint.** The roster is re-parsed
line-by-line off the committed carrier log (every
`w21 blkinit blk=` line): it spans :47728..:55898, opening
`blk=loop1` at :47728 and closing `blk=loop3` at :55898;
`blk=vda` is the second-to-last roster entry at :54874; and
:55894 is a `[HYP]` VMCS-controls line that is not in the
roster at all. The doc now reads
"`/sys/block` roster at :47728..:55898 ends `blk=loop3`;
`blk=vda` second-to-last at :54874" -- the wrong `:55894`
endpoint and the wrong `ends blk=vda` claim are both gone.
The bind claim itself held throughout (vda is in the
roster); trivia-class narration defect. Re-derived in
`corr_rev1_roster_window_corrected`.

**F-W21BW-REV-2 (n) -- TRACK-U carried a truncated
preads typo.** The `| w21-blk-write |` row's
`baseline-preas` is spelled `baseline-preads` (the
baseline pre-reads of sectors 16..23). The
`| w21-blk-write-rev |` row keeps the token verbatim
inside its own defect description -- that is the frozen
review row, not a propagation. The token propagated
nowhere else (grep of the tree finds it only in the rev
row's quote and the rev lane's lib.rs decl comment, both
frozen). Re-derived in `corr_rev2_tracku_preads_spelled`.

## Discipline kept

- Zero edits to `r_rev_w21_blk_write.rs` -- the
  `defect_n_w21bw_rev*` pins assert the corrected state and
  flip green on this branch; `corr_defect_pins_verbatim`
  re-checks both names verbatim plus the review doc's
  finding ids and the addendum CLOSED count (exactly 2).
- Zero edits to the review doc's findings -- the closure is
  an append-only `## Corrective addendum
  (corr-w21-blk-write)` with `| id | status | closure |`
  rows and a Defect pins paragraph.
- Zero production bytes: the merge-range diff carries only
  `docs/tracku/W21_BLK_WRITE.md`, the one TRACK-U literal,
  this lane's pin file + lib.rs admits + TRACK-U END row +
  .gitignore negation, the corr doc, the review addendum,
  and the sidecar.
- Every corrected literal was re-derived from the committed
  log, not from the review's paraphrase: the roster window,
  endpoint, vda position, and the :55894 HYP class are all
  asserted off the committed bytes in `corr_rev1`.

## Gates

- serial r01a-host suite (paired clean trees, run from
  /tmp): this lane's 4 pins green; both
  `defect_n_w21bw_rev*` pins flipped green; paired
  FAILED-name comm attribution recorded in the sidecar
  `kernel/logs/solo-integration/corr-w21-blk-write.cmd.txt`.
- `bash tools/check-abi-freeze.sh`: PASS (doc-side lane,
  zero kernel bytes).
- rustfmt: own pin file formatted + clean; lib.rs never
  formatted wholesale (mod-declaring file -- own lines
  match sibling style).
- US-ASCII: all lane files clean.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  skipped -- zero vmm_smoke bytes on this lane.
