# W13-VIRTIO-RNG -- a virtio-rng entropy device for the Alpine guest: spec-5.5 device model on the 31.1 transport, third function on the CF8/CFC bridge, named deterministic source; guest `virtio_rng` probe leg attempted verbatim (or named-bound parked)

Status: **IMPLEMENTED** on `feat/w13-virtio-rng` (base
`origin/wave1/integration` @`02672b72b`). The lane gives the Alpine
Linux guest a third PCI virtio function -- an entropy device it can
enumerate -- on top of the same transport, engine, flat window, and
host bridge the blk/net chains landed. Nothing in the frozen ABI
changed: `vmm_smoke` is the test-domain vehicle crate.

## 1. The device -- `vmm_smoke/src/virtio/rng.rs`

- One queue (`RNG_NQ == 1`): the requestq, index 0 -- the spec
  assigns exactly one queue; `NUM_QUEUES` reads 1.
- PCI identity: vendor `0x1AF4`, device `0x1044` (`0x1040 + 4` --
  non-transitional, the merged net/blk convention; transitional
  `0x1005` rejected -- this transport is modern-only, VERSION_1
  mandatory), class `0xFF 0x00 0x00` (unclassified -- what QEMU's
  `virtio-rng-pci` reports), subsystem `0x0044` (transport-derived).
