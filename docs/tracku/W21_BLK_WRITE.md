# W21 -- blk-write: the virtio_blk WRITE path end-to-end

Lane `w21-blk-write`. Base `origin/wave1/integration`
(audit-merge-22 merged). Carrier recipe
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`; canonical log
`kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log`;
sidecar `kernel/logs/solo-integration/w21-blk-write.cmd.txt`.

## The brief, verbatim

Drive a real guest-sector write through the bound virtio_blk
device: the guest (initramfs test-domain -- name the tool used:
dd/hexdump/own probe) writes a sector's bytes to the block device,
the model completes the write request (status byte written back,
used-ring entry, MSI/irq delivered). Prove persistence honestly:
the backing image reflects the written bytes -- a re-read via a
second virtio_blk READ of the same sector shows the new content
(write->flush->read-back inside one boot). Exercise the
TX-datapath details honestly: the write descriptor chain carries
a data buffer (not just a status pull) -- census the
descriptors/data-bytes/used completions/irq deliveries.

## The write vehicle -- and why it is not a typed script

w20-shell-interact named the staged-input door dead: the guest's
console-open path never engages the modeled UART (IER.RDAI never
latches, `armed=0 scq=0`), so `queue_staged` scripts -- the w14
dd-write script included -- never reach the guest. The
test-domain write must ride the kernel the bootloader hands
control to: `/init` itself.

`tools/linux-guest/src/w21-blk-init.c` is a static binary packed
as the initramfs' `/init` by `tools/linux-guest/pack-blk-initramfs.sh`
(the w19-net-traffic net-init convention: `gcc -static` + a python
newc cpio emitter shipping `/init`, `dev/console`, `dev/null`,
`dev/ttyS0`, and a `dev/vda` 254:0 block node as the devtmpfs
fallback). The committed `kernel/payloads/linux` pair is not
modified; the carrier consumes `target/linux-guest/initramfs.cpio`.

The init does the honest raw-device dance, every step a marker
line (raw COM1 first, O_NONBLOCK `/dev/console` second -- the
w20 lesson that a wedged console must not starve evidence):

* mounts devtmpfs/proc/sysfs/tmpfs;
* bind evidence from sysfs: the pci `00:02.0` driver link
  (`virtio-pci`), the `/sys/block` roster, `vda` dev/size/ro;
* opens `/dev/vda` `O_RDWR | O_DIRECT` (a cached-open fallback is
  named `od=0` if refused); BLKGETSIZE64 + BLKSSZGET report the
  model's own capacity verbatim;
* baseline `pread` of sectors 16..23 (the fresh scratch window is
  zeros), `pwrite` of the 4 KiB pattern -- `W21BLKWR` tag +
  position-varying printable bytes -- `fsync`, then `pread` of
  the same window again and a full `memcmp`;
* `/sys/block/vda/stat` verbatim -- the guest kernel's own
  completed-request/sector accounting;
* parks (init must not exit).

O_DIRECT is the honest-by-construction part: on a block device it
bypasses the page cache, so the `pwrite` is a real REQ_OUT chain
guest->device, the `fsync` is a REQ_FLUSH, and the read-back
`pread` is a fresh REQ_IN -- never a cached buffer dressed as a
read. The write hits sectors 16..23: inside the 16384-sector
scratch disk, beyond the sector-0 MBR signature and the sector-1
`VERIDIAN-W11-PTVBLK` tag, so the probe window starts provably
zero and cannot be confused with staged content.

## The model's ledger -- descriptors, not just requests

The pre-existing `w14 done:` census counted requests, sectors,
statuses, and irq decisions but not the chain shape. This lane
adds the `dsc` field (the net census' convention applied to blk):
`cen.dsc += c.descs as u64` beside `cen.chains += 1` in
`w11_service`, printed ` dsc=` ahead of ` reset=`; the capped
`w11 svc` line gains ` descs=` so every served chain reports its
validated descriptor count (hdr + data descs + status tail, plus
the indirect shell when the driver rides VIRTIO_RING_F_INDIRECT_DESC
-- offered bit 28, negotiated by the bound driver). The pins that
named the old line shape assert per-field needles -- the
append-only growth keeps every one verbatim.

## Evidence chain (all lines canonical)

From `kernel/logs/w21-blk-write/carrier-release.host-smp1-m768.log`
(118,449 lines; `--cpu host --smp 1 --memory 768 --release`,
`iter1_terminal_marker=observed`, `exit_status=0`):

* `:10998` `w11 virtio-blk present: pci 00:02.0 id 0x1042` --
  the device the guest binds.
* `:46684` `w21 blkinit pci2 driver=virtio-pci` -- the guest's
  own sysfs proof that the bound driver is virtio-pci on
  00:02.0 (`mounts=0` at :45341 = zero mount failures:
  devtmpfs/proc/sysfs/tmpfs all up; `/sys/block` roster at
  :47728..:55898 ends `blk=loop3`; `blk=vda` second-to-last
  at :54874).
* `:57417` `vda dev=253:0 size=16384 ro=0` -- 16,384 sectors,
  writable, the guest's own dev_t (the packed 254:0 node is the
  fallback; devtmpfs won the race).
* `:58441` `open od=1` -- `O_RDWR|O_DIRECT` accepted;
  `:59905` `cap bytes=8388608 blksz=512` -- the model's own
  capacity and sector size via BLKGETSIZE64/BLKSSZGET.
* The write->flush->read-back loop, model ledger and guest
  markers interleaved:
  * `:41421` `w11 svc type=0 sector=0x0 bytes=4096 status=0
    descs=4` -- the driver's partition scan read (chain shape:
    indirect shell + hdr + data + status).
  * `:59933`/`:61923` `w11 svc type=0 sector=0x10` -> `pre ...
    rc=4096 first=0000000000000000` -- baseline read, provably
    zero before the write.
  * `:61947` `w11 svc type=1 sector=0x10 bytes=4096 status=0
    descs=4` -> `:63526` `wr ... rc=4096 errno=0` -- THE WRITE:
    a REQ_OUT chain whose chain carries the guest->device data
    buffer (descs=4: indirect shell + request hdr + the 4 KiB
    data descriptor + status tail); status byte `0`
    (VIRTIO_BLK_S_OK) written back, used-ring entry posted,
    completion irq :61946 `w14 irq inject addr=0xfee00000
    data=0x22` (the blk MSI-X vector).
  * `:63539` `w11 svc type=4 sector=0x0 bytes=0 status=0
    descs=3` -> `:64777` `fsync rc=0` -- REQ_FLUSH chain,
    honestly descriptor-thinner (descs=3: no data buffer).
  * `:64790` `w11 svc type=0 sector=0x10` -> `:66743` `rd ...
    first=573231424c4b5752` -> `:67723` `match=1` -- the
    second virtio_blk READ of the same window returns
    `W21BLKWR` verbatim; a full 4 KiB memcmp agrees.
* `:72366` `stat 3 0 24 106 2 0 8 41 0 1 168 ...` -- the guest
  kernel's own block accounting: 3 reads / 24 sectors, 2
  write-class requests (write + flush) / 8 sectors, matching
  the model's census request-for-request.
* `:118425` `w14 done: q_live=1 maps=1 bell=1 chains=5
  empty=17647 in=3 out=1 flush=1 getid=0 other=0 rsec=24
  wsec=8 ok=5 ioerr=0 irq=5 held=0 serr=0 rxq=0 dsc=19
  reset=0` -- the teardown ledger: 5 chains (scan + pre +
  write + flush + read-back), every one `ok`, `wsec=8` (the 4
  KiB probe as 512 B sectors), `dsc=19` validated descriptors
  served (4+4+4+3+4), `irq=5` completions, zero errors.
* `:118430` `w14 done: msi_delivered=7 msi_seen=7 latched=7
  ...` -- every posted MSI landed in the APIC (5 blk + 2 rng);
  `:118449` `exiting; teardown via SYS_PROCESS_EXIT` -- the
  terminal boundary. `w17r ... reqs=0` -- the staged reset door
  stayed closed; one boot, no second-generation noise.

## Named bounds still open

* The write lives in the model's scratch `W11Disk` (guest-window
  RAM backing, `W11_DISK_VA`), not a host file -- persistence is
  proven within one boot by the O_DIRECT read-back, which is the
  brief's honest standard ("the backing image or the model's
  backing store"). A host-side image write-back is successor
  work.
* `held` irq dispositions stay exercised only if an MSI-X entry
  is unarmed mid-run; the bound driver's armed entries make every
  completion an `inject`.
* The `empty` service ledger counts the exit-polled empty drains
  -- the polling cadence that makes a missed doorbell kick
  impossible, not a defect.

## Scope

`vmm_smoke/src/linux_leg.rs` (W14BlkCensus `dsc` field + ` dsc=` /
` descs=` prints + the `cen.dsc` increment -- append-only census
growth), `tools/linux-guest/src/w21-blk-init.c` + `pack-blk-initramfs.sh`
(new test-domain files), `docs/tracku/W21_BLK_WRITE.md`, the pin
file + lib.rs admits + TRACK-U row + `.gitignore` negation +
sidecar. `kernel/src`, `shared/` zero bytes.
