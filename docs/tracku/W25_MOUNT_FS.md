# w25-mount-fs -- guest mounts a real fs image off virtio-blk, reads/stat/dents/byte-compares it e2e

Verdict: FIXED -- every stage proven by verbatim wire marks +
a run-measured census; the mount, the fd, the byte-exact
compare, and the umount all derive from real guest events.

Successor lane dispatched on `feat/w25-mount-fs` off
`wave1/integration` (tip `f0a51649e`). Goal: the first REAL
FILESYSTEM MOUNT in the guest, end to end. The virtio-blk disk
already persists bytes (w22-blk-persist / w24-blk-verify proved
backing-side); the missing e2e was guest-side VFS: a real
filesystem image on a reserved region of the authored
disk.img, mounted by the guest, with open(2)/read(2)/
fstat(2)/getdents64(2) of real files and a byte-exact compare
against the pack-time pattern, then umount(2) and the
post-unmount negative leg. All work is tools + vmm_smoke-side
(the leg is declared test domain); zero kernel/src bytes.

## The filesystem choice, verbatim

The built guest `.config`
(`target/linux-guest/buildroot-2026.08/output/build/linux-*/.config`)
carries:

    CONFIG_EXT4_FS=y
    # CONFIG_EXT2_FS is not set
    # CONFIG_ROMFS_FS is not set
    CONFIG_MSDOS_PARTITION=y
    CONFIG_VIRTIO_BLK=y
    CONFIG_DEVTMPFS=y
    CONFIG_DEVTMPFS_MOUNT=y