- Spec 5.5.1 taken verbatim: **no device cfg** (`RngDeviceCfg` is the
  zero-byte image -- the DEVICE_CFG cap reports length 0, reads return
  the defined zeros, writes are the defined no-op) and **no device
  feature bits** (offered = `TRANSPORT` exactly; any device bit in a
  driver mask is the transport's `FeaturesRejected`, not a violation).
- Requestq service (spec 5.5.6): pop one validated chain -- every
  real descriptor must be device-writable (`DescNotWritable`; the
  driver posts buffers the device fills) checked before a byte
  moves -- then `backend.fill` per span in <=512-byte chunks through
  a stack bounce buffer, the chain completes with `used.len` = bytes
  written guest-side, and the queue's interrupt decision is
  evaluated. Queue-empty idles; malformed chains are counted
  (`Transport(Queue(..))`), never a crash.
- **Short fill is an outcome**: a backend returning fewer bytes than
  the span (or 0 -- the drained-source case) ends the chain early;
  `used.len` reports exactly what landed and the rest of the buffer
  is untouched. The leg source never short-fills; the semantic
  exists so a real feed can honestly say "nothing right now".
- Two-class error split, same as console/vsock/blk/net: routed
  violations -> named `RngError` + `DEVICE_NEEDS_RESET`;
  `Transport(..)` carries the engine's own latching. Execution
  outcomes stay completions (rng has no status byte -- completion is
  the answer).
- `RngBackend` trait: `fill(dst) -> usize` -- the source itself is
  the caller's. The K leg binds **`W13Entropy`: a seeded xorshift64*
  PRNG keyed off the named constant `W13_RNG_SEED`
  (`0x5713_5EED_D11C_E47E`) -- DETERMINISTIC and NON-CRYPTOGRAPHIC**,
  named verbatim because it is the contract: this lane grows the
  virtio control surface, not an entropy claim. No `/dev/urandom`
  read path exists on this leg and none is added; nothing claims
  hardware entropy -- never fabricated. A real feed swaps the backend
  without touching the model.
- `set_mem_gap(lo, hi)` -- the leg declares the flat window's
  index-0 `KERNEL_GPA` hole; a descriptor overlapping it fails
  `RngError::MemGap`, never writes through the scratch stand-in.
- `forbid(unsafe_code)`, `no_std`, no alloc.

## 2. The leg glue -- `vmm_smoke/src/linux_leg.rs`

- **Third PCI function**: rng sits at bus 0 dev 4 fn 0 -- the next
  virtio-pci slot after net's 00:03.0. `w11_cfg_decode` keeps its
  name/shape and gains the `W13_PCI_DEVNO` arm (slot 2).
- **Device-generic cfg machinery**: `w12_cfg_write`/`w12_cfg_read`
  serve the rng leg through `W12PciDev::Rng` -- one code path serves
  all three devices, tag `"w13"`, and the corr suite's lane-indexed
  BAR3 splices stay verbatim.
- **BAR3 pin**: rng's internal MSI-X page is pinned at `ram_size +
  W13_BAR3_PIN_OFF` (`+0x2000` -- one page above net's `+0x1000`, two
  above blk's); `win_len` reaches `ram_size + 0x3000` when all three
  commit. Same eager gmem-commit + shadow-echo semantics, per-device
  state (`w13_bar3_*`). The inherited bounds (probe-lookalike
  `0xFFFF_F000` wedge, rewrite-never-remaps, dead `eager map failed`
  NPF arm) are named in the ADR verbatim.
- **Notify BAR**: one doorbell page (the single requestq) -- blk's
  single-cursor scheme (`w13_notify_gpa`, re-keyed on BAR rewrite;
  lazy gmem-map on first NPF; the same bounded map-failure bound).
- **Per-exit poll**: the requestq drains on every serviced exit
  gated on `queue_engine(Q_REQ)` live + `!needs_reset` -- kicks are
  advisory under this harness, a missed kick can never stall a fill.
- **Interrupts**: used-ring notify rides the SAME merged inject
  door -- MSI-X `Inject{data}` -> `vm_inject_interrupt`; INTx stays
  unwired (the blk/net ADR bound). Never a second path.
- **Census**: `w13 done: rng_present= rng_fills= rng_bytes=
  rng_needs_reset= rng_notify=` closes the run, joining the union
  block.

## 3. Device present, guest bind parked -- the honest evidence line

`linux_leg` prints `[vmm_smoke] w13 virtio-rng present: pci 00:04.0
id 0x1044` when the flat window committed (the device needs no
image -- spec 5.5.1 defines neither cfg nor features). The
guest-side `virtio_rng`/`hwrng` bind is **parked** with the named
blocker standing: Alpine's `linux-virt` builds
`CONFIG_HW_RANDOM_VIRTIO=m`, so even enumerated, no module can
bind without an initramfs/module loader. (a) [corrected by
corr-w13-virtio-rng, closing F-W13VR-REV-1]: the original text
read "the guest still needs the timer tick to advance past
`Calibrating delay loop` into PCI enumeration -- the boot parks
at the OOM frontier before enumerating" -- wrong. The committed
carrier log proves the guest RAN `pci_direct_probe`: the
calibration is skipped (:67923), 557 `outl 0xCF8` latches + ~551
data-port reads are the devfn scan, then `pci_sanity_check`
failed because no 00:00.0 host bridge function answered on bus 0
-- `PCI: Fatal: No config space access function found` (:110792)
and `PCI: System does not support PCI` (:126706). The corr lane
models the platform host bridge at 00:00.0
(`vmm_smoke/src/boot/pcihost.rs` -- the i440FX-class header:
Intel vendor `0x8086`, device `0x1237`, rev `0x02`, class
HOST_BRIDGE `0x0600`, serving the same `w11_cfg_decode` arm
convention -- never a second decode path), so the sanity check
lands and the bus-0 walk reaches the virtio functions; the wider
platform decode (PAM/DRAM semantics, companion functions) stays
parked to the pci-hostbridge lane. Device presence is proven
VMM-side -- the PCI function responds, the transport negotiates.
Never fabricated.

## 4. Gates + bookkeeping

- Host pin suite: `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh` -- zero `kernel/src`/`shared`
  bytes.
- `cargo check -p vmm_smoke --target x86_64-unknown-none`.
- `init/src/loader.rs` `stage_span` re-measured on the union ELF:
  78 PT_LOAD pages + 4 stack + DDENV = demand 83, band widened
  3888..3970 -> 3888..3971 inside the same fence headroom
  (3971..4096); the six sibling band pins + the two loader census
  cells re-aimed with this lane's tag per convention.
- KVM carrier leg: `tools/run-w3-linux-guest-r2.sh
  --linux-guest-carrier --cpu host --smp 1 --memory 512 --release`
  -- verbatim tails in
  `kernel/logs/solo-integration/w13-virtio-rng.cmd.txt`.
- TRACK-U END row `| w13-virtio-rng |`; lib.rs sorted MODS/ROWS
  admits + END `pub mod r_w13_virtio_rng;`.
