# REVIEW - `w13-pic-8259` (PR #146 -> `wave1/integration`)

**Verdict: REVISE** - 0 critical / 1 major / 6 minor / 4 notes.

Reviewed at the fused head: lane `feat/w13-pic-8259` @ `1febfe6a4`
merged with `origin/wave1/integration` @ `72db1020e` (review merge
`465db2e9a`, zero conflicts - the lane was exactly one commit behind
the wave tip). Every claim below was re-derived from the merged
source and, where the claim is behavioral, re-executed against a
standalone harness compiling `vmm_smoke/src/boot/pic.rs` directly.
Nothing in the PR text, ADR, lane doc, or sidecar was trusted.

## Scope of the claim

The lane adds a dual i8259A PIC pair to `vmm_smoke`
(`vmm_smoke/src/boot/pic.rs`, 551 lines): per-unit ICW1-4 init
sequencer, OCW1 IMR, the OCW2 EOI/rotation matrix, OCW3
read-select/special-mask/poll, IRR/ISR/IMR fully-nested resolution
with a rotation floor, the slave->IR2 cascade with an empty-slave
spurious answer, ELCR stores at `0x4D0`/`0x4D1`, and an `out: u16`
delivery latch drained under the leg's RFLAGS.IF gate into the
shared `vm_inject_interrupt` door. `linux_leg` instantiates
`PicPair` beside `pit`/`rtc`, feeds it the PIT ch0 / RTC IRQ8 edges
(same edges the IO-APIC sees) while `!hpet.legacy_irq0_claimed()`,
arms the six PIC/ELCR ports in the CF8/CFC dispatch, and prints a
`w13 done:` census. ADR `docs/adr/W13_PIC_8259.md`, lane doc
`docs/tracku/W13_PIC_8259.md`, pins
`kernel/tests/r01a-host/src/r_w13_pic_8259.rs` (20 `#[test]`).

## Re-derivation per axis

### 1. Merge + surface - clean

- Fused head carries lane head + wave tip; zero committed conflict
  markers in the lane's files (pinned).
