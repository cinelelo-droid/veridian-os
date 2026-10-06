# W25-FSYNC-DIR -- fsync(2)/fdatasync(2) on DIRECTORY fds:
# first fdatasync(2) end-to-end in the guest, the dirent-inode
# flush of a create / rename / unlink proven by byte-exact
# getdents64 readback, the regular-fd baseline, and the
# -EBADF/-EINVAL/-EROFS refusal taxonomy

This lane lands the **fsync(2)/fdatasync(2) on directory
fds** contract in the guest. fsync on a directory fd already
rode **w25-file-mmap's `w dsy` stage** -- an
O_RDONLY|O_DIRECTORY parent-dir open + fsync draining the
`fmap.bin` dirent under the counted census mark `w25fm w dsy
rc=` (three linux_leg census arm sites; TRACK-U
`| w25-file-mmap |` records "directory fsync `w dsy rc=0`")
-- the merge-window precedent this lane's dirfd flush builds
on. The lane's true firsts: **fdatasync(2)** end-to-end in
the guest (zero hits across the linux_leg + tools tree at
base P1), the dirfd flush proven by the **dirent-delta
getdents64 readbacks** of a create / rename / unlink, and
the pair's **refusal taxonomy** (-EBADF on the closed dirfd,
-EINVAL -- not -ESPIPE -- on a pipe end, -EROFS classified
on the MS_RDONLY mount). The w24-fileio-persist `w fsy`
mark is a regular-fd flush in a different family.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-fsync-dir-uart.h` door header
(lseek 8 / fsync 74 / fdatasync 75 / rename 82 / mkdir 83 /
rmdir 84 / unlink 87 / umount2 166 / getdents64 217, the
O_DIRECTORY 00200000 / O_CREAT 0100 / O_TRUNC 01000 /
MS_RDONLY 1 flag words, the EBADF 9 / EINVAL 22 / EROFS 30
errnos -- every verdict host-probed on 6.8.0-1061-aws under
sudo unshare BEFORE the guest run).

The lane proves the whole contract honestly:

- **The watched dir + dirfd.** `mkdir("/w25fsd.d", 0700)` on
  the writable ramfs rootfs, then
  `open(dir, O_RDONLY|O_DIRECTORY)` -- a flush drains the
  inode, it does not need write access on the fd (`mkd`,
  `dfd`).
- **The create flush.** `fsd.t1` created O_RDWR|O_CREAT|
  O_TRUNC with a 4 KiB pattern write (`crt w=4096`), then
  **fsync on the DIRECTORY fd** returns rc 0, and a fresh
  O_DIRECTORY open + getdents64 sweep reads the `fsd.t1`
  dirent back byte-exact with d_type=DT_REG (`fsy de=1`) --
  the create's dirent inode drained, not just the file's
  data.
- **The rename + fdatasync door.** `rename(fsd.t1, fsd.rn)`
  rc 0 with the post-scan proving the new dirent present and
  the old absent (`rnm ne=1 og=1`), then
  **fdatasync(dirfd)** rc 0 with the `fsd.rn` record still
  byte-exact (`fda de=1`) -- the data-only sibling drains the
  same dirent inode.
- **The unlink flush.** A second file `fsd.t2` created and
  unlinked inside the watched dir, fsync(dirfd) rc 0, and the
  readback proves `fsd.t2` gone while `fsd.rn` survives
  (`unl ug=1 kp=1`) -- the removal's dirent delta drained
  too.
- **The regular-fd baseline.** `fsync(ffd)` on the still-open
  regular file returns rc 0 (`fil`) -- the file door this
  family of marks previously exercised.
- **Refusal doors, each pinned verbatim.** fsync on a closed
  dirfd earns `-EBADF` (rc=-9, `ebf`); fsync on a pipe end
  earns `-EINVAL` (rc=-22, `eiv`) -- host-verified on 6.8:
  the pipe f_op carries no fsync door at all, so -ESPIPE (the
  seek-class refusal fadvise earns on pipes) is NOT this
  syscall's verdict; and the ro-mount door mounts ramfs
  MS_RDONLY over `/w25fsd.ro` (mrc=0) with fsync + fdatasync
  on its dirfd returning rc 0 (frc=0 drc=0) -- nothing dirty
  to flush; -EROFS is the create/write-class refusal, not the
  bare flush (`ero`).
- **Teardown + ledger.** Close the watched fds (the ro fd
  before the umount -- an open fd pins the mount busy),
  umount, unlink `fsd.rn`, rmdir both dirs (`cls u=7`), and
  the `cnt` mark carries the per-syscall ledger
  `fs=6 fd=2 dr=23 rn=1`.

Marks ride the whole-line COM1 ledger: `w25fsd <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check
(failures emit `w25fsd fail <stage>` and park -- `fail` sits
between the prefix and the stage name so no census needle can
alias it), the `w25rz` hush preamble stays uncounted, and the
persona never forks (pid 1, single COM1 writer).

The carrier's `w25fsd done:` census counts the fifteen stage
markers plus the ledger fields -- all 1s on the wire, ledger
`fs=6 fd=2 dr=23 rn=1`:

    [guest] w25fsd ini pid=1 ppid=0 ok=1
    [guest] w25fsd mkd rc=0 ok=1
    [guest] w25fsd dfd fd=3 ok=1
    [guest] w25fsd crt fd=4 w=4096 ok=1
    [guest] w25fsd fsy rc=0 de=1 ok=1
    [guest] w25fsd rnm rc=0 ne=1 og=1 ok=1
    [guest] w25fsd fda rc=0 de=1 ok=1
    [guest] w25fsd unl rc=0 ug=1 kp=1 ok=1
    [guest] w25fsd fil rc=0 ok=1
    [guest] w25fsd ebf rc=-9 ok=1
    [guest] w25fsd eiv rc=-22 ok=1
    [guest] w25fsd ero mrc=0 frc=0 drc=0 ok=1
    [guest] w25fsd cls u=7 ok=1
    [guest] w25fsd cnt fs=6 fd=2 dr=23 rn=1 ok=1
    [guest] w25fsd all ini=1 mkd=1 dfd=1 crt=1 fsy=1
           rnm=1 fda=1 unl=1 fil=1 ebf=1 eiv=1 ero=1
           cls=1 ok=1
    [vmm_smoke] w25fsd done: ini=1 mkd=1 dfd=1 crt=1
            fsy=1 rnm=1 fda=1 unl=1 fil=1 ebf=1 eiv=1
            ero=1 cls=1 cnt=1 all=1 fs=6 fd=2 dr=23
            rn=1
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-fsync-dir/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-fsync-dir.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_fsync_dir.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-fsync-dir union, FEATURED re-measure) */` --
the fifteen w25fsd census arms + the fs/fd/dr/rn ledger
parses + `w25fsd done` print unioned on top of the
w25-fadvise union tip grew the FEATURED union ELF one page
(first LOAD 140 -> 141; agent.ld-linked, readelf per-segment
ceil(filesz/4096) + 16 stack + DDENV): 168 PT_LOAD pages
(141+16+11) = demand 185, band 3888..4073, `limit: 4071 ->
4073`, lane-tip ELF sha256
970c9dc833cc91686c5509326c4afd984c804710c065b8be4d84f925101a5f8b.
F-W25FSD-REV-2 corr note: the antecedent first recorded "two
pages, 139" -- the stale w25-fadvise LANE-TIP measure; the
unioned-upon tip `487b25b25` already measures first LOAD 140
(base ELF sha256 `fa505229b1cf..`).
