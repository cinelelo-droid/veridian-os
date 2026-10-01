# W13-UART16550-RX CORR -- corrective closure of rev-w13-uart16550-rx

Lane `corr/w13-uart16550-rx`. Closes all five findings of the
hostile review `rev-w13-uart16550-rx`
(`docs/reviews/REVIEW_W13_UART16550_RX.md` -- REVISE 0c/0M/1m/4n;
review PR #159 of impl lane PR #155 @`bb71fc24f`, reviewed at the
fused head `3c683793a`). Branched off the review head `10946ba6c`
and fused with `origin/wave1/integration`. Every
`defect_*_w13urx_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W13URX-REV-1 (m) -- MCR read-back echoed all 8 bits.**
  `uart16550.rs` gains `pub const MCR_MASK: u8 = 0x1F` and the
  `reg_write` offset-4 arm stores `v & MCR_MASK` -- the silicon
  MCR is a 5-bit latch (DTR/RTS/OUT1/OUT2/LOOP); bits 5..7 read 0
  instead of echoing the write. `out 0x3FC, 0xFF` now reads 0x1F;
  each defined bit still latches and reads back verbatim
  (behavioral re-derivation in
  `r_corr_w13_uart16550_rx::corr_rev1_mcr_5bit_latch`, and the
  defect pin `defect_m_w13urx_rev1_mcr_5bit_readback` flips).
  The unit's doc header names the +4 cell a 5-bit latch.
- **F-W13URX-REV-2 (n) -- IRQ4 reached only the IO-APIC.**
  On silicon the ISA IRQ4 line wires BOTH interrupt sinks in
  parallel -- the master 8259's IR4 input and the IO-APIC's GSI4
  RTE -- the twin-raise convention the fused leg's own PIT/RTC
  lines already follow (`pic.raise_line` beside
  `ioapic.assert_line`). The leg's UART edge block now calls
  `pic.raise_line(pic::PIC_IRQ_UART)` (new `PIC_IRQ_UART: u8 = 4`
  constant beside `PIC_IRQ_PIT`/`PIC_IRQ_RTC` in `pic.rs`)
  alongside `assert_line(UART_IRQ_PIN)`: a PIC-mode guest with
  RTE[4] masked and IMR IR4 unmasked receives IRQ4 through the
  8259 pair (re-derived behaviorally --
  `corr_rev2_uart_irq4_pic_twin_raise` drives the init sequence
  and resolves the raise to `(4, 0x24)` on INT; a masked IR4
  parks in IRR). The lane doc's "pin 4's source replaces this
  door's RTE route" sentence and the ADR's "named follow-up
  input" bullet are re-worded to the parallel-sink truth (the
  parked-claim list drops PIC-pin binding -- it is landed, not
  parked); the leg comment names the parallel sink.
- **F-W13URX-REV-3 (n) -- the w4 loader cell was orphaned.**
  The lane's `expected_count("init/src/loader.rs")` re-aim left
  `r_w4_bzimage_consumer`'s 4_745 literal red at the lane's own
  tip, unlisted in the lane sidecar. The fused tip already heals
  the literal to the re-derived 4_860 (`/* Re-aim
  (rev-w13-uart16550-rx fuse): ... */` on the assert, matching
  the live recount); the lane sidecar's SIBLING DRIFT section now
  names `r_w4_bzimage_consumer` verbatim. Closure re-derived by
  `corr_rev3_orphaned_w4_cell_named`: the tag stands, the literal
  equals `crate::expected_count("init/src/loader.rs")`, and the
  sidecar names the orphan.
- **F-W13URX-REV-4 (n) -- `con::uart_in` pinned-but-unrouted.**
  Per the review's first correct state, the dead surface is
  removed: `consumer.rs` drops `pub fn uart_in` and
  `UART_LSR_READY` (nothing called them -- the COM1 `in` dispatch
  routes every 0x3F8..=0x3FF offset through `uart_rx.reg_read`,
  and the defect pin forbids `con::uart_in(` in the leg).
  `r_w4_bzimage_consumer`'s fixed-reply asserts are re-aimed onto
  the model itself -- a fresh `Uart16550` reads LSR = 0x60
  (THRE|TEMT) and RBR = 0, the byte surface the removed function
  faked -- tagged `/* Re-aim (corr-w13-uart16550-rx): ... */`.
- **F-W13URX-REV-5 (n) -- `w13 irq4 out=` ordinals diverged.**
  The uart census block's IoOutcome->ordinal map is reordered to
  the enum's declaration order the hpet `w11 fire` block follows:
  Inject=1, Coalesced=2, MaskedDrop=3, PendLatch=4, DeliverNow=5,
  catch-all 6 (previously DeliverNow=2/PendLatch=3/Coalesced=5).
  Re-derived by `corr_rev5_census_out_enum_order` and the defect
  pin.

## Discipline kept

- Same door: no second inject path -- the twin-raise feeds the
  leg's existing `pic` unit in parallel, exactly the PIT/RTC
  pattern; the ioapic `assert_line` route is untouched.
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/` bytes.
- US-ASCII throughout; parked claims named verbatim.
- Review-file defect pins byte-stable; the review doc's findings
  are byte-stable under the append-only corrective addendum.
- Sibling drift expected-red, classified in the sidecar, not
  chased: `r_rev_w13_uart16550_rx::census_literals_rederived`
  (`rows == 574` literal predates this lane's END row),
  `r_w13_uart16550_rx::evidence_and_bookkeeping`
  (`rows == 563` literal predates this lane's END row -- the
  `successor_admits` hatch convention covers it),
  `r_w4_bzimage_consumer::w4_lane_grammar` (`rows == 565` same
  class), and
  `r_corr_w4_bzimage_consumer::evidence_and_bookkeeping` (R0_14
  kernel/src LoC census drift at the fused tip).

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- serial suite; own 7 pins + all 5 defect pins green.
- `bash tools/check-abi-freeze.sh` -- zero kernel/src + shared/
  drift; no amendment needed.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `rustfmt --check` on touched files.

Verbatim tails + ledger in
`kernel/logs/solo-integration/corr-w13-uart16550-rx.cmd.txt`. PR
base `wave1/integration`, title `corr-w13-uart16550-rx: ×5`.
