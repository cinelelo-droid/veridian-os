# REVIEW - `w12-virtio-net` (PR #139 -> `wave1/integration`)

**Verdict: REVISE** - 0 critical / 1 major / 2 minor / 1 note.

Reviewed at the fused head: lane `feat/w12-virtio-net` @ `2680561f7`
merged with `origin/wave1/integration` @ `149f2e06b` (review merge
`af6097509`, five union conflicts resolved ours-add - `.gitignore`
w12 block, TRACK-U w12 END row, `init/src/loader.rs` stage_span
3963, lib.rs MODS/ROWS/END, linux_leg w12 txq-poll + notify/BAR3
blocks). PR #139 is open with a merge conflict against the wave tip;
this review ran on the union the lane would land as. Every claim
below was re-derived from the merged source; nothing in the PR text
was trusted.

## Scope of the claim

The lane adds a virtio-net device model to `vmm_smoke`
(`vmm_virtio::net`, NET_PCI_ID `0x1041`, two queues rxq/txq - no
controlq, S5.1.4 cfg image reduced to `mac`+`status` (8 B), features
`MAC|STATUS` on top of the transport set, routed violations ->
named `NetError` + `DEVICE_NEEDS_RESET`) wired into `linux_leg`'s
CF8/CFC bridge as a second function at `00:03.0`, `W12Wire` null
backend (ADR R-5: no datapath grows), `set_mem_gap` on the
KERNEL_GPA hole, two-page notify window, `w12 done:` census. Guest
`virtio_net`/`ethN` bind is PARKED on `CONFIG_VIRTIO_NET=m` with no
initramfs - the named bound, not fabricated.

## Re-derivation per axis

### 1. Merge + surface - clean

- Fused head carries both the lane head and the wave tip; zero
  committed conflict markers in any lane file (`<<<<<<<`/`>>>>>>>`/
  `|||||||` absent - pinned).
- Wire/ABI: diff between impl base `112112893` and lane head
  `2680561f7` touches only `vmm_smoke/`, `init/src/loader.rs`
  (stage_span re-measure `3956 -> 3963`, demand 75 = 70 PT_LOAD + 4
  stack + DDENV - the established grant-band arm), `docs/`,
  `kernel/logs/`, `.gitignore`, `TRACK-U-NATIVE-USERLAND.md`,
  `kernel/tests/r01a-host/`. **Zero `kernel/src`, `shared/` bytes
  moved** - `tools/check-abi-freeze.sh` PASS x3 verbatim at this
  head (manifest identical, provenance walk empty, bound proof
  @ 4a50e8145).
- LAPIC untouched: zero `lapic` hits in the production diff;
  w10's scope is clean.

### 2. The device model (`vmm_smoke/src/virtio/net.rs`, 706 lines) - a real machine, one spec defect

- `#![forbid(unsafe_code)]`, `no_std`, no alloc - verified.
- Identity: `VIRTIO_DEV_NET = 1`, `NET_PCI_ID = 0x1040 + 1 = 0x1041`
  computed const, `NET_CLASS = 0x02_00_00`, subsys derived
  `0x0041`, `NUM_QUEUES` reads 2.
- Real S5.1.6 machine on the shared engine - `pop_avail`,
  `chain_descs`, `packet_descs` (indirect-shell exclusion via
  rposition-of-last-Direct - the same construction the w11 review
  verified exact against queue.rs:819+887), `check_gap`,
  `complete_and_raise` -> `raise_queue_irq`; no forked queue code
  (no `walk_chain`/`walk_indirect`/`pop_avail` definitions).
- TX (`service_tx`, net.rs:393-472): pop -> all-readable direction
  gate on every packet desc -> first-desc >= NET_HDR_LEN -> 10-byte
  header read -> `flags == 0 && gso_type == NONE` ->
  `TxFeatureNotNegotiated` + NEEDS_RESET on offload bits -> streams
  post-header descs to `backend.tx_write` chunked at CHUNK=1518 ->
  `used.len = 0`. Backend failure completes silently - the wire's
  accounting, correct by contract.
- RX (`service_rx`, net.rs:481-571): unconfigured-queue routed check
  FIRST (before the empty-wire early-out - can never hide behind
  `rx_len() == 0`), held buffers while `rx_len() == 0` (idle step,
  no pop - spec-faithful), all-writable gate, zeroed header
  `copy_in`, `rx_fill` loop with `want` captured before the drain
  (truncation honest), `used.len = 10 + filled`, `truncated` flag.
