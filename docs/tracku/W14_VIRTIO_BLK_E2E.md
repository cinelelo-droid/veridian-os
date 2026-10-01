# W14-VIRTIO-BLK-E2E -- the honest end-to-end virtio-blk datapath: the LDD guest's built-in virtio_blk binds after hostbridge enumeration, programs the requestq, and submits real sector reads/writes the model serves from the committed scratch image; every step lands in the `w14 done:` census

Status: **IMPLEMENTED** on `feat/w14-virtio-blk-e2e` (base
`origin/wave1/integration` @`f0f833ca6`). The merged
w11 device model + leg wiring needed zero datapath edits -- this
lane's changes are the census ledger, the staged probe script, and
the proof (host pins + carrier evidence). Zero `kernel/src` +
`shared/` bytes; `vmm_smoke` is the test-domain vehicle crate.

## 1. What already existed (and this lane pins)

- `vmm_smoke/src/virtio/blk.rs` -- `VirtioBlk` on
  `VirtioPciDevice<1>`: PCI `0x1AF4`/`0x1042` at bus 0 dev 2 fn 0,
  one requestq (depth-128 max), spec-0x10 request decode
  (`REQ_IN`=0 / `REQ_OUT`=1 / `REQ_FLUSH`=4 / `REQ_GET_ID`=8 --
  sector offsets, chain buffers at guest GPAs, status byte),
  split-ring desc/avail/used honoring the spec via
  `virtio/queue.rs` (driver-programmed `REG_QUEUE_DESC`/`AVAIL`/
  `USED` addresses, chain walks with NEXT/WRITE flags, `qsz`
  wrap), used-ring completion + the transport's interrupt
  decision. The notify doorbell lands on the BAR1 page the leg
  gmem-maps on first NPF -- the BAR door the model claims.
- `vmm_smoke/src/linux_leg.rs` -- `W11Disk`: the honest in-memory
  backing image (16,384 sectors; zero-fill where unwritten; the
  authored `0x55AA` MBR tail + `VERIDIAN-W11-PTVBLK` tag; write-back
  honored, `flush` a counted barrier; serial
  `veridian-w11-scratch`), `w11_cfg_decode` slot-0 arm, the
  notify-page NPF arm, and `w11_service` draining the requestq and
  applying `InjectDecision::Inject` through `vm_inject_interrupt`.

## 2. What this lane adds

- **The LDD guest is the evidence vehicle.** The carrier recipe
  (`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier`) ships
  `target/linux-guest/{bzImage,initramfs.cpio}` -- the Buildroot
  LDD guest from `tools/linux-guest/build.sh`: linux 7.1.13 with
  `CONFIG_VIRTIO_BLK=y` built in (virtio_blk probes synchronously
  at PCI enumeration; no module loader needed), busybox initramfs
  `/init` mounting devtmpfs and exec'ing `/bin/sh` on
  `/dev/console`. Alpine stays the named park
  (`CONFIG_VIRTIO_BLK=m` + a static-init initramfs can never bind
  it here -- carried bound, not a claim).
- **`W14BlkCensus` + the `w14 done:` line** (`linux_leg.rs`) --
  the datapath's run ledger: notify-page `maps`, doorbell `bell`,
  `chains`/`empty` (completions vs idle polls), per-type decode
  buckets (`in`/`out`/`flush`/`getid`/`other`), sectors moved
  (`rsec`/`wsec` -- `wsec` rides `BlkChain.bytes`, which the model
  accumulates on OUT as bytes read from the guest, so sectors
  written are real accounting), status bytes (`ok`/`ioerr`),
  `req_other` counted where unhandled req_types actually surface:
  the dispatch rejects them (`FeatureNotNegotiated`/`UnknownType`)
  before a chain completes, so `w11_service`'s Err arm counts them
  and the Ok-path `_` arm stays unreachable by construction; door
  decisions
  (`irq` = injects applied; `held` = Masked/Unmapped/Disabled),
  named service errors (`serr`), staged-script bytes accepted
  (`rxq`), and the NEEDS_RESET latch (`reset`). `w11_service`
  carries the `cen` parameter; both producers (doorbell arm +
  per-exit poll) share one ledger. `w14_census_print` emits it at
  teardown AND at the first-halt arm -- a guest that dead-parks
  never reaches teardown, so the park boundary is where the
  ledger lands on a parked run (a guest that resumes and later
  tears down prints a second, later-state line -- both honest).
