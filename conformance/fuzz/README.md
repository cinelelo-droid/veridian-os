# conformance/fuzz — Phase 39.3 host-side fuzz corpus

Host-executable **pure-parser drivers** over the roadmap's five named
LDD-facing surfaces, plus a committed `.hex` corpus per harness with
pinned verdicts (`expected.txt`). Everything runs on a normal host
toolchain — no kernel, no SVM — and every run is deterministic: the
corpus replays verbatim and the seeded sweeps are SplitMix64-driven
(the same PRNG the retiring `guest_control` harness used).

```sh
# From ANY cwd — never from inside the repo (the root .cargo/config.toml
# sets build-std and breaks a host-target build):
tools/run-r39-3-fuzz.sh
# or directly:
(cd /tmp && cargo run --manifest-path $REPO/conformance/fuzz/Cargo.toml --bin fuzz-run)
(cd /tmp && cargo test --manifest-path $REPO/conformance/fuzz/Cargo.toml)
```

`fuzz-run` exits nonzero on any corpus drift; the `expected.txt` pins
are the contract — a drift is a finding to disposition, never text to
edit into silence (P39-R8). Structural registration pins live in
`kernel/tests/r01a-host/src/r39_3.rs`.

## Harnesses and their parsers

| harness | corpus | drives | surface |
|---|---|---|---|
| `d3-wire` | 27 cases | `D3SessionTable` (`shared/src/d3_session.rs:51`: `bind:67` `release:96` `pull_next:155` `arm_pull:136` `lapse_pull:145` `add_fd:110` `owns_fd:101` `drop_fd:124`) + reply codecs (`shared/src/d3_contract.rs`: `d3_vfs_err:241`, `d3_vfs_is_err:249`, `d3_vfs_err_code`, `d3_vfs_val_payload`) | The 8-word `[op,tid,a2..a7]` mailbox wire the LDD consumes — only `D3_VFS_HELLO`(0x40) binds; `D3_OP_HELLO`(0x30) returns the unknown-op sentinel since a-d3-corr (F-D3-A-7). NEXT/CLOSE, pull arming, fd ownership, the 0x30..0x4F op space. The per-domain `match op` dispatch lives in Ring-3 mains (not host-compilable) — the driver mirrors it 1:1 over the table + codecs. |
| `n1-vb-wire` | 16 cases | `codec::try_decode` (`vmm_smoke/src/vb1/codec.rs:33`), `Session::feed_bytes` (`session.rs:515`), `Connector::feed_bytes` (`connector.rs:494`), `contract::{decode_header, validate_frame, op_min_payload}` (`shared/src/vbridge_contract.rs:251`) | **N1 deferral (honest)**: `shared/src/n1_contract.rs` is absent — the N1 wire contract never landed (34-K1 deferred). The harness drives the surviving net-provider wire: the VB1 session carrying `VB_FUNC_CLASS_NET` exports — magic/len bounds, class/op tables, min-payload, direction legality, tag windows, epoch — exactly the wire an N1 LDD would ride. |
| `vsock-frames` | 23 cases | `VsockDevice::service_doorbell` → `on_tx_chain`/`on_tx_pkt` (`vmm_smoke/src/virtio/vsock.rs` ~lines 1180–1700: header field checks, conn table `MAX_CONNS=8`, credit window `VSOCK_RX_CAP=4096`, inbound-shut, dead-tuple RST absorb) | Full virtio-vsock device armed the r31_4 way (BARs, `{INDIRECT,EVENT_IDX,VERSION_1}`, 3 queues). Records are packet posts — CID/port/type/op/flags/len attacks, write-flag inversion, indirect shells, credit exhaustion, lifecycle. |
| `virtq-desc` | 33 cases | `QueueLayout::compute` (`vmm_smoke/src/virtio/queue.rs:283`), `pop_avail`/`walk_chain` (`:909`/`:767`), `vring_need_event` (`:1006`) | The armed queue engine of a real `VirtioPciDevice` — desc-table content in guest RAM: chain loops, OOB heads/nexts, `addr+len` wraps, unknown flag bits, indirect-table attacks (not-negotiated, NEXT-set, len-0/odd, misaligned, OOB, nested), avail-ring index jumps. |
| `pci-cfg-write` | 15 cases | `CfgShadow::new` + `CfgShadow::write` (`vmm_smoke/src/pt/cfgshadow.rs:752`) against a `MockDoor` | Guest-written config dwords — BAR whitelist (probe/program/partial/IO/ROM), authored MSI/MSI-X caps (door-forward vs drop), excised curated spans, cap-chain walk (loop/runaway/below-0x40), command-door + MSI-X door refusal, drop histogram integrity. |

