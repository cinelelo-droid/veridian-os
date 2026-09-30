# CORR lane: w12-virtio-net corrective (rev-w12-virtio-net)

Lane `corr/w12-virtio-net`, branched off `rev/w12-virtio-net` head
`046cdd673` (the rev head `af6097509` already fused
`origin/wave1/integration` @`149f2e06b`), PR into
`wave1/integration`. Closes all four findings of
`docs/reviews/REVIEW_W12_VIRTIO_NET.md` (**REVISE — 0c/1M/2m/1n**;
impl lane PR #139 @`2680561f7`). The six `defect_*_w12vn_rev*` pins
in `kernel/tests/r01a-host/src/r_rev_w12_virtio_net.rs` assert the
fixed shapes and flip green with **zero edits** to the review file
or the review doc.

## What landed

- **F-W12VN-REV-1 (m)** — *shared `win_len` regressed on BAR3 commit
  order.* `w12_cfg_write` assigned `*win_len = pin_gpa + 0x1000`
  unconditionally; both devices share `w11_win_len`, so a
  net-then-blk commit order shrank the flat window below net's
  pinned MSI-X page (`ram_size + 0x1000`) and every later
  `msix_table_entry`/`set_pba_bit` on it failed `MsixMem` — net
  interrupts dead while chains still completed. The commit now
  max-updates: `*win_len = (*win_len).max(pin_gpa + 0x1000)`
  (`vmm_smoke/src/linux_leg.rs`) — the window may only grow, so
  commit order can no longer orphan an earlier pin's page.

- **F-W12VN-REV-2 (M)** — *`NET_HDR_LEN = 10` was spec-wrong.*
  `VIRTIO_F_VERSION_1` is transport-mandatory on this device
  (`FeaturesRejected` without it), and under VERSION_1 the header
  is the 12-byte `virtio_net_hdr_v1` — `num_buffers` at bytes
  10-11 (spec §5.1.6.2). The 10-byte header streamed the driver's
  `num_buffers` onto the wire as TX payload and wrote a truncated
  RX header with `used.len = 10 + filled`. Now: `NET_HDR_LEN = 12`
  (`vmm_smoke/src/virtio/net.rs`) propagates through the TX skip,
  the `< 12` first-desc bounds on both queues, and
  `used.len = 12 + filled`; RX writes the full 12-byte header —
  all fields zeroed (nothing negotiated) except `num_buffers = 1`
  (each packet lands in one buffer — MRG_RXBUF is never offered).
  The ADR's "legacy 10-byte" premise and the tracku doc's matching
  claims are re-aimed.

- **F-W12VN-REV-3 (m)** — *the rxq doorbell was leg-dead.* The
  notify-NPF arm gmem-mapped `page == nb2` and `continue`d with no
  model call — `doorbell`/`service_rx` had zero linux_leg call
  sites, so the unconfigured-rxq routed check and any non-null
  backend's fill path were unreachable from the hardware arm.
  `w12_service_rx` (new, same shape as the txq drain
  `w12_service` — one `service_rx` step per avail chain, IRQ
  decisions through `vm_inject_interrupt`, bounded `w12 rx head=`
  log) now runs on the rxq page. Under `W12Wire` (`rx_len() == 0`)
  the service yields idle and posted buffers stay held — the kick
  is serviced, the model decides, the arm is no longer dead. The
  ADR's "RX doorbell is a no-op" bound is replaced with the real
  disposition (routed, idle under the null wire; deliberately not
  on the per-exit poll — the doorbell is its arm).

- **F-W12VN-REV-4 (n)** — *TRACK-U census drift.* The
  `| w12-virtio-net |` row claimed "19 tests" against a 24-test
  pin file and carried the stale 10-byte claims; re-aimed to 24
  and the VERSION_1 header shape.

## Scope guard

`vmm_smoke/` (net.rs header shape + linux_leg.rs win_len /
`w12_service_rx`), the lane pin file `r_w12_virtio_net.rs`
(10-byte literals re-aimed — lane files are re-aimable), the ADR,
the tracku doc, and bookkeeping files moved — zero `kernel/src` /
`shared/` bytes; `tools/check-abi-freeze.sh` passes at this head.
Zero edits to `r_rev_w12_virtio_net.rs` or
`docs/reviews/REVIEW_W12_VIRTIO_NET.md`.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml
  --lib` — the six defect pins green, the lane's 24 pins green, the
  corr pin green; remaining failures are pre-existing sibling
  census literals (classified, not chased).
- `bash tools/check-abi-freeze.sh` — PASS.
- `cargo check -p veridian-kernel -p vmm_smoke --target
  x86_64-unknown-none` — clean.

Verbatim gate tails:
`kernel/logs/solo-integration/corr-w12-virtio-net.cmd.txt`.
