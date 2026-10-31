# REVIEW - `w13-uart16550-rx` (PR #155 -> `wave1/integration`)

**Verdict: REVISE** - 0 critical / 0 major / 1 minor / 4 notes.

Reviewed at the fused head: lane `feat/w13-uart16550-rx` @ `bb71fc24f`
merged with `origin/wave1/integration` @ `f643e7bab` (review merge
`3c683793a`; conflict files resolved OURS-additive - the leg carries
both census splits, six sibling stage_span literals re-aimed to the
measured union band, TRACK-U/`.gitignore`/lib.rs unions). Every claim
below was re-derived from the merged source and the committed
188,422-line carrier log; the w10 review family fabricated log lines,
so every verbatim claim was grepped against the log itself and every
behavioral claim re-driven against the real `vmm_smoke` models
(`vmm_boot::uart16550::Uart16550`, `vmm_boot::ioapic_guest::IoApic`)
mounted host-side. Nothing in the PR text, ADR, lane doc, or sidecar
was trusted.

## Scope of the claim

The lane adds `vmm_smoke/src/boot/uart16550.rs` (373 lines): the full
8-register 16550 file - RBR drain + LSR.DR|OE + IER 4-bit latch +
computed IIR INT-ID priority + DLAB divisor steering + MCR.OUT2
gating INTR + MSR pin image 0xB0 + SCR probe byte - plus a bounded
32-entry wire queue (`queue_input`/`advance`, one byte per serviced
exit) and an INTR level->edge latch (`take_irq_edge`). The leg wires
`advance()` + `take_irq_edge() -> ioapic.assert_line(UART_IRQ_PIN=4)`
per serviced exit, arms a once-only scripted input (`W13_SCRIPT =
b"echo w13-rx\n"`) behind `rdai_armed() && RTE[4] unmasked`, routes
COM1 `0x3F8..=0x3FF` in/out through `reg_read`/`reg_write` (THR still
feeds the line-buffered TX sink), and prints a `w13 done:` UART +
PIC census. Pins: `r_w13_uart16550_rx.rs` (11 `#[test]`). Lane doc
`docs/tracku/W13_UART16550_RX.md`, ADR `docs/adr/W13_UART16550_RX.md`,
sidecar `kernel/logs/solo-integration/w13-uart16550-rx.cmd.txt`.

## Re-derivation per axis

### 1. Merge + surface - clean

- The lane's own commit (`bb71fc24f` vs base `fc9d5cbb5`) touches
  only `vmm_smoke/`, `init/src/loader.rs` (stage_span re-aim),
  `docs/`, `kernel/logs/`, `kernel/tests/r01a-host/`, `.gitignore`,
  `TRACK-U-NATIVE-USERLAND.md` - **zero `kernel/src` + `shared/`
  bytes** (`git diff --stat` verified; 18 files).
- `stage_span` honestly re-aimed: `init/src/loader.rs` holds
  `base: 3888, limit: 3970` at this head - the lane's own commit
  wrote 3970 claiming union demand 79; the measured built-union ELF
  at the fused tip is 77 PT_LOAD pages -> demand 82 (77 + 4 stack +
  1 DDENV) -> `limit:3970` is correct at the union (re-derived by
  `readelf -l` + `agent_staged_pages` counting), and six sibling
  stage_span literals carry the fused 3970 comment chain.
- `init/src/loader.rs` census cell: live recount at the fused tip is
  4,860; the wave's cell (4_751) ran 100 behind live (4,851 on
  theirs) and the lane's 4_756 was exact at its own tip. Re-aimed in
  the fuse with the provenance comment (lib.rs + r_w4 assert
  literal).
- Fused-tip census fix (merge fidelity, not a lane defect): the
  merged leg had two `w13_injects` declarations (PIC drains and
  pin-4 ioapic injects conflated under one label). Resolved to
  `w13_pic_injects` (PIC drains -> `pic_injects=`) vs `w13_injects`
  (pin-4 ioapic injects only, `pin == UART_IRQ_PIN` -> `inj4=`).

### 2. Carrier log verbatim - all true, honest tail

Committed log `kernel/logs/w13-uart16550-rx/carrier-release.
host-smp1-m512.log`: **188,422 lines exactly** (`wc -l`).

