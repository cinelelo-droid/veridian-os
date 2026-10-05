# REVIEW: w25-mount-fs (hostile independent review)

Lane reviewed: `feat/w25-mount-fs`, merged onto `wave1/integration`
at merge `ab34c4e5a` (parents `493ad8ef1` / `a2d6a852d`; the lane
tip content commit `9fa35faaf` branched off `f0a51649e`, matching
the doc's claim). This review lane cut from `origin/wave1/integration`
tip `d2bac3491` -- merge `ab34c4e5a` plus the integrator heal
commit, verified byte-for-byte below.

Carrier: `kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.log`
(sha256 `57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee`,
109,894 lines -- recomputed on this tree, byte-identical to the
sidecar's `iter1_log_sha256` claim and to the carrier's own
embedded `.cmd.txt` record), invocation
`kernel/logs/solo-integration/w25-mount-fs.cmd.txt`.

Method: every claim re-derived from the committed carrier bytes
and the merged source, never from the lane's own report or pins.
The packed image was rebuilt independently in /tmp and verified
with debugfs (`stats`, `stat <ino>`, `cat`, `ls -l`), `file`,
`dumpe2fs`, and `e2fsck -fn` rather than trusting the pack
script's own prose. The mount path was audited at the syscall
door and the `.config` was consulted for which filesystem drivers
the guest could actually register.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 3 notes

The substantive claim is TRUE and pinned: the first real
filesystem mount ran end to end -- the guest kernel's VFS parsed
the ext2-layout superblock off vda1 via real virtio-blk REQ_IN
requests, mounted ext4 read-only, and served open/read/fstat/
getdents64/a nested file read with byte-exact payload checks,
then umount2 with a post-umount ENOENT negative leg no faked
mount can produce. Four record-class findings are filed as
`defect_*` pins asserting the FIXED state (expected-red until a
corr lane).

## Claim-by-claim re-derivation

### Claim 1: the mount marks are verbatim and emitter-consistent

All 14 `w25mf` marks re-extracted from the committed carrier and
each traced to its committed emitter (the stale-log class --
a log that outlives edited emitters -- is DISPROVEN; every mark
byte-matches the code that produces it at the reviewed sha):

- `:47966` `w25mf init pid=1` -- persona entry.
- `:49095` `w25mf pwait tries=0` -- `/dev/vda1` opened on the
  first try (tries counts FAILED attempts; 0 = immediate).
- `:50830` `w25mf p1 dev=253:1 start=128 size=1920` -- the
  kernel's OWN sysfs partition record (`/sys/block/vda/vda1/`
  {dev,start,size}), not a persona claim. dev 253:1 is vda1's
  real virtio-blk major:minor; start 128 / size 1920 matches the
  authored MBR partition (LBA 128, 1920 sectors).
- `:52609` `w25mf mnt rc=0 dev=vda1 fstype=ext4 ro=1` -- the
  mount(2) call returned 0. The trailing fields are a
  compile-time literal echo of the call arguments (finding
  F-W25MF-REV-3); rc=0 is measured.
- `:53684` `w25mf mtab hit=1` -- `/proc/mounts` carried the
  verbatim row `/dev/vda1 /mnt ext4 ro` -- the kernel's own mount
  table independently confirms dev node, mountpoint, fstype, and
  the ro flag the literal echo asserted.
- `:54845` `w25mf opn rc=0 fd=3` -- open(2) `/mnt/hello.txt`
  returned fd 3 (stdin/stdout/stderr taken; honest numbering).
- `:56707` `w25mf rd rc=0 n=4096 first=5732354d46483031` -- the
  first 8 bytes decode to ASCII `W25MFH01`, the authored hello.txt
  tag.
- `:58225` `w25mf stt rc=0 size=4096 blks=8` -- fstat saw 4096 B
  in 8 x 512 B blocks, matching the authored inode (blks 15-18,
  four 1 KiB extents = 8 x 512).
- `:59581` `w25mf den rc=0 n=5 h=1 w=1` -- getdents64 enumerated
  5 entries (`.`, `..`, `lost+found`, `hello.txt`, `w25dir`)
  with saw-hello and saw-w25dir flags set.
- `:60771` `w25mf r2 rc=0 n=2048` -- nested `w25dir/inner.bin`
  read returned the authored 2048 B.
