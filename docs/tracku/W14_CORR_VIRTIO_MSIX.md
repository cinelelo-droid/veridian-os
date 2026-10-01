# W14 corr -- virtio-msix findings closure

Lane `corr/w14-virtio-msix` closes all four findings of the
hostile review `rev-w14-virtio-msix`
(`docs/reviews/REVIEW_W14_VIRTIO_MSIX.md` -- verdict REVISE,
0c/1M/1m/2n; review PR #183 of impl lane PR #179). Branched off
the review head `fa5896030`; the rev tip already carries
`origin/wave1/integration` `8331c706f` via merge `5eac65741` +
resolution `f9d4c532f`, so the corr-time fuse reports "Already up
to date" (no merge commit needed -- fusion requirement met at the
branch point).

Pins: `kernel/tests/r01a-host/src/r_corr_w14_virtio_msix.rs`
(6 tests). Sidecar:
`kernel/logs/solo-integration/corr-w14-virtio-msix.cmd.txt`.
Review pin file `r_rev_w14_virtio_msix.rs` and the review doc's
findings carry zero edits -- the four `defect_*_w14msix_rev*`
pins assert the correct state and flipped green on the artifact
fixes alone; an append-only corrective addendum marks each
finding CLOSED.

## F-W14MSIX-REV-1 (M) -- RH bit bypasses the destination set: CLOSED

The defect: `msi_write` resolved `addr & 0x8 != 0` (the
redirection-hint bit) to `IcrDest::Bsp` unconditionally -- the
destination set was never decoded, so a well-formed RH=1 message
addressed away from the BSP latched locally instead of counting
`remote` (silent misdelivery + a miscounted bucket).

The closure: the RH arm is gone; the destination set decodes
through the same `dest_targeted` path for both RH forms --

- `vmm_smoke/src/boot/consumer.rs` `msi_write`: the
  `if addr & 0x8 != 0 { IcrDest::Bsp }` shortcut is removed; the
  physical arm (`dest8` / widened `dest32`) and the logical arm
  (`dest_targeted(true, dest8)` / the x2APIC `Undecoded` bound)
  now serve RH=0 and RH=1 identically. The hint's semantics --
  lowest-priority arbitration WITHIN the decoded set -- are
  degenerate on a lone-vCPU model: the BSP wins any set it
  belongs to, and a set without it resolves `Remote`.
- Verbatim pin evidence: `msi_write(0xFEE0_1000 | 0x8, 0x42)` ->
  `Remote` (physical dest8=1), `msi_write(0xFEE2_0000 | 0x8 |
  0x4, 0x42)` -> `Remote` (flat-logical mask 0x20 misses the BSP
  bit under the unprogrammed-LDR bit-0 convention). Membership
  still delivers: `0xFEE0_0000 | 0x8` -> `Latched`, and
  `0xFEE0_1000 | 0x8 | 0x4` -> `Latched` (mask 0x01 carries the
  BSP bit). Under x2APIC, RH + logical keeps the named
  `Undecoded` bound (the 8-bit MDA still cannot carry the 32-bit
  cluster|mask destination).
- The disposition partition is unchanged -- every offered message
  still lands in exactly one bucket; the remote count now names
  the routed-away RH sends honestly.

## F-W14MSIX-REV-2 (m) -- x2APIC widened DestID off by a nibble: CLOSED

The defect: the doc comment claimed `addr[59:36]` carried
DestID[31:8] ("VT-d compat-MSI layout") and the decode computed
`dest8 | ((addr_hi >> 4) & 0xFF_FFFF) << 8` -- dropping
DestID[31:28] and folding `addr_hi`'s reserved low byte into the
destination. The kernel-programmed layout (Linux
`x86_msi_msg_addr_hi`) places DestID[31:8] at `addr_hi[31:8]` =
`addr[63:40]`, with `addr_hi[7:0]` reserved.

The closure: `vmm_smoke/src/boot/consumer.rs` `msi_write`
computes

    dest8 | ((addr >> 32) as u32 & 0xFFFF_FF00)

-- `addr_hi[31:8]` widens the id in place; `addr_hi[7:0]` is
ignored. The doc comment on `msi_write` now describes the real
field map.

