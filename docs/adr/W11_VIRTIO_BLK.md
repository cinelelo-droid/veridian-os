# W11 — virtio-blk device model for the Linux-guest leg

Lane `w11-virtio-blk`, branch `feat/w11-virtio-blk` off `wave1/integration`.
Status: implemented (device model + leg wiring + host pins); guest probe
evidence state recorded in `docs/tracku/W11_VIRTIO_BLK.md`.

## Problem

The Alpine bzImage boots under `vmm_smoke/src/linux_leg.rs` to
`Calibrating delay loop` (w9) but sees no block device, so there is
nothing to mount for a future `/init` leg. The virtio PCI transport
(`vmm_smoke/src/virtio/pci.rs`), the split-virtqueue engine
(`queue.rs`), and the `GuestMem` flat-slice accessor already exist and
are exercised by `console.rs`/`vsock.rs` — the missing piece is the
§5.2 device on top plus the bus wiring that lets the guest's PCI probe
reach it.

## Decision

1. **`vmm_smoke/src/virtio/blk.rs`** — a `VirtioBlk<'a>` model in the
   exact `console.rs` pattern: it wraps `VirtioPciDevice<'a, 1>`
   (one requestq; `VIRTIO_BLK_F_MQ` is not offered) and adds the
   §5.2.6.4 request state machine. No second virtqueue implementation —
   `pop_avail`/`complete`/`needs_irq` come from `queue.rs`, notify
   decode / MSI-X decision / NEEDS_RESET latching from `pci.rs`.
   `forbid(unsafe_code)`, `no_std`, no alloc.

2. **Guest-visible contract**:
   - PCI: vendor `0x1AF4`, device `0x1042` (`0x1040 + 2`), class
     `0x01 0x00 0x00` (mass storage / SCSI — what QEMU's
     `virtio-blk-pci` reports), subsystem device id `0x0042`.
   - Virtio device id 2, non-transitional modern device
     (`VIRTIO_F_VERSION_1` in the offered transport set).
   - Offered device features: **`VIRTIO_BLK_F_FLUSH` (bit 9) only**.
     `SIZE_MAX`/`SEG_MAX`/`GEOMETRY`/`RO`/`BLK_SIZE`/`TOPOLOGY`/
     `CONFIG_WCE`/`MQ`/`DISCARD`/`WRITE_ZEROES`/`LIFETIME`/
     `SECURE_ERASE`/`ZONED` are not offered.
   - Device config = `virtio_blk_config` (36 B, spec §5.2.4):
     `capacity` in 512-byte sectors; every other field is 0 because
     its feature bit is not offered — spec-conformant drivers read
     only negotiated fields.
   - Request types honored: `IN` (0), `OUT` (1), `FLUSH` (4),
     `GET_ID` (8). Request layout per §5.2.6.4: header desc
     (`{type:u32, ioprio:u32, sector:u64}`, 16 B, device-readable),
     zero or more data descs, one-byte status desc (device-writable,
     the last byte of the chain). Status values: `VIRTIO_BLK_S_OK=0`,
     `VIRTIO_BLK_S_IOERR=1`, `VIRTIO_BLK_S_UNSUPP=2` (UNSUPPORTED is
     defined but unreachable under the violation rulings below).

3. **Backing store**: in-memory generated disk. The leg commits
   `W11_DISK_SECTORS` 512-byte sectors through grant-band frames mapped
   at a private VA; `W11Disk` (in `linux_leg.rs`) implements the
   `BlkBackend` trait over them. Provenance: generated — zero-filled
   except a `0x55AA` MBR signature at bytes 510–511 of sector 0 and an
   ASCII tag `VERIDIAN-W11-PTVBLK` in sector 1; it is a scratch disk
   for the probe leg, not a real rootfs (a future lane stages a real
   image — the payload member door exists).