- `:62148` `w25mf cmp ok=1 hok=1 iok=1` -- both payloads matched
  the persona's independent re-derivation of the fill pattern.
- `:63190` `w25mf umn rc=0` -- umount2 succeeded.
- `:64254` `w25mf post rc=2` -- re-opening `/mnt/hello.txt`
  after umount returned errno 2 (ENOENT) -- the negative leg.
- `:65296` `w25mf done ok=1` -- persona-side fold of
  `mnt_rc==0 && mtab_hit==1 && hello_ok && inner_ok &&
  den_n>=5 && saw_hello && saw_w25dir`.
- `:109885` the census line (below); `:109894` the teardown
  `exiting; teardown via SYS_PROCESS_EXIT` (the sidecar's own
  cite says `:109897` -- three lines off; F-W25MF-REV-2).

Wire order verified: p1<mnt<mtab<opn<rd<stt<den<r2<cmp<umn<
post<done<census -- the same order the TRACK-U row asserts.

### Claim 2: the packed image is a REAL filesystem, not a blob

`tools/linux-guest/pack-w25-mount-initramfs.sh` writes `disk.img`
(1 MiB) by hand, not by mtools/mkfs: an MBR sector0 with 0x55AA
and a type-0x83 partition at LBA 128 length 1920, a
`VERIDIAN-W25-MNTFS` tag sector1, then a 960-block ext2-layout
region at sectors 128..2047. Independent verification on a
locally rebuilt image:

- `file` reports `Linux rev 1.0 ext2 filesystem data,
  UUID=00010203-0405-0607-0809-0a0b0c0d0e0f` exactly as the
  TRACK-U row claims.
- `debugfs` fully parses the fs: superblock magic 0xEF53 at
  fs+1024+56, 960 blocks / 128 inodes / inode size 128, GDT,
  block+inode bitmaps, inode table blocks 5-12, root dir blk13
  ino2, lost+found blk14 ino11, hello.txt blks 15-18 ino12
  (4096 B), w25dir blk19 ino13, inner.bin blks 20-21 ino14
  (2048 B), FILETYPE dirents.
- `cat` of both inodes returns byte-exact the authored payload:
  8 B tag (`W25MFH01` / `W25MFI01`) + `0x40+(i&0x3f)` fill.
- `e2fsck -fn` is NOT clean (F-W25MF-REV-4): free-block count
  off-by-one (declared 938 vs e2fsck's computed demand -- the
  wanted-used set always extends one block past the authored
  frontier) plus unset tail padding in both bitmaps. A real
  `mke2fs -t ext2` image built the same size is fsck-clean, so
  this is a hand-writer nit, not an ext2 convention.

The mount is real VFS work, not a stub: the persona issues
`mount("/dev/vda1","/mnt","ext4",MS_RDONLY)` through the
lane-local syscall door (`w25_sc5`, nr 165); the guest .config
has `CONFIG_EXT4_FS=y`, `CONFIG_MSDOS_PARTITION=y`, and both
`CONFIG_EXT2_FS`/`CONFIG_ROMFS_FS` off -- so the ext4 driver
reading a rev-1 FILETYPE ext2-layout is the ONLY honest mount
path available, exactly as the lane doc claims. The w18 syscall
census corroborates: `nr=165 seen=1 done=1` (one mount, one
completion) and `nr=217 seen=1` for getdents64.

### Claim 3: census fields map to evidence; a suppressed leg cannot pass

`W25MntMarks` is a 22-field ledger with `u64::MAX` sentinels per
field -- a stage whose mark never arrives prints
`18446744073709551615`, which no plausible guest string can fake
(the persona's own counters are bounded by construction: rc>=0
branches only, tries<200, fd>0). The single `line()` builder is
fed by BOTH uart scan sites (exit loop + tail flush), so a late
mark cannot escape the census. `marks=14` counts every whole-token
`w25mf ` line, including the two marks that carry no census arm
(`init`, which has no field, is still counted in `marks`).

Field->evidence mapping (census <- wire): `mnt`/`opn`/`rd`/`stt`/
`den`/`r2`/`umn`/`post` take the mark's `rc=`; `fd` takes `fd=`;
`rdn`/`r2n` take `n=`; `stz` takes `size=`; `dnn` takes den's
`n=`; `dh`/`dw` take `h=`/`w=`; `mtab` takes `hit=`; `cmp` takes
`ok=`; `fin` takes done's `ok=`; `pw` takes `tries=`; `p1s`/`p1z`
take p1's `start=`/`size=`; `img`/`part`/`sbm` are measured LIVE
on the W11 backing (MBR partition entry re-read + 0xEF53 magic
at fs+1024+56), not relayed from guest text; `fsec` counts REQ_IN
sectors >= `W25MF_FS_LBA`=128 on the W14 blk census -- 82 sectors
of real virtio datapath reads inside the partition window.

