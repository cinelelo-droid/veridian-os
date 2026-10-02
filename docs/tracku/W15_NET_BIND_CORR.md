# W15-NET-BIND CORR -- corrective closure of rev-w15-net-bind

Lane `corr/w15-net-bind`. Closes all four findings of the
hostile review `rev-w15-net-bind`
(`docs/reviews/REVIEW_W15_NET_BIND.md` -- REVISE 0c/0M/2m/2n;
review of impl lane PR #199, impl `43e782d3b` + fuse
`904c2ec15`, reviewed at the rev head `45ce35383`). Branched
off the review head and fast-forwarded to the
`wave1/integration` tip `f252f4e15` (the rev head was already
merged at the tip). The evidence spine the review re-derived
stays SOUND: the sha256-paired canonical log, the five `w15
cfg rd` ID-probe landings, the `w13 pci done` arithmetic
closure, the all-zero negotiation/door census honestly
carried, and the mid-initcall park at `Serial: 8250`. Every
`defect_*_w15nb_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w15_net_bind.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W15NB-REV-1 (m) -- the cfg-rd offsets now quote the
  transcript verbatim and name the real registers.** The
  committed log prints decimal offsets (`print_u64` is
  base-10, vmm_smoke/src/main.rs): `off=10` is cfg byte 0x0A
  (the class-code word, v=0x200 = class 0x02 network /
  subclass 0x00 ethernet) and `off=14` is 0x0E (the
  header-type byte, v=0). The ADR's measured-run bullet now
  quotes `off=10`/`off=14` verbatim, names both registers,
  and marks the probe ID-only (vendor:device dword, class
  word, vendor word, device word, header byte -- enumeration
  stopped before BAR space was ever read); the lane doc's
  transcript annotation names the same registers. The
  hex-rewritten offset forms and the BAR-field label are
  gone from the ADR, lane doc, impl sidecar, impl pins, and
  the impl TRACK-U row. `corr_rev1_cfg_offsets_verbatim`
  re-derives the base-10 printer, the committed decimal
  lines, the ban, and the corrected naming.
- **F-W15NB-REV-2 (m) -- bound (i) re-scoped to what the log
  proves.** The committed log records `PCI: Using host
  bridge windows from ACPI` (windows consumed, not absent)
  + `PCI: Using E820 reservations for host bridge windows`,
  then the guest dead-parked mid-initcall at `Serial:
  8250/16550` before ANY config-space write ran on ANY
  function (`cfc_wr=0`, zero `w15 cfg wr` prints). The ADR,
  lane doc, and impl sidecar now state `cfc_wr=0` is fully
  explained by the pre-write-phase park and that
  host-bridge window usability was never exercised on this
  run -- the unusable-window mechanism is gone.
  `corr_rev2_acpi_window_scoped` re-derives the ordering
  windows-consumed < park < zero-write ledger straight from
  the committed log, plus the ban and the scoping wording.
- **F-W15NB-REV-3 (n) -- the test count re-derived.** The
  impl pin file carries ten `#[test]` fns (the PR body +
  commit both said 10); the lane doc's "Nine tests", the
  impl sidecar's "9 tests", and the impl TRACK-U row's "9
  tests" all read ten now.
  `corr_rev3_test_count_rederived` recounts the file live
  and asserts both the ban and the corrected count on all
  three surfaces.
- **F-W15NB-REV-4 (n) -- the LOC figure re-derived.** The
  impl sidecar's EXPECTED-RED note now quotes the live
  `git diff --numstat 892c9e006..904c2ec15 --
  vmm_smoke/src/linux_leg.rs` figure: +422 insertions / -28
  deletions (the review's +423/-29 was itself off by one on
  each side -- the sidecar carries the re-derived live
  pair). `corr_rev4_loc_figure_rederived` runs the numstat
  and asserts the sidecar quotes it, and that the stale
  figure is gone.

## Discipline kept

- The defect pins assert the correct state and flipped
  green with zero edits to `r_rev_w15_net_bind.rs`; the
  review doc's findings are byte-stable under the
  append-only corrective addendum (four CLOSED rows).
- Doc/sidecar/TRACK-U literal fixes only -- zero
  `kernel/src`, `shared/`, `tools/`, and `vmm_smoke` bytes
  on this lane (nothing the guest observes; the reviewed
  milestone stands untouched).
- This pin file carries no central-table census strings,
  so the review file's frozen `users` count stays green --
  zero review-file edits means no re-aim is possible from
  this side.
- The rev pin's own `rows == 617` census literal is FROZEN
  and goes expected-red at this lane's tip (621 + this row
  = 622) -- classified, not chased; same class as the
  ledger-census literals other sibling pins carry.
- US-ASCII on every authored line; `rustfmt
  +nightly-2026-09-02 --edition 2021` clean on the new pin
  file.

## Gates

- serial host suite (`R01A_HOST_REPO_ROOT` +
  `RUST_MIN_STACK`, run from /tmp -- the repo's build-std
  config must not apply): this lane's pins + all four
  `defect_*_w15nb_rev*` green; the rev lane's other pins
  green except its frozen row-census literal (expected-red,
  named above) and the usual census-drift class.
- `tools/check-abi-freeze.sh`: PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`:
  clean (no vmm_smoke edits on this lane).
- rustfmt on `r_corr_w15_net_bind.rs`: clean.
- US-ASCII asserted in `corr_bookkeeping` for the pin
  file, this doc, and the review doc.