- `check_gap` on packet descs - `MemGap` routed, never serves the
  scratch stand-in.
- `fail` latches NEEDS_RESET on every routed violation; engine
  `Queue(..)`/`Notify*` pass through as `NetError::Transport(..)`
  with the transport's own latching. MSI-X table entries re-read
  from guest RAM each eval (`msix_decide`); mask -> PBA bit +
  `Masked`.
- Host pins `r_w12_virtio_net` - 24 `#[test]`, all green at this
  head; `r_corr_w11_virtio_blk` defect pins stay green (the
  generalized `w12_cfg_*` machinery preserves the corr-fixed
  lane-indexed splices `sh[lane]`/`eff[i]=pin[lane]`/`bytes[i]=sh[lane]`).

### 3. PCI enumeration wiring (`vmm_smoke/src/linux_leg.rs`) - in code, not just the log

- `w11_cfg_decode` (name kept for corr-pin stability) decodes
  bus0/dev -> slot: dev2 -> 0 (blk), dev3 -> 1 (net), else MAX
  dead-bus. Verified.
- `pci_slot == 1` routes cfg read/write through `W12PciDev::Net`
  (`w12_cfg_read` shadow-splices BAR3; `w12_cfg_write` commits the
  internal page at `pin_gpa = ram_size + 0x1000`).
- Device-I/O dispatch on BOTH paths: `blk_hit` first, `net_hit`
  fallthrough (`w12_present` and the armed io_bar range), dead-bus
  default otherwise - read and write verified.
- Notify NPF: two NOTIFY_MULTIPLIER-strided pages
  (`W12_NOTIFY_LEN = 0x2000` = `next_power_of_two(2*0x1000)` -
  matches `notify_len` for `NET_NQ = 2`), per-page bitmask
  `w12_notify_map`, re-keyed on BAR rewrite; `page == nb2 + 0x1000`
  (txq) drains via `w12_service`; a per-exit txq poll exists too
  (advisory-doorbell ruling, same as blk).
- `w12_present = w11_win_len != 0`; the `w12 virtio-net present:
  pci 00:03.0 id 0x1041` line is the VMM-presented flag - honest.
- `w12 done:` census (present/tx_chunks/tx_bytes/needs_reset/
  notify_pages) exists in code at :3096; absent from the carrier
  log - the run parks before census, consistent.

### 4. K-log verbatim - honest

- `kernel/logs/w12-virtio-net/carrier-release.host-smp1-m512.log`:
  `w12 virtio-net present: pci 00:03.0 id 0x1041` (L12112),
  `Calibrating delay loop` (L286460) - the guest parks at the
  identical pre-enumeration point as w9/w11. No `w12 svc err` /
  `io_write err` / `notify map` lines - consistent with the
  parked-before-probe claim; no guest `virtio_net`/`ethN` bind -
  the PARKED bound named verbatim in `docs/tracku/W12_VIRTIO_NET.md`
  (`CONFIG_VIRTIO_NET=m`, no initramfs) - not fabricated.
- Sidecar `kernel/logs/solo-integration/w12-virtio-net.cmd.txt`
  honest: TIMESTAMP/RUNNER/BASE/VERDICT(DEVICE-PRESENT+
  PARKED-PROBE)/BOUNDS/GATES/CI-POSTURE all present.

### 5. Census + bookkeeping honesty - one wrong count

- TRACK-U END row `| w12-virtio-net |` present at :918; lib.rs
  sorted MODS (`r_w12_virtio_net` after `r_w11_virtio_blk`) and
  ROWS (`| w12-virtio-net |` last of the w12 block) admits + END
  decl - convention honored.
- **The row claims "19 tests"; `r_w12_virtio_net.rs` carries 24
  `#[test]`** - count wrong (F-4).
- stage_span `3888..3963` on the fused head; sibling-literal census
  pins expecting `3956`/`3960` drift expected-red - integrator
  class, same as every wave merge.
- Suite at fused head: **7731 pass / 207 fail / 19 ignored** - the
  impl's claimed 207 expected-red reproduces exactly (TRACK-U row
  census literals, init LoC census, stage_span literals, audit-merge
  unions, mutex-poison cascades - zero failures in w12/net/virtio
  scope).

## Findings

### F-W12VN-REV-1 (m) - the shared `win_len` regresses on reverse BAR3 order