Negative-check strength (the "does a suppressed leg change a
field" test): suppressing the mount leg yields `mnt` absent ->
`mnt` prints the sentinel AND `marks` drops to 13 AND downstream
legs never arm (fd/rd/stt/den/r2/cmp all sentinel) -- the census
changes in >20 places. Suppressing only `umount` leaves
`umn`=sentinel and `post` absent. The census cannot be passed
with a stubbed leg.

### Claim 4: the read payload is the filesystem's bytes, not the packed copy

The packed `disk.img` bytes and the mounted-fs bytes are
identical by construction, so the differentiator is the PATH:
the payload arrives through open("/mnt/hello.txt") -> VFS ->
ext4 -> virtio-blk REQ_IN against sectors >=128. A read that
returned packed-copy bytes without the mount would fail `opn`
(the file lives under /mnt, which is empty before mount) and the
post-umount ENOENT leg (`post rc=2` requires the name resolution
to actually toggle with the unmount -- a fabricated lookup could
keep "reading" forever). `cmp ok=1 hok=1 iok=1` folds the
persona's independent `0x40+(i&0x3f)` re-derivation over both
files' full lengths, and `fsec=82` proves the REQ_IN datapath
served real disk sectors.

`w22 img delta_sectors=0` at `:109850`: the RO mount left the
backing byte-identical across all 2048 sectors.

### Claim 5: census totals vs TRACK-U row

The `| w25-mount-fs |` row quotes the census verbatim
(`mnt=0 mtab=1 opn=0 fd=3 rd=0 rdn=4096 stt=0 stz=4096 den=0
dnn=5 dh=1 dw=1 r2=0 r2n=2048 cmp=1 umn=0 post=2 fin=1 marks=14
pw=0 p1s=128 p1z=1920 img=1 part=1 sbm=1 fsec=82`) -- every field
matches the carrier line byte for byte. The row's "7 tests"
count matches `r_w25_mount_fs.rs` (7 `#[test]` fns). The row's
`file`-reports claim, the .config bit list, the wire-order
assertion, and the bookkeeping list all verified independently.

### Claim 6: the sidecar's recorded invocation matches the carrier

`kernel/logs/solo-integration/w25-mount-fs.cmd.txt` CARRIER
section names `iter1_n=14` and
`iter1_log_sha256=57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee`
-- both recomputed identical to the committed log's actual
sha256 and mark count, and to the `.cmd.txt` record embedded
inside the carrier itself. The qemu invocation in the carrier's
own record (backing `disk.img`, ESP dir `target/w25mf-run2/esp`)
matches the sidecar's RUN command.

## Findings

### F-W25MF-REV-1 (m) -- the sidecar's SECOND PASS paired-diff does not reconcile

`w25-mount-fs.cmd.txt` records a committed-state paired diff of
"85 newly-red / 0 healed vs base `f0a51649e`" alongside totals
"9,858 pass / 685 fail" head and "9,875 pass / 661 fail" base.
The arithmetic is impossible: with +7 new green tests,
`fails_head - fails_base = head_only - base_only` requires
`head_only - base_only = 24`; the claimed 85/0 requires 85. To
produce 85/0 the diff would need a base failed-set of ~600 (an
unrecorded run) or ~61 healed names it claims are 0. The
dirty-pass block has the same shape: "15 newly-red + 15 healed"
against totals requiring `head_only - base_only = 12` (676-661,
plus the +3 own red tests = 15 head-only -- consistent only if
"newly-red" there means head-only INCLUDING own pins, which then
demands 3 base-only heals the block lists as 15). Either the
name-diff came from a second base run the record never names, or
the healed set was mislabeled. The committed gate evidence does
not self-derive. FIXED: the SECOND PASS block's claimed
newly/healed set reconciles arithmetically with its own recorded
totals (or names the run it diffed).

### F-W25MF-REV-2 (n) -- teardown line cite is off by three

The sidecar's GOAL EVIDENCE cites the teardown mark at
`:109897`; the carrier's last line is `:109894` (the file has
109,894 lines per its own record). The mark text is correct;
the line number is not. FIXED: the cite names the true line
(or drops the number).