- Lane diff touches only `vmm_smoke/`, `docs/`, `kernel/logs/`,
  `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `kernel/tests/r01a-host/`. **Zero `kernel/src` + `shared/` bytes**
  (verified: `git diff <impl-base>..HEAD -- kernel/src shared` empty);
  abi-freeze gate PASS.
- `stage_span` carry-forward verified: `init/src/loader.rs:2330-2331`
  holds `base: 3888, limit: 3964`, byte-identical between lane head
  and wave tip (the lane did not silently edit it; 0-line diff both
  directions).

### 2. ICW sequencer - mostly honest, one asymmetric hole (F-1)

- ICW1 opens `expect = ICW2 [|ICW3] [|ICW4]` and resets
  IRR/ISR/IMR/read-select/SMM/poll/AEOI/`low`/`init_done`
  (pic.rs:166-189) - matches silicon's ICW1 reset.
- SNGL=1 skips ICW3; IC4=0 retires after ICW3; ICW2 low-3 masked
  (8-align) - all re-derived green.
- **F-W13PIC-REV-1 (M)**: the model's own contract says
  "Mid-ICW-sequence units hold INT deasserted like silicon"
  (`Pic::winner` doc + the `expect != 0` gate at pic.rs:154) - but
  that gate only protects the *slave* path
  (`resolve()` consults `slave.winner()` at :466/:485). The master's
  resolve loop (:469-529) reads `master.irr & !master.imr` with **no
  `expect` check**: any device edge landing between the master's ICW1
  and ICW2 resolves immediately against `icw2 = 0` and latches
  vector `0 | line` = CPU exception vectors 0-7, which the leg then
  injects through `vm_inject_interrupt` as ordinary interrupts. The
  lane's own pins bake the wrong shape: `reset_state_and_uninit_delivery`
  asserts `take_pending() == Some((0, 0))` (vector 0 delivered from a
  never-initialized pair) and `cascade_default_is_ir2` asserts
  `Some((8, 0))`. Reproduced: ICW1 0x11 to master, then `raise_line(0)`
  delivers `(0, 0)` before any ICW2 landed.

### 3. OCW decode + arbitration - sound except SMM overshoot (F-3)

- OCW2 matrix (nonspecific/specific EOI, rotate-on-EOI both forms,
  set-priority, rotate-in-AEOI set/clear, reserved NOP) re-derived
  with an independent scenario - green.
- Priority `rank()`/`top_line()`/`in_service_rank()` arithmetic and
  the fully-nested preempt-only-if-strictly-higher rule - green.
- **F-W13PIC-REV-3 (m)**: special-mask mode releases the *whole*
  in-service gate - `winner()`/resolve skip the rank check entirely
  when `special_mask` is set (pic.rs:158/:479). On silicon SMM
  releases the lines *not* in service; the in-service level itself
  stays masked. Reproduced: IR0 in service, re-raise IR0, OCW3
  `0x68` -> `(0, 0x20)` delivered a second time.

### 4. Cascade + spurious - two defects (F-4, F-5)

- Cascade direction, two-step EOI (slave then master IR2), and
  slave-base vector arithmetic - green on the manual-EOI path.
- **F-W13PIC-REV-4 (m)**: the cascade re-arm is head-only -
  `resolve()` runs `master.irr |= 1 << cascade` once before the loop
  (:465-468), never inside it. With master AEOI the cascade ISR bit
  clears in the same pass that consumed it; a second pending slave
  line then sits in the slave IRR with no re-armed IR2 -
  `int_asserted() == false` while a deliverable request exists
  (lost-INT). Reproduced: slave masked, raise IRQ8+IRQ9, unmask ->
  only `(8, 0x28)` drains; IRQ9 stranded.
- **F-W13PIC-REV-5 (m)**: the empty-slave IR2 resolve answers with
  the *master's* spurious shape `(7, master.icw2 | 7)` (:507-515).
  On silicon the master's INTA on the cascade line hands off to the
  slave, and the *slave* answers its own `icw2 | 7` - the
  architected spurious IRQ15, vector `0x2F` under the Linux init,
  reported as line 15. The model emits `(7, 0x27)` and the pin
  `spurious_irq7_on_empty_cascade` bakes it.

### 5. Poll + ELCR + single-mode - defects (F-7, F-8, F-9)

- **F-W13PIC-REV-7 (m)**: the OCW3 poll-read is inert - `read_cmd`'s
  poll arm (:270-279) returns `0x80 | top_line(irr & !imr)` with no
  in-service arbitration and no ISR commit. On silicon the poll-read
  is an INTA: it applies full arbitration (a line blocked behind the
  in-service stack is *not* reported) and commits the reported line's
  ISR bit while consuming its IRR bit. Reproduced both directions:
  isr0 + pending irr4 -> reads `0x84` though nothing is deliverable;
  unblocked pending line -> reads `0x8x` yet IRR stays latched and
  ISR never commits. `poll_command_answers_pending` bakes the inert
  answer.
- **F-W13PIC-REV-8 (n)**: `write_elcr`/`read_elcr` (:437-454) store
  and return all eight bits verbatim - ELCR0 bits 2:0 (IRQ0/1/2
  trigger select) are hardwired edge (read 0) on the platform
  silicon; a guest ELCR probe reads back its own writes. The lane's
  `elcr_round_trip` writes `0xF8`/`0xE0` - bits already 0 - so it
  never exercises the dishonest bits.
- **F-W13PIC-REV-9 (n)**: `cascade_line()` (:370-376) collapses
  three distinct states - ICW3 not yet landed, SNGL=1 (no cascade
  word ever written), ICW3=0 programmed (no slave attached) - into
  one IR2 default. A guest that declared the master single still
  gets slave deliveries through a phantom IR2. Reproduced: master
  ICW1 `0x12` (SNGL, IC4=0), ICW2, then `raise_line(8)` delivers
  `(8, 0)`.

### 6. Latch lifecycle - one defect (F-2)

- **F-W13PIC-REV-2 (m)**: ICW1 resets IRR/ISR/IMR (:179-181) but
  never the `out` latch (:294) - a resolved-but-undrained delivery
  survives a guest re-init and still injects; worse,
  `take_pending` recomputes the vector from the *new* ICW2 while
  `last` records the old - a phantom INT the request file no longer
  backs. Reproduced: raise -> out=0x0001 -> master ICW1 -> bit
  survives; same on the slave half (out=0x0100 survives slave ICW1).

### 7. Wiring + injection door - mostly honest, one dead input (F-6)

- PIT ch0 -> `pic.raise_line(PIC_IRQ_PIT)` and RTC IRQ8 ->
  `pic.raise_line(PIC_IRQ_RTC)` sit beside the IO-APIC asserts under
  `!hpet.legacy_irq0_claimed()` (linux_leg.rs:2194-2204) - the
  "both sinks see the line" contract holds *there*.
- **F-W13PIC-REV-6 (m)**: the HPET leg-rt fire loop feeds only the
  IO-APIC - `ioapic.assert_line(f.pin)` at :2214 has no PIC twin.
  On silicon, leg-rt drives the IRQ0/IRQ8 wires to *both* the 8259A
  and the IO-APIC; the pair's IR0/IRQ8 inputs go dead exactly when
  the HPET owns the legacy lines - the reverse of the lane's own
  "same edge feeds both sinks" rationale.
- Drain path reuses the merged `vm_inject_interrupt` door inside the
  same `rf & 0x200` IF-gated block, ioapic-first-then-pic
  (:2331/:2348) - no second interrupt path. Green.
- INTx documented-unbound verified against code, not doc:
  `virtio/pci.rs:420` writes `cfg[CFG_IRQ_PIN] = 0` - no level source
  exists; the edge-only named bound is honest.
- Port arms: all six (0x20/0x21/0xA0/0xA1/0x4D0/0x4D1) present in
  both write (:2442-2453) and read (:2580-2591) dispatch. Green.
- Census print `w13 done: pic_raises= pic_injects= pic_out=
  pic_spurious= pic_imr=` (:3311-3319). Green (print exists;
  counter semantics have drift - F-11).

### 8. The 20 pins - all pass at head; two bake wrong shapes

All 20 `#[test]` in `r_w13_pic_8259.rs` re-run green at the fused
head; none is vacuous in the assert-on-constant sense
(`PIC_CASCADE_DEFAULT == 2` is a const pin but the same test also
drives the model). However two pins *name the defect as the
correct shape*: `reset_state_and_uninit_delivery`/`cascade_default_is_ir2`
pin F-1's mid-init vector-0 delivery, `poll_command_answers_pending`
pins F-7's inert poll, and `spurious_irq7_on_empty_cascade` pins
F-5's wrong-unit spurious answer - those assertions will correctly
flip under the corr lane.

