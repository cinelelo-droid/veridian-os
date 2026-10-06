# REVIEW w25-vfs-links (hostile review lane)

Scope: the merged `w25-vfs-links` chain (link(2)/symlink(2)/
readlink(2)/rename(2)/unlink(2) inode-ops e2e in the guest on
a mounted block-backed ext2: devtmpfs-wait + mount /dev/vda1
-> /mnt ext4-driver-on-ext2-layout rw -> create + 48B write ->
link a->b -> shared-inode proof (stat(b).st_ino == stat(a)
.st_ino, nlink 1 -> 2 on both names) -> symlink + readlink
round-trip + stat-follows vs lstat-S_IFLNK distinguish ->
-EEXIST link refusal -> same-dir rename b->c keeping the
inode -> -EXDEV cross-fs rename refusal -> unlink c with the
getdents64 dirent pair bracketing removal + nlink decay ->
pread64 EOF door + readback -> -ENOENT pair -> close/umount2
+ post-detach -ENOENT; census `w25vl` + the
lk/sy/rl/rn/un/st/gd ledger). Merge point: `11ce31cea` on
`wave1/integration` (parents `eadddc2b6` integration /
`741228371` lane tip; the lane authored `b51618dcd` content +
unions `d4f3ca589` + `741228371` on `14ad0290b`). Review tree:
`11ce31cea` itself. Review-only: no `vmm_smoke`,
`kernel/src`, `init/src`, `tools`, or impl-pin edits were
made by this lane.

VERDICT: **REVISE -- 0C/1M/0m/5nn**

One major and five nits. The major: the lane's headline
novelty claim -- "none of the five name-inode ops was ever
the measured object (ambient/side-door uses only)" -- is
falsified by measured predecessors. `w25-fsync-dir` (merged
`70e263bfa`, already an ancestor of this lane's own base
`14ad0290b`) emits the counted marks `w25fsd rnm rc=0 ne=1
og=1 ok=1` and `w25fsd unl rc=0 ug=1 kp=1 ok=1` -- rename(2)
and unlink(2) WERE the measured objects (each mark binds the
op's own rc plus the getdents64 readbacks in its verdict;
census counts `rnm=1`/`unl=1`; the cnt ledger counts `rn=1`).
readlink(2) outputs are the measured fields of w25-unshare's
counted `w25un nsp`/`dif` marks; symlink(2) rcs are the
measured `l1=`/`l2=` fields of w25-openat2's counted `w25o2
set` mark; rename/unlink events are w25-inotify's counted
`w25in mov`/`del` marks. Only link(2) stands as a true first
measured door, and the inode-GRAPH semantics (shared-inode
equality, nlink transitions, inode-keep through rename,
follow-vs-nofollow distinguish) remain genuinely
first-of-kind -- the lane's substance stands; its novelty
headline does not. Two non-precedents were checked and
excluded honestly: `w25lk unl` is fcntl F_UNLCK and `w25kc
lnk`/`unl` are KEYCTL_LINK/KEYCTL_UNLINK -- different
syscalls, different objects. The nits: the doc/TRACK-U rnm
leg fabricates an s-name readlink probe ("both old names
answer -ENOENT -- b via open, s via readlink" where exactly
one name was renamed and only open(b) is probed); the doc's
sym/rlk literals name wrong paths (wire `rlk n=16` proves the
16-byte absolute target); the doc's disk.img geometry is the
stale F-W25FS-REV-2 template text (true member 1,114,112 B =
2,176 sectors, MBR @LBA128 len 2048, fs 128..2175); the
TRACK-U pin column + re-aim cell carry the stale lane-tip
measure (4075/187/170 + sha f743e005) while the same row's
evidence cell carries the true merged-tip figures; and the
merge's supersession cascade left ~22 foreign `"limit: 4075"`
pins + the w10 census (991 vs live 992) red on the merged
tree (F-W25FS-REV-5 class -- sanctioned integrator-heal
misses). Every load-bearing claim otherwise re-derived clean:
merge identity + exact 17-file scope, all seventeen sidecar
needle offsets byte-exact, every mark field decode verbatim
(including the cnt ledger recomputed from source call sites),
emit-after-check line by line, the census machinery (24 decls
/ 17 arms x2 sites / 7 dec_field parses x2 / done print
order), pack re-run byte-exact on all three recorded shas,
the merged-tip ELF sha reproduced (the F-W25FA-REV-1 critical
class does NOT recur -- armed 4076 covers demand 188
exactly), and the host-kernel probe reproduced on this box
(every door's semantics real-kernel-true, incl. the getdents64
same-fd EOF shadow that produced the honest iter-1 defect
story).

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `11ce31ceac1a6cb78b05f5a19b6a237e77c067fc` gives parents
   `eadddc2b6` + `741228371`; subject `Merge branch
   'tmp-pr580' into wave1/integration` (w25-vfs-links). The
   lane-authored window `14ad0290b..741228371` touches zero
   kernel/src/shared/libveridian bytes; the merge-side window
   `eadddc2b6..11ce31cea` adds exactly the seventeen
   sanctioned files -- the identical set (.gitignore,
   TRACK-U, lane doc, loader.rs armed-cell clause, sidecar,
   carrier .log+.cmd.txt, comm-head-only/healed + suite
   base/head snapshots, lib.rs, impl pin file, pack script,
   persona .c, door .h, linux_leg.rs). The lane's only
   init/src edit is the armed-cell mega-clause (comment text
   + the `limit:` literal).
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   119,747 lines, sha256
   `ecf2790e86076ef44893eb68601ef3fad3c40092b598d3b721e5ba05a0af659f`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown` is the last line (:119747);
   `marker_misses=0`; carrier host record is this box's own
   kernel class (`6.8.0`, nested-VMX-Intel).
