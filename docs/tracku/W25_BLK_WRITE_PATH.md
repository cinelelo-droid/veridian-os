# W25 blk-write-path -- the guest's own virtio-blk WRITE datapath, e2e

Lane `w25-blk-write-path` proves the FIRST guest write into the
image-backed store on virtio-blk end to end. Prior legs proved
the read datapath (w14/w22 legs read 4 KiB windows + w24's
boot-2 persist-verify read sectors), and the w21-blk-write lane
already proved the guest's own REQ_OUT write datapath e2e
(pwrite `W21BLKWR` -> `w11 svc type=1` -> fsync REQ_FLUSH ->
read-back `match=1`); what w21 never covered is a write landing
in the image-backed frames with host-side writeback proof. The
disk image is the 1 MiB initramfs-carried backing whose dirty
sectors flush host-side via the writeback tool (w22 machinery).

Verdict: **FIXED.** The guest persona opens `/dev/vda`
`O_RDWR|O_DIRECT`, pwrite()s a patterned 4 KiB buffer
(`W25WRIT` + deterministic fill) at sectors 64..71, fsync()s
(a real REQ_FLUSH on the wire), re-reads through a SHIFTED
window (sectors 60..75 -- a same-offset echo cannot pass), and
verifies byte-exact (`match=1`, `done ok=1`). The model's new
`w25 done` census shows the write landing in the backing
frames: REQ_OUT chains served, sectors moved guest->disk,
writeback delta count, and `pat` -- sectors of the write
window whose full 512 bytes re-derive to the lane's fill
inside the W11 frames. A fabricated completion could not
produce `pat=8`.

Scope: evidence + pins + docs + bookkeeping + the leg-side
w25 census block (vmm_smoke is declared test domain) + the
stage_span re-aim the loader's own denial line demanded.
ZERO kernel/src bytes.

## The run

```
tools/linux-guest/build.sh            # buildroot-2026.08, kernel 7.1.13
tools/linux-guest/pack-w25-blk-initramfs.sh target/linux-guest/initramfs.cpio
VMM_SMOKE_FEATURES=w22-virtio-console \
tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host \
  --smp 1 --memory 768 --release --timeout 3600 \
  --run-root target/w25-run \
  --log kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.log
```

Payload: buildroot-2026.08 kernel 7.1.13 `bzImage` (the
fragment's `CONFIG_VIRTIO_BLK=y` set -- the committed
`kernel/payloads/linux/bzImage` is a different build without
the blk driver and CANNOT bind vda; the lane re-built the
recipe verbatim) + `pack-w25-blk-initramfs.sh` output (newc
cpio: `/init` = `w25-blk-init.c`, `/disk.img` = deterministic
1 MiB image carrying the `VERIDIAN-W25-BLKIMG` tag). Committed
log:
`kernel/logs/w25-blk-write-path/carrier-release.host-smp1-m768.log`
(132,159 lines, sha256
`2c33001466336cedf3a8ad9f0ad9e77a94c991283212240574bca5060a297925`).
Line numbers below are that file's.

## The scenario chain (verbatim)

Image staged into the backing frames at boot:

```
:12539 [vmm_smoke] w22 img staged bytes=1048576 sectors=2048 off=0xff1a4
:12540 [vmm_smoke] w11 disk committed sectors=2048
```

The guest persona: mounts -> printk-mute -> vda bound -> the
probe, THE WRITE, the flush, the shifted read-back, the
verdict:

```
:64846 [guest] w25 blkinit vda dev=253:0 size=2048 ro=0
:68386 [guest] w25 blkinit open od=1
:70110 [guest] w25 blkinit cap bytes=1048576 blksz=512
:72698 [guest] w25 blkinit pre sec=64 n=4096 rc=4096 first=0000000000000000 zero=1
:74571 [guest] w25 blkinit wr sec=64 n=4096 rc=4096 errno=0
:76043 [guest] w25 blkinit fsync rc=0 errno=0
:78371 [guest] w25 blkinit rd sec=60 n=8192 rc=8192 first=0000000000000000
:79532 [guest] w25 blkinit match=1
:80789 [guest] w25 blkinit imgdelta=1
:87476 [guest] w25 blkinit done ok=1
```

`pre ... zero=1` proves the window was pristine before the write;
`rd sec=60` reads a DIFFERENT range (sectors 60..75) whose embedded
4 KiB at offset 2048 is the window -- the shifted position makes a
same-offset echo impossible. `match=1` is the guest's own memcmp
verdict; `imgdelta=1` diffs the live vda window against the pristine
`/disk.img` member; `done ok=1` is the verdict byte.