`w12_cfg_write` commits a device's BAR3 page with
`*win_len = pin_gpa + 0x1000` (linux_leg.rs:1019) - an
**unconditional assign, not a max**. Both devices share
`w11_win_len` (blk call site :2323 passes `pin_gpa = ram_size`;
net call site :2341 passes `pin_gpa = ram_size + 0x1000`, both
`&mut w11_win_len`). If the guest commits net's BAR3 **before**
blk's, blk's later commit shrinks `win_len` from
`ram_size + 0x2000` to `ram_size + 0x1000`, orphaning net's pinned
BAR3 frame: `gmap.set_window` re-arms the smaller bound and every
subsequent `GuestMem` slice (`w12_service` :1231-1232,
`w11_service` same shape) excludes offset `ram_size + 0x1000`.
Net's `msix_table_entry`/`set_pba_bit` at `msix_table_gpa() =
ram_size + 0x1000` then fail `VirtioPciError::MsixMem`
(GuestMem::check OutOfRange - blk's own pin at `ram_size` remains
readable at the boundary). Effect: every net queue-IRQ eval errors
through `complete_and_raise` -> `raise_queue_irq` (chains still
complete; interrupts die silently; `w12 svc err` bound counts it).
Enumeration order (dev2 before dev3) hides it in the default leg,
but the commit order is the guest's choice and the regression is
deterministic whenever net lands first. The fix is the max-update
(`*win_len = (*win_len).max(pin_gpa + 0x1000)` or equivalent) -
one token.

### F-W12VN-REV-2 (M) - `NET_HDR_LEN = 10` is spec-wrong under the mandatory `VIRTIO_F_VERSION_1`

net.rs:80 pins the header at the **legacy** 10-byte shape and the
ADR (S2, :47-49) asserts it verbatim: "`VERSION_1` in the offered
transport set... the packet header is the legacy 10-byte
`virtio_net_hdr`". The premise is wrong: spec S5.1.6.2 makes
`num_buffers` present whenever `VIRTIO_F_VERSION_1` is negotiated
(or `MRG_RXBUF`, never offered) - i.e. the
`virtio_net_hdr_v1` is **12 bytes**. This transport *requires*
VERSION_1 (`pci.rs:203` "always offered, required to be acked";
`pci.rs:1181` `driver_features & VIRTIO_F_VERSION_1 == 0 ->
FeaturesRejected`), so every driver reaching FEATURES_OK uses the
12-byte header - Linux's `virtio_net_hdr_sz` keys on
`virtio_has_feature(VERSION_1)` exactly. Consequences, all
deterministic:

- **TX**: `skip = NET_HDR_LEN` (net.rs:445) consumes 10 header
  bytes; the driver's `num_buffers` at bytes 10-11 is streamed to
  the backend as frame payload - every transmitted packet gains
  two leading junk bytes on a real wire.
- **RX**: a 10-byte zeroed header is `copy_in`'d (net.rs:528-529)
  and `used.len = 10 + filled` (net.rs:559); the VERSION_1 driver
  advances `hdr_len = 12` before parsing - bytes 10-11 it reads as
  `num_buffers` are the first two payload bytes, and its
  `len - 12` payload loses the same two bytes the other way.
  Spec-side the field must be `num_buffers = 1` here anyway (no
  MRG_RXBUF), not whatever payload bytes happen to land there.
- **First-desc bound**: `hdr.len < NET_HDR_LEN` (net.rs:418/:514)
  accepts a 10- or 11-byte first descriptor - a truncated modern
  header - instead of ruling `TxHeaderBad`/`RxHeaderBad` below 12.

The null `W12Wire` makes this invisible today, but the lane's claim
is a real spec-faithful device model - under the only reachable
negotiation mode it corrupts every packet both directions. The
correct state is a 12-byte header throughout (bounds >= 12,
skip = 12, RX writes 12 bytes with `num_buffers = 1`,
`used.len = 12 + filled`), or the ADR must carry a different
negotiation story - which it cannot: VERSION_1 is transport-fixed.

### F-W12VN-REV-3 (m) - the rxq doorbell is leg-dead

The notify-NPF handler (linux_leg.rs:2726-2780) maps the rxq
doorbell page (`page == nb2`) through gmem and `continue`s -
**no model call at all**: `w12_service` runs only for
`page == nb2 + 0x1000` (txq, :2770) and the per-exit poll drains
the transmitq only (:2154-2163). `VirtioNet::doorbell`,
`service`, and `service_rx` have zero call sites in linux_leg.rs.
Two real consequences: the model's unconfigured-queue routed
violation on rxq (`service_rx`'s first check ->
`NotifyUnconfiguredQueue` + NEEDS_RESET) is unreachable from the
hardware path, and a non-null `NetBackend`'s fill path is dead in
the leg - the trait seam the model exposes ends at the doorbell
map. Invisible under `W12Wire` (rx_len == 0 forever - the comment
at :2720-2725 documents exactly this), but the hardware contract
is incomplete: `page == nb2` must route `dev.doorbell`/
`service_rx` like the txq arm routes its drain.

### F-W12VN-REV-4 (n) - TRACK-U test count wrong

The `| w12-virtio-net |` ledger row (TRACK-U:918) ends its pins
cell with "**19 tests**"; `r_w12_virtio_net.rs` carries 24
`#[test]` - the census text is wrong.

