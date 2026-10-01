# W13-VIRTIO-RNG CORR -- corrective closure of rev-w13-virtio-rng

Lane `corr/w13-virtio-rng`. Closes all three findings of the
hostile review `rev-w13-virtio-rng`
(`docs/reviews/REVIEW_W13_VIRTIO_RNG.md` -- REVISE 0c/1M/0m/2n;
review PR #167 of impl lane PR #165 @`5bdada383`, reviewed at the
rev head `4dff4ffcb`). Branched off the review head; the rev head
already fused `origin/wave1/integration`. Every
`defect_*_w13vr_rev*` pin flips green with zero edits to
`kernel/tests/r01a-host/src/r_rev_w13_virtio_rng.rs` and zero
edits to the review doc's findings (append-only corrective
addendum).

## Per-finding closure

- **F-W13VR-REV-1 (M) -- the guest DID enumerate and died at
  `pci_sanity_check`; no 00:00.0 host bridge answered.** New
  `vmm_smoke/src/boot/pcihost.rs` models the platform host bridge:
  the i440FX-class identity header (Intel vendor `0x8086`, device
  `0x1237` -- QEMU `-M pc`'s 00:00.0 -- rev `0x02`, class
  HOST_BRIDGE `0x0600`, subsystem pair `0x1AF4`/`0x1100`, INTx
  unwired at line `0xFF`/pin 0, BARs/ROM/cap-pointer hardwired 0).
  `cfg_read`/`cfg_write` serve the 256-byte image; the writable
  surface is COMMAND + the cache-line/latency pair + the `0x40+`
  PMC block, everything else read-only per PCI convention.
  `w11_cfg_decode` gains the `dev == 0` -> `pcihost::HOST_SLOT`
  arm inside the SAME decode (never a second config path), and
  both the CFC write dispatch and the CFC read dispatch bind
  `pcihost::HOST_SLOT` unconditionally -- chipset fabric, not a
  virtio-window gate. `pci_sanity_check` now lands a HOST_BRIDGE
  class AND an Intel vendor on bus 0, so `pci_direct_probe`'s
  devfn walk reaches the virtio functions; the wider platform
  decode (PAM/DRAM semantics, companion functions) is parked to
  the pci-hostbridge lane, named verbatim. Behavioral
  re-derivation in `corr_rev1_host_bridge_armed_same_decode`,
  `corr_rev1_host_bridge_behavioral`, and
  `corr_rev1_host_bridge_consts_and_admit`; the defect pin's own
  decode-window predicate (`dev == 0` inside the 1400-byte window)
  flips green. The stale claims are corrected verbatim -- the lane
  doc's "parks at the OOM frontier before enumerating", the ADR's
  "parked on the OOM frontier" bullet, and the sidecar's "answers
  cfg cycles VMM-side only" diagnosis each carry the original
  wording inside the correction.
- **F-W13VR-REV-2 (n) -- TRACK-U "16 tests" vs 17 actual.**
  `TRACK-U-NATIVE-USERLAND.md`'s `| w13-virtio-rng |` row re-aimed
  to "17 tests" -- the pin file's actual `#[test]` census,
  re-derived by `corr_rev2_tracku_pin_count` (row cell matches,
  file counts 17).
- **F-W13VR-REV-3 (n) -- the corr-twin loader cell was orphaned.**
  The lane's `4_860 -> 4_865` loader census re-aim left
  `r_corr_w13_uart16550_rx::corr_rev3_orphaned_w4_cell_named` red
  at this tip, unlisted in SIBLING DRIFT. The literal is healed to
  `4_865` (matching the live `init/src/loader.rs` recount) tagged
  `Re-aim (corr-w13-virtio-rng)`, and the lane sidecar's SIBLING
  DRIFT section now names `r_corr_w13_uart16550_rx` verbatim.
  Re-derived by `corr_rev3_orphaned_corr_cell_named`.

## Discipline kept

- Same arm: the host bridge is served through `w11_cfg_decode` and
  the existing CFC dispatches -- no second config-decode path was
  added; the model lives in the `vmm_boot` mount the pins drive.
- `vmm_smoke` is test-domain: zero `kernel/src` + `shared/` bytes.
- US-ASCII throughout; parked claims named verbatim (the wider
  platform decode -> pci-hostbridge lane; the `virtio_rng` module
  bind -> the named `CONFIG_HW_RANDOM_VIRTIO=m` loader bound).
- Review-file defect pins byte-stable; the review doc's findings
  are byte-stable under the append-only corrective addendum.
- Sibling drift expected-red, classified in the sidecar, not
  chased: `r_rev_w13_virtio_rng::pci_tail_evidence_rederived`
  (asserts the dev-0 arm's absence -- red by design, frozen review
  file), `r_rev_w13_virtio_rng::census_literals_rederived`
  (`rows == 577` predates this lane's END row), and
  `r_w13_virtio_rng::evidence_and_bookkeeping` (`rows == 576`,
  already red at the rev tip) -- the last-row/last-mod asserts
  are covered by the `successor_admits` hatches.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` -- serial suite; own 7 pins + all 3 defect pins green.
- `bash tools/check-abi-freeze.sh` -- zero kernel/src + shared/
  drift; no amendment needed (no census file moves).
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `rustfmt` on own new files; the tree's pre-existing drift
  untouched.

Verbatim tails + ledger in
`kernel/logs/solo-integration/corr-w13-virtio-rng.cmd.txt`. PR
base `wave1/integration`, title `corr-w13-virtio-rng: ×3`.