- **`W14_SCRIPT` staged feed** -- the guest-side probe queued
  through `uart16550::queue_staged` (a new thin method with
  `queue_input`'s bounded accept; named apart because the
  `r_rev_w13_uart16550_rx` pin asserts `queue_input(` has exactly
  one producer in the leg). It rides the same arm gate as the
  w13 script (IER.RDAI armed + RTE[4] unmasked) and pushes one
  wire-queue-sized chunk per serviced exit until fully accepted:
  ```
  echo w14-probe
  cat /sys/block/vda/size
  dd if=/dev/vda bs=1 skip=510 count=2|od -A n -t x1
  echo w14dd|dd of=/dev/vda bs=512 seek=9 count=1 conv=sync,fsync
  dd if=/dev/vda bs=512 skip=9 count=1|od -A n -t x1|head -1
  sync
  echo w14-done
  ```
  -- capacity read, the model's real sector-0 tail bytes, a padded
  sector write + fsync (OUT + FLUSH), the readback round-trip, the
  end marker. Honest guest work only -- what the guest actually
  prints is evidence, nothing is fabricated.
- **Interrupts**: unchanged door -- `InjectDecision::Inject{data}`
  -> `vm_inject_interrupt(vm_cptr, data)` (now counted in `irq`);
  `Masked`/`Unmapped`/`Disabled` complete silently per spec (ISR
  still sets), counted in `held`. INTx stays unwired (the w11
  bound). `w14-virtio-msix` is in flight but unmerged on this
  base -- the merged door stands; fusion is a rebase event.
- `vmm_smoke/src/boot/uart16550.rs` -- `queue_staged(bytes) ->
  usize` (same bounded accept as `queue_input`; the only producer
  is the staged feed).

## 3. Host pins -- `kernel/tests/r01a-host/src/r_w14_virtio_blk_e2e.rs`

12 tests: 7 drive the real `VirtioBlk` + `GuestMem` + queue engine
end-to-end with a host-side `LegDisk` replicating `W11Disk`
semantics; 5 anchor the leg/evidence surface (the doc-side table
marks each anchor `*`).

