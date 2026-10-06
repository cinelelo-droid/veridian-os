# CORR-W25-MREMAP -- corrective lane for rev-w25-mremap

Lane `corr/w25-mremap`, PR `corr-w25-mremap: x3`,
branched off `origin/wave1/integration` tip `336d76130`
(the tip already carrying this review's merge `05461c5d2`
-- no fuse needed). Closes the three findings of
`rev-w25-mremap` (`docs/tracku/reviews/w25-mremap.md`,
verdict REVISE -- 0C/0M/2m/1nn). All three are
committed-record falsities on the impl sidecar
`kernel/logs/solo-integration/w25-mremap.cmd.txt` and the
paired-suite record files
`kernel/logs/w25-mremap/{comm-head-only,comm-healed}.txt`;
zero production bytes touched.

## Finding -> fix map

| id | sev | falsity | closure |
|----|-----|---------|---------|
| F-W25MR-REV-1 | m | `comm-head-only.txt` committed empty while `comm-healed.txt` carried the 12 TRUE head-only lines; the sidecar declared "ZERO head-only", "no newly-red test at all", and classified the set as "proven flake". | The comm files now record the honest direction: `comm-head-only.txt` carries exactly the 12 true head-only lines (recomputed `comm -23` of `suite-head-failed.txt` vs `suite-base-01bb-failed.txt`, asserted line-equal in-pin) and `comm-healed.txt` is empty (`comm -13` names nothing). The sidecar's SECOND PASS records the honest direction and files the 12 under their true classes: 4 stage_span-family armed-literal displacements (the lane's own armed re-aim moved the literal to 4067; the sibling pins assert 4066) + 8 review_bookkeeping dirty-tree scope trips (the suite runs on a dirty pre-commit tree; the scope guards diff `HEAD` and see the lane's uncommitted bytes at head, not at the detached-clean base). The earlier serial base re-run is disclosed as circular evidence -- on the base tree 4066 holds and the tree is clean, so all 12 cannot but pass there. |
| F-W25MR-REV-2 | m | The sidecar claimed the 6.8 host kernel "produces every verdict the guest later printed". | A same-size `mremap(.., MREMAP_MAYMOVE)` on real Linux returns the old VA -- relocation is only attempted for a blocked grow, and `MREMAP_DONTUNMAP` alone forces a same-size move. The persona's `mov` verdict requires `nva != map`, so it fails and the persona parks before the later marks emit; the full mark chain is unproducible on the host. The sidecar now scopes the claim to the verdicts a real host reaches and names the veridian-specific same-size relocation choice the wire records. The corr pin re-compiles and re-runs the review's probe on this box: `same_size_maymove_moved=0`, `dtm_moved=1 dtm_pv=1 dtm_zr=1`. |
| F-W25MR-REV-3 | nn | "sibling lanes' censuses print all-zero on this run" -- falsified by the frozen carrier itself. | `w25rtc done:` carries device-ambient nonzero counters (idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5 -- the rtc leg's loader wall-clock reads populate them every boot) and `w25mf done:` carries u64::MAX sentinel ledgers. The sidecar's sweep now scopes the zero-claim to mark-driven censuses and names both exceptions verbatim; both lines are re-parsed off the frozen carrier in-pin. |

## Defect pins flipped green

`kernel/tests/r01a-host/src/r_rev_w25_mremap.rs` (frozen,
untouched):

- `defect_m_w25mr_rev1_comm_direction_swapped` -- green:
  comm-head-only.txt line-equals the true head-only set,
  comm-healed.txt is empty, and the sidecar carries none
  of the inverted record's literals while recording the
  honest direction + classification.
- `defect_m_w25mr_rev2_host_verify_overclaimed` -- green:
  the overclaim literal is gone; the premise pins
  (`nva != map` in init.c; same-size/MAYMOVE/same VA/6.8
  in `kernel/logs/rev-w25-mremap/host-verify.txt`) stand.
- `defect_n_w25mr_rev3_sibling_census_zeroed` -- green:
  the sweep no longer carries the unqualified literal and
  names `w25rtc`/`w25mf`; the carrier's `w25rtc done:` /
  `w25mf done:` lines stand verbatim.

## Corr pins (new)

`kernel/tests/r01a-host/src/r_corr_w25_mremap.rs` --
6 tests, all record-surface re-derivations:

- `corr_rev1_comm_direction_honest` -- recomputes the
  comm -23/-13 sets from the committed failed lists,
  counts the two classes (4 + 8), asserts the comm files
  hold exactly those sets, and sweeps the sidecar for the
  inverted record's literals + the honest record.
- `corr_rev2_host_verify_scoped` -- re-compiles and
  re-runs the mremap host probe on this box (same-size
  MAYMOVE must not move; DONTUNMAP same-size must
  relocate + preserve + zero-refault), checks the
  premises stand, and sweeps the sidecar for the scoped
  claim.
- `corr_rev3_sibling_census_named` -- re-parses the
  frozen carrier's `w25rtc done:` / `w25mf done:` lines
  and asserts the sidecar names both exceptions.
- `corr_defect_pins_verbatim` -- the three defect pin
  names + three finding ids stand verbatim; the review
  doc's append-only addendum closes exactly the three.
- `corr_scope_record_surfaces_only` -- the lane delta
  over the merge base is confined to declared record
  surfaces (no kernel/src/shared/libveridian/vmm_smoke/
  init/pm/tools bytes; frozen pins, impl doc, carrier
  pair, failed lists, and the whole rev evidence dir
  byte-identical; inside `kernel/logs/w25-mremap/` only
  the two comm files; review doc append-only; impl
  sidecar delta confined to the fix sites; TRACKER
  row-confined; lib.rs/.gitignore add-only).
- `corr_bookkeeping` -- TRACK-U END row, lib.rs x3
  admits, corr doc + sidecar + gate logs exist, US-ASCII
  surfaces, `.gitignore` negations.

## Gates

- Module-scope pin run: `cargo test --lib
  r_corr_w25_mremap` (6/6) plus the three defect pins of
  `r_rev_w25_mremap` green on the committed head.
- Paired suite: detached merge-base worktree vs the
  committed corr tip, `cd /tmp &&
  RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
  CARGO_TARGET_DIR=/tmp/<leg>-target cargo test
  --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
  --lib`; verbatim logs + sorted FAILED lists +
  `suite-failed-diff.txt` under
  `kernel/logs/corr-w25-mremap/`.
- `bash tools/check-abi-freeze.sh`; `rustfmt --edition
  2021` on the authored pin file; US-ASCII on every
  authored surface.

Sidecar: `kernel/logs/solo-integration/corr-w25-mremap.cmd.txt`.