3. **All seventeen sidecar needle offsets byte-exact.** The
   `w25vh` hush preamble (:45803 `ver1idian` echo-off rc=0,
   :46792 mounts=0) then the seventeen counted marks in wire
   order -- :48191 `ini pid=1 ppid=0` -> :51142 `mnt rc=0
   dev=vda1 fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128
   pz=2048` -> :52809 `crt fd=3 w=48 ino=12 nl=1` -> :53970
   `lnk rc=0` -> :55488 `hst ino=12 nl=2 eq=1` -> :56618
   `sym rc=0` -> :58233 `rlk n=16 eq=1 fo=1 li=1` -> :59438
   `eex rc=-17` -> :61097 `rnm rc=0 ino=12 nl=2 en=2` ->
   :62302 `exd rc=-18` -> :64169 `unl rc=0 nl=1 pre=1 post=0
   keep=1` -> :65612 `eof rc=0 n=48 eq=1` -> :67011 `eno
   rc=-2 rc2=-2` -> :68150 `cls u=1` -> :69553 `umn rc=0
   post=2` -> :71592 `cnt lk=3 sy=1 rl=1 rn=2 un=1 st=7
   gd=3` -> :75213 `all` -> `[vmm_smoke] w25vl done:` :119740
   -> teardown :119747. Every mark a singleton; zero `w25vl
   fail `.
4. **Every field decode verbatim.** The marks carry the
   persona's own computed verdicts -- the refusal doors carry
   their real errnos (rc=-17 EEXIST, rc=-18 EXDEV, rc=-2
   ENOENT), `ok=1` everywhere, and the all-mark is the
   all-ones aggregate. The census done line carries all
   seventeen stage counts plus the lk/sy/rl/rn/un/st/gd
   ledger verbatim.
5. **Emit-after-check, line by line.** Every counted mark is
   emitted after its `v_*` verdict is computed in source
   order (the emit appends `ok=<v>` -- a failed stage prints
   `ok=0` as itself). `fail()` emits `w25vl fail <stage>`
   and parks; the fail token sits between the prefix and the
   stage name so a fail line can never alias a counted `w25vl
   <stage> ` mark.
6. **Census machinery.** `w25vl_dec_field` :11266
   (space-prefixed fields -- " st=" cannot alias "hst="/"
   fstype="); 24 `let mut w25vl_` decls :14234.. (17 stage
   counters + lk/sy/rl/rn/un/st/gd); 17 unguarded
   `contains("w25vl <stage> ")` arms at BOTH the THR-line
   drain (:19529..:19584) AND the tail-flush pending-line
   mirror (:25910..:25965) = 34 arm sites; the seven ledger
   dec_field parses at both sites; `w25vl done:` print :29111
   strictly after `w25fs done:` :28991 in source order.
