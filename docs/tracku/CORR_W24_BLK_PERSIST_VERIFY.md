# CORR-W24 BLK-PERSIST-VERIFY -- corrective leg

Lane `corr-w24-blk-persist-verify` (corr/w24-blk-persist-verify
off origin/wave1/integration @0f0b657bc, the tip carrying the
review's merge) closing the lone finding of the hostile review
`rev-w24-blk-persist-verify`
(`docs/reviews/REVIEW-W24-BLK-PERSIST-VERIFY.md`, verdict SOUND
-- 0c/0M/0m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w24_blk_persist_verify.rs`)
and zero edits to the review doc's findings (append-only
corrective addendum) -- the defect pin flips green via a real
fix. F-W24BPV-REV-1 is a record correction on the impl lane
doc's `imgdelta=1` bullet
(`docs/tracku/W24_BLK_PERSIST_VERIFY.md`). Zero `kernel/src`/
`shared`/`init`/`libveridian`/`tools`/`vmm_smoke` bytes.

No corrective carrier re-run is owed: the bytes the finding
cites are already on the committed carrier -- the review
itself re-derived `att sec=24 rc=512 first=57323247454e0100
att=1` at :142961, `imgdelta=1` at :147616, `w22 img wb
sec=0x18 57323247454e0100` at :198681, and `w22 img
delta_sectors=9 dumped=9` at :198682 off `kernel/logs/
w24-blk-persist-verify/carrier-release.host-smp1-m768.log` --
so the committed carrier stays the runtime evidence under the
frozen pins. The fix's obligation is re-derived host-side by
`r_corr_w24_blk_persist_verify.rs`: the compare's scope
re-parsed off `tools/linux-guest/src/w22-blk-init.c`
(`PROBE_SEC` 16, `PROBE_LEN` 4096, `pread`/`memcmp` on the
same window only), the carrier's cited lines re-asserted in
order, and the corrected bullet re-read for the scoped
attribution.

## Finding -> fix map

**F-W24BPV-REV-1 (n) -- the `imgdelta=1` bullet
over-attributes the delta to "(the 9 written sectors)".**
`docs/tracku/W24_BLK_PERSIST_VERIFY.md`'s bullet read
"`imgdelta=1` -- the guest compared the vda window against
the pristine `/disk.img` member copy and detected the delta
(the 9 written sectors)." imgdelta's compare is
window-scoped: `w22-blk-init.c` preads `PROBE_LEN` (4096 = 8
sectors) off `/disk.img` at `PROBE_SEC` (16) and memcmps
against the live vda window `rbuf` read at the same offset --
sectors 0x10..0x17 only. Boot-1's writes were the 8-sector
pattern window (`wr sec=16 n=4096`) plus the 1-sector
`W22GEN` ledger (`wratt sec=24`); the ninth written sector
(0x18) sits outside imgdelta's window, and its divergence is
proven by the `att` read-back (`first=57323247454e0100`,
gen=1) and the host-side `w22 img wb sec=0x18` dump -- not by
imgdelta. The bullet now reads "the guest compared the live
vda probe window (`PROBE_SEC` 16, `PROBE_LEN` 4096 = the 8
sectors 0x10..0x17) against the pristine `/disk.img` member
copy at the same window and detected the delta on those
eight written sectors. The ninth written sector -- the 0x18
`W22GEN` ledger -- sits outside the compare's window; its
divergence is proven by the `att` read-back above and the
host-side `w22 img wb sec=0x18` dump below, not by this
window-scoped memcmp." -- the detection scoped to the probe
window, the ninth sector's proof named, the `(the 9 written
sectors)` attribution gone doc-wide. Re-derived live in
`corr_rev1_imgdelta_scopes_probe_window` (the compare's
`PROBE_SEC`/`PROBE_LEN`/`ATTEMPT_SEC`/`pread`/`memcmp`/`pwrite`
scope re-parsed off the source, the carrier's
`persist`/`imgdelta`/`att`/`wb`/`delta_sectors` lines
re-asserted in order, and the bullet asserted scoped with
`the 9 written sectors` absent doc-wide).

## Discipline kept

- Zero edits to `kernel/tests/r01a-host/src/
  r_rev_w24_blk_persist_verify.rs` and zero edits to the
  review doc's findings -- the corrective addendum is
  append-only.
- The defect pin asserts the corrected state and flips green
  by a real fix, not by re-aiming the assertion.
- Zero `kernel/src`/`shared`/`init`/`libveridian`/`tools`/
  `vmm_smoke/src` production bytes -- the only touch outside
  lane bookkeeping is the lane doc's imgdelta bullet.
- The mechanism was never in doubt -- the review is SOUND;
  this lane corrects the record, not the machinery.
- US-ASCII on every authored/corrected file.
- No `.gitignore` change -- this lane authors no log files.

## Gates

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- own pins
  green; `defect_n_w24bpv_rev1_imgdelta_nine_sector_scope`
  flips green on the committed tree; paired base-vs-head
  FAILED-name diff recorded verbatim in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (zero kernel/src,
  zero shared/ touch).
- `rustfmt +nightly-2026-09-02 --edition 2021` on the
  authored pin file; lib.rs is NOT rustfmt-normalized (the
  crate tree is not rustfmt-clean at tip; authored hunks
  follow file house style).
- US-ASCII verified on all authored + corrected files.

## Expected-red (classified, not chased)

- The defect pin was red at base by design and flips green on
  this branch -- the lane's purpose.
- Sibling census-literal drift from the +1 TRACK-U END row,
  the +1 lib.rs decl, and the +1 MODS/ROWS admit (TRACK-U row
  counters, decl-count censuses, `successor_admits`-class
  last-row/last-mod pins on other lanes, including
  `r_ext_smp_ipi::lane_admissions_are_at_end_and_evidence_is_ascii`)
  -- integrator-owned, re-aimed at the next fuse.
- Head-relative self-purity pins on prior lanes reading this
  lane's docs/TRACK-U/lib.rs edits as a touch inside their
  frozen scopes -- the same class every later lane records;
  integrator-owned, green again at the next fuse.