No ext2 or romfs driver registers for `mount -t`, so the
honest mount is the ext4 driver reading an ext2-layout image
(rev-1 FILETYPE, `file` reports "Linux rev 1.0 ext2
filesystem"); the goal's "ext2 or romfs -- pick whatever the
guest kernel build supports" resolves to ext2-on-disk via the
only in-tree fs driver that mounts it. Host-verified before
any guest run: `mount -o loop,ro -t ext4` of the generated
partition produced the real directory listing, stat sizes
4096/2048, and byte-exact files.

## The authored region (tools/linux-guest/pack-w25-mount-initramfs.sh)

The pack script generates `disk.img` (1 MiB, 2048 sectors)
inside the persona initramfs; the VMM stages it onto the
virtio-blk backing exactly like the w22 precedent:

- sector 0: MBR, signature `0x55AA`, one type-`0x83` Linux
  partition at LBA 128, length 1920 sectors. The partition
  start sits ABOVE every sibling scratch window (w22 persist
  16..24, w25 shell 64..72) so a real mount cannot collide
  with their counters.
- sector 1: the lane tag `VERIDIAN-W25-MNTFS` (backing-side
  identity check).
- sectors 128..2047: the hand-built ext2-layout filesystem
  (960 x 1KiB blocks; superblock at fs+1024 magic `0xEF53`,
  GDT blk 2, bitmaps blk 3/4, inode table blk 5..12, root dir
  blk 13, `lost+found` blk 14, `hello.txt` blks 15..18 ino 12
  (4096 B), `w25dir` blk 19 ino 13, `inner.bin` blks 20..21
  ino 14 (2048 B); FILETYPE directory entries).
- Both files carry a known-good pattern written at pack time:
  8-byte tag (`W25MFH01` / `W25MFI01`) then the byte stream
  `0x40 + (i & 0x3f)` -- the persona re-derives the expected
  bytes in-guest and compares byte-exact; nothing is quoted.

The image is built by a Python newc/ext2 writer at pack time
-- no mkfs dependency, fully deterministic bytes.

## The persona (tools/linux-guest/src/w25-mount-init.c)

One `-nostdlib` static binary as `/init`, packed as a
standalone initramfs (the stock payload's /init is a busybox
shell and cannot be this lane's driver). Every call is a
direct x86_64 syscall through the shared
`src/w25-proc-uart.h` door (carried byte-identical); the three
syscalls the header does not carry -- fstat (5),
getdents64 (217), umount2 (166) -- plus the mount flag,
O_DIRECTORY/O_NOFOLLOW, the x86_64 stat layout and the
dirent64 record are defined lane-locally.

- hush marks under the uncounted `w25mx` prefix: devtmpfs
  (which publishes the REAL `/dev/vda1` node -- the sysfs
  record on the wire reads `dev=253:1` while the packed cpio
  node is a fallback), proc, sysfs; printk-mute and ttyS0
  echo-off so nothing else garbles the counted marks.
- `w25mf init pid=1` -- persona main entered as init.
- `w25mf pwait tries=0` -- open of `/dev/vda1`, retried up to
  200 x 100 ms while the partition scan publishes the node.
- `w25mf p1 dev=253:1 start=128 size=1920` -- the KERNEL's own
  sysfs partition record for vda1
  (`/sys/block/vda/vda1/{dev,start,size}`): the authored MBR
  was parsed by a real partition scan, not claimed.
- `mount("/dev/vda1","/mnt","ext4",MS_RDONLY)` -> `mnt rc=0`;
  then `/proc/mounts` scanned for `"/dev/vda1 /mnt ext4 ro"`
  -> `mtab hit=1`.
- open `/mnt/hello.txt` -> `opn rc=0 fd=3`; read -> `rd rc=0
  n=4096 first=5732354d46483031` (hex first-8 = the W25MFH01
  tag, verbatim off the mounted file); fstat -> `stt rc=0
  size=4096 blks=8`.
- open `/mnt` O_DIRECTORY|O_NOFOLLOW + getdents64 walk ->
  `den rc=0 n=5 h=1 w=1` (`.`, `..`, `lost+found`,
  `hello.txt`, `w25dir`; both authored names seen).
- open+read `/mnt/w25dir/inner.bin` -> `r2 rc=0 n=2048`.
- `cmp ok=1 hok=1 iok=1` -- byte-exact compare of BOTH files
  against the re-derived pack pattern.
- `umount2("/mnt",0)` -> `umn rc=0`; then the negative leg:
  re-open `/mnt/hello.txt` MUST fail -> `post rc=2` (ENOENT
  through the VFS on the now-bare cpio rootfs -- a faked
  mount could not produce this).
- `done ok=1` -- the persona's own fold (mnt==0 AND
  mtab==1 AND hello_ok AND inner_ok AND dnn>=5 AND saw both
  names), then `pause()` -- pid 1 must not exit.

Every marker goes raw on COM1 (ioperm + outb + THR-empty
poll), whole lines in a single pass -- the w19p discipline.

## What each mark proves (wire order, not claim)

1. `w25mf p1 dev=253:1 start=128 size=1920` -- the kernel's
   partition scanner parsed the authored MBR and enumerated
   vda1 at exactly the packed LBA/length.
2. `w25mf mnt rc=0 dev=vda1 fstype=ext4 ro=1` -- mount(2)
   returned success with the real arguments.
3. `w25mf mtab hit=1` -- the mount is real in VFS state:
   `/proc/mounts` carries `/dev/vda1 /mnt ext4 ro`.
4. `w25mf opn rc=0 fd=3` + `w25mf rd rc=0 n=4096
   first=5732354d46483031` -- a real fd returned 4096 bytes
   whose head is the pack-time tag.
5. `w25mf stt rc=0 size=4096 blks=8` -- fstat reports the
   authored inode's size/blocks.
6. `w25mf den rc=0 n=5 h=1 w=1` -- getdents64 enumerated the
   mounted root's real dirents and found both authored names.
7. `w25mf r2 rc=0 n=2048` -- the nested-directory file read
   proves path resolution crosses the mount root.
8. `w25mf cmp ok=1 hok=1 iok=1` -- both files byte-exact vs
   the pattern re-derived in-guest: the bytes on the wire
   came off the real fs, not a staged echo.
9. `w25mf umn rc=0` + `w25mf post rc=2` -- umount succeeded
   and the post-unmount open is ENOENT: the mount was a real
   VFS attachment, released on umount.
10. `w25mf done ok=1` -- the persona's own stage accounting
    agrees.

## The census (vmm_smoke/src/linux_leg.rs)

`W25MntMarks` is a 22-field stage ledger -- every parsed
field defaults to `u64::MAX`, so a stubbed leg can never
emit the real numbers (the negative check). `line(&mut self,
ln)` is called from BOTH UART scan sites (the exit loop and
the tail flush) -- one parse site, no drift. REQ_IN fetches
whose sector lands inside the fs window (>=
`W25MF_FS_LBA` = 128) fold into `W14BlkCensus::fsec`, so the
census can prove mount traffic crossed the real blk
datapath. At teardown the leg prints the measured line:

    [vmm_smoke] w25mf done: mnt=0 mtab=1 opn=0 fd=3 rd=0
    rdn=4096 stt=0 stz=4096 den=0 dnn=5 dh=1 dw=1 r2=0
    r2n=2048 cmp=1 umn=0 post=2 fin=1 marks=14 pw=0 p1s=128
    p1z=1920 img=1 part=1 sbm=1 fsec=82

Three backing-side fields are measured on the LIVE W11 disk
image at teardown (never compile-time): `img` (a disk.img was
staged), `part` (the MBR entry at +446 reads verbatim
type=0x83 / LBA 128 / 1920), `sbm` (the 0xEF53 magic at
fs+1024+56). `fsec=82` counts REQ_IN sectors inside the
partition window -- real mount traffic. `w22 img
delta_sectors=0` independently proves the RO mount left the
backing byte-identical.

## Pins (kernel/tests/r01a-host/src/r_w25_mount_fs.rs)

`machinery_intact_at_tip`, `guest_init_wired`,
`carrier_log_mount_proof` (every stage verbatim + wire order
+ the sysfs record + the tag hex + ENOENT + the
pristine-backing delta), `census_honest` (field-exact values
+ `fd>0`/`pw<200`/`fsec>0` ranges for the nondeterministic
fields + exactly-one raw mark per stage),
`docs_hold_mechanism`, `sidecar_holds_invocation`,
`lane_bookkeeping` (TRACK-U row, lib.rs MODS/ROWS/END admits,
.gitignore negation, ASCII on every authored file).

## Gates (verbatim tails in kernel/logs/solo-integration/w25-mount-fs.cmd.txt)

paired r01a-host suite (this lane's pins green; sibling
literal-count drift = EXPECTED-RED, listed in the sidecar);
`tools/check-abi-freeze.sh` real exit code;
`VMM_SMOKE_FEATURES=w22-virtio-console cargo build -p
vmm_smoke --target x86_64-unknown-none --release`;
`gcc -fsyntax-only` on the persona .c; `rustfmt` on the pin
file; `init/src/loader.rs` live recount vs the census arm
(re-aimed 5_173 -> 5_183 with the stage_span re-aim); the
stage_span limit re-aimed 4025 -> 4027 after the loader's
own denial line measured demand 139 (122 PT_LOAD = 98+13+11
+ 16 stack + DDENV on the built union ELF).
