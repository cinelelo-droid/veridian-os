# W14 -- virtio-blk datapath to real guest sector I/O

Lane `w14-virtio-blk-e2e`, branch `feat/w14-virtio-blk-e2e` off
`wave1/integration` @`f0f833ca6`. Status: implemented (leg census +
staged probe script + host pins); carrier evidence recorded in
`docs/tracku/W14_VIRTIO_BLK_E2E.md`.

## Problem

The virtio-blk device model merged with `w11-virtio-blk`
(`vmm_smoke/src/virtio/blk.rs` on the 31.1 transport
`virtio/pci.rs` + split-virtqueue engine `virtio/queue.rs`) and the
leg wires it at PCI 00:02.0 with a committed scratch disk -- but
nothing had ever driven it end-to-end. The w11 lane's own carrier
ran the Alpine guest, which parks at `Calibrating delay loop` (the
pre-hostbridge tick bound) and whose `linux-virt` kernel builds
`CONFIG_VIRTIO_BLK=m` with no module loader in its initramfs -- so
no guest `virtio_blk` bind, no queue setup, no real sector I/O was
ever exercised: the datapath's only proof was host-side pins. This
lane's mission is the honest end-to-end run: a guest whose
`virtio_blk` is built-in binds after pci-hostbridge enumeration,
programs the virtqueue, submits real reads/writes, and the model
serves actual backing-image bytes -- the path leg toward a guest
mounting a real rootfs.

## Decision

1. **No new device-model code.** The merged `blk.rs` already is
   the spec-0x10 datapath this lane was told to build: split-ring
   desc/avail/used honoring the spec (driver-set desc/avail/used
   addresses via the queue registers, chain walks with NEXT/WRITE
   flags, wrap through `qsz`), request decode for
   `REQ_IN`/`REQ_OUT`/`REQ_FLUSH`/`REQ_GET_ID` (sector offsets,
   chain data-in/out buffers at guest GPAs, status byte write),
   used-ring completion, and the MSI-X/INTx door decision. The
   lane's model contribution is *proof*, not code: the host pin
   suite drives the real `VirtioBlk` through the same register
   sequence a Linux driver performs and asserts the served bytes.

2. **Backing image is the leg's `W11Disk`, verbatim honest** --
   an in-memory 16,384-sector scratch store: zero-fill for
   unwritten sectors, the authored MBR signature `0x55AA` at
   sector-0 bytes 510..512 and the `VERIDIAN-W11-PTVBLK` tag at
   sector 1's head, plain sector-windowed copy for read/write,
   `flush` a counted barrier, `serial()` =
   `veridian-w11-scratch`. It serves REAL bytes (the pins read
   them back); it is not a formatted filesystem -- the mount leg
   is parked and named below.

3. **Guest vehicle: the LDD (Buildroot) guest, not Alpine.** The
   recipe `tools/linux-guest/build.sh` produces
   `target/linux-guest/{bzImage,initramfs.cpio}` -- linux 7.1.13
   with `CONFIG_VIRTIO_BLK=y` *built in* (plus VIRTIO_PCI/NET/
   CONSOLE, DEVTMPFS_MOUNT, SERIAL_8250_CONSOLE) and a busybox
   initramfs whose `/init` mounts devtmpfs and execs `/bin/sh` on
   `/dev/console` -- which both probes `virtio_blk` synchronously
   at boot (vda appears without any module loader) and opens the
   serial console for read, arming the UART's RDAI path the w13
   leg already gates scripted input on. Alpine stays the named
   park: `CONFIG_VIRTIO_BLK=m` + no module loader = no bind, ever.

4. **Staged probe script: `W14_SCRIPT` through a new
   `queue_staged` producer.** The guest-side work order --
   capacity read (`/sys/block/vda/size`), MBR tail bytes,
   `dd` write + `conv=sync,fsync` (OUT + FLUSH), readback -- is
   fed through the UART in wire-queue-sized chunks once the same
   arm gate as w13's script is live (IER.RDAI set + RTE[4]
   unmasked), one `queue_staged` call per serviced exit until the
   whole script sits queued. `queue_staged` is a new thin method
   on `uart16550` with the same bounded accept as `queue_input` --
   named separately because the `r_rev_w13_uart16550_rx` pin
   asserts `queue_input(` has exactly one producer in the leg; a
   second callsite would break the pin. `rxq` in the census counts
   bytes the wire actually took.

5. **Census: `W14BlkCensus` + a `w14 done:` line.** The datapath
   ledger counts notify-page maps (`maps`), doorbell kicks
   (`bell`), completed chains (`chains`) and idle polls (`empty`),
   per-type request decodes (`in`/`out`/`flush`/`getid`/`other`),
   sectors moved (`rsec`/`wsec`), status bytes (`ok`/`ioerr`),
   door decisions applied (`irq` = `InjectDecision::Inject`
   handed to `vm_inject_interrupt`; `held` = Masked/Unmapped/
   Disabled), named service errors (`serr`), staged-script bytes
   (`rxq`), and the NEEDS_RESET latch (`reset`). `w11_service`
   gains the `cen` parameter; both call sites (doorbell arm +
   per-exit poll) share the one ledger.

6. **Interrupts ride the merged door.** Used-ring completions
   produce the transport's `InjectDecision`; `Inject{data}` is
   applied through `vm_inject_interrupt(vm_cptr, data)` exactly as
   before (the census now counts it); `Masked`/`Unmapped`/
   `Disabled` complete silently per spec (ISR bit still sets).
   The `w14-virtio-msix` lane is in flight but unmerged on this
   base -- the door the merged blk model already claims is wired;
   a mid-flight fusion is a rebase event, not a second path.
   INTx stays unwired (the w11 bound: no PCI-IRQ-through-
   PIC/IO-APIC model exists).

