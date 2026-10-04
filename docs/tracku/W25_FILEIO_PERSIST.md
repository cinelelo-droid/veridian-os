# w25-fileio-persist -- file-level guest persistence across a reset commit

Successor lane dispatched on `feat/w25-fileio-persist` off
`origin/wave1-integration` (tip `5ed91b5c8`). Goal: prove a file
written through the guest's real filesystem layer survives a
boot-generation reset byte-identically -- gen-0's shell mounts the
staged disk image's ext2 partition on the virtio-blk device
(the shipped chain `mount -t ext2 /dev/vda1 /mnt/data ||
mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1
/mnt/data`; `w25fp-mnt-rc=0` proves the mount succeeded
without naming which arm bound it -- the guest .config
records `# CONFIG_EXT2_FS is not set`, so `-t ext2` could
only bind through the ext4 driver's EXT4_USE_FOR_EXT2
fallback), commits `echo
W25FP-FILE-MARKER-2e9d4c8f0157ab > /mnt/data/f` + `sync`
(the write rides VFS -> ext2 -> bio -> virtio_blk REQ_OUT onto the
model-private W11 backing -- never `dd`; `sync` is the durability
point because cf9 is a machine reset, not an fs-aware shutdown),
the cf9 reset door commits
gen-0 -> gen-1, gen-1's shell remounts read-only and byte-compares
the file back verbatim (`w25fp-file-match=1`). w22/w24-blk-persist
proved sector-level persistence backing-side; w24-boot-gen3 proved
gen-3 userspace; w25-guest-shell proved the interactive shell. This
lane is the first to close the loop at FILE granularity on the
guest's own VFS.

## Finding: the persistence path was already sound; the mark channel was not

Nothing in the virtio-blk model needed a change: the authored
`disk.img` member rides the initramfs, `w22_newc_find` stages it
into the W11 private frames, and the guest enumerates it as
`[vda] 384 512-byte logical blocks` (196,608 B = the MBR + ext2
image). What needed building was (a) the image itself inside the
payload window's radix-12 bound and (b) an evidence channel that
survives the serial wire's printk interleave.

## Image path (`tools/linux-guest/pack-w25-fileio-initramfs.sh`)

