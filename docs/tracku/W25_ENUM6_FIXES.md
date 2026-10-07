# W25-ENUM6-FIXES: the ext-cpuid-msr-proven defect, implemented in vmm_smoke

Base: `68dcca0bf` (`origin/wave1/integration` tip at branch, carries the
w25-cfg8-fixes merge `7901b7c29`, the w25-pkeys merge `b0b3b029c`, and
the corr-w25-mempolicy heal `68dcca0bf`). Branch: `fix/w25-enum6-fixes`.

DISCLOSURE: the lane brief file (`brief_w25_enum6_fixes.txt`) was absent
on the box. The contract was reconstructed from the merged
w25-cfg8-fixes sibling (`kernel/tests/r01a-host/src/r_w25_cfg8_fixes.rs`
+ `docs/tracku/W25_CFG8_FIXES.md` + its sidecar) and the ext-cpuid-msr
expected-red pin
`defect_m_enum_6_read_only_x2apic_version_never_mutates`; the recovery is
recorded here, in the TRACK-U row, and in the sidecar.

The ext-cpuid-msr formal lane (`docs/tracku/EXT_CPUID_MSR_POLICY.md`,
products `docs/verification/interrupt_projection.py --enum` over
`enumeration_products.rs`) proved one production defect with an executed
witness -- F-ENUM-6, a WRMSR to the read-only x2APIC VERSION register
(0x803) landing in the LAPIC register file so the next RDMSR echoed the
guest's store -- and retained it expected-red at the APIC/IRQ boundary
(`[DECISAO] STOP at APIC/IRQ overlap ... integrator routing`). This lane
implements exactly that defect -- the dispatch's fix grant, per the
ext-smp / w25-ept-fixes / w25-tmr6-fixes / w25-iommu2-fixes /
w25-cfg8-fixes precedent: a defect proven with a production-executed
witness grants the fix.