## Verified non-findings (hostile checks that came back clean)

- Indirect-shell exclusion: `packet_descs`' rposition-of-last-
  Direct exact (engine pushes the shell as the last `Direct` then
  returns - same construction the w11 review verified against
  queue.rs:819).
- Descriptor bounds/cycles/indirect guards fully engine-covered;
  `chain_descs` bounds `chain.len` to scratch (136 slots).
- TX `used.len = 0`, RX `used.len = header + filled` shapes -
  the *values* are F-2, the structure is right.
- `check_gap` identical to blk's convention (`MemGap` on overlap,
  shell excluded) - consistent, not a defect.
- BAR3 shadow/pin/read splices preserve the corr-fixed
  `sh[lane]`/`eff[i] = pin[lane]`/`bytes[i] = sh[lane]` lanes -
  `r_corr_w11_virtio_blk` pins green.
- `w12_cfg_read` returns the guest's shadow while the transport
  cfg holds `pin` - self-consistent design; MSI-X table reads
  land in the flat window.
- Probe pass-through (`0xFFFF_F000`), rewrite-never-remaps, and
  the dead "eager map failed" NPF arm - the carried w11 bounds,
  verbatim.
- `w12_notify_map` bitmask math (`(page - nb2) >> 12` -> bits 0,1)
  and BAR-rewrite re-key - correct.
- `rx_len()` checked before pop - held buffers never burned; the
  unconfigured-rxq check precedes the empty-wire early-out inside
  the model (the leg's failure to reach it is F-3).
- `msix_decide` re-reads enable/mask state from the cfg image every
  eval - nothing cached.
- `NetBackend::rx_fill` contract trusted (returns <= dst.len()) -
  a violating backend panics on `buf[..got]`; contract-bound
  internal trait, not guest-reachable.
- `w12 done:` census prints only on clean teardown - absent from a
  run that parks at delay-calibration; consistent, not missing.

## Gates re-derived at this head

1. `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<wt>
   cargo test --manifest-path <wt>/kernel/tests/r01a-host/Cargo.toml
   --lib` - impl head af6097509 measured 7731 pass / 207 fail / 19
   ignored (all sibling census literals - classified expected-red
   drift; the impl claimed 207, reproduced exactly; zero w12-scope
   failures); this lane adds 7 green + 6 expected-red
   `defect_*_w12vn_rev*` pins and the expected +1 census drift on
   `r_w12_virtio_net::evidence_and_bookkeeping` (TRACK-U rows
   551 -> 552, integrator re-aims) -> 7737 / 214 / 19.
2. `cargo test --lib r_w12_virtio_net` - 24/24 green.
3. `cargo test --lib r_corr_w11_virtio_blk` - all pins green.
4. `bash tools/check-abi-freeze.sh` - PASS x3 verbatim.
5. `cargo check -p veridian-kernel -p vmm_smoke --target
   x86_64-unknown-none` - clean.
6. rustfmt --check on the pin file - clean.
7. CI posture: repo-wide outage since 09-28 (every check fails at
   job setup, BlobNotFound) - red CI is infra, not code.

## Bounds of this review

Hostile and read-only on production + lane files; the fused head is
a local merge, not the pushed lane - the findings stand at any union
since none touches the conflicting regions' semantics. K-leg
conclusions are code-derived (the guest parks before PCI
enumeration, so no runtime net evidence exists - consistent with
the lane's own parked claim). The defect pins assert the CORRECT
state and stay red until a corr lane lands; the corr lane must not
edit this file or `r_rev_w12_virtio_net.rs`.
