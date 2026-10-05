# CORR-W25 SCHED -- corrective leg

Lane `corr-w25-sched` (corr/w25-sched off
origin/wave1/integration tip `e84a710c5` -- the
rev-w25-sched review's own merge plus the integrator's
follow-on healing) closing the two findings of the
hostile review `rev-w25-sched`
(`docs/reviews/REVIEW-W25-SCHED.md`, verdict REVISE --
1c/0M/0m/1n). Zero edits to the review pin file
(`kernel/tests/r01a-host/src/r_rev_w25_sched.rs`) and
zero edits to the review doc's findings (append-only
`## Corrective addendum (corr-w25-sched)`). The lane
delta is record surfaces only: the lib.rs admit
re-sort plus this lane's own bookkeeping surfaces.

No corrective carrier re-run is owed: both findings
are record-class (a provenance chain the integrator
already healed on this lane's base, and a two-seat
admit re-sort in the successor_admits tables). No
emitted bytes change, so the committed carrier stays
the runtime evidence under the frozen pins, and each
fix's obligation is re-derived host-side by
`r_corr_w25_sched.rs`.

## Finding -> fix map

**F-W25SD-REV-1 (C, integrator-owned) -- the merged
tip's stage_span band under-provisioned the FEATURED
union ELF by three slots.** The review's own
post-review fusion note records that the integrator
healed it on the base while healing the identical
rev-w25-ipv6 F-1: `init/src/loader.rs` carries
`limit: 4051` and the prov chain carries the verbatim
union numbers `146 PT_LOAD pages (120+15+11) + 16
stack + DDENV = demand 163`. CLOSED untouched -- the
fix needed zero bytes from this lane; the band
3888..4051 admits demand 163 (`3888 + 163 <= 4051`).
Re-derived in
`corr_rev1_stage_span_band_covers_union_demand` (the
live `limit:` literal re-extracted off the committed
loader, the union demand recomputed from the prov
chain's own numbers, the prov entries re-asserted).

**F-W25SD-REV-2 (n) -- MODS/ROWS admits sat at
admission order while three surfaces claimed sorted
inserts.** `r_w25_seccomp` / `| w25-seccomp |`
preceded sched although ascii `sched < seccomp`,
while the TRACK-U impl row ("sorted MODS insert
after `r_w25_rtc_wallclock` + sorted ROWS insert
after `| w25-rtc-wallclock-rev |`"), the moved
lines' arm comments ("admitted sorted"), and the
lane sidecar ("MODS/ROWS sorted inserts still
adjacent-correct") all claimed sorted inserts.
CLOSED by re-sorting the two seats in
`kernel/tests/r01a-host/src/lib.rs` -- MODS now
`r_w25_rtc_wallclock` < `r_w25_sched` <
`r_w25_seccomp` and ROWS now
`| w25-rtc-wallclock-rev |` < `| w25-sched |` <
`| w25-seccomp |`, each sched seat the literal
next-entry seat its sorted-insert claim names. The
frozen defect pin asserts exactly these positions,
so re-sorting is the narrowest real fix -- every
pre-existing sorted claim is true again instead of
editing the claims, zero other-lane row edits, zero
functional impact (n-AM35-1 class). Re-derived in
`corr_rev2_mods_rows_sorted_admit` (the three-entry
windows around the sched seats re-extracted off the
committed bytes; all three claim surfaces re-read
true).

## Defect-pin status (honest account)

Every finding's FIXED condition holds on this
branch. `defect_C_w25sd_rev1_stage_span_band` reads
green at merged truth integrator-side (limit 4051 /
demand 163 prov, untouched) and
`defect_n_w25sd_rev2_mods_rows_sorted_admit` flips
green by the real re-sort (the positional
assertions hold on the committed lib.rs bytes).
Both defect pins and the whole review pin file
carry zero bytes in the lane delta; the review
doc's findings are unchanged with the closure
recorded in the append-only corrective addendum.

## Gates

- Paired base-vs-head host suite on
  `e84a710c5`-detached vs this branch tip:
  `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml --lib`
  -- FAILED-name diff shows `defect_n_w25sd_rev2`
  flipping green plus this lane's expected-red class
  only (integrator-owned sibling self-purity/scope
  pins + the rev lane's END-row bookkeeping asserts
  displaced by this lane's END row).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `rustfmt --edition 2021` on this lane's pin file;
  US-ASCII on every authored file.
- Logs under `kernel/logs/corr-w25-sched/`; sidecar
  `kernel/logs/solo-integration/corr-w25-sched.cmd.txt`.