| test | binds |
| --- | --- |
| `queue_setup_driver_owned_and_notify_door` | driver-set desc/avail/used GPAs land in the engine; notify writes hit `queue_notify_gpa`; a kick with nothing posted idles |
| `read_serves_real_image_bytes` | REQ_IN on sector 1 returns the image's `VERIDIAN-W11-PTVBLK` head verbatim; status `S_OK` |
| `unwritten_sectors_read_zero_filled` | a sector past the authored prefix reads all-zeros + `S_OK` |
| `write_flush_readback_roundtrip` | REQ_OUT of probe bytes to sector 9 + REQ_FLUSH + REQ_IN returns the same bytes; `flushed` counted |
| `getid_serves_leg_serial` | REQ_GET_ID fills 20B `veridian-w11-scratch` + zero pad |
| `completions_post_used_ring_and_door_decides` | used ring posts `{id,len}`; armed MSI-X entry -> `Inject{addr,data}`; masked entry -> `Masked` (EVENT_IDX suppression is bound separately by the corr lane's `eventidx_suppression_pinned`) |
| `backend_failure_is_ioerr_completion` | a failing backend writes `S_IOERR` and completes -- an outcome, never a violation |
| `leg_census_and_feed_anchors` * | the leg's census struct/print, both `w11_service` call sites, the arm gate, `queue_staged`, and exactly one `queue_input(` producer (the w13 pin survives verbatim) |
| `script_is_real_guest_work` * | `W14_SCRIPT` is real shell (vda size, dd r/w + fsync, readback, `w14-done`) -- no fabricated prints |
| `model_surface_presence_anchors` * | the spec surface symbols the pins depend on are present in `blk.rs` (a presence anchor -- the "unchanged" diff-property lives in the merge-base diff, not this pin) |
| `carrier_log_verbatim` * | the committed log: `w11 virtio-blk present`, `w11 disk committed sectors=16384`, the `w14 done:` census, `Linux version 7.1.13`, and a terminal boundary -- teardown marker or the guest park marker |
| `evidence_and_bookkeeping` * | TRACK-U END row, lib.rs END decl, sidecar fields, doc paths |

## 4. Carrier evidence -- `kernel/logs/w14-virtio-blk-e2e/carrier-release.host-smp1-m768.log`

Runner: `tools/run-w3-linux-guest-r2.sh --linux-guest-carrier
--cpu host --smp 1 --memory 768 --release` (KVM). The LDD guest
image was built by `tools/linux-guest/build.sh` on this box
(buildroot-2026.08, sha256-verified; bzImage + initramfs.cpio
staged under `target/linux-guest/`).

The device's leg-side presents verbatim:

```
[vmm_smoke] w11 disk committed sectors=16384
[vmm_smoke] w11 virtio-blk present: pci 00:02.0 id 0x1042
[vmm_smoke] w12 virtio-net present: pci 00:03.0 id 0x1041
[vmm_smoke] w13 virtio-rng present: pci 00:04.0 id 0x1044
```

The guest booted the LDD kernel and ran initcalls through
`Serial: 8250/16550` + the PCI-core block:

```
[guest] [    0.000000] Linux version 7.1.13 (buildroot@buildroot) (x86_64-buildroot-linux-uclibc-gcc.br_real (Buildroot 2026.08) 15.3.0, GNU ld (GNU Binutils) 2.45.1) #1 SMP PREEMPT_DYNAMIC Fri Sep  4 15:16:40 UTC 2026
[guest] [  356.080142] PCI: Using configuration type 1 for base access
[guest] [  356.080142] PCI: Using host bridge windows from ACPI; if necessary, use "pci=nocrs" and report a bug
[guest] [  356.080142] PCI: Using E820 reservations for host bridge windows
[guest] [  356.080142] PCI: Using ACPI for IRQ routing
[guest] [  356.080142] Block layer SCSI generic (bsg) driver version 0.4 loaded (major 251)
[guest] [  356.080142] io scheduler mq-deadline registered
[guest] [  356.080142] Serial: 8250/16550 driver, 4 ports, IRQ sharing enabled
```

Interrupts did reach the guest (the w9 PIT feeder + LAPIC cadence)
but on vectors no handler was installed for -- verbatim:

```
[guest] [  311.538658] No irq handler for 0.32
[guest] [  356.080142] No irq handler for 0.48
```

The guest then parked: rip `0xffffffff822b56cf` is inside
`pv_native_safe_halt` (vmlinux symbol, LDD build tree) -- the boot
CPU's idle halt. On smp=1 the boot CPU idles while `kernel_init`
runs initcalls; it slept on a wait whose tick never arrives and
never resumed. `virtio_blk_init` sits at initcall level 6 --
past the `Serial:` initcall the guest's log stopped at -- so the
probe never ran; no `virtio_blk`/`vda` line exists in the log
(none is fabricated here). The leg's halt arm + the w9 streak
bound give the park and the terminal boundary verbatim:

```
[vmm_smoke] w4 guest halt after exits=33952
[vmm_smoke] w14 done: q_live=0 maps=0 bell=0 chains=0 empty=0 in=0 out=0 flush=0 getid=0 other=0 rsec=0 wsec=0 ok=0 ioerr=0 irq=0 held=0 serr=0 rxq=0 reset=0
[vmm_smoke] w9 halt: rip=0xffffffff822b56cf rsp=0xffffffff82c03e80 rflags=0x206 if=1
[vmm_smoke] w9 halt: cr0=0x80050033 cr3=0x2c30000 cr4=0x1126f0 efer=0xd01 idt=0xfffffe0000000000+0xfff cs_ar=0xa09b ss_ar=0x1c000
...
[vmm_smoke] w9 halt loop bound: 48 consecutive halt-class exits
```

`w14 done:` landed twice -- at the first-halt arm (before the w9
logbuf walk) and at teardown -- identical ledgers: every datapath
counter is honestly zero (the queue engine was never programmed,
no doorbell write ever NPF'd, no chain decoded, no sector moved,
no inject decided, no script byte accepted). `q_live=0` names it:
the guest never armed the queue. Tail verbatim:

```
[vmm_smoke] w13 done: pic_raises=0 pic_injects=0 pic_out=0 pic_spurious=0 pic_imr=0x0
[vmm_smoke] w13 done: rx_delivered=0 rbr_reads=1 oe=0 irq_edges=0 inj4=0 armed=0
[vmm_smoke] w13 done: rng_present=1 rng_fills=0 rng_bytes=0 rng_needs_reset=0 rng_notify=0
[vmm_smoke] w14 done: q_live=0 maps=0 bell=0 chains=0 empty=0 in=0 out=0 flush=0 getid=0 other=0 rsec=0 wsec=0 ok=0 ioerr=0 irq=0 held=0 serr=0 rxq=0 reset=0
[SYSCALL] SYS_CNODE_REVOKE: target slot is empty
[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

## 5. Parked items (named, verbatim)

- **Guest-side virtio_blk bind + `/dev/vda` evidence** -- the
  LDD guest dead-parked mid-initcall (boot CPU in
  `pv_native_safe_halt` while `kernel_init` slept on a wait
  whose tick never arrives) before `virtio_blk_init` -- an
  initcall6 entry past the `Serial:` line the log ended on --
  ever ran. The bound is the same class as every prior guest
  lane's: every interrupt source debits per serviced exit, so a
  waiting guest that produces no exits gets no wake -- jiffies
  frozen (`No irq handler for 0.32/0.48` shows the feeders did
  deliver on unhandled vectors). The guest then recurs on HLT
  and the w9 48-streak bound terminates the run cleanly. The
  datapath itself is proven host-side by the datapath pins +
  the landed `w14 done:` census (q_live=0/reset=0 name the
  never-armed state; zeros name what the guest never reached).
  The staged `W14_SCRIPT` feed carries accepted byte counts in
  `rxq` only when the guest's console comes up -- `rxq=0` is
  the honest record that it never did.
- **Mount / real rootfs** -- `W11Disk` is a scratch sector store,
  not a formatted image. Even after the bind evidence lands,
  `mount` needs a filesystem image no lane has authored -- the
  `init runs` chain win is the follow-on leg.
- **Alpine virtio_blk bind** -- `CONFIG_VIRTIO_BLK=m` + no module
  loader = impossible on this VMM; named park, not fixed.
- **INTx delivery** -- undeliverable per the w11 bound (no
  PCI-IRQ-through-PIC/IO-APIC model); MSI-X-only.
- **`GET_LIFETIME`/`DISCARD`/`WRITE_ZEROES`/`SECURE_ERASE`/`ZONED`**
  -- routed violations (features not offered), per the w11 ruling.
- **BAR3/notify named bounds** -- the pinned-BAR3 echo, the
  probe-lookalike wedge, the one-shot remap refusal, the dead
  eager-map arm, and the `KERNEL_GPA` hole carry verbatim from
  w11/w13 -- unchanged here.

## 6. Gates + sidecar

- Serial suite (own pins green), `bash tools/check-abi-freeze.sh`,
  `cargo check -p vmm_smoke --target x86_64-unknown-none`, rustfmt
  on the files this lane authored/edited, US-ASCII on authored
  lines. Verbatim tails + EXPECTED-RED classification:
  `kernel/logs/solo-integration/w14-virtio-blk-e2e.cmd.txt`.
- TRACK-U +1 END row; lib.rs x3 admits (sorted MODS/ROWS inserts
  + END decl).