### F-W25MF-REV-3 (n) -- the `mnt` mark prints call-argument literals among measured fields

`w25mf mnt rc=0 dev=vda1 fstype=ext4 ro=1` -- `rc=0` is measured,
but `dev=vda1 fstype=ext4 ro=1` is a compile-time literal echo
(`w25_ln_str(&ln, "dev=vda1 fstype=ext4 ro=1")`) of the mount()
arguments. A mount that silently dropped MS_RDONLY would still
print `ro=1`. Mitigation that keeps this an n not an m: the
independent `mtab hit=1` leg verifies `/dev/vda1 /mnt ext4 ro`
verbatim in the kernel's own mount table, so all three literal
fields are cross-checked one mark later (same class as
`defect_n_w25ud_rev3`). FIXED: the `mnt` mark names measured
values (e.g. re-emit the matched /proc/mounts row) or drops the
literal fields.

### F-W25MF-REV-4 (n) -- the authored image is not e2fsck-clean, undisclosed

The hand-rolled ext2 writer produces a filesystem that mounts,
enumerates, and serves byte-exact payloads (independently
verified via debugfs), but `e2fsck -fn` flags it: the declared
free-block count is one below e2fsck's computed demand (the
wanted-used set always extends one block past the authored
frontier at every recount) and both bitmaps leave their tail
padding unset. A same-size `mke2fs -t ext2` reference image is
clean, so this is writer-slack, not an ext2 idiom. The nit is
cosmetic for this lane (RO mount, no repair path exercised) but
undisclosed anywhere; a future lane reusing the writer for a RW
mount would inherit it silently. FIXED: the writer emits
fsck-clean metadata (mark the demanded reserve + bitmap tail
padding) or a lane surface names the nit.

## Checked and waived

- Stale-log class: every mark's text byte-matches its committed
  emitter at `ab34c4e5a`; the census print order matches
  `linux_leg.rs`. Disproven.
- Fabricated-blob class: debugfs/`file`/`dumpe2fs` all parse the
  image as a real rev-1 ext2-layout fs with byte-exact payloads.
  Disproven (the fsck nits are filed as F-W25MF-REV-4).
- Census omission of `blks=`/`first=`/`dev=`: the census is a
  selection; those fields live verbatim on the wire and are
  pinned in `r_w25_mount_fs.rs`. Waived.
- `w18 nr=217 seen=1 done=0`: getdents64 exit-frame sampling is
  a sibling lane's honest counter (the syscall completed; the
  frame sampler records exits, not the mid-loop returns).
  Waived.
- The `:10865` "fault gpa" line is the vcpu_sregs mid-run
  fault-INJECTION instrumentation (deliberate GPF target
  relocation), not a kernel fault. Waived.
- `marks=14` includes `init`/`pwait`, which carry no census arm;
  that is the documented counter semantics (every whole-token
  `w25mf ` line), not a leak. Waived.
- `pwait tries=0` means first-try success; `pw` asserted <200.
  Honest bound. Waived.

## Defect pins

- `defect_m_w25mf_rev1_sidecar_pairdiff_reconciles` -- parses the
  SECOND PASS block's own numbers and demands the claimed
  newly/healed reconcile with the recorded totals.
- `defect_n_w25mf_rev2_teardown_line_cite` -- demands the cite
  name the true line.
- `defect_n_w25mf_rev3_mnt_mark_literal_fields` -- demands the
  `mnt` mark stop printing call-argument literals.
- `defect_n_w25mf_rev4_image_fsck_nits` -- demands the fsck nits
  be fixed or disclosed.

All four assert the FIXED state and stay expected-red until a
corr lane; each re-anchors on the surrounding surface so a fix
cannot accidentally pass by deleting the record.

## Corrective addendum (corr-w25-mount-fs)