- Authored fresh each pack, byte-deterministic: MBR sector with one
  type-0x83 partition at LBA 128, `VERIDIAN-W25FP-IMG` provenance
  tag at sector 1, sectors 2..127 zeroed (the 128-sector gap keeps
  the w14 slot's absolute `dd seek=9` scratch and every sibling
  lane's pattern window clear of filesystem metadata), then a
  128 KiB ext2 built with `mke2fs -b 1024 -N 16 -O none`, fixed
  UUID, `E2FSPROGS_FAKE_TIME=0`.
- The member `disk.img` appends immediately before `TRAILER!!!` so
  `w22_newc_find` picks it up like its sibling lanes' members.
- Payload-window budget: the single radix-12 window carries kernel
  3,540 pages + this archive, bounded at 4,095 -- the committed
  loader print says `payload window staged: 4084 pages`
  (canonical carrier :12432; kernel member 3,540 verbatim at
  `w4 map_range gpa=0x100000 pages=3540` :12709 and
  `w19sb member snap=3540p` :12722), real arithmetic
  3,540 + 544 = 4,084. To buy the disk.img
  pages, only `pf-probe` + `tick-probe` drop out. The virtio probes
  (`vsock-probe`, `rng-probe`, `con-probe`) stay: empirically their
  queue traffic is the deliverable vector that keeps the early
  hlt-idle park windows alive -- dropping all five dead-parks the
  boot deterministically at exits~6693 (a 20 s guest-time window
  with no deliverable vector; the same packed archive minus the
  probes stalls identically, the stock archive plus nothing boots
  clean through gen-3). `usr/bin/cf9rst` stays -- the w21 door
  scripts reset through it.

## Leg machinery (`vmm_smoke/src/linux_leg.rs`; the hvc0 door machinery is `w22-virtio-console` gated -- the w25fp needle const, `w25fp_find` scans, tally fields and the census print compile unconditionally, so the w25fp strings are present in the featureless ELF)

- `W25FP_GEN_SCRIPTS: [&[u8]; 4]` indexed by `w17r_commit`:
  gen-0 mount+write+sync+verdict (seven commands), gen-1
  ro-mount+cat+byte-compare+verdict, gen-2/3 empty (streams
  bit-identical to the predecessor's). The critical path is
  trimmed to the minimum because a hlt-idle park tears down after
  2,048 polls (~20 s guest time) with no deliverable vector:
  every hvc0 open/write/close costs ~40-50 exits of that window.
  An earlier variant that also duplexed the gen-0 `cat` and kept
  `umount` still landed the marker verbatim on hvc0
  (`carrier-release.host-smp1-m768.marker-hvc0-bound.log`) but
  bounded ~4 commands short of `cf9rst`.
  Feed one byte per paced gate (`rdai_armed && rx_claimed &&
  wire_pending==0 && LSR_DR==0`) at both feed sites, staged behind
  the w24 generation markers and ahead of the generation's w21
  door (`w21` gate gains `w25fp_script_off == len`), so a
  generation's file work always precedes its reset write. Feed
  latch + cursor re-arm at every commit; `w25fp fed gen=N` prints
  per generation.
- Verdict tallies on TWO doors: the uart line path counts
  `w25fp-mnt-rc=` / `w25fp-wr-done` / `w25fp-rd-done` /
  `w25fp-file-match=1` / `W25FP-FILE-MARKER` per completed line
  (both sites: the running tally and the tail flush), and
  `W22ConSink::flush` counts the same needles on the hvc0 mirror
  (`w25fp_has` byte-window match) -- the serial wire shreds marks
  under printk interleave, so the scripts duplex one combined
  verdict line per gen onto `/dev/hvc0` (plus gen-1's `cat
  /mnt/data/f` for the byte-verbatim read-back) and the console
  channel carries the clean copy.
- Closing census `w25fp done: img= gen= stq= mnt= wr= rd= ok= mk=
  bksec= bkref=` -- `bksec` is the leg's own needle scan over the
  live W11 backing (`none` when absent), `bkref` the same scan over
  the staged image's pristine member copy (0 proves the bytes the
  backing carries arrived through the guest's fs layer, not the
  packed image).

## Evidence

Canonical: `kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.log`
(1,144,990 lines, sha256 `b33df9acc4c166d9d326452fae34aeef3d598d8942e023ffaf8625357d8bff12`).
Verbatim landmarks, all present in the committed log:

- `w22 img staged bytes=196608 sectors=384` (line 12727) ->
  `w25fp fed gen=0 @exits=18780` (113739) -> guest `virtio_blk
  virtio0: [vda] 384 512-byte logical blocks` (276327) ->
  `[VMM][hvc0] w25fp-mnt-rc=0 w25fp-wr-done` (333159) -> `w17r
  reset req cf9 v=14 @exits=58906` (333657) -> `SYS_VM_RESET
  gen=1` -> `w17r reset commit n=1 @exits=58907 gen=1`
  (333665..333666).
- Gen-1: `w25fp fed gen=1 @exits=74949` (418891) -> `[vda] 384`
  re-enumerates (563204) -> `cat /mnt/data/f` emits
  `[VMM][hvc0] W25FP-FILE-MARKER-2e9d4c8f0157ab` byte-identical
  (616896) -> `[VMM][hvc0] w25fp-mnt-rc=0 w25fp-file-match=1
  w25fp-rd-done` (617156) -> `w17r reset req kbd` -> `SYS_VM_RESET
  gen=2` -> `commit n=2` (617635..617644).
- Gen-2 -> `w17r reset req triple` -> `SYS_VM_RESET gen=3` ->
  `commit n=3` (879721..879724) -> `w17r done: reqs=3 kbd=1 cf9=1
  triple=1 commit=3 defer=2 refused=0 gen=3 pending=0
  script=90/90` (1144968) -> closing
  `w25fp done: img=1 gen=3 stq=598 mnt=2 wr=1 rd=1 ok=1 mk=1
  bksec=172 bkref=0` (1144975) -> `exiting; teardown via
  SYS_PROCESS_EXIT` (1144990).
- `bksec=172` names the live-backing sector holding the file
  payload; `bkref=0` proves the pristine packed image never
  carried it -- the marker exists on the backing only because
  the guest's ext2 wrote it there. `mnt=2` counts both mount
  verdicts (gen-0 rw, gen-1 ro, both rc=0), `wr=1`/`rd=1`/`ok=1`
  the write/read/match verdicts, `mk=1` the marker sighting.

Also committed beside it:

- `carrier-release.host-smp1-m768.marker-hvc0-bound.log` -- an
  earlier variant (gen-0 `cat` duplex + `umount`) that landed the
  marker verbatim on hvc0 yet bounded ~4 commands short of
  `cf9rst`; the record that motivated the 7-command critical
  path.
- `carrier-release.host-smp1-m768.denied-stage135.log` +
  `denied-stage136.log` -- the loader's own denial lines that
  drove the two stage_span re-aims (the hvc0 duplex grew the
  union ELF one PT_LOAD page each time).
- `carrier-debug-packed-v2.log` -- the packed-archive variant that
  first proved `bksec=172 bkref=0` host-side before the mark
  channel existed (it also rode the tree under the byte-identical
  alias `carrier-release.host-smp1-m768.bksec172-probe-dropped-variants.log`;
  the duplicate was deduplicated to this one path by
  corr-w25-fileio-persist).
- `carrier-debug-stockcpio.log` + `carrier-debug-probes-dropped.log`
  -- the bisect pair naming the probe-skip bound (drop pf+tick,
  keep the virtio probes whose queue traffic is the park's
  deliverable vector).