## Corpus encodings

- **d3-wire**: each 64-byte chunk = one mailbox message `[op, tid, a2..a7]` (u64 LE). Trailing <64B = `tail:short`.
- **n1-vb-wire**: a raw byte stream — `VB_MAGIC u32 | len u32 | class u16 | op u16 | tag u32 | payload`; the runner streams it through `try_decode`, the accepter `Session`, and a `Connector` primed with `connect`+`send_export`.
- **vsock-frames**: records `[q:u8, split:u8, fl:u8, len:u16][payload]` replayed against ONE device — conn state persists across records. `q`: 0=RX 1=TX 2=EVENT. `split`: 2-desc chain boundary. `fl` bit0: invert the WRITE flag; bit1: indirect shell at `ITAB`.
- **virtq-desc**: `mode:u8(bit7=indirect withheld) | head:u16 | avail_idx:u16 | ndesc:u8 | desc-image | itab-image`. mode1 = `{size u16, desc u64, avail u64, used u64}` → `QueueLayout::compute`; mode2 = `{event,new,old}:u16` → `vring_need_event` + `needs_irq`.
- **pci-cfg-write**: `declsel:u8 | image[256] | records{off:u16, size:u8, pad:u8, value:u32}`. `declsel[2:0]` picks the declared-BAR preset, bit3 = door refuses `write_command`, bit4 = refuses `write_msix_mc`.

`conformance/fuzz/tools/gen_corpus.py` regenerates the corpus
deterministically — `python3 conformance/fuzz/tools/gen_corpus.py` +
`git diff` audits corpus drift (the script exists so no seed is a
binary blob; inputs are field-built).

## guest_control mining (row 39.3's transfer duty)

`kernel/src/guest_control/fuzz_harness.rs` (~221 lines, `#[cfg(test)]`,
dies with the module in 39.4). Transferred case families:

- **decode totality** — random-bytes legs in every harness's `sweep`.
- **valid-then-corrupt** — canonical stream + per-byte mutation (all five).
- **packed-field policy** — VB1 class/op/tag combos, vsock op×flags, desc
  flag bits, PCI size/alignment classes.
- **length/index/sequence attacks** — VB1 `len` lies (short/oversize/
  truncated-tail), vsock `hdr.len` vs gathered bytes, desc-chain next
  indices, avail-ring index jumps, PCI cap-chain loops.
- **the PRNG itself** — `src/prng.rs` carries SplitMix64 verbatim so
  seeded sweeps replay bit-identically.

## Coverage notes (honest bounds)

- `VirtqError::TotalBytesOverflow` (>2^32 chain total) is not reachable
  through in-RAM descriptor tables at qsize 8 + the 4 KiB itab image;
  `len-wrap` exercises the addr+len range guard that gates it.
- `VirtqError::AreaOverflow` decodes to `AreaOutOfRange` under the
  layout checks' ordering — `layout-wrap` pins the observed verdict.
- `d3_session` slot-index methods are preconditioned (`idx` must come
  from `bind`/`find`); the driver mirrors production discipline and
  never fabricates an index — OOB-index is not a wire input.