The model's service lines prove the chain was served, not
fabricated -- REQ_OUT (type=1) carried the write, REQ_FLUSH
(type=4) carried the fsync:

```
:70131 [vmm_smoke] w11 svc type=0 sector=0x40 bytes=4096 status=0 descs=4
:72711 [vmm_smoke] w11 svc type=1 sector=0x40 bytes=4096 status=0 descs=4
:74584 [vmm_smoke] w11 svc type=4 sector=0x0 bytes=0 status=0 descs=3
:76087 [vmm_smoke] w11 svc type=0 sector=0x3c bytes=4096 status=0 descs=4
:76088 [vmm_smoke] w11 svc type=0 sector=0x44 bytes=4096 status=0 descs=4
```

`type=1` is the REQ_OUT the pwrite issued -- the model validated the
chain (header, 4 KiB of data descs device-readable, status byte
device-writable), streamed the bytes into the backend, and published
the used-ring completion -- BEFORE the guest's `wr` marker could
print (the svc line precedes it: the model completes, then pwrite
returns). `type=4` is the fsync's REQ_FLUSH. The two `type=0` reads
at `0x3c`/`0x44` are the shifted-window pread's two block requests.

## Host-side: bytes in the backing frames

Teardown diffs live `W11_DISK_VA` against the pristine member
copy. Exactly the eight window sectors diverged and each dumps
verbatim (`w22 img wb`) -- sector `0x40` carries the `W25WRIT`
head byte-for-byte:

```
:132118 [vmm_smoke] w22 img wb sec=0x40 573235575249544748494a4b4c...
:132119..:132125 [vmm_smoke] w22 img wb sec=0x41..0x47 4041424344...
:132126 [vmm_smoke] w22 img delta_sectors=8 dumped=8
```

Sector `0x40`'s dump opens `57 32 35 57 52 49 54` = ASCII
`W25WRIT` -- the lane's tag byte-for-byte inside the backing frame,
followed by the `0x40 + (i & 0x3f)` fill every later sector shows
verbatim. Only the eight written sectors diverged; nothing else in
the 2048-sector image moved.

## The w25 census

```
:132128 [vmm_smoke] w25 done: img=1 out=1 wsec=8 flush=1 wb=8 pat=8 serr=0
:132127 [vmm_smoke] w22 done: img=1 sectors=2048 b1_out=0 b1_wsec=0 b1_flush=0 b2_in=4 b2_rsec=32
:132115 [vmm_smoke] w14 done: q_live=1 maps=1 bell=1 chains=6 empty=19519 in=4 out=1 flush=1 getid=0 other=0 rsec=32 wsec=8 ok=6 ioerr=0 irq=5 held=0 serr=0 rxq=232 dsc=23 reset=0
```

- `out` -- REQ_OUT chains served by the model (the pwrite's
  chain, batched or split by the guest's block layer).
- `wsec` -- sectors moved guest->disk = the 8-sector window.
- `flush` -- REQ_FLUSH requests = the fsync.
- `wb` -- image-delta count measured by the teardown pass
  (exactly the written window).
- `pat` -- sectors of the window whose full 512 bytes match
  the re-derived fill INSIDE the backing frames. `pat=8` is
  the headline: the guest's write() landed in the model's
  W11 frames exactly where the driver addressed it.
- `serr` -- dispatch errors = 0.

## Ordering proof

The markers sit in one monotone chain -- write accepted by
the model before the read-back, read-back before the verdict,
census after teardown:

```
:72698 pre (pristine window)   -> :72711 svc type=1 (REQ_OUT served)
:74571 wr rc=4096 (write ret)  -> :74584 svc type=4 (REQ_FLUSH)
:76043 fsync rc=0              -> :78371 rd shifted window
:79532 match=1                 -> :80789 imgdelta=1
:87476 done ok=1               -> :132126 delta_sectors=8 dumped=8
:132128 w25 done census        -> :132159 teardown
```

## Bounds

- The `w11 svc` log is capped at the first 16 services; the
  write sits inside the cap on this run.
- `imgdelta=1` compares the live vda window against the
  pristine `/disk.img` member -- the guest-visible delta.
- The persona parks after `done`; teardown follows the
  carrier's `w15 post-userspace bound` path.
- stage_span re-aim: the loader's denial line on this tree
  named demand 132 -- the merge tip had already drifted to
  131 (one page over the declared 130 band) and this lane's
  census block adds one PT_LOAD page. `init/src/loader.rs`
  re-aims `limit` 4018 -> 4020 (band 3888..4020, inside the
  4020..4096 fence headroom) with the supersession comment
  appended; sibling pins that grep `limit: 4018` classify as
  expected-red literal drift (integrator-owned).
