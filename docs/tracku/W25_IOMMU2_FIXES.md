# W25-IOMMU2-FIXES: the ext-iommu-dma-proven defect, implemented in kernel/src

Base: `8f858235b` (`origin/wave1/integration` tip at branch, carries the
ext-iommu-dma merge `17ac9d743`+`afb1cf66b` and the corr-w25-handle-at
union heal). Branch: `fix/w25-iommu2-fixes`.

The ext-iommu-dma formal lane (`docs/tracku/EXT_IOMMU_DMA_CORRECTNESS.md`,
products `docs/verification/interrupt_projection.py --iommu` over
`iommu_products.rs`) proved one production defect with an executed
witness -- F-IOMMU-2, kernel write-only DMA widening -- and retained it
expected-red at the kernel/src boundary. This lane implements exactly
that defect -- the dispatch's kernel-src grant, per the ext-smp /
w25-ept-fixes / w25-tmr6-fixes precedent: a defect proven with a
production-executed witness grants the fix. Nothing else under
`kernel/src` is touched.

## F-IOMMU-2 -- `map_domain_page` write-only widening (fixed)

`map_domain_page` (`kernel/src/iommu/intel_vtd.rs`) encoded every SLPT
leaf with the read bit hardwired on:

```rust
let entry = encode_slpt_leaf_entry(hpa.0, true, perms.write);
```

A VT-d SLPT leaf carries independent R and W permission bits: the entry
is present while either bit is set, so a W-only leaf (`hpa | SLPT_RW`)
is architected -- CAP.ZLR exists precisely to describe zero-length reads
on write-only second-stage pages, and `intel_encoding::cap_zlr` decodes
the capability bit. The doc comment on the same site (Phase 26.6, F-20)
claimed the opposite -- that write-without-read was inexpressible and
that the W bit had no meaning on a non-readable leaf. That premise was
wrong: the W bit is meaningful with R=0; the entry is present for
writes, and a device read through it faults.

The executed witness (ext-iommu-dma, F-IOMMU-2 native write-only
widening): a `perms = write-only` request admitted by the production
SYS_DMA_MAP gate and the broker's authority door, then
`map_domain_page(read=false, write=true)` wrote `0xa003` -- R|W -- and
the resulting `dma_read` moved data. Silent authority amplification:
the granted mask was write-only and the hardware mask was read+write.

Fix -- preserve the caller's mask verbatim:

```rust
let entry = encode_slpt_leaf_entry(hpa.0, perms.read, perms.write);
```

and the stale F-20 comment is retracted in place (same comment block,
same line count): the W-only leaf is architected, `cap_zlr` decodes
the capability, and SPR28-class errata concern device read behavior on
write-only pages -- never a license to widen the granted mask. A
request with no permission bits now encodes a not-present leaf (zero
authority, never amplified), which `unmap_domain_range` already drains
correctly through the `slpt_leaf_existing` slot walk.

Walk-side safety: `SLPT_PRESENT` (bit 0) is consulted only on non-leaf
entries while descending, where directory entries still encode R|W; a
W-only leaf is reachable through them and is only read at the leaf
slot itself (`read_leaf_pte` returns the raw word). No caller relied
on the widening: the selftest maps read+write, the virtio path forwards
the granted perms, and the claim-ledger door is bookkeeping-only.
AMD-Vi's `map_domain_page` already honored the mask verbatim.

Products re-derived: the corrected edge no longer violates the
permission predicate, so it expands to its terminal state -- the graph
reports 3 states; 2 transitions; 0 violations (was 2/2/1), with the
witness line now
`native W-only witness leaf=0xa002 DMA-read=Err(Fault { ... reason: ReadDenied }) data=[85] copied=0`
and no `WITNESS F-IOMMU-2` block. The seven positive IOMMU products and
the three SPEC premise witnesses are unchanged (needle-pinned).

## Scope and re-anchors

`kernel/src` bytes are limited to `iommu/intel_vtd.rs` -- pinned by
`scope_kernel_src_limited_to_proven_site`. Test/record domain: this pin
file, the ext-iommu-dma re-anchors (tagged `Re-aim (w25-iommu2-fixes)`:
`defect_m_iommu_2_write_only_never_adds_read` goes live, and
`native_kernel_finding_and_shortest_witness_retained` is re-anchored to
the corrected product as `f_iommu_2_fixed_w_only_request_never_widened`),
lib.rs x3 admits, TRACK-U END row, `.gitignore` +2 negations.

Collateral expected-red (integrator-owned): the head-only class every
kernel/src-carrying lane triggers -- sibling corr/scope pins whose
frozen windows cannot name a successor lane's production file (see the
w25-ept-fixes sidecar's PAIRED ATTRIBUTION for the class list). The
comment rewrite was kept line-neutral so the kernel/src LoC census pins
do not move.

## Gates

- `python3 docs/verification/interrupt_projection.py --iommu` -- post-fix
  counts as above; the positive products unchanged.
- r01a-host suite, paired base-vs-head legs -- verbatim commands and
  classified red sets in `kernel/logs/solo-integration/w25-iommu2-fixes.cmd.txt`;
  tails under `kernel/logs/w25-iommu2-fixes/`.
- `bash tools/check-abi-freeze.sh` -- no host-boundary ABI change: the
  fix is a permission-bit operand inside an existing leaf write; no new
  syscall, no struct/ABI surface.
- `cargo +nightly-2026-09-02 check -p veridian-kernel --target x86_64-unknown-none --features guest-apic-bus` -- clean.
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target x86_64-unknown-none` -- consumer build unchanged.
- `rustfmt` clean on the authored pin file; US-ASCII on authored surfaces.

## Hazards for successors

- `SLPT_PRESENT` (bit 0) doubles as the leaf R permission: presence on a
  leaf means "at least one of R|W is set" in hardware terms, but in-tree
  code that probes `leaf & 1` tests readability specifically. Anything
  new that treats a W-only leaf as present-for-anything must check
  `leaf & 3 != 0` instead.
- Do not reintroduce a hardwired permission bit in the leaf encoding;
  the faulting behavior of a narrower-than-default mask is the guest's
  requested isolation, and silently widening it re-opens F-IOMMU-2.
- ZLR errata (e.g. SPR28) are a device-read-behavior concern on
  write-only pages; they are not a reason to grant read. If a platform
  needs a workaround it belongs at the gate/admit layer with the
  decision on record -- never in the encoder.