7. **Persona door ledger.** Call sites == the cnt mark's
   ledger: `w25vl_link(` x3 (lnk + eex + eno), `w25vl_symlink(`
   x1, `w25vl_readlink(` x1, `w25vl_rename(` x2 (rnm + exd),
   `w25vl_unlink(` x1, `w25vl_stat(` x6 + `w25vl_lstat(` x1
   = st=7, `vl_dir_has(` x3 fresh-fd passes = gd=3 (the
   iter-1 fix -- a shared dir fd's getdents64 stream sits at
   EOF on the second pass), `w25vl_umount2(` x1,
   `w25vl_pread64(` x2 (eof readback + at-size). mnt tr=0 is
   the 200x100ms devtmpfs partition-scan wait hitting try 0.
8. **uapi constants.** The uart.h binds the real x86_64
   numbers: stat=4 lstat=6 pread64=17 rename=82 link=86
   unlink=87 symlink=88 readlink=89 umount2=166
   getdents64=217; stat record 144 B with st_ino@8 st_nlink@16
   st_mode@24 st_size@48; O_CREAT 00000100 / O_TRUNC 00001000
   / O_NOFOLLOW 00400000; S_IFMT 0170000 / S_IFREG 0100000 /
   S_IFLNK 0120000; ENOENT=2 EEXIST=17 EXDEV=18.
9. **Pack script.** The verbatim re-run on this tree
   reproduces ALL THREE recorded shas byte-exact: init ELF
   `cf34fdef42c4e6d18db2154b2d33fba7523c9e84d97305c71a6a86445be116d9`,
   fs.img
   `59b826e9369ae646a753e470454265fd34e779a54fd137ddd2ee01d88058c779`,
   initramfs.cpio
   `4d291b4ab5eb6bd1abc925191d7bf7a142f792347d2a7e2265e84d83085ab7f8`
   (evidence: pack-rerun.txt). Own-parse of the packed
   disk.img: member 1,114,112 B = 2,176 sectors, MBR 0x55AA +
   `VERIDIAN-W25VL-IMG` tag + type-0x83 partition @LBA128 len
   2048, fs spanning sectors 128..2175.
