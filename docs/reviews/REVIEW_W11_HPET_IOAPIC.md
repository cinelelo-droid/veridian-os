# REVIEW-W11-HPET-IOAPIC -- hostile independent review of lane `w11-hpet-ioapic`

Date: 2026-09-30. Branch `rev/w11-hpet-ioapic` carries
`impl/w11-hpet-ioapic` (head `fd8bc9cf1`) merged onto
`wave1/integration` -- verified first-hand: `git merge-base
--is-ancestor 4a50e8145 fd8bc9cf1` is true via merge commit
`f96653029` (the union is real -- not a claimed re-derive). Review
lane -- findings filed, no code fixed (pin file + this report +
ledger row + sidecar only). Read-only on production files and on
the lane's own files.

Lane under review: `impl/w11-hpet-ioapic` (PR #128) -- the VMM-side
device-model half of the w9 named bound: a guest-visible IO-APIC
(`vmm_smoke/src/boot/ioapic_guest.rs` -- IOREGSEL/IOWIN indirection
at `0xFEC0_0000`, ID/VER/ARBID + 24-entry REDTBL), an HPET register
block (`vmm_smoke/src/boot/hpet.rs` at `0xFED0_0000` -- GEN_CAP/
GEN_CFG/GEN_INT_STATUS/MAIN_CNT + three timers, counter debits
`HPET_TICKS_PER_EXIT` = 1_000_000 per serviced exit at the
advertised 100 MHz), a trap-and-emulate instruction decoder
(`vmm_smoke/src/boot/insn.rs` -- EPT violations carry fault GPA +
access class only, so `linux_leg` fetches <=15 bytes at guest RIP
through `w9_walk`+`GpaMap`, decodes the MMIO subset, applies it,
advances RIP), and the ACPI surface (`acpi.rs` -- MADT type-1 I/O
APIC + type-2 IRQ0->GSI2 ISO, `HPET` table at band+0x600,
`ACPI_IMAGE_LEN` 0x600->0x700). Injection rides the pre-existing
`vm_inject_interrupt` door; kernel LAPIC untouched.

Verdict: **REVISE** -- `0c/0M/3m/4n` (0 critical / 0 major / 3
minor / 4 notes).

Every claim was independently re-derived at the merged head: the
merge union via `git merge-base`, the register models by
re-executing them on the host suite mount (`crate::vmm_boot`), the
ACPI image by re-emitting and re-summing every table's checksum
mod 256, the decoder by re-decoding the observed forms, the leg
wiring by reading `linux_leg.rs` end-to-end, the carrier log by
re-counting its `w11`/`__common_interrupt`/`HPET`/`IOAPIC` lines,
the census by re-running the recount commands, and the ABI surface
via `git diff` and `tools/check-abi-freeze.sh`. Nothing in the ADR,
the lane doc, the sidecar, TRACK-U, or the PR description was
trusted. The lane is substantively good work -- the models are
real, the ACPI bytes are consistent with what the guest parses,
the evidence is committed and honest -- but three modeled-semantics
defects stand: the unmask path to delivery bypasses the RTE
filters `assert_line` enforces, an HPET comparator programmed
behind the running counter can never fire (contradicting the
code's own comment), and the VAL_SET arm deviates from the spec's
two-phase sequence.

| id | class | file:line | summary -- reproduction / counter-evidence | corrective scope |
|----|-------|-----------|-------------------------------------------|------------------|
| F-W11HI-REV-1 | minor | `vmm_smoke/src/boot/ioapic_guest.rs:232-246` vs `:269-283` + `:303-312` | **Unmask-time delivery bypasses the RTE filters `assert_line` enforces.** `assert_line` refuses non-Fixed delivery (`UnsupportedDelivery`), logical-dest (`LogicalDest`), and vectors <0x10 (`BogusVector`) -- the pin file and the module doc name those as "named outcome variants, never injected". But the low-dword REDTBL write path checks only `!rte.masked && pend`: a level-triggered pend latched while masked is delivered on unmask regardless of delivery mode, dest mode, or vector floor. `take_pending` (`:303-312`) re-reads only the vector, so the bypass reaches `vm_inject_interrupt` intact -- the leg's `let _ = dev.write(...)` discards the `DeliverNow` Option but `out` was already latched in-model. Re-derived live: RTE[3] = level + delivery=2 (SMI) + masked -> `assert_line` -> `PendLatch`; unmask write (mode still SMI) -> `Some(DeliverNow{pin:3, vector:0x40})`, `take_pending()` -> `Some((3, 0x40))`. Same shape with vector 0x05 -> `Some((4, 5))`. Real hardware does fire a pending level interrupt on unmask -- but it delivers the *programmed* semantics; this model's own contract is that filtered classes never inject, and the unmask path contradicts it. | Route the DeliverNow check through the same delivery/logical/vector-floor predicates `assert_line` applies (filtered RTEs keep the pend and produce the named outcome instead of latching `out`). Expected-red pin `defect_m_w11hi_rev1_unmask_delivernow_bypasses_rte_filters`. |
| F-W11HI-REV-2 | minor | `vmm_smoke/src/boot/hpet.rs:185-196` | **A comparator programmed at-or-behind the running counter can never fire.** The crossing test is `timer.comp > prev && timer.comp <= counter` (non-wrap arm). A guest that programs `comp <= counter` while the counter runs -- e.g. arms a periodic tick late -- gets a permanently dead comparator: `counter` only grows, so `comp > prev` is false at every subsequent `advance` forever. The block's own comment (`:188-190`) describes the intended semantic: "a comp that was programmed in the past fires on the first advance after int_enb, which is the honest 'fire immediately' case" -- the predicate contradicts the comment. Re-derived live: counter=3*TICKS, then comp=1*TICKS + `TN_INT_ENB` -> 0 fires across 10 advances, `fired()==0`. Hardware fires when the counter equals-or-passes the comparator -- the model swallows that class silently. | Extend the crossing test so an enabled comparator with `comp <= counter` fires on the first advance after arm (the comment's own wording), keeping the wrap arm consistent. Expected-red pin `defect_m_w11hi_rev2_past_comparator_never_fires`. |
| F-W11HI-REV-3 | minor | `vmm_smoke/src/boot/hpet.rs:293-307` | **The VAL_SET arm deviates from the HPET spec's two-phase sequence.** Spec semantics (and the reason the bit exists): for a periodic timer, the first COMP write with TN_VAL_SET set programs the *comparator*, the second programs the *period* (Tn_PER_INT cache), and hardware self-clears TN_VAL_SET. This model adds every COMP write under VAL_SET into `comp` (`accum = val; comp += val`) and never clears the bit: the canonical guest program -- CFG |= PERIODIC\|VAL_SET, COMP=5M (first match), COMP=1M (period) -- lands `comp = 6M`, firing one period late; a third write keeps accumulating. Re-derived live: writes 5_000_000 then 1_000_000 -> `mmio_read(Tn_COMP)` returns 6_000_000; spec-correct is 5_000_000 with period 1M. The impl pin only ever exercises the degenerate comp=0 case (`0 + 2M == 2M` passes), so the drift is invisible to the lane's own tests. | Implement the two-phase sequence: first COMP write under VAL_SET -> comparator (and clear VAL_SET in `cfg`), second -> `accum` only. Expected-red pin `defect_m_w11hi_rev3_val_set_two_phase_sequence`. |

Nits (named, not pinned as defects):

| id | class | file:line | note |
|----|-------|-----------|------|
| F-W11HI-REV-4 | note | `vmm_smoke/src/boot/ioapic_guest.rs:148-158` (`decode_rte`) + TRACK-U row text | `active_low` (and `dest`) are decoded but never consulted -- polarity is inert at this bound (assert events are abstract edges; there is no deassert path). The TRACK-U row's "edge/level/polarity/mask semantics" overstates: edge/level/mask are real, polarity is decoded-only. Harmless, but name it. |
| F-W11HI-REV-5 | note | `vmm_smoke/src/boot/insn.rs` (0x66/0xC7 arm) + `vmm_smoke/src/linux_leg.rs:381` | Decoder micro-gaps on legal-but-unobserved forms: `0x66 C7 /0` (operand-size-16 mov-imm) reads a 4-byte immediate instead of 2; the leg's cmpxchg path writes rAX via `size.max(4)`, zero-extending byte/word accumulators. Unreachable in observed guest MMIO traffic (mov dword forms only); correctness debt if the subset grows. |
| F-W11HI-REV-6 | note | `vmm_smoke/src/boot/hpet.rs:288` + `:185` | MAIN_CNT is writable while the counter runs (spec permits writes only while halted), and `timer.comp == 0` is a dead-timer sentinel -- a genuine comp of 0 can never fire (counter 0 passes it before the next check). Both are deliberate simplifications at this bound; neither is named anywhere. |
| F-W11HI-REV-7 | note | PR #128 description vs `vmm_smoke/src/boot/ioapic_guest.rs:27` | PR text says the ioapic dispatch window is `0xFEC00000..+0x100`; the code dispatches `IOAPIC_WINDOW = 0x1000`. The code is right (EPT faults are page-granular); the text is stale. |

## Verified -- claims that re-derived clean (not findings)

- **Merge union**: `4a50e8145` (`wave1/integration` tip) is an
  ancestor of lane head `fd8bc9cf1` via merge `f96653029` --
  `git merge-base --is-ancestor` verified; the diff shape at the
  head is the union the sidecar claims.
- **IOREGSEL/IOWIN is a real indirection, not a stub**: the
  select latch persists across ops; IOWIN serves the selected
  register (ID write masks to bits 27:24, ARBID mirrors ID, VER =
  `(23<<16)|0x11`, dead offsets read 0). Re-executed on the host
  mount -- the guest's `IOAPIC[0]: apic_id 0, version 17` line is
  byte-consistent with `IOAPIC_VER` (ver 0x11=17, MRE 23 -> GSI
  0-23).
- **REDTBL -> injection is real**: `assert_line` -> `out` latch ->
  `take_pending` returns `(pin, programmed vector)`; the leg
  drains it to `vm_inject_interrupt(vm_cptr, vec)` under
  `RFLAGS.IF & 0x200` (`linux_leg.rs:1378-1395`). RTE-masked level
  asserts latch `pend` and deliver on unmask (the F-1 path is the
  filter bypass, not a plumbing absence).
- **HPET counter ticks**: gated on `GEN_CFG.enable`, monotonic,
  1_000_000/exit quantum, dword-halves reads correct -- not a
  constant-read stub.
- **ACPI bytes are consistent end-to-end**: re-emitted
  `emit_all` -- RSDP (both checksums), XSDT (3 entries:
  FADT/MADT/HPET), FADT, MADT (fixed + x2APIC + type-1
  {id 0, `0xFEC0_0000`, gsi 0} + type-2 ISO {bus 0, IRQ 0 -> GSI 2,
  flags 0}), HPET (56 B at band+0x600, ETBID `0x8086_A200`,
  address `0xFED0_0000`, min_tick 0x80), DSDT -- every checksum
  re-sums to 0 mod 256. Guest-side confirmation is verbatim in the
  committed log: `ACPI: APIC 0xF0400 000052`, `ACPI: HPET
  0xF0600 000038`, `INT_SRC_OVR (bus 0 bus_irq 0 global_irq 2)`,
  `ACPI: HPET id: 0x8086a200 base: 0xfed00000`, `IOAPIC[0]` at
  `0xfec00000` GSI 0-23.
- **48 live ops claim is literally true**: exactly 48 `w11 mmio
  ioapic` lines -- which is also the print cap (`*logs < 48` at
  `linux_leg.rs:391`); more ops may have run silently. The claim
  matches the log verbatim. `0 w11 mmio hpet` lines -- the guest
  never issued HPET MMIO (its `HPET id` line derives from table
  bytes, not registers); the lane's own sidecar says exactly this.
- **Honest bound is verbatim and true**: guest parks at
  `rip=0xffffffff810023e8/ef` IF=1 awaiting a LAPIC LVT tick
  (w10-guest-tick scope); `tsc: No reference (HPET/PMTIMER)
  available`, `TSC deadline timer available` -- the guest prefers
  the deadline path. `0 w11 inj` lines: no RTE-routed inject ever
  fired live (the guest parked before unmasking GSI2) -- the lane
  claims pin-level proof + feeder evidence only, which is exactly
  what the log holds.
- **The direct-0x30 feeder fallback is defensible, not a bypass**:
  with RTE[2] masked, `MaskedDrop`/`PendLatch` ->
  `vm_inject_interrupt(0x30)` -- the 8259 virtual-wire path (IRQ0
  reaches the CPU on the remapped-PIC vector regardless of the
  RTE); `__common_interrupt: 0.48` (vector 48d = 0x30) x9 in the
  log is that tick landing. The one `0.32` line (vector 32d =
  0x20) is a stray pre-existing w9-class inject the sidecar quotes
  verbatim without attributing -- observed, immaterial.
- **Zero kernel-side drift**: `git diff` of `kernel/src`,
  `shared/`, `init/` vs the merge-base is empty for this lane --
  no LAPIC edits (the `LAPIC_ADDR 0xFEE0_0000` const in `acpi.rs`
  is pre-existing, read for the MADT fixed header only); abi-freeze
  PASS at the lane head.
- **MMIO windows disjoint**: `0xFEC0_0000..+0x1000` and
  `0xFED0_0000..+0x1000` never guest-mapped (EPT-fault service
  path at `linux_leg.rs:1570-1590`); no overlap with GpaMap
  regions or other door ranges.
- **Undecodable insns can't panic**: `decode` `None` -> census
  counter + bounded print (8) -> `return false` -> the
  `ept_repeat` bound terminates the retry; verified no unwrap on
  the decode path.
- **Bookkeeping**: pin file + `pub mod` at lib.rs END, TRACK-U
  row, sidecar with verbatim tails, ADR naming the decoder subset
  and no-EOI/logical/non-Fixed bounds -- all present and sorted.

## Census re-derived at the rev head

`git ls-files` src inventory: **248** files / **160,265** LoC /
**141** `asm!` sites / **639** `unsafe` blocks (fn|impl|block
form) -- consistent with the sidecar's class (the per-lane literal
cells drift by +-my own row/pin adds; classified expected-red, not
chased, per convention).

## Gates re-run on this branch

- host r01a suite (from `/`, `RUST_MIN_STACK=16777216`): lane head
  `7646 passed / 206 failed / 19 ignored` -- the 206 are the frozen
  census/bookkeeping literal class disclosed in the impl sidecar;
  this review adds its own 3 `defect_*` expected-reds + the +-1
  row-census drift. Rev pin file: 8 green + 3 expected-red.
- `bash tools/check-abi-freeze.sh` -- PASS (amendment-covered).
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none` -- PASS.

Verbatim tails: `kernel/logs/solo-integration/rev-w11-hpet-ioapic.cmd.txt`.
Review pins: `kernel/tests/r01a-host/src/r_rev_w11_hpet_ioapic.rs`.
