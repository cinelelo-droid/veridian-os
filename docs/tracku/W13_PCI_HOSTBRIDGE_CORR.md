# W13 corr -- pci-hostbridge findings closure

Lane `corr/w13-pci-hostbridge` closes all three findings of the
hostile review `rev-w13-pci-hostbridge`
(`docs/reviews/REVIEW_W13_PCI_HOSTBRIDGE.md` -- verdict REVISE,
0c/1M/0m/2n; review PR #174 of impl lane PR #172). Branched off
the review head `2cd8fa113` and fused with the
`wave1/integration` tip `13364103c` (merge `e9d800825`;
OURS-additive conflicts keep both parents' surfaces).

Pins: `kernel/tests/r01a-host/src/r_corr_w13_pci_hostbridge.rs`
(7 tests). Sidecar:
`kernel/logs/solo-integration/corr-w13-pci-hostbridge.cmd.txt`.

## F-W13PHB-REV-1 (M) -- dev-4 virtio-rng cfg-unreachable: CLOSED

The defect: the impl/rev fuse kept impl's `PciFunc` topology
(HostBridge/VirtioBlk/VirtioNet) and dropped the corr image's
dev-4 arm wholesale, so `route()` answered `Absent` for dev 4 and
`W12PciDev::Rng` was a dead variant -- the rng enumerated at the
wave tip but not in the merged tree.

The closure re-arms rng through the SAME single decode, one
decode owner per function slot:

- `vmm_smoke/src/boot/pcihost.rs`: `pub const DEV_VIRTIO_RNG:
  u8 = 4`, the `PciFunc::VirtioRng` variant, and the
  `DEV_VIRTIO_RNG => PciRoute::Function(PciFunc::VirtioRng, off)`
  arm inside `route()`'s existing table -- the host bridge's
  00:00.0 arm and the rng's 00:04.0 arm coexist as rows of the
  one `match`, never a second config path.
- `vmm_smoke/src/linux_leg.rs`: `w11_cfg_decode` gains
  `PciFunc::VirtioRng -> slot 3`; both CFC dispatches construct
  `W12PciDev::Rng(&mut w13_rng)` behind `3 if w13_present` and
  count `w13_pci.rng` -- the same guard convention the blk/net
  arms use (`W12PciDev::Rng` is live again). The rng's BAR3
  machinery rides the existing `w12_cfg_read`/`w12_cfg_write`
  helpers at `plan.ram_size + W13_BAR3_PIN_OFF` unchanged.
- `PciCensus` gains `pub rng: u64`; the census line prints
  `rng=` beside `net=`.

## F-W13PHB-REV-2 (n) -- merged image surface dropped: CLOSED

The corr image's QEMU-shaped surface is restored on the fused
model's reset image (`PciHostBridge::new()`):

- subsys vendor `0x1AF4` at 0x2C + subsys id `0x1100` at 0x2E
  (from the carried `HOST_SUBSYS_*` consts) -- read-only, a
  write drops and counts in `ro_writes`;
- the IRQ-line byte reads `0xFF` at 0x3C (pin 0x00 -- the model
  has no legacy interrupt route; the byte stays writable per the
  pinned QEMU `pci_default_write_config` mask).

Acknowledged, not restored: the corr image's `0x40..` writable
PMC register block. The impl image's pinned surface asserts the
tail of config space RO (`cfg_write(0xFC, 4, _)` drops +
`ro_writes == 1`); a `0x40..` writable block would break that
pinned contract -- two pinned writable surfaces cannot both
hold. The fused surface is therefore the impl's QEMU
`pci_default_write_config` writable set (COMMAND IO/MEM/BME +
INTx-disable, CLS, latency, IRQ-line) plus the restored
identity bytes above; the PMC-block writability drop is named
here verbatim per the finding's "explicitly acknowledge +
document" arm.

## F-W13PHB-REV-3 (n) -- write-only malformed ledger: CLOSED

`PciHostBridge::malformed` is consumed, not dropped: the census
now takes the model's ledger as a third argument and prints it
as `mal=` (`w13_pci_census(&w13_pci, w13_host.ro_writes(),
w13_host.malformed())` at both call sites -- the halt-waypoint
print and the end-of-run print). Reads still error identically
but cannot mutate (the leg keeps counting those Err returns in
its own `w13_pci.malformed` lane); the model's write-side ledger
is now observable, so the two ledgers cannot drift silently.

## Discipline kept

- One decode owner per function slot: the rng arm lives in
  `route()`'s table beside the host bridge's; no parallel
  `dev == 4` shim exists anywhere in the leg.
- Zero `kernel/src` + `shared/` bytes; vmm_smoke-only edits.
- Zero edits to `r_rev_w13_pci_hostbridge.rs`; the review doc's
  findings stand byte-verbatim under an append-only corrective
  addendum.
- Re-aims tagged `Re-aim (corr-w13-pci-hostbridge)`:
  `r_w13_pci_hostbridge.rs` x4 (dev scan `vec![0,2,3,4]`, census
  `rng` field in the zero-sum, the 3-arg census needle, TRACK-U
  rows 585).
- US-ASCII only; `--` for em-dash.

## Expected-red (integrator-owned, classified not chased)

- `r_rev_w13_pci_hostbridge`'s green carrier-log pins assert the
  OLD artifact's verbatim surface and flip red by design on the
  fresh log: `log_type1_accepted_fatal_absent` (type-1 acceptance
  moved :112456 -> :114990; 182,386 lines not 160,221),
  `census_line_verbatim_and_counters` (the mid-run census is now
  `rng=5`-carrying at :182361 with rescaled counters), and
  `evidence_extracts_pair_verbatim` (every extract anchor shifted).
  `missing_pieces_parked_verbatim` stays green -- `pci 0000:` is
  still 0 hits log-wide and the doc/ADR/sidecar needles are
  untouched.
- `r_corr_w13_virtio_rng`'s
  `corr_rev1_host_bridge_armed_same_decode` asserts the dropped
  arm's flat-decode shape (`pci_slot==pcihost::HOST_SLOT` x2,
  `let mut pci_host=`, 0x40.. writable) -- a frozen-shape assert
  that cannot hold against the fused route table.
- `r_w13_pci_hostbridge::evidence_and_bookkeeping` was re-aimed
  tagged; sibling census-literal drift elsewhere in the suite is
  the pre-existing integrator-owned class.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` -- serial suite,
  defect_*_w13phb_rev* green, own pins green.
- `bash tools/check-abi-freeze.sh` -- PASS.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `rustfmt +nightly-2026-09-02 --edition 2021` on own files.
- Fresh carrier log
  `kernel/logs/w13-pci-hostbridge/carrier-release.host-smp1-m768.log`
  (`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
  --cpu host --smp 1 --memory 768 --release`) -- the census
  shape changed (`rng=` nonzero now), so the log is regenerated
  honestly.
