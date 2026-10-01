# CORR lane: w13-pic-8259 corrective (rev-w13-pic-8259)

Lane `corr/w13-pic-8259`, branched off `rev/w13-pic-8259` head
`21d5b0dff` (already fused with `origin/wave1/integration`
@`72db1020e`), PR into `wave1/integration`. Closes all eleven
findings of `docs/reviews/REVIEW_W13_PIC_8259.md` (**REVISE --
0c/1M/6m/4n**; review PR #148 of impl lane PR #146 @`1febfe6a4`,
reviewed at the fused head `465db2e9a`). The eleven
`defect_*_w13pic_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w13_pic_8259.rs` assert the
fixed shapes and flip green with **zero edits** to the review
file or the review doc's findings (a corrective addendum marks
each CLOSED).

## What landed

- **F-W13PIC-REV-1 (M)** -- *the master resolved mid-ICW.*
  `resolve()` never gated on the master's init state: an edge
  landing between master ICW1 and ICW2 resolved against
  `icw2 = 0` and injected a CPU-exception vector through the
  merged door (the lane's own pins had baked `Some((0,0))` /
  `Some((8,0))` as correct). `resolve()` now gates on
  `master.init_done` -- an uninitialized or mid-sequence master
  holds the whole pair's INT deasserted like silicon; edges
  latch IRR and deliver once the sequence completes. `init_done`
  is set only when an ICW sequence actually completes (F-11), so
  the gate covers both the never-initialized and the mid-ICW
  window.

- **F-W13PIC-REV-2 (m)** -- *`out` survived ICW1.* ICW1 resets
  the request file but not the resolved-delivery latch: a stale
  vector injected under the NEW ICW2 base -- a phantom INT the
  request file no longer backed. ICW1 now retires that unit's
  `out` half alongside IRR/ISR/IMR (`out &= 0xFF00` on master
  ICW1, `&= 0x00FF` on slave ICW1), matching the silicon reset
  semantics.

- **F-W13PIC-REV-3 (m)** -- *SMM re-fired the in-service line.*
  `special_mask` skipped the whole in-service rank check, so a
  line already in service re-fired on re-raise. On silicon SMM
  releases only the lines NOT in service -- the in-service level
  itself stays masked. Both `winner()` and the master resolve
  loop now apply `cand &= !isr` under SMM.

- **F-W13PIC-REV-4 (m)** -- *head-only cascade re-arm.* The
  re-arm ran once at resolve() head; after an AEOI cascade
  delivery consumed master IR2 in-pass, a second pending slave
  line stranded in the slave IRR with `int_asserted() == false`
  -- a lost INT. The re-arm now runs inside the loop every
  iteration, so the second line re-presents IR2 in the same
  resolve pass (and after manual EOI clears the in-service
  cascade line, the next resolve pass re-presents it).

- **F-W13PIC-REV-5 (m)** -- *master-shaped spurious answer.* An
  empty-slave IR2 resolve answered `(7, master.icw2|7)`. On
  silicon the cascade INTA hands off to the slave, which answers
  its own spurious shape: the empty-cascade resolve now latches
  `out |= 1<<15` and `take_pending` computes
  `(15, slave.icw2|7)` = `(15, 0x2F)` -- the architected spurious
  IRQ15 -- with no slave ISR commit, counted in `spurious`.

- **F-W13PIC-REV-6 (m)** -- *HPET leg-rt fires never reached the
  pair.* The fire loop fed only `ioapic.assert_line(f.pin)`;
  while `legacy_irq0_claimed()` holds, the pair's IRQ0/IRQ8
  inputs saw nothing -- the lane's own "same edge feeds both
  sinks" contract broken on exactly the route that claims the
  lines. The loop now twin-raises the PIC on the wires the pin
  maps to: pin 2 -> `PIC_IRQ_PIT`, pin 8 -> `PIC_IRQ_RTC`.

- **F-W13PIC-REV-7 (m)** -- *the poll-read was inert.* OCW3 poll
  armed a flag whose read answered `0x80|line` straight from the
  IRR with no in-service arbitration and no ISR commit -- on
  silicon the poll-read IS an interrupt acknowledge. The
  poll-read now applies the same arbitration a delivery uses
  (init gate, mask, in-service block, SMM masking only the
  in-service level) and commits the reported line IRR -> ISR.

- **F-W13PIC-REV-8 (n)** -- *ELCR0 hardwired bits.* IRQ0/1/2
  trigger-select is hardwired edge on platform silicon; the
  model stored all bits verbatim. ELCR0 writes now mask
  `v & 0xF8`; reads return 0 for bits 2:0.

- **F-W13PIC-REV-9 (n)** -- *declared-single cascade collapse.*
  `cascade_line()` folded SNGL, ICW3 = 0, and never-programmed
  into one IR2 default, so a master the guest declared single
  still delivered slave lines through a phantom cascade. It now
  returns `Option<u8>` -- `None` when `single || icw3 == 0` --
  and `PIC_CASCADE_DEFAULT` is gone.

- **F-W13PIC-REV-10 (n)** -- *"16 tests" miscount.* The lane doc
  and the TRACK-U row claimed 16 tests against a 20-test pin
  file; both re-aimed to 20.

- **F-W13PIC-REV-11 (n)** -- *census honesty.* (a) `init_done`
  set on a bare OCW1 (no ICW ever run) so `initialized()`
  reported a pair no sequence produced -- OCW1 is now IMR-only,
  `init_done` latches only when the expected ICW stream retires;
  (b) `raises` counted `irq >= 16` calls the model ignores --
  only lines that actually latch count now; (c) `last` recorded
  the resolve-time vector while the drain recomputed it -- the
  drain-time vector is recorded now, the one actually injected.

## Lane-pin re-aims

`r_w13_pic_8259.rs` literals that pinned the defective shapes
carry `/* Re-aim (corr-w13-pic-8259): ... */` markers: the
reset-state pin asserts pre-init silence + drop-not-defer
semantics, the spurious pin asserts `(15, 0x2F)`, the cascade
pin asserts the declared-single refusal, the poll pin asserts
INTA arbitration, the ELCR pin asserts the hardwired bits, and
the bookkeeping row census reads 562.

## Scope guard

`vmm_smoke/` (pic.rs model + linux_leg.rs twin raise), the lane
pin file `r_w13_pic_8259.rs` (re-aimed literals), the corr pin
file `r_corr_w13_pic_8259.rs` (new), the ADR + lane doc re-aims,
the review doc addendum, TRACK-U +1 END row, lib.rs sorted
MODS/ROWS admits + END decl -- zero `kernel/src` / `shared/`
bytes; `tools/check-abi-freeze.sh` passes at this head. Zero
edits to `r_rev_w13_pic_8259.rs` or to the review doc's
findings.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib -- --test-threads=1` -- the eleven defect pins green, the
  lane's 20 pins green, the corr's 13 pins green; remaining
  failures are sibling census literals (classified in the
  sidecar, not chased -- incl. the rev lane's own
  `review_evidence_and_bookkeeping` row census 561 -> 562,
  integrator-owned expected-red like every prior corr lane).
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none` -- clean.
