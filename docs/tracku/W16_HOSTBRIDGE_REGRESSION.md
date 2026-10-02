# W16: hostbridge regression lane -- `corr_rev1_host_bridge_behavioral`

Lane `w16-hostbridge-regression` (branch `feat/w16-hostbridge-regression`,
cut from `origin/wave1/integration` tip `489bfea0b`).

## The red pin

`r_corr_w13_virtio_rng::corr_rev1_host_bridge_behavioral` at
`kernel/tests/r01a-host/src/r_corr_w13_virtio_rng.rs:127`, verbatim
panic at the pre-lane tip:

```
thread 'r_corr_w13_virtio_rng::tests::corr_rev1_host_bridge_behavioral' panicked at src/r_corr_w13_virtio_rng.rs:127:9:
assertion `left == right` failed
  left: Some(0)
 right: Some(3735928559)
```

The pin writes `0xDEAD_BEEF` to config offset 0x40 of the modeled
00:00.0 i440FX host bridge and expects the read-back verbatim.

## Root cause -- which merge turned it red

- `79a28404a` (corr-w13-virtio-rng): the lane's `PciHostBridge`
  model carried `fn writable(a) = 0x04..=0x05 | 0x0C..=0x0D | a >=
  0x40` -- the `0x40..` PMC register block writable, which is what
  the pin asserts. Option-returning API. Green at that state.
- `9327730cd` (w13-pci-hostbridge impl): rewrote
  `vmm_smoke/src/boot/pcihost.rs` -- new `PciHostBridge` gating
  writes through `lane_mask` = QEMU `pci_default_write_config`'s
  type-0-header set (COMMAND mask + CLS + latency + IRQ line).
  The `0x40..` block is read-only under it; writes drop and count
  in `ro_writes`.
- `7d841584a` (**the red merge**: "Merge
  origin/wave1/integration@1f2194da0 into rev/w13-pci-hostbridge"):
  the union brought the pin file (re-aimed to the fused Result API
  by `/* Re-aim (rev-w13-pci-hostbridge): .ok() */` tags) together
  with the narrowed model -- `cfg_read(0x40, 4)` has answered
  `Some(0)` since that commit.
- `8331c706f` ("Merge corr/w13-pci-hostbridge into wave1
  integration", TRACK-U=592): carried the red pin to integration.

## Verdict: DRIFT, not a lost arm

Two pinned writable surfaces collided at the fuse and the
collision was **reviewed and ruled**, not lost by accident:

- `docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md` F-W13PHB-REV-2
  CLOSED row: "The corr image's `0x40..` PMC writable block stays
  dropped and is acknowledged + documented verbatim in
  `docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md` (impl's pinned RO tail
  wins the collision)."
- `docs/tracku/W13_PCI_HOSTBRIDGE_CORR.md`: "a `0x40..` writable
  block would break that pinned contract -- two pinned writable
  surfaces cannot both hold."
- Frozen green pin
  `r_corr_w13_pci_hostbridge::corr_rev2_fused_surface_carried`
  asserts `ro_writes == 1` on an RO-surface write and that the
  corr doc acknowledges the drop verbatim -- restoring `0x40..`
  writability would falsify it (and the frozen review surface).

The arm never stopped firing -- the regression worry ("probe
ordering/census wiring lost the decode") is re-derived false at
merged truth:

- `PciCf8::route()` still maps `DEV_HOST_BRIDGE` (dev 0) to
  `PciRoute::Function(PciFunc::HostBridge, off)`.
- `w11_cfg_decode` still maps `PciFunc::HostBridge` to leg slot 2
  (`linux_leg.rs:1856`).
- Both CFC dispatches still bump `w13_pci.host` and serve
  `w13_host` (the read arm `w13_host.cfg_read(off, cfc_n)`, the
  write arm `w13_host.cfg_write(off, cfc_n, val)`).
- `w13_pci_census` still consumes `w13_host.ro_writes()` +
  `w13_host.malformed()` at both call sites.

## Fix applied

Re-aim to merged truth, zero production bytes:

- `corr_rev1_host_bridge_behavioral`: the `0x40` write now asserts
  the drop -- `cfg_read(0x40, 4) == Some(0)` and `ro_writes()`
  counts one RO-touching write -- instead of the superseded
  model's verbatim read-back.
- `corr_rev1_host_bridge_armed_same_decode`: same fuse, same
  drift class -- the honest decode rewrite removed the
  `dev == 0` / `pci_slot==pcihost::HOST_SLOT` / `let mut pci_host`
  needle text; the pin now asserts the fused-shape equivalents
  (the `(2, off)` HostBridge map arm, the `route()` table's
  `DEV_HOST_BRIDGE` arm, `w13_pci.host += 1` in both dispatches,
  the `w13_host` instantiation).

Sibling `corr_rev3_orphaned_corr_cell_named` (the `loader.rs`
census literal pinned at 4_874 vs live 4_949) is a different
drift class -- integrator-owned census literal, classified in the
sidecar's EXPECTED-RED, not chased.

## Discipline kept

- Zero `kernel/src`/`shared/`/`tools`/`vmm_smoke` bytes; the only
  source file touched is the sibling corr pin file's own asserts,
  each tagged `Re-aim (w16-hostbridge-regression)`.
- US-ASCII on authored lines; no `Re-aim`-free literal rewrites.
- Pin file stays out of the central census table (no
  `current_value`/`*_count`-API/`expected_str_len`/`SUCCESSORS_*`
  strings).

## Gates

`cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
--lib` + `bash tools/check-abi-freeze.sh` + `cargo check -p
vmm_smoke --target x86_64-unknown-none` + rustfmt --check on the
touched files. Verbatim tails + EXPECTED-RED in
`kernel/logs/solo-integration/w16-hostbridge-regression.cmd.txt`.
PR base `wave1/integration`.
