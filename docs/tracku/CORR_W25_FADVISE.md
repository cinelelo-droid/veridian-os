# CORR-W25 FADVISE -- the corrective lane closing the five findings of rev-w25-fadvise

`corr/w25-fadvise` closes the five findings of the
hostile review `rev-w25-fadvise`
(`docs/tracku/reviews/w25-fadvise.md`, verdict REVISE --
1C/0M/0m/4nn; the review merged at `21bf28208` on
`wave1/integration`, and this lane branched off that
tip -- the review merge was already in, so no fuse was
needed). One finding is a critical on
`init/src/loader.rs` -- the stage_span armed-cell clause
recorded a falsified merged-tip re-measure and the armed
band under-covered true merged-tip demand by one slot --
and four are record-honesty nits on the impl sidecar
`kernel/logs/solo-integration/w25-fadvise.cmd.txt`, the
TRACK-U `| w25-fadvise |` row, and the lib.rs ROWS seat.
The frozen `defect_*_w25fa_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_fadvise.rs` assert
the corrected states; this lane's fixes flip all five
green, and the lane's own pins re-derive each healed
state independently (the page-span arithmetic recomputed
off the review's frozen `stage-span-measure.txt`, the
frozen carrier's `w25rtc`/`w25mf` lines re-parsed
verbatim, the ROWS seat re-asserted positionally, the
pin-file `#[test]` census re-counted, the door
enumerations re-derived against the uart.h ABI words).

Scope: the sanctioned F-1 loader clause plus record
surfaces. Zero kernel/src, shared, libveridian,
vmm_smoke, pm, or tools bytes; the `init/` delta is
exactly `init/src/loader.rs`, itself confined to the
appended `Re-aim (corr-w25-fadvise, F-W25FA-REV-1
closure)` clause on the armed-cell mega-line (no armed
literal moved -- `limit: 4072` was already the armed
value at base; no prior clause text touched); the rev
pin, impl pin, impl doc, carrier pair, and both
`kernel/logs/{w25,rev-w25}-fadvise/` evidence dirs are
byte-identical; the review doc delta is an append-only
`## Corrective addendum (corr-w25-fadvise)`; the TRACK-U
delta is the new `| corr-w25-fadvise |` END row plus the
two in-row fix-site edits on `| w25-fadvise |` (the
"7 tests" miscount and the five-name door enumeration);
the impl sidecar delta is confined to the two fix sites
(the VERDICT door enumeration and the foreign-census
sweep); the lib.rs delta is add-only (sorted MODS admit
+ pair-adjacent ROWS admit + END decl + lane comment
block); the .gitignore delta is add-only. No corrective
carrier re-run is owed: nothing on the wire was wrong --
only the record, the armed-band provenance clause, and
the ledger counts were.

## Finding -> fix map

- **F-W25FA-REV-1 (critical)** -- the stage_span clause's
  recorded "merged-tip" union-ELF sha256 `f95cacf4..` was
  byte-exact the LANE-TIP union ELF (rebuilt on
  `75625510a`, zero `w25pp` arms there); the true
  merged-tip `a9982b19b` union ELF rebuilds to sha256
  `fa505229b1cf..` = 167 PT_LOAD pages (140+16+11) =
  demand 184 > the then-armed `limit: 4071` (band
  3888..4071 = 183 slots) -- the belt `stage >=
  spec.stage_span.limit` denied the 184th demand page.
  The integrator armed `4071 -> 4072` at the review
  merge; this lane appends the honest true-measure
  clause (`Re-aim (corr-w25-fadvise, F-W25FA-REV-1
  closure)`) recording the merged-tip count, pages,
  demand, and sha256 verbatim, with honest provenance
  (grafted, then re-measured on the union it shipped).
  The pinned arithmetic is re-derived in-pin off the
  frozen `stage-span-measure.txt`: 140+16+11 pages + 16
  stack + 1 DDENV = 184 demand, 3888..4071 = 183 slots
  under-covers, 3888..4072 = 184 slots covers, fence
  headroom 4072..4096 = 24 free slots.
- **F-W25FA-REV-2 (nn)** -- the sidecar's foreign-census
  sweep claimed "the `[vmm_smoke] w25** done:` lines
  zeroed" on this run, falsified by `w25rtc`'s
  device-ambient nonzero counters (`idx=32 drd=30 dwr=2
  uip=6 bcd=19 sts=5` at :97799 -- the kernel's own
  rtc_cmos boot-probe accesses on the emulated door, not
  persona marks) and `w25mf`'s u64::MAX never-staged
  sentinels (:97803). CLOSED: the sweep scopes the
  zero-claim to mark-driven persona counters (62 of 65
  `w25* done:` lines) and names both exceptions verbatim
  in-window, plus this lane's own w25fa; the frozen
  carrier lines are re-parsed in-pin.
