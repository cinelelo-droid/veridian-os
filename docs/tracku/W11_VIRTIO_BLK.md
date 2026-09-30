# W11-VIRTIO-BLK — a real virtio-blk device for the Alpine guest: §5.2 device model on the 31.1 transport, CF8/CFC host bridge in `linux_leg`, generated scratch disk; guest `virtio_blk`/`vda` probe leg attempted verbatim (or named-bound parked)

Status: **IMPLEMENTED** on `feat/w11-virtio-blk` (base
`origin/wave1/integration`). The lane gives the Alpine Linux guest
a virtio-blk device it can see — the missing piece between
"console boots to `Calibrating delay loop`"
(`w9-native-halt-console`) and mounting a rootfs for the `/init`
leg. Nothing in the frozen ABI changed: `vmm_smoke` is the
test-domain vehicle crate.

## 1. The device — `vmm_smoke/src/virtio/blk.rs`

- One requestq (`BLK_NQ == 1`; `VIRTIO_BLK_F_MQ` is never offered —
  `NUM_QUEUES` reads 1).
- §5.2.4 config image, 36 bytes: `capacity` (le64) live, every
  other field zero — `size_max`/`seg_max`/geometry/`blk_size`/
  `topology`/`writeback`/`num_queues` are spec-dead behind features
  this model never offers (`BLK_SIZE`, `MQ`, `TOPOLOGY`,
  `WRITE_BACK`, `GEOMETRY`, `SEG_MAX` all unoffered).
- Offered feature set: `TRANSPORT | VIRTIO_BLK_F_FLUSH` exactly.
- Request state machine (§5.2.6.4): `{type, ioprio, sector}` header
  → data descs → status byte. `IN` fills device-writable descs from
  the backend; `OUT` drains readable descs to it; `FLUSH` (no data
  descs) calls `backend.flush()`; `GET_ID` writes the serial
  zero-padded to 100 B. Status byte = last byte of the chain's last
  desc; `used.len` = bytes written + 1 for IN/GET_ID, else 1.
- Two-class error split (same as console/vsock): routed violations
  (unknown/gated type, FLUSH-without-feature, FLUSH-with-data,
  header/status/direction shape failures, non-512 payload,
  sector-window past capacity, chain < 2 descs) → named `BlkError` +
  `DEVICE_NEEDS_RESET`. Backend execution failure → the chain
  completes with `S_IOERR` (a completion, not a violation).
- `BlkBackend` trait: `capacity()`/`read()`/`write()`/`flush()`/
  `serial()` — the disk itself is the caller's. The K leg binds a
  generated scratch image; host pins bind a `Vec<u8>` array.
- `forbid(unsafe_code)`, `no_std`, no alloc — payload streams in
  512-byte chunks through a stack bounce buffer; descs that split
  sector boundaries are handled by bounding each chunk to BOTH the
  desc tail and the current sector edge.

## 2. The leg glue — `vmm_smoke/src/linux_leg.rs`

- **Flat guest-RAM window** (`W11_GVA_BASE = 0x0000_1000_0000_0000`):
  every guest-RAM frame is `vspace_map_frame`'d at
  `win_base + gpa`. `GuestMem` needs a contiguous slice, and
  `GpaMap::read` is re-pointed through the window —
  `SYS_FRAME_UNMAP` tears every caller mapping of a cap and
  `SYS_VSPACE_MAP_FRAME` refuses an occupied VA, so the legacy
  map→copy→unmap read path cannot coexist with the model's view.
  When the window is absent the legacy path still runs (census
  unaffected). Partial install → device honestly not presented.
  Zero-fill and authored frames are mapped **at mint time** while
  their caps still sit at a root slot; the two payload-window
  members are mapped post-commit via the `cptr + (j << 12)`
  encoding — every index except 0, which shares its cptr with the
  containing CNode (kernel `cptr_has_remaining_bits` stops the
  cptr walk at level 1, so an index-0 leaf resolves to the CNode
  itself and can never be re-mapped). The kernel member's first
  page (`KERNEL_GPA`) is the one honest hole: a scratch frame
  keeps the window one live mapping, `GpaMap::read` short-stops
  on it, and the model's `set_mem_gap` makes any descriptor
  overlapping it fail `BlkError::MemGap` — never silently served
  from the stand-in.
