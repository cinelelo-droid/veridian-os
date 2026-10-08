# CORR-W25-FCHMODAT2 -- corrective leg of rev-w25-fchmodat2

The corrective leg closing the findings of
`docs/tracku/reviews/w25-fchmodat2.md` (VERDICT REVISE --
1C/0M/1m/0nn; review merged at `dbf9a2e00` onto
`wave1/integration`, the tip this lane branched off; rev pin
`kernel/tests/r01a-host/src/r_rev_w25_fchmodat2.rs`, review
evidence `kernel/logs/rev-w25-fchmodat2/`). The two
`defect_F_w25f2_rev{1,2}_*` pins assert the FIXED states;
this lane lands the remedy with zero edits to the review
pin, the review doc's findings, the review sidecar, and the
review evidence -- closure rides the corr pin
`kernel/tests/r01a-host/src/r_corr_w25_fchmodat2.rs`, this
doc, and the append-only `## Corrective addendum
(corr-w25-fchmodat2)` at the END of the review doc.

## F-W25F2-REV-1 (C) -- committed diff3 markers in loader.rs -- ALREADY CLOSED integrator-side

The merge `cefc5ce29` shipped raw unresolved diff3 conflict
markers inside `init/src/loader.rs`:2837-2843 (born in that
merge -- the file is clean on both parents `af1ce624a` +
`dada58693` and on the merge base `460aa7232a`), leaving the
merged tip uncompilable (`cargo check -p init` fails on the
marker block).

The integrator healed it before this corr lane opened:
commit `63e8ef7ba` ("merge rev-w25-cachestat into
wave1/integration (chronological union)" -- the merge's
`merge_identity_and_window` pin caught the debris; the cure
was a chronological fold with the f2 clause appended at the
end of the loader clause chain) rides this lane's base
`dbf9a2e00`. Verified live on the base AND at head:

    init/src/loader.rs `^<<<<<<<`/`^=======`/`^>>>>>>>`/
    `^|||||||` line count: 0
    cargo check -p init: Finished (2 dead-code warnings only)

Transcript: `kernel/logs/corr-w25-fchmodat2/init-check.txt`;
marker scan: `kernel/logs/corr-w25-fchmodat2/marker-scan.txt`.
Zero init/src bytes touched by this lane -- the defect pin
was green at base.

## F-W25F2-REV-2 (m) -- pin class marker-blindness -- CLOSED

The finding: `stage_span_held` in the impl pin asserted
`"limit: 4096"` (and friends) present in loader.rs, and
stayed green on the merged tip while those needles sat
INSIDE the unresolved conflict markers -- a presence grep
cannot distinguish "needle live in a compiling file" from
"needle parked inside conflict debris".

Heal committed: `stage_span_held` now scans every .rs file
this lane touched -- init/src/loader.rs,
vmm_smoke/src/linux_leg.rs, kernel/tests/r01a-host/src/
lib.rs, and the pin file itself -- for `^<<<<<<<` /
`^=======` / `^>>>>>>>` / `^|||||||` lines and fails loudly
on any hit BEFORE trusting the presence needles. The guard
text carries the marker literals the defect pin
`defect_F_w25f2_rev2_pin_marker_blindness` asserts, and the
corr pin re-derives the scan functionally (zero marker
lines on all four files at head -- marker-scan.txt).

## Discipline kept

- Zero kernel/src, shared/, libveridian/, pm/, init/src,
  tools/, vmm_smoke/ bytes (the impl pin file is
  test-domain; init/src/loader.rs untouched -- F-1 was
  integrator-healed).
- Zero edits to the review pin file, the review doc's
  findings, the review sidecar, and the review evidence;
  the review doc delta is append-only (addendum at file
  END).
- TRACK-U +1 END row `| corr-w25-fchmodat2 |`; lib.rs x3
  admits (sorted MODS `r_corr_w25_fchmodat2`, pair-adjacent
  ROWS after `| w25-fchmodat2-rev |`, END decl);
  `.gitignore` +2 negations for the corr evidence dir.
- US-ASCII on every authored file and authored line.

## Gates

    cd /tmp && RUST_MIN_STACK=16777216 \
    R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated> \
    cargo test --manifest-path \
    <wt>/kernel/tests/r01a-host/Cargo.toml --lib
    (paired base-vs-HEAD FAILED comm diff; defect flips
    green; verbatim tails + EXPECTED-RED in
    kernel/logs/solo-integration/corr-w25-fchmodat2.cmd.txt
    and kernel/logs/corr-w25-fchmodat2/)
    bash tools/check-abi-freeze.sh -- PASS
    cargo check -p init -- Finished (transcript committed)
    rustfmt --edition 2021 on this lane's own pin files only
    US-ASCII verified on authored surfaces
