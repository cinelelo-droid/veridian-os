# W25-TMR6-FIXES: the ext-timer-proven kernel defect, implemented in kernel/src

Base: `1bc1edf82` (`origin/wave1/integration` tip at branch). Branch:
`feat/w25-tmr6-fixes`.

The ext-timer-correctness formal lane
(`docs/tracku/EXT_TIMER_CORRECTNESS.md`, products
`docs/verification/interrupt_projection.py --timer` +
`kernel/tests/r01a-host/src/timer_products.rs`) proved one kernel defect
with a production-executed witness and retained it expected-red under
[DECISAO] -- "Kernel register-write fix required". This lane implements
exactly that defect -- the dispatch's kernel-src grant, per the
ext-smp / w25-ept-fixes precedent: a defect proven with a
production-executed witness grants the fix. Nothing else under
`kernel/src` is touched.

## F-TMR-6 -- kernel TMICT accepted in deadline mode (fixed)

`observe()` in `kernel/src/vm/guest_apic_runtime.rs` maps the guest
LAPIC timer registers. Its `0x380` (TMICT, initial count) arm stored
the written value into `timer_initial` and `timer_current`
unconditionally. Intel SDM: initial-count writes are ignored while the
LVT timer is in TSC-deadline mode (LVTT bits 18:17 == 2). The
VMM-side LAPIC model already carries exactly this contract --
`vmm_smoke/src/boot/consumer.rs`:

```rust
// Intel SDM: initial-count writes are ignored in deadline mode.
if self.deadline_mode() { return; }
```

with `deadline_mode()` decoding `(LVTT >> 17) & 3 == 2`.

The kernel runtime did not. The executed witness: arm deadline mode
(`0x320 = (2<<17)|0xec`), write `TMICT=7` (accepted -- the defect),
switch LVTT back to one-shot (`0x320 = 0xec`), tick: the phantom
count 7 armed the timer and `tick_deadline` delivered `Fixed(0xec)` --
"F-TMR-6 kernel count mode: 3 states; 3 transitions; 1 violations".

Fix -- the report's own minimal correction, mirroring the VMM guard
on the kernel register-write path:

```rust
0x380 => {
    // Intel SDM: initial-count writes are ignored in deadline mode.
    if (bus.local[target].timer_lvt >> 17) & 3 != 2 {
        bus.local[target].timer_initial = value;
        bus.local[target].timer_current = value;
    }
    false
}
```

The write is ignored in deadline mode; the count registers keep their
last count-mode values (faithful: TMICT reads back the last stored
value on hardware, it is just not updated). In count modes the arm
behaves exactly as before, and the x2APIC TMICT MSR (`0x838`) shares
the same offset-mapped arm -- covered by the same guard.

Products re-derived: the witness is gone -- "F-TMR-6 kernel count
mode: 4 states; 3 transitions; 0 violations; 1 terminal states" (the
phantom fire no longer occurs, so the graph now reaches a terminal
instead of cutting at the violating edge; was 3/3/1). The seven
positive products are unchanged bit-for-bit: deadline windows
149797/149796/0, PIT debit 12497/12496/0, RTC divider UIP
99521/99520/0, source door composition 18725/18724/0, two-vCPU
deadlines HLT 177157/177156/0, prior-findings DCR 5/4/0, HZ pacing
10/9/0.

## Residual bounds (recorded, not this grant)

- F-TMR-7 (VM-wide door broadcast): the legacy door has no recipient
  contract -- a BSP deadline expiry delivered to an AP is the same
  F-IRQ-7 class. `defect_m_tmr_7_timer_delivers_only_to_its_cpu` stays
  ignored and its product still emits the 3/3/1 witness. That is the
  IRQ-delivery lane's grant, not this one's.
- A count-mode-armed timer that switches INTO deadline mode keeps its
  armed count registers -- on hardware the initial/current counts are
  simply not serviced while deadline mode is selected, and the
  deadline MSR drives expiry instead. The model already behaves that
  way: `tick_deadline` routes on `(timer_lvt >> 17) & 3` before
  touching `timer_current`.
- No-KVM host bound: the carrier path (`/dev/kvm` absent) is
  unchanged; the products execute the production bodies, never a live
  guest.

## Scope and re-anchors

`kernel/src` bytes are limited to `kernel/src/vm/guest_apic_runtime.rs`
-- pinned by `r_w25_tmr6_fixes::scope_kernel_src_limited_to_proven_site`.
Test/record domain: this pin file, the ext-timer `defect_m_tmr_6`
re-anchor (`#[ignore]` removed -- the pin goes live asserting the
fixed state; `Re-aim (w25-tmr6-fixes)` tags on the file header and
the pin), lib.rs x3 admits, TRACK-U END row, this doc, sidecar,
`.gitignore` +2 negations.

The ext-timer lane's pinned `BASE..SOURCE_HEAD` window
(`11ce31ce..43a32475`) predates this lane and stays green: the fix
lands outside its literal window, and its `identity()` check compares
compiled-vs-tree sources so the new runtime text carries through.

Collateral expected-red (integrator-owned): none identified at lane
head. The enlarged head-only class every kernel/src-carrying lane
triggers still applies -- sibling corr/scope pins whose frozen scopes
cannot name a successor lane's production file (see the sidecar's
PAIRED ATTRIBUTION for the classified comm diff).

## Gates

- `cargo +nightly-2026-09-02 check -p veridian-kernel --target
  x86_64-unknown-none --features guest-apic-bus` -- clean (the
  acpi-including VMX feature set).
- `python3 docs/verification/interrupt_projection.py --repo . --harness
  . --out <dir> --timer` -- post-fix counts as above.
- r01a-host suite, paired base-vs-head legs -- verbatim commands and
  classified red sets in
  `kernel/logs/solo-integration/w25-tmr6-fixes.cmd.txt`; tails under
  `kernel/logs/w25-tmr6-fixes/`.
- `bash tools/check-abi-freeze.sh` -- no host-boundary ABI change: the
  fix is a condition on an existing register-write arm; no new
  syscall, no struct/ABI surface.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none` -- consumer build unchanged.

## Hazards for successors

- The extractor slices the runtime at byte positions
  `runtime.index("        0x320 => {")` .. `runtime.index("        0x300
  if matches!")` -- edits to the timer-write arms must keep that
  eight-space arm indentation and stay inside the window, and the
  slice is embedded verbatim in the generated compiler (the pin
  `report()` asserts the whole block is carried through).
- Keep the guard on `(timer_lvt >> 17) & 3 == 2` -- the deadline-mode
  selector, not `deadline != 0`. An armed deadline with a nonzero
  deadline field while LVTT reads a count mode must still accept the
  TMICT write (mode is read from LVTT, matching
  `Local::tick_deadline`'s own decode and the VMM model).
- `timer_divide` (0x3e0) and the deadline MSR arm (0xffff) are not
  gated by this contract -- SDM accepts DCR and TSC-deadline writes in
  every LVTT mode; do not extend the guard to them.