| claim | line(s) | verified |
| --- | --- | --- |
| `Command line:` (serial console + earlycon) | 15798 | yes |
| `earlycon: uart0 at I/O port 0x3f8 (options '115200')` | 20174 | yes |
| `printk: legacy console [ttyS0] enabled` @181.581501 | 79178, 79734 | yes (dup) |
| `printk: legacy bootconsole [uart0] disabled` @185.347194 | 80350, 80956 | yes (dup) |
| `Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled` @202.038921 | 188237 | yes |
| `w4 guest halt after exits=35185` | 188418 | yes |
| `[USERFAULT] ring-3 fault ... parking thread 7` tail | 188422 | yes (the doc's em-dash renders `--` in the log - disclosed) |

Absence proofs (the parked claims are honest by what is NOT there):
zero `w13 done:` census lines, zero `w13 script armed`, zero `w13
inj`/`w13 irq4`, zero `login:`, zero shell-prompt evidence - the run
genuinely ends at the w4 halt + USERFAULT, so every claim of guest
RX consumption is (correctly) absent; none is fabricated. The
claimed INTR/inject census deltas are honestly parked: the census
legs exist in the leg source but never print because the bound hits
first - the doc says exactly that.

### 3. 16550 semantics vs spec - correct (one minor divergence)

Independently re-driven at the fused tip (fresh drives, not the
lane's vectors):

- RBR: one byte per `+0` read, DR clears only when the latch empties;
  `advance()` moves exactly one queued byte per call; a wire byte
  completing while RBR is unread sets LSR.OE, drops the NEW byte,
  keeps the old (non-FIFO 16550); OE reports-then-clears on the LSR
  read. Correct.
- IER: 4-bit latch (`v & 0x0F`); masked classes never pend; IIR
  reports INT-ID of the highest pending ENABLED class (RLS 011 >
  RDA 010; THRE 001 / MS 000 never generated - parked legs, instant
  TX drain / static modem). Correct.
- DLAB: `+0`/`+1` under DLAB read/write the DLL/DLM latch - never
  drain RBR, never arm IER; RBR byte survives a DLAB window.
  Correct.
- MCR.OUT2 gates the INTR level (PC-AT tri-state); the level's 0->1
  latches one edge, holding high latches no second edge, a drain->
  re-pend re-arms a fresh edge. Correct.
- MSR = 0xB0 wired-high image - verbatim the pre-lane leg's literal
  reply (`port == SERIAL_PORT + 6 -> 0xB0`, verified in the lane
  base). SCR is the read/write probe byte. Correct.
- `queue_input` returns the partial accepted count past RXQ_CAP=32;
  the caller names the dropped tail. Correct.

### 4. IRQ4 path - single door, honest park

- `uart_rx.advance()` -> `if uart_rx.take_irq_edge() { ioapic.
  assert_line(uart16550::UART_IRQ_PIN) }` is the ONLY UART interrupt
  site in the leg (one `advance`, one `take_irq_edge`, one
  `assert_line(UART_IRQ_PIN)`); the resolved vector drains through
  the shared `ioapic.take_pending()` -> `vm_inject_interrupt` door
  under `rf & 0x200` (RFLAGS.IF). NO second interrupt path.
- Level-vs-edge: the model latches the INTR *level*'s rising edge
  into the ioapic's own IRR/pending machinery (edge-inject parity;
  the level RTE's re-assert-on-EOI case is the RTE policy inside the
  shared ioapic model) - the park is named in the ADR/doc.
- The `edge` latch cannot be shadowed: only `advance()` raises the
  level between a latched edge and its drain.

### 5. Scripted-input honesty - clean

`W13_SCRIPT = b"echo w13-rx\n"` is the only producer (`queue_input`
appears once), armed once behind `rdai_armed() && !decode_rte(4,
rte(4)).masked`, printed by the single `w13 script armed n=` line.
No fabricated guest-side reception evidence exists anywhere (the
carrier has zero w13 prints and zero shell evidence - the guest
never consumed input, and nothing claims it did).

### 6. Census / literals - one unlisted orphan

- TRACK-U: `| w13-uart16550-rx |` row at END; 574 `| ` rows at this
  head after this review's row (573 at the reviewed fuse `3c683793a`;
  the `eca571290` re-fuse unions `| audit-merge-11-w1 |` first). The
  lane pin's `rows == 563` literal is expected-red here (successor
  rows landed) - integrator-owned drift, classified in the sidecar.
- lib.rs: MODS/ROWS sorted admits present for the lane; this
  review's `r_rev_w13_uart16550_rx` / `| w13-uart16550-rx-rev |`
  admits are sorted inserts + the END decl; `successor_admits`
  covers the lane's last-row/last-mod hatches.