All four findings are addressed on `corr/w25-mount-fs`
(branched off the `wave1/integration` tip carrying this
review's merge, `d7777a35a`). Finding text above is
unchanged; the rows name where each correction landed.
F-W25MF-REV-1 and F-W25MF-REV-2 are record corrections on
the impl sidecar
(`kernel/logs/solo-integration/w25-mount-fs.cmd.txt`);
F-W25MF-REV-3 is a machinery correction on the test-domain
persona (`tools/linux-guest/src/w25-mount-init.c` measured
emit); F-W25MF-REV-4 is a machinery correction on the pack
writer
(`tools/linux-guest/pack-w25-mount-initramfs.sh`). No
carrier re-emission is owed or possible -- the frozen
carrier's sha256/line-count re-anchors pin it verbatim, so
the committed carrier stays the runtime evidence of the run
that happened and the corrected emitters are what any
future emission would print. Zero
`kernel/src`/`shared`/`init`/`libveridian`/`vmm_smoke`
bytes; zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_mount_fs.rs`.

| id | status | closure |
| --- | --- | --- |
| F-W25MF-REV-1 | CLOSED | The impl sidecar's SECOND PASS block now self-derives: the paired comm diff was re-derived by `corr-w25-mount-fs` at the surviving commits `9fa35faaf` (the pre-squash `45db51738` content -- same 10,562-test inventory) vs `f0a51649e`, giving the true name diff 0 healed / 5 newly-red against the re-derived totals 9,876/667 and 9,874/662, so `5 - 0 == 667 - 662`. The recorded `9,858/685`, `9,875/661` and `0 healed; 85 newly-red` figures survive verbatim inside labeled-correction notes, and the sorted failed-name lists of both re-derived runs are committed at `kernel/logs/corr-w25-mount-fs/rev1-repro-{base,head}-failed.txt`. The dirty-pass block keeps its recorded text with a note naming the same non-self-deriving shape. Re-derived in `corr_rev1_sidecar_pairdiff_reconciles` (the claim's arithmetic re-parsed, the diffed commits named, the head-only set recomputed off the committed lists). |
| F-W25MF-REV-2 | CLOSED | The GOAL EVIDENCE teardown cite now names the carrier's real last line `:109894` (the file's own 109,894-line count); the `:109897` cite is gone. Re-derived in `corr_rev2_teardown_cite_true` (the cite line re-read, the carrier's last line and line count re-parsed off the committed log). |
| F-W25MF-REV-3 | CLOSED | The `w25mf mnt` mark in `tools/linux-guest/src/w25-mount-init.c` no longer prints call-argument literals: the persona slurps `/proc/mounts` BEFORE the mark prints and emits `dev=`/`fstype=`/`ro=` parsed off the kernel's own matched mount-table row (a mount that silently dropped MS_RDONLY now prints `ro=0`; on a correct run the emitted text is byte-identical to the frozen carrier's `w25mf mnt rc=0 dev=vda1 fstype=ext4 ro=1`). The independent `mtab hit=1` leg is untouched one mark later. Re-derived in `corr_rev3_mnt_mark_measured` (literal gone, slurp ordering re-read, the row-token emit sites verified, the frozen carrier's mark re-read verbatim). |
| F-W25MF-REV-4 | CLOSED | The pack writer emits fsck-clean metadata: for the `first_data_block=1` image, block-bitmap bit i binds block i+1, so the allocated set is bits 0..20 (blocks 1..21) with block 0 as the boot reserve outside the bitmap but inside the used total (22 used / 938 free), and both bitmaps set their out-of-range tail padding (blocks past 960; inodes past 64). `e2fsck -fn` on the writer's image exits clean: `14/64 files, 22/960 blocks`. Re-derived in `corr_rev4_image_fsck_clean` (the corrected loops re-read, the used-set arithmetic recomputed off the authored layout, the committed writer's own python body re-run and the image e2fsck'd). |

Defect pins: `defect_m_w25mf_rev1_sidecar_pairdiff_reconciles`,
`defect_n_w25mf_rev2_teardown_line_cite`,
`defect_n_w25mf_rev3_mnt_mark_literal_fields`, and
`defect_n_w25mf_rev4_image_fsck_nits` assert the corrected
states; all four flip green on this branch by real change with
zero edits to this file's findings and zero edits to the
review pin file (every re-anchor was satisfiable -- no
caveat class is owed). The frozen carrier
`kernel/logs/w25-mount-fs/carrier-release.host-smp1-m768.log`
is untouched: its sha256
`57a3ef9b7797fc338161ce11d8e1df172273578565df92f1581dcfa8b25a9fee`
and 109,894-line count are re-anchored verbatim by the green
pins, so it stays the runtime evidence of the run that
happened.
