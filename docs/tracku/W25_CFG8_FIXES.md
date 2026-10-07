# W25-CFG8-FIXES: the ext-cfgspace-proven defect, implemented in kernel/src

Base: `a742a967d` (`origin/wave1/integration` tip at branch, carries the
corr-w25-bpf merge `d68e431a0` and the bpf armed-literal fence heal
`a742a967d`). Branch: `fix/w25-cfg8-fixes`.

The ext-cfgspace formal lane (`docs/tracku/EXT_CFGSPACE_CORRECTNESS.md`,
products `docs/verification/cfgspace_projection.py` over
`cfgspace_products.rs`) proved one production defect with an executed
witness -- F-CFG-8, the native kernel capability-evidence walk marking a
legal 48-cap chain malformed -- and retained it expected-red at the
kernel/src boundary. This lane implements exactly that defect -- the
dispatch's kernel-src grant, per the ext-smp / w25-ept-fixes /
w25-tmr6-fixes / w25-iommu2-fixes precedent: a defect proven with a
production-executed witness grants the fix. Nothing else under
`kernel/src` is touched.

## F-CFG-8 -- `read_capability_evidence` terminal-next bound (fixed)

`read_capability_evidence` (`kernel/src/pci/ecam.rs`) walks the
function's standard capability list: `0x34` head pointer, each cap's
byte 1 the `next` link, dword-aligned entries in `0x40..=0xFC`, bounded
by `capchain::MAX_STANDARD_CAP_HOPS` (= 48 -- exactly the number of
dword-aligned slots the region can carry). The old arm order was:

```rust
hops += 1;
if hops >= capchain::MAX_STANDARD_CAP_HOPS {
    evidence.list_malformed = true;
    break;
}
pointer = ((dword >> 8) & 0xff) as u16;
```

The bound fired before the current cap's `next` byte was consumed, so a
chain occupying all 48 legal slots and terminating with `next = 0` was
marked `list_malformed` -- a valid, correctly-terminated list reported
as broken, which lets every consumer treat the function's MSI/MSI-X
evidence as unproven rather than absent. The executed witness
(`F-CFG-8 native capability terminal bound`, `native_caps` seeds
1/2/47/48): the 48-cap seed produced 4 states / 4 transitions / 1
violation with a shortest witness at `production configuration seed=3`.

Fix -- read the terminal next byte before the bound decides (the edit
is line-neutral; kernel/src LoC does not move):

```rust
hops += 1;
let next = ((dword >> 8) & 0xff) as u16;
if next != 0 && hops >= capchain::MAX_STANDARD_CAP_HOPS { // F-CFG-8
    evidence.list_malformed = true;
    break;
}
pointer = next;
```

The bound still fires: a chain whose 48th cap carries a nonzero link
(would-be 49th hop, a cycle, or a runaway walk) is malformed exactly as
before -- the guard now bounds the walk's reads, not the chain's
length. This is the same refusal point the door's own
`door_msix_cap_offset` walk takes (its `hops >= MAX` check sits at the
top of the next iteration, so it already refuses only a 49th read).
The shared invariants are untouched: `capchain::MAX_STANDARD_CAP_HOPS`,
`CAP_PTR_OFFSET`, `standard_cap_link_valid`, `status_declares_cap_list`
are byte-identical, and both `list_malformed` arms survive (the
invalid-link arm and the continuing-chain bound arm).

Products re-derived: the formerly violated seed expands to a terminal
safe state -- the graph reports `5 states; 4 transitions; 0 violations`
(was 4/4/1) with no `WITNESS F-CFG-8` line (the F-IOMMU-2 witness shape:
the corrected edge completes rather than truncates). The ten positive
CFG products, the F-CFG-1..7 defect subproducts, and the SPEC I2/I3
premise witnesses are unchanged (needle-pinned in
`r_w25_cfg8_fixes::positive_products_unchanged`).

## Scope and re-anchors

`kernel/src` bytes are limited to `pci/ecam.rs` -- pinned by
`scope_kernel_src_limited_to_proven_site`. Test/record domain: this pin
file, the ext-cfgspace re-anchors (tagged `Re-aim (w25-cfg8-fixes)`:
`defect_m_cfg_8_valid_terminal_capability_chain_never_malformed` stays
live, and `native_cfg_8_shortest_witness_retained` is re-anchored to
the corrected product as `f_cfg_8_fixed_terminal_chain_never_malformed`),
lib.rs x3 admits, TRACK-U END row, `.gitignore` +2 negations.

Collateral expected-red (integrator-owned): the head-only class every
kernel/src-carrying lane triggers -- sibling corr/scope pins whose
frozen windows cannot name a successor lane's production file, the
TRACK-U +1-row census drift, and the kernel/src content census (see the
w25-iommu2-fixes sidecar's PAIRED ATTRIBUTION for the class list). The
edit was kept line-neutral so the kernel/src LoC census pins do not
move.

Disclosed sibling shape (out of grant): `capchain::walk_standard_caps`
carries the same pre-terminal bound check (`hops += 1` then
`hops >= MAX` before reading `dump[offset + 1]`). It is not the proven
defect site -- the F-CFG-8 product compiles `read_capability_evidence`
only, and the dispatch's kernel-src grant is scoped to it -- so it is
recorded here for the integrator rather than edited.

## Gates

- `python3 docs/verification/cfgspace_projection.py` -- post-fix counts
  as above; every other product unchanged.
- r01a-host suite, paired base-vs-head legs -- verbatim commands and
  classified red sets in `kernel/logs/solo-integration/w25-cfg8-fixes.cmd.txt`;
  tails under `kernel/logs/w25-cfg8-fixes/`.
- `bash tools/check-abi-freeze.sh` -- no host-boundary ABI change: the
  fix is a read-order inside an existing bounded loop; no new syscall,
  no struct/ABI surface.
- `cargo +nightly-2026-09-02 check -p veridian-kernel --target x86_64-unknown-none --features guest-apic-bus` -- clean.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target x86_64-unknown-none` -- consumer build unchanged.
- `rustfmt` clean on the authored pin file; US-ASCII on authored surfaces.

## Hazards for successors

- Do not move the hop bound back ahead of the terminal `next` read: the
  bound exists to cap the walk's reads (a cycle or runaway chain), and
  evaluating it before consuming the current link re-opens F-CFG-8 --
  a maximally long but legal chain must terminate cleanly.
- `capchain::walk_standard_caps` and `door_msix_cap_offset` are the two
  other standard-list walks; their bound placement differs
  deliberately (door walk refuses at the top of the next iteration).
  Any future change to the shared `MAX_STANDARD_CAP_HOPS` constant must
  keep all three walks' refusal points consistent.
- A cap at a legal link whose `next` byte points at itself or a cycle
  is still malformed via the bound; do not add a separate cycle bitmap
  to this read-only walk -- the hop bound is the whole defense.
