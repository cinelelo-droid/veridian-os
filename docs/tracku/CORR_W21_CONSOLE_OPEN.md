# W21-CONSOLE-OPEN CORR -- corrective closure of
# rev-w21-console-open

Lane `corr/w21-console-open`. Closes all six findings of the
hostile review `rev-w21-console-open`
(`kernel/logs/rev-w21-console-open/REVIEW-W21-CONSOLE-OPEN.md`
-- REVISE 0c/0M/3m/3n; review of impl PR #285, merged at
`wave1/integration` tip `17589c497` which carries the review
merge `dcec0e0b7`). Branched `corr/w21-console-open` off that
tip. Every `defect_*_w21co_rev*` pin flips green with zero
edits to `kernel/tests/r01a-host/src/r_rev_w21_console_open.rs`
and zero edits to the review doc's findings (append-only
corrective addendum).

## Per-finding closure

- **F-W21CO-REV-1 (m) -- the staged-byte accounting is honest.**
  The scripted total is 572 bytes (W13 12 + W14 232 + W15 186 +
  W20 52 + W17 90, re-derived from the const literals), the
  provably-drained bound is 508 (`reboot -f\n` is W17 bytes
  16..25; W17 sits last in the FIFO so it lands at stream
  offset 482+26 = 508), and the trailing 64 bytes (the
  `w17-rb-miss` / sysrq fallback door behind `reboot -f`) are
  unreachable by design once the reset commits -- verified in
  the committed log (`w17-rb-miss`, `w17-srq-miss`,
  `sysrq-trigger` all absent). The "ENTIRE ~596-byte staged
  stream drained" claim is corrected on
  `docs/tracku/W21_CONSOLE_OPEN.md` (:141-146), the impl
  sidecar, the TRACK-U impl row, and the review row's quoted
  claim; the corr pin re-derives the arithmetic from the
  script literals.
- **F-W21CO-REV-2 (m) -- the irq=0 mechanism is the verified
  one.** The fabricated "x86 ISA irqs are noprobe to
  `probe_irq_on`" claim is gone from
  `vmm_smoke/src/boot/uart16550.rs` (header + input-source
  block), `vmm_smoke/src/linux_leg.rs` (both feed-gate comment
  blocks and the script-const comments),
  `kernel/tests/r01a-host/src/r_w21_console_open.rs` (module
  header), `r_rev_w13_uart16550_rx.rs` and
  `r_rev_w14_console_echo.rs` (re-aim comments), the lane doc,
  the impl sidecar, and the TRACK-U row. The verified cause is
  named verbatim on each: irq4 was probeable and asserted once
  -- `w13 irq4 out=3` MaskedDrop at :41431, the probe-window
  THR poke -- but undeliverable (PIC guest-disabled :149 and
  RTE[4] masked), so `probe_irq_off` returned 0 and
  `8250_port.c:1264` wrote `port->irq = 0`.
- **F-W21CO-REV-3 (m) -- the transient-RDAI feed hazard is
  closed at the uart layer.** `rdai_armed()` alone is also
  true inside `autoconfig_irq`'s IER=ALL_INTR probe window
  (8250_port.c:1250; observed two windows of 2 and 20 serviced
  exits on the committed carrier run -- and `w13 script armed
  n=1` fired inside the first one, so the hazard is real, not
  theoretical) and the startup RBR flushes (:2278/:2312), both
  of which read-and-discard RBR. The fix is a quiescence
  predicate on the model: `rx_claimed()` requires IER.RDAI
  held for `RDAI_QUIESCE` (64 -- 3x+ the widest observed
  transient window) consecutive `advance()` ticks since its
  last edge; any RDAI edge in `reg_write` (arm or drop)
  restarts the hold, and the hold ticks at the top of
  `advance()` so empty-queue exits count. All ten feed gates
  (5 serviced + 5 park) add `rx_claimed()` after
  `rdai_armed()`. Driven live in
  `corr_rev3_transient_rdai_window_closed`: the claim opens at
  exactly the 64th armed tick, an RDAI drop closes it, a
  re-arm restarts the hold, and THREI churn is not an edge.
- **F-W21CO-REV-4 (n) -- the park-leg w13 feed prints the w13
  label.** `linux_leg.rs` park site now prints
  `w13 script armed n=` (two w13 arm prints total: serviced +
  park); the w15 label survives nowhere -- it only ever lived
  on the typo.
- **F-W21CO-REV-5 (n) -- the re-aim count is 11.** The lane
  doc's "9 sibling pin files" undercounted; a filesystem walk
  of `kernel/tests/r01a-host/src` (the corr pin re-derives it
  live) counts 11 sibling pin files carrying the
  `Re-aim (w21-console-open)` tag: r_w13_uart16550_rx,
  r_rev_w13_uart16550_rx, r_w14_virtio_blk_e2e,
  r_rev_w14_virtio_blk_e2e, r_rev_w14_console_echo,
  r_w15_net_bind, r_corr_w15_halt_wake, r_w16_pf_delivery,
  r_audit_merge18, r_w20_shell_interact, r_rev_w17_clean_reboot.
- **F-W21CO-REV-6 (n) -- the bound citation is qualified.**
  `serial_8250 bound 4:64-95` is a deinterleaved-only reading
  of /proc/tty/drivers (the three writers interleave the
  [guest] wire bytewise); the sidecar and TRACK-U citations
  now carry `deinterleaved` -- matching the qualifier the lane
  doc already used.

## What the lane touched

`vmm_smoke/src/boot/uart16550.rs` (the `rdai_hold` field, the
`RDAI_QUIESCE` bound, `rx_claimed()`, the RDAI-edge reset in
`reg_write`, the hold tick in `advance()`, header/comment
truth) and `vmm_smoke/src/linux_leg.rs` (`rx_claimed()` on all
10 feed gates, the w13 park label, gate comments) -- the only
production-adjacent bytes are the F-3 guard the review itself
scoped to vmm_smoke machinery. Zero `kernel/src`, `shared`,
`tools`, `init/src` bytes.

Honesty bound: the committed carrier log
(`kernel/logs/w21-console-open/carrier-release.host-smp1-m768.log`)
predates the guard -- it records the rdai_armed-only gate's
run. The quiescence term is proven in-suite (the corr pin
drives the hold lifecycle live) and is timing-additive only:
it delays the first staged byte by RDAI_QUIESCE exits after
the arm edge and can never feed inside a transient window.
A re-carrier run is not claimed here.

## Defect pins

`defect_m_w21co_rev1_stream_total_honest`,
`defect_m_w21co_rev2_irq0_mechanism_named`,
`defect_m_w21co_rev3_transient_rdai_window`,
`defect_n_w21co_rev4_park_arm_label`,
`defect_n_w21co_rev5_reaim_count`,
`defect_n_w21co_rev6_bound_cite_form` -- all six flip green via
the artifact fixes; zero pin-file edits.

Lane pin `kernel/tests/r01a-host/src/r_corr_w21_console_open.rs`
(8 tests); sidecar
`kernel/logs/solo-integration/corr-w21-console-open.cmd.txt`;
TRACK-U END row `| corr-w21-console-open |`; lib.rs x3 admits
(sorted MODS + sorted ROWS + END decl).