10. **Host-kernel probe** (this box, real Linux
    6.8.0-1061-aws): link a->b rc=0 shares the inode
    (ino_eq=1) with nlink 2 on both names; symlink + readlink
    round-trips; stat follows to the target's inode while
    lstat reports the link's own S_IFLNK inode; link onto an
    existing name -EEXIST(17); same-dir rename keeps the
    inode + the old name answers -ENOENT(2); cross-fs rename
    -EXDEV(18); getdents64 on the SAME fd's second pass reads
    EOF (pass1 sees the name, pass2 sees 0 -- the iter-1
    defect's real kernel semantics); unlink clears the dirent
    + decays nlink; pread at st_size returns 0; the -ENOENT
    pair answers 2/2 (evidence: host-probe.txt).
11. **stage_span.** The armed cell on the merged tree is
    `base: 3888` / `limit: 4076`; this review rebuilt the
    FEATURED union ELF with the recorded RUSTFLAGS +
    `--features w22-virtio-console` on `11ce31cea` (evidence:
    stage-span-measure.txt): sha256 `35c2233ce2..84400e9`
    BYTE-EXACT the integrator clause's recorded merged-tip
    sha; 171 PT_LOAD pages (144+16+11) + 16 stack + DDENV =
    demand 188; 3888 + 188 = 4076: the armed band covers the
    true demand exactly. The F-W25FA-REV-1 critical class does
    NOT recur -- the integrator graft re-measured honestly.
12. **Novelty (narrow sense).** Zero `w25vl` marks, zero
    `SYS_link` door constants, and zero `_link(` persona call
    sites anywhere at merge P1 -- link(2) and the
    shared-inode identity proof are the lane's true firsts.
    See F-1 for the falsified part.
13. **Foreign census disclosed honestly.** The sidecar's w25
    family sweep names the all-zero mark-driven censuses
    (named example `w25fs done:` :119739 all-zero) and
    discloses the ambient exceptions verbatim: `w25rtc`
    device counters (:119684), `w25mf` u64::MAX sentinels
    (:119688), plus the w25fp stq=250 (:119689) and w25fm
    stq=83 (:119690) queue depths -- the F-W25FA-REV-2 fix
    held.
14. **Suite records.** `suite-base-a404731-failed.txt` 910
    lines, `suite-head-failed.txt` 955 lines (matching the
    lane's recorded counts), `comm-head-only.txt` 46 records
    (45 corr/rev-scope CLASS A + the w25-futex stage_span
    literal CLASS B), `comm-healed.txt` names the single
    r_rev_w25_sched base-side transient; the lane's own
    module absent from the head FAILED set.
15. **Bookkeeping.** TRACK-U `| w25-vfs-links |` END row;
    lib.rs MODS insert sorted (`r_w25_vfs_links` after
    `r_w25_vcpu_inject`) + ROWS insert sorted (`|
    w25-vfs-links |` after `| w25-vcpu-inject-rev |`) + END
    decl with the lane comment block; `.gitignore` +2
    negations; all authored files US-ASCII.

## Findings

### F-W25VL-REV-1 (major): the headline novelty claim is falsified -- rename + unlink were already counted measured objects (the `w25fsd rnm`/`unl` precedents)

The doc's novelty paragraph (:14-18), the TRACK-U `|
w25-vfs-links |` row, the init.c prologue (:7-9), and the
impl pin's prologue all claim the five name-inode ops "were
never the measured object" / "no link/symlink/readlink/
rename/unlink mark exists anywhere in the tree" /
"ambient/side-door uses only".

Re-derived at merge P1 `eadddc2b6` (and at the lane's own
base `14ad0290b` -- the w25-fsync-dir merge `70e263bfa` is
already an ancestor of both):

- `kernel/logs/w25-fsync-dir/carrier-release.host-smp1-m768.log`
  :38100 emits `w25fsd rnm rc=0 ne=1 og=1 ok=1` -- a counted
  census mark binding rename(2)'s own rc plus the new/old
  dirent getdents64 readbacks in its verdict.
- :40237 emits `w25fsd unl rc=0 ug=1 kp=1 ok=1` -- the
  unlink(2) rc + gone/kept dirent readbacks, counted.
- :46341 emits `w25fsd cnt fs=6 fd=2 dr=23 rn=1` -- the
  fsync-dir persona's own per-syscall ledger counts the
  rename door (persona `w25fsd_rename` increments n_rn;
  the cnt self-check binds `n_rn == 1`).
- :94330 `w25fsd done: ... rnm=1 ... unl=1 ... rn=1` -- the
  census counted both stage marks.
- `kernel/logs/w25-unshare/...` :35152 `w25un nsp` + :38567
  `w25un dif` -- counted marks whose recorded fields ARE
  readlink(2) outputs (the /proc/self/ns magic-link inode
  numbers parsed per class).
- `kernel/logs/w25-openat2/...` :34496 `w25o2 set ... l1=0
  l2=0` -- a counted mark carrying the two symlink(2) rcs in
  its verdict.
- `kernel/logs/w25-inotify/...` :60634 `w25in mov` + :62381
  `w25in del` -- the rename/unlink event pair counted
  (corroborating: the event, not the syscall, is the measured
  object).
- Non-precedents checked and excluded: `w25lk unl` (:59154)
  is fcntl F_UNLCK and `w25kc lnk`/`unl` are
  KEYCTL_LINK/KEYCTL_UNLINK -- neither is a vfs name-inode
  op.

Genuinely first in this lane: link(2) as the measured door
(zero `SYS_link` constants + zero `_link(` call sites + zero
`lnk` marks at P1), the hardlink shared-inode identity proof
(stat(b).st_ino == stat(a).st_ino + nlink on both names), and
the inode-graph semantics chain (inode-keep through rename,
nlink decay, follow-vs-nofollow distinguish). The lane's
substance and all its wire evidence stand; the "none of the
five name-inode ops was ever the measured object" headline
and prior-art paragraph do not.

FIXED state: the TRACK-U row + the lane doc + the init.c
prologue + the impl-pin prologue name the w25-fsync-dir
precedent honestly (e.g. "rename/unlink rode w25-fsync-dir's
counted `w25fsd rnm`/`unl` marks; link(2) and the
shared-inode identity are the true firsts"). Pin:
`defect_M_w25vl_rev1_name_inode_ops_not_first`.

### F-W25VL-REV-2 (nn): "both old names answer -ENOENT -- b via open, s via readlink (en=2)" -- fabricated second probe

The doc's rnm leg (:97-100) records: "both old names answer
-ENOENT -- b via open, s via readlink (en=2)". The TRACK-U
`| w25-vfs-links |` row carries the same shape: "both old
names -ENOENT en=2".

Re-derived: exactly ONE name is renamed -- the persona calls
`w25vl_rename(W25VL_B, W25VL_C)` (init.c :586) on the
hardlink b; s (the symlink) still exists and still resolves
to a's target, so a readlink(s) probe would return the
target bytes, never -ENOENT. The only post-rename probe is
`w25_open(W25VL_B, ...)` (:594) -> -ENOENT; the mark's `en=2`
field (:61097) is that single probe's errno magnitude -- it
cannot evidence two probes. No readlink-on-s call site
exists anywhere in the persona (the single `w25vl_readlink(`
site is the rlk stage :532).

FIXED state: the doc + TRACK-U name the single b-name open
probe. Pin: `defect_n_w25vl_rev2_rnm_enoent_fabricated`.

### F-W25VL-REV-3 (nn): the doc's sym/rlk literals are falsified -- wrong target + link paths

The doc (:89-93) records `symlink("w25vl-a.txt",
"/mnt/w25vl-s")` and `readlink("/mnt/w25vl-s", ...)` -- a
relative 11-byte target and an extension-less link name.

Re-derived: the persona calls `w25vl_symlink(W25VL_A,
W25VL_S)` (init.c :514) with W25VL_A = "/mnt/w25vl-a.txt" and
W25VL_S = "/mnt/w25vl-s.txt" (:81-84) -- the absolute
16-byte target and the .txt link name. The wire's own `rlk
n=16` (:58233) proves it: a relative "w25vl-a.txt" target is
11 bytes.

FIXED state: the doc names the real paths. Pin:
`defect_n_w25vl_rev3_sym_rlk_literals_falsified`.

### F-W25VL-REV-4 (nn): disk.img geometry falsified three ways (F-W25FS-REV-2 class, second instance)

The doc (:27-33) records "disk.img (1 MiB, 2048 sectors)",
"partition at LBA 128, length 1920 sectors", and "sectors
128..2047".

Re-derived (own-parse of the packed cpio member, evidence
pack-rerun.txt): the disk.img member is 1,114,112 B = 2,176
sectors -- the "1 MiB" is the inner fs.img; the MBR type-0x83
entry reads LBA=128, length=2048 sectors (not 1920); the fs
spans sectors 128..2175 (not 128..2047). The kernel's own
wire `pz=2048` (:51142) and the w22 census `sectors=2176`
(:11245/:119652) agree with the MBR, not the doc.

FIXED state: the doc names the true geometry (2,176-sector
member, LBA128 len 2048, fs 128..2175). Pin:
`defect_n_w25vl_rev4_disk_geometry_falsified`.

### F-W25VL-REV-5 (nn): the TRACK-U pin column + re-aim cell carry stale lane-tip literals

TRACK-U `| w25-vfs-links |` pin column records "stage_span
re-aim (4075/187/170 PT_LOAD + sha f743e005)" and the re-aim
cell records "`init/src/loader.rs` `limit: 4074 -> 4075`" --
both are the lane tip `b51618dcd`'s own measure before the
w25-futex + rev-w25-fsync-dir landings it unioned.

Re-derived: the merged-tip measure is 171 PT_LOAD pages
(144+16+11) = demand 188, armed `limit: 4076`, sha256
`35c2233c..84400e9` -- all verified byte-exact by this
review's ELF rebuild. The same row's own evidence cell
already carries the true merged-tip figures ("171 PT_LOAD
(144+16+11) + 16 stack + DDENV = demand 188, band
3888..4076 ... sha256 `35c2233ce2..84400e9` -> `limit: 4075
-> 4076`") -- the row is internally inconsistent.

FIXED state: the pin column + re-aim cell record the
merged-tip measure (4076/188/171 + `35c2233c..` + "4075 ->
4076"). Pin: `defect_n_w25vl_rev5_tracku_pin_cell_stale`.

### F-W25VL-REV-6 (nn): merge supersession cascade misses (F-W25FS-REV-5 class)

The union re-armed `init/src/loader.rs` `limit: 4075 ->
4076` (demand 187 -> 188) and grafted a new TRACK-U END row.
On the merged tree the healed literal pins are red again:

(a) ~22 foreign pin files still bind `"limit: 4075"` as the
    ARMED cell needle (r_rev_w25_{cap_prctl, fadvise,
    fsync_dir, itimer, keyctl, madvise, mount_api, mremap,
    netlink_route, ppoll, process_vm, scm_rights, syncfs,
    userfaultfd, xattr}, r_corr_w25_{fadvise, fsync_dir,
    itimer}, r_w25_{fadvise, fsync_dir, futex, madvise,
    scm_rights, syncfs}) -- the F-W25FS-REV-5 class of
    cascade misses (the integrator's heal re-derives the
    literals at the next union).
(b) `r_rev_w10_guest_tick`'s census asserts `rows == 991`;
    the merge grafted this lane's END row making the live
    count 992 (this review's own row makes 993).

FIXED state: the integrator heal has re-derived the literals
-- every foreign pin binding the ARMED cell binds
`limit: 4076`, and the w10 asserted census equals the live
TRACK-U `|` row count. Pin:
`defect_n_w25vl_rev6_merge_cascade_misses`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile inside
  the r01a-host suite (head leg below).
- FEATURED union ELF rebuild (verbatim RUSTFLAGS,
  `--features w22-virtio-console`): merged tip `35c2233c..`
  = 171 PT_LOAD pages, demand 188 -- byte-exact the grafted
  clause, grounding the armed-cell verification and F-5.
  Evidence: stage-span-measure.txt.
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR): base
  (detached `eadddc2b6` worktree, the merge's integration
  parent) vs head (this lane's tree) -- verbatim tails and
  the comm in the rev sidecar; defect_* pins EXPECTED-RED by
  design.
- `bash tools/check-abi-freeze.sh`: verbatim tail in
  abi-freeze.txt -- final `PASS: frozen surface identical`.
- `rustfmt --edition 2021` on r_rev_w25_vfs_links.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-vfs-links/`:
- `evidence-slices.log` -- the mark chain + hush marks +
  singleton counts + zero fail.
- `source-audit.log` -- merge identity/scope, census
  machinery, persona door sites, the F-1 precedents verbatim
  (w25-fsync-dir counted rnm/unl marks + census + ledger at
  P1), the falsified literal surfaces.
- `sidecar-literals.txt` -- all falsified literals vs their
  re-derived ground truth.
- `host-probe.txt` -- the link/symlink/readlink/rename/
  unlink/stat-lstat/refusal/getdents64 door probe on the
  real host kernel.
- `pack-rerun.txt` -- the verbatim pack re-run reproducing
  all three recorded shas byte-exact + the own-parse of the
  packed disk.img geometry.
- `stage-span-measure.txt` -- the merged-tip FEATURED rebuild
  with per-LOAD page spans.
- `abi-freeze.txt` -- check-abi-freeze verbatim tail.
- `base-failed.txt` / `head-failed.txt` / `suite-comm.txt` /
  `suite-failed-diff.txt` / `suite-healed-diff.txt` --
  this review's own paired suite records (base
  `eadddc2b6` vs this lane's head).

## Corrective addendum (corr-w25-vfs-links)

Lane `corr/w25-vfs-links` (branched off
`origin/wave1/integration` tip `1bc1edf82e` -- the tip
carrying this review's own merge `40e7101e4` plus the
integrator heal, so no fuse was needed) closes the five
lane-side findings; F-6 was integrator-healed at this
review's merge and is verified green at base. The frozen
`defect_*_w25vl_rev*` pins assert the healed states; the
five lane-side ones hold at this lane's head. Closures
keyed to the FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25VL-REV-1 | CLOSED | all four surfaces asserting the falsified novelty claim now name the measured-object precedents: the TRACK-U row, lane doc, init.c prologue, and impl-pin prologue record that w25-fsync-dir's counted `w25fsd rnm`/`unl` marks already bound rename(2)/unlink(2)'s own rcs plus dirent readbacks (census rnm=1/unl=1, ledger rn=1), that readlink(2) outputs are w25-unshare's measured `w25un nsp`/`dif` fields, and that symlink(2) rcs are w25-openat2's measured `w25o2 set` l1=/l2= fields; the lane's true firsts are rescoped to the link(2) door itself and the hardlink shared-inode identity proof |
| F-W25VL-REV-2 | CLOSED | the lane doc's rnm leg, the impl sidecar gloss, and the TRACK-U row now record the single post-rename probe: the renamed b-name answers -ENOENT on open (`en=2` is that one probe's errno magnitude); the s-name was never renamed and still resolves to a's target -- no readlink(s) probe exists in the persona (`w25_open(W25VL_B, ...)` is the only post-rename probe; `w25vl_readlink(` has exactly one call site, the rlk stage) |
| F-W25VL-REV-3 | CLOSED | the lane doc + impl sidecar name the persona's real absolute paths -- `symlink("/mnt/w25vl-a.txt", "/mnt/w25vl-s.txt")` and `readlink("/mnt/w25vl-s.txt", ...)`; the wire's own `w25vl rlk n=16` proves the 16-byte absolute target (a relative "w25vl-a.txt" target would be 11 bytes) |
| F-W25VL-REV-4 | CLOSED | the lane doc names the true packed geometry (own-parse in `kernel/logs/rev-w25-vfs-links/pack-rerun.txt`): the `disk.img` member is 1,114,112 B = 2,176 sectors (the 1 MiB figure is the inner fs.img member), the MBR type-0x83 partition sits at LBA 128 with length 2048 sectors (the kernel's own wire `pz=2048` agrees), and the ext2 filesystem spans sectors 128..2175 -- all three falsified literals ("1 MiB, 2048 sectors" / "length 1920 sectors" / "sectors 128..2047") are gone |
| F-W25VL-REV-5 | CLOSED | the TRACK-U row's pin column now records the merged-tip measure (4076/188/171 PT_LOAD + ELF sha `35c2233c..`) and its re-aim cell records `init/src/loader.rs` `limit: 4075 -> 4076`; the stale lane-tip literals (4075/187/170 + `f743e005` + `limit: 4074 -> 4075`) are gone from the row |
| F-W25VL-REV-6 | CLOSED | integrator-healed at this review's merge `40e7101e4`: every pin binding the armed cell `limit: 4075` now also binds `limit: 4076`, and `r_rev_w10_guest_tick`'s census asserts 997 == the live TRACK-U `|` row count; verified green at base, no lane edit owed. Note: this lane's own +1 END row re-arms the live census to 998 at head -- the same END-row cascade class this finding recorded; the integrator re-heals at this lane's merge |

Defect pins:
`defect_M_w25vl_rev1_name_inode_ops_not_first`,
`defect_n_w25vl_rev2_rnm_enoent_fabricated`,
`defect_n_w25vl_rev3_sym_rlk_literals_falsified`,
`defect_n_w25vl_rev4_disk_geometry_falsified`,
`defect_n_w25vl_rev5_tracku_pin_cell_stale`,
`defect_n_w25vl_rev6_merge_cascade_misses` in
`kernel/tests/r01a-host/src/r_rev_w25_vfs_links.rs` -- the
first five flip green lane-side (paired base-vs-head suite
comm, verbatim under `kernel/logs/corr-w25-vfs-links/`);
the sixth is green at base (integrator heal) and re-arms
head-only on this lane's +1 END row -- the same
integrator-owned cascade class, not a lane defect.