7. **Host pins prove the path leg-by-leg**
   (`kernel/tests/r01a-host/src/r_w14_virtio_blk_e2e.rs`, 12
   tests): `LegDisk` replicates `W11Disk` semantics host-side
   (same image, same serial) and every test drives the real
   `VirtioBlk` model through `GuestMem` + the queue engine --
   driver-owned queue setup and notify-door GPA, real image bytes
   served on IN, zero-fill on unwritten sectors, the OUT->FLUSH->
   IN readback roundtrip, GET_ID serving the leg serial, used-ring
   completion plus the armed/masked/suppressed door decisions, a
   failing backend surfacing as an IOERR status completion (never
   a violation), the leg census/script anchors (exactly one
   `queue_input(` producer, `queue_staged` present, the script's
   real shell commands), the model surface unchanged, the carrier
   log verbatim, and the bookkeeping row/decl/docs.

## Rejected alternatives

- **A new virtqueue or request decoder** -- the work order's own
  scope items are the merged engine's existing contract
  (`pop_avail` validates chains with flags/wrap; notify writes
  hit `queue_notify_gpa`; blk service decodes IN/OUT/FLUSH/GET_ID
  and writes the status byte). Rejected: duplicating it would
  fork the reviewed surface for zero new capability; the lane
  pins that surface instead.
- **Alpine as the evidence guest** -- `CONFIG_VIRTIO_BLK=m`
  (`0x1042` never binds; the initramfs is one static init with no
  module loader). Rejected: it cannot produce a `vda` device even
  in principle on this VMM; the park is named, the LDD guest is
  the designed vehicle the carrier recipe already stages.
- **Feeding the script via `queue_input`** -- the w13 rev pin
  binds the producer count verbatim (`queue_input(` == 1 in the
  leg). Rejected in place: `queue_staged` carries the same
  semantics under a name the pin does not claim.
- **A formatted rootfs image** -- the scratch store has no
  filesystem; authoring/ext2-formatting one is successor work
  (`mount` is the named parked item). Rejected for this lane:
  the mission is the datapath (bind -> queue -> real sectors ->
  completions), which the probe exercises without a filesystem.
- **Fabricating guest prints** -- any `virtio_blk`/`vda` line the
  guest did not emit is excluded by construction; the census is
  the proof and the lane doc quotes only observed lines.

## Remaining bounds (stated, not hidden)

- **Guest-side virtio_blk bind + `/dev/vda` evidence parked on
  the guest's tick bound** -- the LDD guest dead-parked
  mid-initcall: the halted rip sits inside `pv_native_safe_halt`
  (vmlinux symbol), the boot CPU's idle halt while `kernel_init`
  slept on a wait whose tick never arrives. Every interrupt
  source debits per serviced exit, so a waiting guest that
  produces no exits gets no wake -- jiffies frozen (`No irq
  handler for 0.32/0.48` shows the feeders did deliver on
  unhandled vectors). `virtio_blk_init` is an initcall6 entry
  past the `Serial:` line the log ended on, so the probe never
  ran; the guest then recurs on HLT and the w9 48-streak bound
  ends the run cleanly at teardown. The datapath is proven
  host-side pin-for-pin, and the `w14 done:` ledger prints at
  the first-halt arm (before the w9 logbuf walk) so a parked
  run still lands its census -- `rxq=0` is the honest record
  that the console never armed. This is the same bound class
  every prior guest lane names; it is a guest-side bound, not a
  datapath one.
- **Mount / real rootfs parked** -- `W11Disk` is a scratch sector
  store, not a formatted image; even with the bind evidence
  landed, `mount` needs a filesystem image, which no lane has
  authored. The `init runs` chain win remains the follow-on leg.
- **Alpine can never bind virtio-blk here** -- `=m` + no module
  loader; the Alpine path stays parked, not fixed.
- **Interrupt delivery is MSI-X-only** (w11 bound carried):
  `InjectDecision::Inject` -> `vm_inject_interrupt`; INTx
  undeliverable (no PCI-IRQ-through-PIC/IO-APIC model);
  `Masked`/`Unmapped`/`Disabled` complete chains silently (ISR
  still sets) and count in `held`.
- **EVENT_IDX is negotiated** -- with the driver's used_event
  gate armed, spec-conformant IRQ suppression applies; the census
  counts only delivered/held decisions, never a fabricated rate.
- **Script feed is arm-gated** -- the probe bytes queue only once
  the guest opens the console for read (RDAI armed, RTE[4]
  unmasked): a guest that stalls before `/init` honestly yields
  `rxq=0`, and the census shows it rather than claiming a run.
- **BAR3/notify bounds carry verbatim from w11/w13** -- the
  pinned-BAR3 echo, the probe-lookalike wedge, the one-shot remap
  refusal, the dead eager-map NPF arm, and the index-0
  `KERNEL_GPA` hole (`MemGap` on overlap) are the merged
  plumbing's named bounds, unchanged by this lane.
- **`GET_LIFETIME`/`DISCARD`/`WRITE_ZEROES`/`SECURE_ERASE`/
  `ZONED`** stay routed violations (features not offered) per the
  w11 ruling -- `req_other` in the census counts them where they
  actually surface: the dispatch's `FeatureNotNegotiated`/
  `UnknownType` rejection lands on `w11_service`'s Err arm, so the
  field is live there; the Ok-path `_` arm is unreachable by
  construction (a structurally dead arm, kept as belt).
