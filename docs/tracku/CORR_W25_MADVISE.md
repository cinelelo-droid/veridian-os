# CORR-W25 MADVISE -- the corrective lane closing the three findings of rev-w25-madvise

`corr/w25-madvise` closes the three findings of the
hostile review `rev-w25-madvise`
(`docs/tracku/reviews/w25-madvise.md`, verdict REVISE --
0C/0M/0m/3nn; the review merged at `89de722c5` on
`wave1/integration`, and this lane branched off that tip --
the review merge was already in, so no fuse was needed).
Two findings are record-honesty nits on the impl sidecar
`kernel/logs/solo-integration/w25-madvise.cmd.txt` -- a
fabricated eiu offset literal and an unqualified
foreign-census zero-claim -- and one is the
`| w25-madvise |` ROWS pair parked pair-adjacent after
`| w25-mremap |` instead of its sorted slot (the
F-W15ED-REV-6 class). The frozen
`defect_*_w25mad_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_madvise.rs` assert
the corrected states; this lane's fixes flip all three
green, and the lane's own pins re-derive each healed
state independently (persona source re-read, host-kernel
madvise probe re-compiled + re-run, frozen-carrier
re-parse, ROWS position re-asserted).

Scope: record surfaces only. Zero kernel/src, shared,
libveridian, vmm_smoke, init, pm, or tools bytes; the rev
pin, impl pin, impl doc, carrier pair, and both
`kernel/logs/{w25,rev-w25}-madvise/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-madvise)`; the TRACK-U
delta is exactly the `| corr-w25-madvise |` END row; the
impl sidecar delta's removed lines are confined to the
two fix sites; the lib.rs delta is the sanctioned pair
reseat plus add-only admits; the .gitignore delta is
add-only. No corrective carrier re-run is owed: nothing
on the wire was wrong -- only the record and the ledger
seat were.

## Finding -> fix map

- **F-W25MAD-REV-1 (nn)** -- sidecar eiu bullet glossed
  the unaligned-addr door as `madvise(map+0x123, ...)`;
  the committed persona calls `w25mad_madvise(map + 1,
  8192, W25MAD_MADV_DONTNEED)` verbatim between the eib
  and eiu emits. CLOSED: the bullet now records
  `madvise(map + 1, 8K, DONTNEED)` with an explicit
  correction note; the fabricated literal is fully gone
  from the record. The host-kernel door probe
  re-compiled + re-run on this box reproduces the
  review's `unaligned(map+1): r=-1 errno=22` verbatim.
- **F-W25MAD-REV-2 (nn)** -- the foreign-census sweep
  claimed "the `[vmm_smoke] w25** done:` lines zeroed" on
  this run, falsified by `w25rtc`'s device-ambient
  counters (`idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5` --
  the kernel's own rtc_cmos boot probe on the emulated
  door, not persona marks) and `w25mf`'s u64::MAX
  never-staged sentinels. CLOSED: the sweep scopes the
  zero-claim to mark-driven counters (`w25ma`/`w25mr`
  named as the honest examples) and names both
  exceptions verbatim in-window; re-parsed off the
  frozen carrier in-pin.
- **F-W25MAD-REV-3 (nn)** -- the `| w25-madvise |` /
  `| w25-madvise-rev |` ROWS pair sat pair-adjacent
  around `| w25-mremap |` (splitting the mremap pair)
  instead of sorted before `| w25-memfd-seal |`.
  CLOSED: the pair moved to the sorted slot as a unit
  under a bracket `pair moved to sorted position
  (F-W25MAD-REV-3)` Re-aim comment, the mremap pair is
  contiguous again, and this lane's
  `| corr-w25-madvise |` row takes the pair-adjacent
  slot after the review row.

## Closure table

| id | severity | status | healed surface |
|----|----------|--------|----------------|
| F-W25MAD-REV-1 | nn | CLOSED | impl sidecar eiu bullet records `map + 1` verbatim + correction note |
| F-W25MAD-REV-2 | nn | CLOSED | impl sidecar census sweep scoped to mark-driven counters + w25rtc/w25mf exceptions named verbatim |
| F-W25MAD-REV-3 | nn | CLOSED | lib.rs ROWS pair reseated to the sorted slot under a bracket comment |

Defect pins flipped green:
`defect_1_w25mad_rev1_eiu_offset_fabricated`,
`defect_2_w25mad_rev2_foreign_sweep_ambient`,
`defect_3_w25mad_rev3_rows_unsorted`
(`kernel/tests/r01a-host/src/r_rev_w25_madvise.rs` --
frozen, untouched).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=/tmp/<leg>-target
  cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- paired base-vs-head run (base detached at `89de722c5`,
  head this branch); sorted FAILED-name comm = base-only
  the three `defect_*_w25mad_rev*` pins flipping green
  lane-side; head-only = sanctioned sibling-scope classes
  only (frozen-scope/self-purity pins reading this lane's
  new files, integrator-owned). Verbatim logs + sorted
  lists under `kernel/logs/corr-w25-madvise/`.
- `bash tools/check-abi-freeze.sh` -- PASS (record-only
  lane, zero ABI surface drift).
- Host-kernel madvise door probe re-compiled + re-run
  (in-pin) -- `unaligned(map+1): r=-1 errno=22` /
  `unmapped(0x700000000000): r=-1 errno=12` /
  `advice=99: r=-1 errno=22` /
  `DONTNEED: r=0 errno=0 zeroed=1` /
  `shared DONTNEED: r=0 errno=0 dirty_kept=1`, matching
  the review's `host-probe.txt` verbatim.
- `rustfmt --edition 2021` on `r_corr_w25_madvise.rs`;
  US-ASCII on every authored surface.

See the sidecar
`kernel/logs/solo-integration/corr-w25-madvise.cmd.txt`
for the verbatim gate tails, the paired attribution, and
the EXPECTED-RED classification.