4. **Leg wiring** (`linux_leg.rs`):
   - The guest has no MCFG (ACPI tables carry none), so config space
     is reached by **CF8/CFC mechanism 1**: a `0xCF8` write latches
     `CONFIG_ADDRESS`; `0xCFC..0xCFF` decode `bus/dev/fn/offset`.
     Our device lives at **bus 0 dev 2 fn 0** — the slot QEMU's
     `virtio-blk-pci` takes in the check-boot-smoke topology. Other
     slots decode to the dead-bus default `0xFFFFFFFF` (size-masked).
   - I/O BAR, notify BAR, and common/device-cfg windows are all the
     transport's decode — the leg forwards port I/O inside the
     assigned I/O BAR and NPFs inside the assigned notify BAR.
   - **GuestMem view**: the model needs a contiguous `&mut [u8]`
     over guest RAM. The leg installs a flat VA window
     (`W11_GVA_BASE + gpa`) by mapping every `GpaMap`-recorded frame
     once, right after the gmem commit pass. `GpaMap::read` is
     re-pointed at this window: the kernel's `SYS_FRAME_UNMAP`
     removes *every* caller mapping of a cap and
     `SYS_VSPACE_MAP_FRAME` refuses an occupied VA, so the old
     map→copy→unmap read path and a shared window cannot coexist —
     routing the census reads through the window makes the window
     permanently stable (and the census reads syscall-free).
   - **Doorbell**: the notify page is `gmem_map`'d (lazily, on first
     NPF) read-write so guest writes retire — EPT violations do not
     advance RIP, so an unmapped doorbell would spin forever. Queue
     progress is driven by a per-exit `pending_avail` poll on queue 0
     rather than by the doorbell itself, so a silently-landed kick can
     never stall the device; each service drains every posted chain.
   - **MSI-X BAR (BAR3)** needs table/PBA storage the model reads by
     GPA. The BAR lands wherever the guest assigns it (always above
     e820 RAM here), and the flat window cannot cover sparse GPAs —
     `SYS_VSPACE_MAP_FRAME` has no replace, there is no vaddr-scoped
     unmap, and a shared backing frame cannot exceed `MAX_MAPPINGS=4`
     recorded mappings, so filling the `[ram_size, BAR3)` hole costs
     one cap per page. Instead the leg **pins the BAR's internal base
     at `ram_size`** — a guest-aligned GPA just past real RAM covered
     by one extra page of the window — while shadowing the guest's
     written base on `BAR3` config read-back (probe writes pass
     through; base writes are stored verbatim for echo, `ram_size` is
     what the transport records). Guest-visible cfg space is bit-
     faithful. The backing frame is committed in both gmem (at the
     guest's assigned GPA, so table writes land) and the window (at
     `ram_size`, so the transport's `msix_table_entry` reads land).
   - Interrupt delivery: `InjectDecision::Inject{addr,data}` →
     `vm_inject_interrupt(vm_cptr, data & 0xFF)` — the existing
     VM-entry door (the MSI-X message data *is* the vector). `Masked`
     entries drop per the transport's PBA semantics; `Disabled`/
     `Unmapped` are dropped silently — no log line exists (the ISR
     bit still sets per spec).

5. **Error rulings** (the same two-class split the hostile suite pins
   on console/vsock): every *routed* guest protocol violation is a
   named `BlkError` plus `DEVICE_NEEDS_RESET` — short/missing/
   misdirected header, missing, non-writable, or zero-length status
   desc, data-desc
   direction violation, `FLUSH` carrying data or sent without the
   negotiated feature, spec-assigned request types whose feature was
   not negotiated (`GET_LIFETIME`/`DISCARD`/`WRITE_ZEROES`/
   `SECURE_ERASE`), unassigned type values, data length not a
   multiple of 512, and a sector window reaching past `capacity`.
   *Execution* failures complete the chain with a status byte instead
   — backend I/O errors write `VIRTIO_BLK_S_IOERR` (the generated
   backend cannot produce one; the trait keeps the path for real
   backends). Unroutable accesses (decode gated off, GPA outside the
   notify window) pass through as transport errors with the device
   clean — the transport's own rules decide which latch.

## Rejected alternatives

- **IDE/PATA emulation** — the guest's `ata_piix`/`ata_generic` probe
  would need two I/O BARs + bus-master IDE DMA + IRQ14/15 (no PIC
  exists in this VMM at all); virtio-blk needs only the transport
  already built. Rejected: much larger device surface, plus an
  interrupt leg with no delivery door.
- **virtio-scsi** — a second device class plus the SCSI command set
  and its own eventq/controlq just to expose one disk. Rejected:
  strictly more machinery for the same guest-visible disk.
- **Kernel-side device** — putting the block device in the Veridian
  kernel/VMX layer instead of `vmm_smoke` would touch the frozen
  surface and the authored VM paths for a test-harness need.
  Rejected: `vmm_smoke` is test-domain; zero frozen-ABI change is a
  lane gate.
- **Doorbell-driven service** (service only on notify NPF) — rejected
  for the poll because a doorbell write landing in a mapped window
  produces no exit; polling `avail.idx` per exit is one aligned read
  and makes the kick purely advisory.

## Remaining bounds (stated, not hidden)

- **INTx interrupts undeliverable** — no PIC/IO-APIC/LAPIC model
  exists. Interrupt delivery is MSI-X-only; a guest that never enables
  MSI-X completes chains but is never interrupted (Linux's modern
  virtio-pci path enables MSI-X whenever the cap is present, and it
  is).
- **MSI-X BAR3 pinned internally** — the transport's stored base is
  `ram_size` regardless of the guest's write; config read-back echoes
  the guest's value faithfully and one frame backs both views. A
  guest that placed BAR3 inside e820 RAM would collide (`gmem_map`
  fails, logged `w11 bar3 collide`) — impossible for a spec allocator
  (BARs never overlap RAM) and harmless to the device (reads hit the
  real RAM frame at that GPA either way only if it were committed;
  uncommitted it stays an honest logged bound).
- **BAR3 probe-lookalike wedge** — the probe heuristic
  `full && (val & !0xFFF) == 0xFFFF_F000` classifies a *real* base
  write whose address bits are all-ones-in-mask as a size-probe:
  `written=false`/`probe=true` latch, cfg echo answers the transport's
  size mask, and the gmem/window commit never runs — guest MSI-X
  table writes then NPF into the generic ept-repeat bound while
  queue service continues (the interrupt leg wedges, the device
  stays live). Reachable only by a guest choosing a `0xFFFFFxxx`
  base — the ROM-space pattern no real allocator picks.
- **BAR3 rewrite can never remap** — a second base write retries the
  window map at the already-occupied `W11_GVA_BASE + ram_size` VA
  (`SYS_VSPACE_MAP_FRAME` refuses occupied VAs), fails
  `w11 bar3 map failed`, and the first committed GPA stands while
  cfg read-back still echoes the new shadow base. One-shot BAR
  semantics — a conformant enumeration writes a BAR once.
- **Dead `eager map failed` NPF arm** — the BAR3 NPF guard is
  unreachable code: `w11_bar3_gpa` is only assigned inside the
  commit's success branch, so an NPF can never land on it; the real
  failure mode (NPF on a base that failed to map) falls through to
  the generic ept-repeat bound instead. Harmless — stated, not
  removed.
- **`GET_LIFETIME`/`DISCARD`/`WRITE_ZEROES`/`SECURE_ERASE`/`ZONED`**
  are violations here (features not offered), not `UNSUPPORTED`
  completions — consistent with the house NEEDS_RESET rule for
  negotiated-feature misuse.
- **One-page hole in the flat window** — the kernel payload member's
  index-0 frame (`KERNEL_GPA`) cannot be re-resolved post-commit:
  a nested index-0 cap shares its cptr with the containing CNode
  (kernel `cptr_has_remaining_bits` stops the cptr walk at level 1),
  so `SYS_VSPACE_MAP_FRAME` sees the CNode, not the frame. Every
  other page maps — zero-fill/authored caps at mint time (still at
  root slots), payload caps via the `cptr + (j << 12)` encoding for
  index > 0. The hole is covered by a scratch frame so `GuestMem`
  stays one live mapping, `GpaMap::read` short-stops on it, and the
  model's `set_mem_gap` fails any descriptor overlapping it
  (`BlkError::MemGap`) rather than trusting stand-in bytes.
- **Capacity is fixed** for the device's life — no resize
  (`config_generation` stays put; the transport's bump door exists
  unused).
- Guest probe evidence (`virtio_blk`/`vda` in the kernel log) is
  attempted by the lane runner and either captured verbatim into
  `kernel/logs/w11-virtio-blk/` or parked with the named blocker —
  see `docs/tracku/W11_VIRTIO_BLK.md`.