GRANT RESOLUTION (disclosed per the dispatch's own instruction): the
defect site is **vmm_smoke-side** -- the host LAPIC emulation in
`vmm_smoke/src/boot/consumer.rs`, not kernel/src. The fix lands there;
`kernel/src` + `shared/` + `libveridian/` + `init/src` carry zero bytes.

## F-ENUM-6 -- `Lapic::write` read-only VERSION (fixed)

`Lapic::write` (`vmm_smoke/src/boot/consumer.rs`) dispatches the named
registers (APIC_BASE, TSCD, TMICT, ICR, EOI, SVR) and bound every other
index in the x2APIC window through the catch-all:

```rust
LAPIC_MSR_FIRST..=LAPIC_MSR_LAST => {
    *self.reg(msr) = value as u32;
}
```

so `WRMSR(0x803, v)` overwrote the register file and `RDMSR(0x803)`
returned the guest's store. The executed witness: `F-ENUM-6 APIC
read-only overlap` reported 3 states / 3 transitions / 1 violation in
all three compiler modes with the shortest witness
`WRMSR x2APIC VERSION=0xdeadbeef; RDMSR expected=0x50014
actual=0xdeadbeef` at `production configuration seed=0`, prefix [0, 0]
(the write prefix that trips the check `got != old`).

Fix -- a named drop arm ahead of the catch-all:

```rust
/// Version register (`LVER`) -- read-only on both windows (x2APIC
/// MSR 0x803, xAPIC MMIO offset 0x30); the architected
/// `0x0005_0014` always reads back (F-ENUM-6).
pub const LAPIC_VER: u32 = 0x803;
```

```rust
// F-ENUM-6 (w25-enum6-fixes): VERSION is read-only on
// both windows -- the store is dropped, the policy the
// file already applies to a non-binding write (TMICT
// under deadline mode; the `_` arm's swallow), so the
// architected 0x0005_0014 always reads back.
LAPIC_VER => {}
```

This is the file's own convention for a non-binding write:
`LAPIC_TMICT` returns early under deadline mode and the `_` arm swallows
out-of-window stores. The same reg file backs the xAPIC MMIO window
(`self.write(0x800 + (off >> 4), value)`), and VERSION (MMIO offset
0x30) is read-only there too, so one arm covers both windows honestly --
no xAPIC-writable register (LDR, DFR, ID) is touched. The read path is
unchanged: `LAPIC_MSR_FIRST..=LAPIC_MSR_LAST => *self.reg(msr) as u64`
now always yields the architected seed `regs[(0x803 - 0x800)] =
0x0005_0014` (version 0x14, MaxLVT 5), since nothing can mutate it.
ICR/SVR/EOI/TMICT/TSCD/APIC_BASE and the catch-all for the remaining
window registers (TPR, LVT entries, DCR, ICR-hi) are byte-identical.

Products re-derived: the formerly violated prefix now expands to a
terminal safe state -- `F-ENUM-6 APIC read-only overlap: 4 states;
3 transitions; 0 violations` with no `WITNESS F-ENUM-6` line and `0
states cannot reach a terminal via safe edges` in all three compiler
modes. The eight positive ENUM products, the F-ENUM-1..5/7/8 defect
subproducts, and the SPEC-ENUM-1/2 premise witnesses are unchanged
(needle-pinned in `r_w25_enum6_fixes::positive_products_unchanged`).

## Scope and re-anchors

`vmm_smoke/src` bytes are limited to `boot/consumer.rs` -- pinned by
`scope_vmm_smoke_limited_to_proven_site`, which also asserts the
kernel-side dirs carry zero bytes. Test/record domain: this pin file,
the ext-cpuid-msr re-anchors (tagged `Re-aim (w25-enum6-fixes)`: the
EXPECTED-RED `defect_m_enum_6_read_only_x2apic_version_never_mutates`
goes live renamed `f_enum_6_fixed_read_only_x2apic_version_never_mutates`,
asserting the corrected product directly), lib.rs x3 admits, TRACK-U END
row, `.gitignore` +2 negations.

Collateral expected-red (integrator-owned): the head-only class every
production-byte-carrying lane triggers -- 33 sibling corr/rev/impl/sweep
scope pins whose frozen windows cannot name a successor lane's bytes
(panics name `vmm_smoke/src/boot/consumer.rs` or this doc). The ext
lane's own `source_scope_excludes_sibling_mechanisms_and_kernel_abi` is
NOT among them: it is a shared red, already failing at base on its
drifted-`2dcf8d5df` window before reaching the non-CPUID consumer check
the LAPIC bytes would trip -- zero attribution delta. See the sidecar's
PAIRED ATTRIBUTION for the class list.

Disclosed sibling shape (out of grant): the same catch-all still binds
the other architecturally read-only x2APIC registers (ID 0x802, PPR
0x80a, LDR 0x80d, ISR/TMR/IRR 0x810..=0x827, ESR 0x828, TMCCT 0x839).
Only VERSION is the proven defect site -- the F-ENUM-6 product exercises
0x803 alone, and 0x802/0x80d/0x80e are writable on the xAPIC MMIO window
this same reg file backs, so a blanket read-only table would need the
write path's mode (MSR vs MMIO) threaded through `Lapic::write` -- that
is APIC routing beyond read-only semantics, the dispatch's stated STOP
boundary; recorded here for the integrator rather than edited.

## Gates

- `python3 docs/verification/interrupt_projection.py --enum` -- post-fix
  counts as above; every other product unchanged.
- r01a-host suite, paired base-vs-head legs -- verbatim commands and
  classified red sets in `kernel/logs/solo-integration/w25-enum6-fixes.cmd.txt`;
  tails under `kernel/logs/w25-enum6-fixes/`.
- `bash tools/check-abi-freeze.sh` -- no host-boundary ABI change: the
  fix is a write-disposition arm inside the VMM's LAPIC model; no
  syscall, no struct/ABI surface, zero kernel/src bytes.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target x86_64-unknown-none`
  -- consumer build carries the new arm.
- `rustfmt` clean on the authored pin file; US-ASCII on authored surfaces.

## Hazards for successors

- Do not let the catch-all bind VERSION again: the register is read-only
  on both windows (x2APIC MSR 0x803 and xAPIC MMIO offset 0x30), and a
  store reaching the register file re-opens F-ENUM-6 -- the guest can
  poison the architected version word every consumer trusts.
- The xAPIC MMIO window shares this reg file: LDR (0x80d), DFR (0x80e),
  and the MMIO-shaped ID write are legal stores there even though their
  MSR indices are read-only under x2APIC. Extending the drop set needs
  the write's provenance (MSR vs MMIO) distinguished -- left to the
  integrator.