- **PCI host bridge**: no MCFG is staged, so the guest uses
  mechanism-1 `CF8`/`CFC`. The device sits at bus 0 dev 2 fn 0
  (the QEMU virtio-blk-pci topology slot); every other slot decodes
  to the dead-bus default. `CFC..CFF` sub-dword offsets are folded
  into the effective cfg offset.
- **BAR3 (MSI-X) pin+shadow**: the transport-internal BAR3 base is
  pinned at `ram_size` (the flat window extends one page over it);
  the guest-written base is accumulated in a shadow dword and echoed
  bit-faithfully on cfg read-back (probe all-ones writes pass
  through so the transport's size-mask answer stays honest). On a
  real base write the internal frame is committed: `vspace_map` at
  `W11_GVA_BASE + ram_size` + `gmem_map` RW at the guest's GPA.
- **Notify doorbell**: the notify BAR page is `gmem_map`'d lazily on
  first NPF (an unmapped doorbell write cannot retire — EPT exits do
  not advance RIP), then the requestq is serviced. Map failure is a
  bounded named bound (8 tries), never an infinite NPF loop.
- **Per-exit poll**: every serviced exit drains the requestq
  (`pending_avail` via the engine) — kicks are advisory under this
  harness, so a missed doorbell can never stall service. Gated on
  the queue being enabled and `!NEEDS_RESET`.
- **IRQ delivery**: INTx is not wired on this VMM (ADR bound) —
  only an armed MSI-X entry produces `Inject{addr,data}` →
  `SYS_VM_INJECT_INTERRUPT(vm, data as u8)`; `Masked`/`Unmapped`/
  `Disabled` complete the chain silently per spec (ISR bit set).
- **Scratch disk**: 4 grant-band 2 MiB frames at `W11_DISK_VA`
  (= 8 MiB = 16,384 sectors) — zero + `0x55AA` MBR signature +
  `VERIDIAN-W11-PTVBLK` tag in sector 1. Provenance documented in
  the ADR; a scratch device for the probe leg, not a rootfs.

## 3. Guest-visible contract

PCI `00:02.0`, device id `0x1042` (virtio id 2), mass-storage class
(`0x01/0x00/0x00`), non-transitional subsys `0x0042`. BAR0 = I/O
(common-cfg 56 B / ISR / 36-byte device-cfg), BAR1 = 64-bit notify,
BAR3 = 32-bit MSI-X table+PBA. One queue, `VIRTIO_BLK_F_FLUSH`
offered, capacity 8 MiB.

## 4. Evidence

- Host pins: `kernel/tests/r01a-host/src/r_w11_virtio_blk.rs` —
  25 `#[test]` fns (`r_w11_virtio_blk::*`), green at branch tip
  (24 + the `mem_gap` overlap guard).
- K leg: `kernel/logs/w11-virtio-blk/carrier-release.host-smp1-m512.log`
  (+ cmd.txt). The device reaches the guest bus verbatim:
  `w11 flat window gva=0x100000000000 len=0x3400000`,
  `w11 disk committed sectors=16384`,
  `w11 virtio-blk present: pci 00:02.0 id 0x1042`.
  Guest boot is UNREGRESSED vs w9 — parks at the identical
  `Calibrating delay loop...` (first-timer-tick bound, w10's lane).
- Guest `virtio_blk`/`vda` probe line: **parked**, blocker verbatim —
  the guest needs the timer tick to advance past delay calibration
  into PCI bus enumeration; driver registration sits behind it
  (LAPIC LVT is the w10-guest-tick lane's live scope). The device is
  proven present VMM-side; nothing guest-visible is fabricated.