- No scope creep into sibling-owned leg regions beyond the fused
  census split documented above.

### 7. Pin vacuity - clean

All 11 lane `#[test]`s drive real behavior: 7 drive the model
directly (RBR/OE, IIR priority, DLAB, MCR/IRQ edges, arm-gate
semantics), 1 end-to-end model+ioapic inject, 3 source/doc anchors.
No tautologies.

## Findings

| id | sev | finding | defect pin |
| --- | --- | --- | --- |
| F-W13URX-REV-1 | m | **MCR read-back is 8 bits; silicon MCR is 5.** `reg_write(4)` stores `self.mcr = v` unmasked and `reg_read(4)` echoes it - `out 0x3FC, 0xFF` reads back 0xFF where silicon reads 0x1F (DTR/RTS/OUT1/OUT2/LOOP only). The sibling register writes ARE masked (`ier = v & 0x0F`); MCR is the one register left unmasked, and a guest can observe the divergence. Correct state: `mcr = v & 0x1F` on write (or the bound named). | `defect_m_w13urx_rev1_mcr_5bit_readback` |
| F-W13URX-REV-2 | n | **The PIC-sink wording is wrong and the gap is now material.** The lane doc says when the PIC binding lands "pin 4's source replaces this door's RTE route" - but on silicon IRQ4 wires to BOTH sinks in parallel (master 8259 IR4 and IO-APIC GSI4); the fused leg's own PIT/RTC/HPET lines twin-raise (`ioapic.assert_line` + `pic.raise_line`). `pic.rs` was absent at the lane's own tip so the park was honest then - but at THIS fused tip the PIC pair is live and pin 4 is the only device line that does not reach it: a PIC-mode guest (RTE[4] masked, IMR IR4 unmasked) never receives a UART interrupt. Correct state: the UART arm twin-raises `pic.raise_line(4)` beside the ioapic assert, and the doc describes parallel sinks, not replacement. | `defect_n_w13urx_rev2_pic_ir4_parallel_sink` |
| F-W13URX-REV-3 | n | **The lane's own census re-aim orphaned a sibling pin, unlisted.** The lane bumped `expected_count("init/src/loader.rs")` to 4_756 but left `r_w4_bzimage_consumer`'s assert literal at 4_745 - that pin is red at the lane's OWN tip, and the sidecar's SIBLING DRIFT section names r_w12_pit_rtc_rev1 drifts twice but never the w4 cell. Correct state: the sidecar names the orphan. | `defect_n_w13urx_rev3_orphaned_w4_loader_cell` |
| F-W13URX-REV-4 | n | **`con::uart_in`/`UART_LSR_READY` survive pinned-but-unrouted.** Every COM1 `in` now routes through `uart_rx.reg_read`, yet `r_w4_bzimage_consumer:343-345` still asserts `uart_in(0x3FD) == UART_LSR_READY` etc. for a function no leg calls - a pin describing the old COM1 surface as if it were live. The docs name its OLD role honestly ("until this lane ... `uart_in` answered") but never that the function + its pins remain as dead surface. Correct state: remove the dead route + re-aim its pins, or name the surviving pinned-but-dead state. | `defect_n_w13urx_rev4_uart_in_dead_route_unnamed` |
| F-W13URX-REV-5 | n | **The `w13 irq4 out=` census ordinals diverge from the sibling convention.** The uart block maps Inject=1, DeliverNow=2, PendLatch=3, MaskedDrop=4, Coalesced=5; the hpet block (and the enum's declaration order) maps Inject=1, Coalesced=2, MaskedDrop=3, PendLatch=4 - so `out=2`/`3`/`4`/`5` mean different outcomes across the two census lines sharing the `out=` token. Correct state: the uart arm follows the enum-declaration order like its sibling. | `defect_n_w13urx_rev5_census_out_enum_order` |

## Verdict

**REVISE** - 0c/0M/1m/4n. The lane's core claims all re-derived
true: every quoted boot line is verbatim in the committed
188,422-line log at its claimed position, the model's 16550
semantics are correct against the spec (RBR drain, drop-new OE with
read-clear, IER gating, INT-ID priority, DLAB steering, OUT2 gate,
MSR image), IRQ4 rides exactly one path through the shared inject
door, the scripted input is named/bounded/gated with zero
fabricated guest-side reception evidence, the parked claims are
honest (the run provably ends at the w4 halt), and all 11 pins are
non-vacuous. The findings are real but minor: one observable
register-fidelity divergence (8-bit MCR), one now-material PIC-sink
gap the doc under-describes, and three notes on census ordinals, a
pinned-but-dead surface, and an unlisted sibling-drift orphan. A
corr lane closes each by production fix or named bound - the defect
pins flip green only on the correct state, zero downstream edits.

Expected-red at this head: the five `defect_*_w13urx_rev*` pins
above, plus sibling-drift fails classified in the sidecar and not
chased: `r_w13_uart16550_rx::evidence_and_bookkeeping` (`rows ==
563` literal predates this row; the last-row/last-mod asserts are
covered by the `successor_admits` hatches), `r40_wfix`'s last-row
assert (no w13-family prefix in its 104-prefix admit list - red
since the w13-family rows landed at END), and the
`r_rev_w13_pic_8259`/`r_rev_w10_guest_tick` rows-census literals
predating this row.

## Corrective addendum (corr-w13-uart16550-rx)

Appended by the corrective lane `corr/w13-uart16550-rx` (branched
off the review head `10946ba6c`, fused with `wave1/integration`).
The findings above stand byte-verbatim; each is closed by a
production or documentation fix and re-derived by the corr pin
file
(`kernel/tests/r01a-host/src/r_corr_w13_uart16550_rx.rs`). Lane
doc: `docs/tracku/W13_UART16550_RX_CORR.md`.

| id | status | closure |
| --- | --- | --- |
| F-W13URX-REV-1 | CLOSED | `vmm_smoke/src/boot/uart16550.rs`: `reg_write(4)` stores `v & MCR_MASK` (`MCR_MASK: u8 = 0x1F` -- the silicon MCR's five defined bits DTR/RTS/OUT1/OUT2/LOOP); bits 5..7 read 0, `out 0x3FC, 0xFF` reads back 0x1F. |
| F-W13URX-REV-2 | CLOSED | `vmm_smoke/src/linux_leg.rs` + `vmm_smoke/src/boot/pic.rs`: the UART edge twin-raises `pic.raise_line(pic::PIC_IRQ_UART)` (new `PIC_IRQ_UART: u8 = 4`) beside `ioapic.assert_line(UART_IRQ_PIN)` -- the parallel-sink wiring silicon puts on IRQ4 (master 8259 IR4 + IO-APIC GSI4), the PIT/RTC convention. Lane doc + ADR re-worded from the "replaces this door's RTE route" follow-up framing to the parallel-sink truth; behavioral re-derivation delivers `(4, 0x24)` on the pair's INT. |
| F-W13URX-REV-3 | CLOSED | `kernel/tests/r01a-host/src/r_w4_bzimage_consumer.rs` healed to `4_860` at the fused tip (re-aim tag `rev-w13-uart16550-rx fuse`, matching the live `init/src/loader.rs` recount); `kernel/logs/solo-integration/w13-uart16550-rx.cmd.txt` SIBLING DRIFT now names `r_w4_bzimage_consumer`. |
| F-W13URX-REV-4 | CLOSED | `vmm_smoke/src/boot/consumer.rs`: the dead `pub fn uart_in` + `UART_LSR_READY` surface removed -- the COM1 `in` dispatch routes every 0x3F8..=0x3FF offset through `uart_rx.reg_read`; `r_w4_bzimage_consumer`'s asserts re-aimed onto the model's own register file (LSR 0x60, RBR 0) with the corr re-aim tag. |
| F-W13URX-REV-5 | CLOSED | `vmm_smoke/src/linux_leg.rs`: the `w13 irq4 out=` census maps IoOutcome in declaration order like the hpet `w11 fire` block -- Inject=1, Coalesced=2, MaskedDrop=3, PendLatch=4, DeliverNow=5, catch-all 6. |

Defect pins: all five `defect_*_w13urx_rev*` flip green with zero
edits to `kernel/tests/r01a-host/src/r_rev_w13_uart16550_rx.rs`
and zero edits to the findings above. Sibling drift newly
expected-red at this head, classified in the sidecar and not
chased: `r_rev_w13_uart16550_rx::census_literals_rederived`
(`rows == 574` literal predates this lane's END row),
`r_w13_uart16550_rx::evidence_and_bookkeeping` (`rows ==
563` literal predates this lane's END row), and
`r_w4_bzimage_consumer::w4_lane_grammar` (`rows == 565`, same
class) -- the last-row/last-mod asserts are covered by the
`successor_admits` hatches.