### 9. ADR / lane doc / K-log / census

- ADR `docs/adr/W13_PIC_8259.md`: claims checked against code -
  INTA-vs-resolve equivalence framed as observable ordering (honest),
  named bounds match the model header. The ADR's cascade section
  states the master answers `ICW2|7` on an empty-slave IR2 - that is
  the spec-wrong behavior of F-5 written down as design.
- Lane doc `docs/tracku/W13_PIC_8259.md:99` and TRACK-U row 930 both
  claim **"16 tests"**; the pin file carries **20** `#[test]`.
  **F-W13PIC-REV-10 (n)**.
- K-log claims in `kernel/logs/solo-integration/w13-pic-8259.cmd.txt`
  verified line-by-line against the committed carrier log
  (`kernel/logs/w13-pic-8259/carrier-release.host-smp1-m512.log`):
  L5144/L5145/L5147/L7730 present verbatim; L65891 "tsc: Unable to
  calibrate against PIT" + L67756 "Calibrating delay loop" present;
  exactly 9x `__common_interrupt ... 0.48` + 1x `0.32`; zero
  `w13 inj`/`w13 done` lines; 74,206 total lines. No fabricated
  claims (contrast the w10 lane's log fabrication).
- **F-W13PIC-REV-11 (n)**: census/bookkeeping drift -
  (a) `write_data` sets `init_done` whenever `expect == 0`
  (:264-265), so a bare OCW1 to a never-initialized unit reports
  `initialized() == true` (no ICW1 ever landed); (b) `raises`
  counts `raise_line` calls including out-of-range `irq >= 16`
  that the match ignores; (c) `last` records the resolve-time
  vector while `take_pending` recomputes at drain - an ICW2
  rewrite between resolve and drain makes the census disagree
  with the injected vector.

## Findings

| id | sev | summary | defect pin |
|----|-----|---------|-----------|
| F-W13PIC-REV-1 | M | master resolves mid-ICW: `expect` gate absent from the resolve loop; vector-0 (icw2=0) deliveries on the reachable init window; slave path honors the gate - asymmetric | `defect_M_w13pic_rev1_master_holds_int_mid_icw` |
| F-W13PIC-REV-2 | m | `out` latch survives ICW1 (phantom INT: stale delivery drains under the new vector base) | `defect_m_w13pic_rev2_icw1_clears_out` |
| F-W13PIC-REV-3 | m | SMM releases the in-service line itself (whole-check skip) - an in-service level re-fires | `defect_m_w13pic_rev3_smm_keeps_in_service_masked` |
| F-W13PIC-REV-4 | m | head-only cascade re-arm strands a second pending slave line after an AEOI cascade delivery (lost INT) | `defect_m_w13pic_rev4_aeoi_cascade_rearm` |
| F-W13PIC-REV-5 | m | empty-slave IR2 resolve answers master-shaped `(7, icw2|7)`; silicon hands INTA to the slave which answers `(15, slave.icw2|7)` | `defect_m_w13pic_rev5_spurious_is_slave_answer` |
| F-W13PIC-REV-6 | m | HPET leg-rt fires never reach `pic.raise_line` - the pair's IRQ0/8 inputs die when HPET claims the lines | `defect_m_w13pic_rev6_hpet_fires_reach_pic` |
| F-W13PIC-REV-7 | m | poll-read is inert: no in-service arbitration, no ISR commit/IRR consume (the architected poll-read is an INTA) | `defect_m_w13pic_rev7_poll_is_inta` |
| F-W13PIC-REV-8 | n | ELCR0 bits 2:0 (IRQ0/1/2) read back written values - hardwired edge on silicon | `defect_n_w13pic_rev8_elcr_hardwired_bits` |
| F-W13PIC-REV-9 | n | `cascade_line()` collapse: SNGL/ICW3=0/unprogrammed all default IR2 - a declared-single master still delivers slave lines | `defect_n_w13pic_rev9_single_master_no_cascade` |
| F-W13PIC-REV-10 | n | "16 tests" miscount in lane doc :99 + TRACK-U row (20 actual) | `defect_n_w13pic_rev10_test_count` |
| F-W13PIC-REV-11 | n | census honesty: `init_done` on bare OCW1; `raises` counts irq>=16; `last` is resolve-time vs drain-time vector | `defect_n_w13pic_rev11_census_honesty` |

**Verdict: REVISE** - 0c/1M/6m/4n. The device model's core
(ICW sequencing, OCW2 matrix, fully-nested arbitration, cascade
direction, wiring into the merged inject door, evidence honesty)
is sound; the eleven defects are reachable states a guest driver
can hit, not speculation - each was reproduced against the merged
source, and each carries an expected-red pin asserting the correct
state (green only via production fixes on a corr lane; zero edits
to `r_rev_w13_pic_8259.rs`).

## Corrective addendum (corr-w13-pic-8259)

Corrective lane `corr/w13-pic-8259` (branched off this review's
head `21d5b0dff`) closed all eleven findings in `vmm_smoke` +
docs/pins -- zero edits to `r_rev_w13_pic_8259.rs`, zero edits
to the findings above. Each defect pin now passes:

| id | status | fix (evidence) |
|----|--------|----------------|
| F-W13PIC-REV-1 | CLOSED | `resolve()` gates on `master.init_done` (subsuming the mid-ICW `expect` window): an uninitialized or mid-sequence master holds the whole pair's INT deasserted; edges latch IRR and deliver once init lands -- no `icw2 = 0` deliveries. `init_done` itself is set only when an ICW sequence completes (F-11), so the gate is silicon-shaped, not a bare flag. |
| F-W13PIC-REV-2 | CLOSED | ICW1's request-file reset retires that unit's `out` half (`out &= 0xFF00` on master ICW1, `&= 0x00FF` on slave ICW1) -- a resolved-but-undrained delivery can no longer drain as a phantom INT under the new ICW2 base. |
| F-W13PIC-REV-3 | CLOSED | the special mask masks the in-service level itself -- `cand &= !isr` in both `winner()` and the master resolve loop, matching silicon (SMM releases only the lines NOT in service). |
| F-W13PIC-REV-4 | CLOSED | the cascade re-arm (`master.irr |= 1<<c` while the slave holds a deliverable request and master IR2 is not in service) now runs inside the resolve loop every iteration -- under AEOI a second pending slave line re-presents IR2 in the same pass. |
| F-W13PIC-REV-5 | CLOSED | an empty-slave cascade resolve commits nothing on the slave and latches `out |= 1<<15`; `take_pending` answers `(15, slave.icw2 | 7)` = `(15, 0x2F)` -- the architected spurious IRQ15, the slave's own answer. |
| F-W13PIC-REV-6 | CLOSED | the HPET leg-rt fire loop twin-raises the pair: routes onto pins 2/8 feed `pic.raise_line(PIC_IRQ_PIT/PIC_IRQ_RTC)` beside `ioapic.assert_line(f.pin)`, so the IRQ0/IRQ8 wires live while `legacy_irq0_claimed()` holds. |
| F-W13PIC-REV-7 | CLOSED | the OCW3 poll-read is an INTA: init-gated, same in-service arbitration as delivery (a blocked line reports 0), and the reported line commits IRR -> ISR. |
| F-W13PIC-REV-8 | CLOSED | ELCR0 writes mask `v & 0xF8` -- IRQ0/1/2 trigger-select bits hardwired edge; reads return 0 for them. |
| F-W13PIC-REV-9 | CLOSED | `cascade_line()` returns `Option<u8>`: `None` for SNGL or ICW3 = 0; `PIC_CASCADE_DEFAULT` removed -- a declared-single master never delivers slave lines. |
| F-W13PIC-REV-10 | CLOSED | lane doc :99 + the TRACK-U `w13-pic-8259` row re-aimed to "20 tests" (the pin file's real count). |
| F-W13PIC-REV-11 | CLOSED | `init_done` only on a completed ICW sequence (a bare OCW1 no longer reports init); `raises` counts only lines that latch (irq >= 16 ignored, not counted); `last` records the drain-time vector -- the vector actually injected. |

Corr pins `kernel/tests/r01a-host/src/r_corr_w13_pic_8259.rs`
behaviorally re-derive each fix; corr doc
`docs/tracku/W13_PIC_8259_CORR.md` carries the per-finding
closure table; gate tails in
`kernel/logs/solo-integration/corr-w13-pic-8259.cmd.txt`.