- Verbatim pin evidence: `0xFEE0_0000 | (0x8000_0000 << 32)` ->
  `Remote` (DestID[31:28] survives), `0xFEE0_0000 | (0xFF << 32)`
  -> `Latched` (the reserved byte is ignored; DestID = dest8 = the
  BSP), `0xFEE0_0000 | (0x100 << 32)` -> `Remote` (DestID[8]).
- Sibling re-aim (tagged `Re-aim (corr-w14-virtio-msix)` in
  `r_w14_virtio_msix.rs`): the impl pin's widened-id vector
  `0x10 << 32` sat entirely inside the reserved byte and now
  honestly resolves `Bsp`/`Latched`; it is re-aimed to
  `0x100 << 32` (DestID[8] set) so the `Remote` assert still
  exercises the widened field.

## F-W14MSIX-REV-3 (n) -- `vec_last` seeds a valid table index: CLOSED

The defect: `W14Msix` derived `Default`, seeding `vec_last` at
`[0; 5]` -- colliding with live table index 0, so a function's
first assignment of index 0 before the first `w14_poll` escaped
`vec_prog` (0 == 0 is no transition).

The closure: `vmm_smoke/src/linux_leg.rs` gains `fn w14_msix() ->
W14Msix` seeding `vec_last: [MSIX_VECTOR_NONE; 5]` via struct
update over `W14Msix::default()`; all three census instances
(`w14_blk`/`w14_net`/`w14_rng`) construct through it. The field
decl `vec_last: [u16; 5]` is unchanged (the review's census-field
anchor stays green); the unassigned sentinel is the model's own
`MSIX_VECTOR_NONE = 0xFFFF` -- outside every live index.

## F-W14MSIX-REV-4 (n) -- `msi_delivered` blind to the NMI leg: CLOSED

The defect: `take_ipi_kind` attributes only the `ipi` latch; a
delivery-mode-4 message latched `nmi_pending` unflagged and
drained through `take_nmi` uncounted.

The closure (producer attribution, not a rename):

- `vmm_smoke/src/boot/consumer.rs`: `Lapic` gains
  `nmi_from_msi: bool` riding the same single-slot discipline as
  `ipi_from_msi` -- set when an MSI dm=4 message latches
  `nmi_pending`, cleared when an ICR dm=4 send latches the same
  leg (last-writer) and when `take_nmi` consumes.
  `pub fn nmi_from_msi(&self) -> bool` exposes the producer of the
  pending latch.
- `vmm_smoke/src/linux_leg.rs` drain: behind the committed NMI
  inject, the leg reads `lapic.nmi_from_msi()` before
  `lapic.take_nmi()` and counts `w14_msi_inj += 1` -- the
  `w14 done: msi_delivered=` line now covers MSI-sourced vectors
  on BOTH legs (`ipi` + NMI), matching its printed claim.

## Discipline kept

- The defect pins' own wording is honored verbatim: the review's
  second-order asserts (`4 => self.nmi_pending = true` still the
  latch arm, `lapic.take_nmi()` still the drain's consume)
  survive -- attribution rides beside them, not instead of them.
- Zero `kernel/src` + `shared/` bytes -- `vmm_smoke` is
  test-domain. Lane diff: `consumer.rs` (sink decode + flag),
  `linux_leg.rs` (constructor + drain count), the ADR's RH
  sentence corrected to the inside-set arbitration, the impl pin
  re-aims above, and this lane's own artifacts.
- The carrier log is NOT regenerated: every fix is
  decode-fidelity or census-edge on a leg where `msi_seen=0` --
  the committed log's census tail stays verbatim-honest, and the
  review's log-verbatim pins stay green.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` -- own 6 pins +
  the 4 defect pins green; the census-drift class is
  classified expected-red in the sidecar.
- `bash tools/check-abi-freeze.sh` -- PASS (no kernel/src bytes).
- `cargo check -p vmm_smoke --target x86_64-unknown-none` -- clean.
- `rustfmt --edition 2021` on the touched/new files; US-ASCII on
  all authored content.
