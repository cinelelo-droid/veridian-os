# W13-SELF-IPI CORR -- corrective closure of rev-w13-self-ipi

Lane `corr/w13-self-ipi`. Closes all eight findings of the hostile
review `rev-w13-self-ipi` (`docs/reviews/REVIEW_W13_SELF_IPI.md` --
REVISE 0c/0M/1m/7n; review PR #156 of impl lane PR #152
@`06e1b4f11`, reviewed at the fused head `623833c1e`). Branched off
the review head `5246ed0e9` and fused with
`origin/wave1/integration`. Every `defect_*_w13sipi_rev*` pin
flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w13_self_ipi.rs` and zero edits
to the review doc's findings (append-only corrective addendum).

## Per-finding closure

- **F-W13SIPI-REV-1 (m) -- ICR latches bypass the enable gates.**
  The whole ICR peek/take surface (`pending_nmi`, `pending_ipi`,
  `peek_nmi`, `peek_ipi`, `take_nmi`, `take_ipi`) now gates on
  `icr_enabled()`: `IA32_APIC_BASE` bit 11 -- or the x2APIC bit the
  guest paired it with (an EN=0/EXTD=1 store is a silicon-illegal
  combination the model carries verbatim but reads as live for
  this door) -- AND the guest's *programmed* `SVR` bit 8.
  `svr_programmed` is set by an explicit `LAPIC_SVR` MSR write or
  by a provable nonzero `MMIO_SVR` value at poll time -- an
  all-zero stub page is indistinguishable from never-programmed
  and does not mark. The never-programmed fixture window reads
  live (the bound `Lapic::new()` pins all stand up); an explicit
  `write(LAPIC_SVR, 0)` closes the surface without clearing the
  latch -- the send is latent and delivers on re-enable.
  `due()`'s own gate is untouched (raw `SVR` bit 8, unprogrammed =
  parked -- pin-locked by `r_rev_w10_guest_tick`).
- **F-W13SIPI-REV-2 (n) -- `ill` double-counts.** `note_icr`
  counts by defined precedence: malformed (`illegal`) preempts
  every other bucket; then undecoded destination; then remote;
  then the delivery-mode dispatch. One send, one bucket -- the
  tally is a partition (`sum == seen` for every drive). The
  `illegal` count never gates delivery: a trigger-level non-INIT
  send still latches its vector per spec-edge (silicon ignores
  the bit); vector<16 and reserved DM=3 stay unlatchable.
- **F-W13SIPI-REV-3 (n) -- cluster sends were "remote".**
  `icr_self_targeted` now returns `IcrDest { Bsp, Remote,
  Undecoded }`: a DFR-cluster logical send (`dfr >> 28 != 0xf`)
  resolves `Undecoded` -- the destination set is UNRESOLVED on
  this flat model and may well carry the BSP's cluster bit. New
  `icr_undecoded` census field; the leg print gains ` und=`
  between `rem=` and `ill=`; the ADR's "counted as parked" claim
  is re-aimed to the real counter. Lane pin
  `targeted_destination_decode` re-aimed: remote stays 3,
  undecoded takes the cluster send.
- **F-W13SIPI-REV-4 (n) -- ICR read-back drops the hi half +
  echoes DS.** `write(LAPIC_ICR)` stores the destination half in
  the new `icr_hi` field (the MMIO ICRH fold stores it the same
  way); `read(LAPIC_ICR)` returns `icr_hi << 32 | (lo &
  !(1 << 12))` -- both halves round-trip and delivery-status bit
  12 is masked RO-idle on read, stored but never echoed.
- **F-W13SIPI-REV-5 (n) -- lane doc misdecodes `v=0x88500`.**
  Doc-only re-aim in `docs/tracku/W13_SELF_IPI.md`: the logged
  send is an INIT send (DM=5) with shorthand all-including-self
  (2), level=0 (the deassert shape), trigger=1 -- not
  "INIT-assert, shorthand self". The parked disposition was
  right; the description now matches the decode.
- **F-W13SIPI-REV-6 (n) -- drain-time LVTT vector.** `tick()`
  latches `due_vec` at fire time on both legs (TSC-deadline
  comparator and TMCCT debit); `due_vector`, `peek_due` and
  `take_due` return the latched vector. Silicon: the IRR bit IS
  the fire-time vector -- a reprogrammed LVTT can no longer move
  a pending fire. `due()`'s gate (pending + bit11 + SVR8 + live
  LVTT mask/vector re-check) is unchanged.
- **F-W13SIPI-REV-7 (n) -- drift fixes unpinned.** The lane pin
  `self_delivery_reaches_inject_door` now anchors both named
  fused-tip drift fixes verbatim: `leg.contains("LAPIC_STUB_GPA
  + 0x1000")` (the flat-window bound over the stub page) and
  `leg.contains("W9_LOGBUF_PAGE")` (the w9 census .bss statics).
  A revert trips the pin.
- **F-W13SIPI-REV-8 (n) -- vec 16..31 rides ty=3 unnamed.** The
  ADR gains a named bound: Fixed/LowestPriority IPI vectors
  16..31 that the decode admits ride the shared
  `vm_inject_interrupt` door's `vector < 32` -> ty=3
  (hardware-exception) encoding; silicon would deliver them as
  normal interrupts; the guest's real IPI traffic sits >= 32.

## Discipline kept

- Same door: no second inject path; the F-4
  peek->commit->consume ordering is preserved (gates refuse the
  offer, they never consume).
- Lane-pin re-aims carry `/* Re-aim (corr-w13-self-ipi): ... */`
  tags: `targeted_destination_decode` (cluster -> undecoded) and
  `level_trigger_decode` (partition: malformed counts `illegal`
  alone, spec-edge latch asserted).
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/` bytes.
- Sibling drift expected-red, classified in the sidecar, not
  chased: `r_rev_w10_guest_tick::rev_bookkeeping_end_and_census`
  (`rows == 565` literal predates this row),
  `r_rev_w13_pic_8259::review_evidence_and_bookkeeping` row census,
  and `r_w13_self_ipi::evidence_and_bookkeeping`'s END-row/END-mod
  asserts (successor append; the `successor_admits` hatch
  convention covers it).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- serial suite; own 10 pins + all 8 defect pins green.
- `bash tools/check-abi-freeze.sh` -- zero kernel/src + shared/
  drift; no amendment needed.
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none`.
- `rustfmt --check` on touched files.

Verbatim tails + ledger in
`kernel/logs/solo-integration/corr-w13-self-ipi.cmd.txt`. PR base
`wave1/integration`, title `corr-w13-self-ipi: ×8`.