- **F-W25FA-REV-3 (nn)** -- the `| w25-fadvise |` ROWS
  admit sat pair-adjacent after `| w25-madvise |`
  instead of its sorted slot before `| w25-fanotify |`.
  CLOSED at the review merge: the integrator reseated
  the row to the sorted slot (seat comment "pair-
  adjacent seat superseded; reseated by integrator");
  this lane verified the defect pin green at base and
  made no edit (the lane's `| corr-w25-fadvise |` row
  takes the pair-adjacent slot after
  `| w25-fadvise-rev |`).
- **F-W25FA-REV-4 (nn)** -- the TRACK-U row recorded "7
  tests" against the committed pin file's 8 `#[test]`
  fns (and the lane's own sidecar records "8 passed").
  CLOSED: the row's pin cell now records "8 tests";
  re-counted in-pin off `r_w25_fadvise.rs`.
- **F-W25FA-REV-5 (nn)** -- the sidecar VERDICT and the
  TRACK-U row enumerated "the six POSIX_FADV_ advisory
  doors (WILLNEED/RANDOM/SEQUENTIAL/NORMAL/NOREUSE)" --
  five names for six doors, omitting DONTNEED (the drop
  door the dnt and wdn stages actually exercise).
  CLOSED: both enumerations name all six
  (WILLNEED/RANDOM/SEQUENTIAL/NORMAL/DONTNEED/NOREUSE);
  the six-door count re-derived in-pin off the uart.h
  ABI words (FADV_NORMAL..NOREUSE = 0..5).

## Closure table

| id | severity | status | healed surface |
|----|----------|--------|----------------|
| F-W25FA-REV-1 | critical | CLOSED | init/src/loader.rs mega-line carries the true merged-tip measure clause (167 PT_LOAD (140+16+11), demand 184, sha fa505229b1cf..) under armed `limit: 4072` |
| F-W25FA-REV-2 | nn | CLOSED | impl sidecar census sweep scoped to mark-driven counters + w25rtc/w25mf exceptions named verbatim in-window |
| F-W25FA-REV-3 | nn | CLOSED | integrator reseat at the review merge verified green at base; `| w25-fadvise |` sorted before `| w25-fanotify |` |
| F-W25FA-REV-4 | nn | CLOSED | TRACK-U `| w25-fadvise |` row records "8 tests" |
| F-W25FA-REV-5 | nn | CLOSED | sidecar VERDICT + TRACK-U enumerations name all six doors incl. DONTNEED |

Defect pins flipped green:
`defect_C_w25fa_rev1_stage_span_under_armed`,
`defect_n_w25fa_rev2_foreign_sweep_ambient`,
`defect_n_w25fa_rev3_rows_unsorted`,
`defect_n_w25fa_rev4_tracku_test_count`,
`defect_n_w25fa_rev5_six_doors_five_named` (F-3 green at
base already -- integrator-healed; verified, not
re-edited).

## Discipline kept

- Zero edits to the review pin file, the impl pin file,
  the impl doc, the carrier pair, and both evidence
  dirs; the review doc delta is the append-only addendum
  at file END (findings stand verbatim).
- The loader.rs delta is the appended closure clause
  only -- the 4071-era clause text and the falsified sha
  stay verbatim as provenance (the frozen
  `stage_span_chain_verbatim` green pin still needs
  them); no armed literal moved (the integrator armed
  `limit: 4072` at the review merge).
- US-ASCII only on every authored surface (`--` for the
  em-dash); the `limit 4071 -> 4072` provenance inside
  the clause carries no colon so no `limit: NNNN` needle
  can alias it.
- The corr TRACK-U row is a single END row; the impl
  row's two in-place fixes keep the row single-line and
  its `| w25-fadvise |` lead intact.

## Gates

- Paired r01a-host suite (base detached
  `21bf28208` vs this lane's committed head; `cd /tmp`,
  `RUST_MIN_STACK=16777216`, isolated
  `CARGO_TARGET_DIR`s): verbatim tails + sorted FAILED
  comm diff in `kernel/logs/corr-w25-fadvise/`; the five
  defect pins flip base-red -> head-green; own
  `r_corr_w25_fadvise::*` pins all green at head;
  head-only residuals are the sanctioned sibling-scope
  classes named in the sidecar's PAIRED ATTRIBUTION
  (this lane carries the enlarged class: one real
  production byte in `init/src/loader.rs` -- the F-1
  clause -- trips the `zero_production_bytes*` /
  `corr_scope_is_records_domain` /
  `corr_scope_zero_production_bytes` families on frozen
  sibling scopes, all integrator-owned).
- `bash tools/check-abi-freeze.sh`: verbatim tail
  recorded in the sidecar.
- FEATURED union ELF rebuild on this tree
  (`cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console`, the review's verbatim RUSTFLAGS):
  sha + readelf PT_LOAD page-span recorded verbatim in
  `kernel/logs/corr-w25-fadvise/elf-remeasure.txt`.
- `rustfmt --edition 2021` on the pin file: clean.
- US-ASCII scan on all authored surfaces: clean.
- No carrier re-run owed: the wire and the frozen
  carrier were right; the record, the clause, and the
  ledger counts were what was wrong.
