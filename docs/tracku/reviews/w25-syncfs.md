# REVIEW w25-syncfs (hostile review lane)

Scope: the merged `w25-syncfs` chain (the first syncfs(2) /
sync_file_range(2) e2e leg: an initramfs rootfs scratch write +
fd-scoped whole-fs flush + byte-exact readback; a mounted ext4
partition on an authored `disk.img` with a 27-byte needle write,
SYNC_FILE_RANGE WRITE+WAIT_BEFORE+WAIT_AFTER flush, syncfs on the
mounted fd, partition-stream readback through the live
virtio_blk backing, umount teardown; the -EBADF/-EINVAL refusal
doors; census `w25fs` with the `bsk=`/`bref=` backing-scan
leads). Merge point: `df29843dd` on `wave1/integration`
(parents `a0a995cbd` integration / `9d858e44c` lane tip; the
lane authored the single commit `9d858e44c` on `901c0cade`).
Review tree: `f32819248` (the reviewed merge plus its
integrator heals; the heals touched only r01a-host pin files --
the reviewed surfaces are byte-identical to the merge itself).
Review-only: no `vmm_smoke`, `kernel/src`, `init/src`, `tools`,
or impl-pin edits were made by this lane.

VERDICT: **REVISE -- 0C/0M/0m/5nn**

Five nits, no mechanism defects. Every
load-bearing claim re-derived clean: merge identity + exact
17-file scope, all seventeen sidecar needle offsets byte-exact,
every mark field decode verbatim, emit-after-check line by
line, the census machinery (20 decls / 17 arms x2 sites /
dec_field x3 x2 / done-print order / backing-scan helpers), the
persona door ledger (4 syncfs / 3 sync_file_range / 2 flush
confirmations == the cnt self-check), the pack script mode +
byte-exact cpio reproduction, the union ELF three-way rebuild
(merged tip demand 186 == armed 4074 - 3888 exactly), the
host-kernel probe on this box (every door semantic
real-kernel-true), the guest kernel choice (carrier banner
`Linux version 7.1.13` Buildroot 2026.08; the in-tree Alpine
6.6.14-0-virt payload is unrelated), and novelty (zero `w25fs`
at the merge base). The nits: the sidecar's ambient-census
block pairs three census rows with fabricated line offsets
(F-1); the lane doc's `disk.img` geometry literals are
falsified three ways against the image's own MBR (F-2); the
grafted lane clause labels the lane-tip ELF sha "merged-tip"
(F-3 -- same facet as F-W25FA-REV-1's label, held nn because
the armed band is honestly healed); and the foreign-census
sweep's "all-zero" claim falsified by w25gr/w25rtc/w25mf on the
same run (F-4, the standing F-W25SR-REV-3 class).

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `df29843ddbd7e0e12e493e3126a384b080435f37` gives parents
   `a0a995cbd` + `9d858e44c`; subject `merge: w25-syncfs --
   syncfs(2)/sync_file_range(2) e2e ...` declaring the
   chronological union, the grafted syncfs clause, the
   FEATURED merged-tip re-measure 169 PT_LOAD = demand 186 ->
   armed 4074, and the superseded-literal heal. The
   lane-authored window `901c0cade..9d858e44c` is the single
   commit `9d858e44c` and touches zero
   kernel/src/shared/libveridian bytes; the merge-side window
   `a0a995cbd..df29843dd` adds exactly the seventeen sanctioned
   files -- the identical set the lane authored (.gitignore,
   TRACK-U, lane doc, loader.rs clause graft, sidecar, carrier
   .log+.cmd.txt, comm-head-only/healed + suite base/head
   snapshots, lib.rs, impl pin file, pack script, persona .c,
   door .h, linux_leg.rs). The merge resolution's only non-lane
   bytes are the armed `limit: 4073 -> 4074` + the appended
   integrator clause inside the same mega-line.
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   117,720 lines, sha256
   `10488a1af3ce16bfe2996bb111bce7cd8347a67cac8423a37a6b80d25aae6dcf`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is the
   last line (:117720); `marker_misses=0`, `exit_status=0`,
   `iter1_terminal_marker=observed`. Zero panic / BUG: / Oops /
   WARNING / "Call Trace" / "unhandled fault" / "not syncing"
   lines anywhere in the run. Carrier host record is this
   box's own kernel (`6.8.0-1061-aws`); the guest's own boot
   banner reads `Linux version 7.1.13 (buildroot@buildroot)`
   (Buildroot 2026.08 gcc 15.3.0).
3. **All seventeen sidecar needle offsets byte-exact.** The
   `w25fy` hush preamble (:45792 echo-off under the disclosed
   `ver1idian` byte-mangle, :46781 mounts=0 -- printk-mute
   never landed, as disclosed) then the seventeen counted
   `w25fs` marks in wire order: ini :48180 -> wrt :49504 ->
   syf :50665 -> rbk :52130 -> srw :53485 -> ebd :54667 ->
   eiv :55872 -> sf2 :57033 -> mnt :59984 -> bwr :61347 ->
   srb :62482 -> bsf :63653 -> brd :65407 -> umn :66989 ->
   cls :68128 -> cnt :69571 -> all :73193 -> census
   `w25fs done:` :117712. Every mark is a singleton; zero
   `w25fs fail ` occurrences.
4. **Field decodes.** ini pid=1 ppid=0 (the static /init is
   pid 1); wrt fd=3 rc=64 (the 64-byte `W25FS-DIRTY-` write on
   the initramfs rootfs); syf rc=0 (fd-scoped whole-fs flush
   accepted); rbk rc=64 n=64 eq=1 (pread64 byte-exact
   readback); srw wr=64 rc=0 (sync_file_range WRITE); ebd
   rc=-9 (bad-fd syncfs -> EBADF); eiv rc=-22 (flag 0x8 ->
   EINVAL); sf2 rc=0 (same-fd repeat); mnt rc=0 dev=vda1
   fstype=ext4 rw=1 hit=1 tr=0 pd=253:1 ps=128 pz=2048 (the
   /proc/mounts + sysfs parse -- pz is the kernel's own
   partition-size read); bwr fd=4 rc=27 (the 27-byte
   `W25FS-BDEV-f5d2a8c1e6b94037` needle); srb rc=0
   (WRITE|WAIT_BEFORE|WAIT_AFTER = 7); bsf rc=0 (syncfs on the
   mounted-fd); brd rc=0 sec=44 eq=1 (partition-stream
   readback -- the needle at backing sector 172 = partition
   128 + data block 44); umn rc=0 cbf=1 post=2 (close+umount,
   post-open ENOENT=2); cls u=2; cnt sf=4 sr=3 fl=2; the
   all-ones aggregate; census `sf=4 sr=3 fl=2 img=1 gen=0
   bsk=172 bref=0`.
5. **Emit-after-check, line by line.** Every `w25fs <stage>`
   emit block is preceded by its `v_*` verdict computation in
   init.c; every failure path parks through `fail()` (the only
   `w25fs fail ` producer -- emits the stage name then HALTs,
   can never alias a counted prefix); `w25fy` marks emit under
   the uncounted prefix so hush can never bend a counted
   census (the byte-mangled `ver1idian` echo-off at :45792 is
   exactly the failure mode it exists for).
6. **Census machinery** (`vmm_smoke/src/linux_leg.rs`):
   `w25fs_dec_field` :11230; 20 counter decls :14125-14146 (17
   stage + sf/sr/fl ledgers); 17 unguarded `contains("w25fs
   <stage> ")` arms at the THR-line drain :19299-19350 AND a
   byte-identical set in the tail-flush pending-line mirror
   :25567-25618; sf/sr/fl dec_field parses at both sites
   (space-prefixed needles cannot alias stage fields); `w25fs
   done:` print :28644 strictly after `w25pp done:` :28447;
   the `bsk=`/`bref=` backing-scan leads :28622-28642 gate on
   `w11_present && w22_img_len != 0` (bsk scans the live
   virtio_blk backing at `W11_DISK_VA`, bref counts needle
   occurrences in the staged pristine member -- 0 this run,
   proving the needle arrived via the guest fs write path).
7. **Persona door inventory.** 4 `w25fs_syncfs(` call sites
   (syf, ebd, sf2, bsf) each `n_sf++`; 3
   `w25fs_sync_file_range(` sites (srw, eiv, srb) each
   `n_sr++`; 2 flush confirmations (rbk eq + brd eq)
   each `n_fl++`; the cnt mark self-checks `n_sf == 4 && n_sr
   == 3 && n_fl == 2` before emitting. The uart.h ABI binds
   the real x86_64 constants (pread64=17, pwrite64=18,
   fsync=74, mount=165, umount2=166, sync_file_range=277,
   syncfs=306; SFR WRITE/WAIT_BEFORE/WAIT_AFTER = 1/2/4;
   EBADF=9 EINVAL=22; needle `W25FS-BDEV-f5d2a8c1e6b94037`
   quoted verbatim on both sides).
8. **stage_span armed cell + clauses, as committed.** Armed
   cell `base: 3888, limit: 4074`; the grafted lane clause
   verbatim present (167 PT_LOAD (140+16+11) = demand 184,
   band 3888..4072, limit 4069->4072, sha `e3124bdd..`) PLUS
   the integrator clause (169 PT_LOAD (142+16+11) = demand
   186, band 3888..4074, armed 4073->4074, sha `dc9e2373..`).
   All three ELFs rebuilt byte-exact on this session: lane tip
   `9d858e44c` -> sha `e3124bdd..` (the clause's "merged-tip"
   sha is BYTE-EXACT THE LANE TIP -- F-3); merged tip
   `df29843dd` -> sha `dc9e2373..` = demand 186 = armed 4074
   exactly; merge base `a0a995cbd` -> sha `6a19e8f4..` = 168
   pages = demand 185 (its own armed 4073 covered). The band
   is sound at the merged tip. Evidence:
   `stage-span-measure.txt`.
9. **Pack + persona.** `pack-w25-syncfs-initramfs.sh` git
   index mode 100755; verbatim re-run on this tree reproduces
   the recorded cpio sha `ee8c236a..` byte-exact; init ELF
   `ecbee2e7..` (EXEC x86-64, entry `0x402186` as recorded,
   mode 0755, 15,480 B); fs.img `cf7a7f28..` (deterministic
   ext2 rev1.0, pinned uuid `..f6`, volume "W25FS"). The
   packed `disk.img` member measures 1,114,112 B = 2,176
   sectors with MBR 0x55AA, tag `VERIDIAN-W25FS-IMG` at sector
   1, one type-0x83 partition LBA=128 length 2048 sectors --
   the kernel's own wire `pz=2048` agrees with the MBR (see
   F-2 for the doc's falsified literals). Evidence:
   `pack-rerun.txt`.
10. **Host-kernel probe.** On this box (Linux 6.8.0-1061-aws),
    raw syscalls reproduce every claimed door: syncfs(fd)=0,
    syncfs(0x7fff) -> -1 EBADF(9), sync_file_range(WRITE)=0,
    sync_file_range(flag 0x8) -> -1 EINVAL(22),
    sync_file_range(WRITE_AND_WAIT=7)=0; syscall numbers
    306/277/74/165/166/17/18 match the persona ABI verbatim.
    Evidence: `host-probe.txt`.
11. **Foreign census state.** The lane's claimed nonzeros are
    real: `w14 done:` :117619 (q_live=1 rsec=2058 wsec=12
    ok=53 irq=22), `w22 done:` :117627 (b2_in=40
    b2_rsec=2058), `w25 done:` :117628 (out=6 wsec=12 flush=7
    wb=4), `w14 blk done:` :117629 (en=1 vprog=2 dec=22
    msi=22) -- the syncfs/sfr flush's own media writes. The
    sweep's "all-zero" claim is falsified by w25gr :117698
    (`rqf=2 rqb=128 rqq=2` -- real getrandom queue fetches),
    w25rtc :117659 (ambient idx=32 drd=30 dwr=2 uip=6 bcd=19
    sts=5), w25mf :117663 (u64::MAX never-staged sentinels);
    w25fp/w25fm's `stq=250`/`stq=66` + `img=1` nonzeros are
    only partially disclosed (see F-1 for the offset
    fabrication, F-4 for the sweep).
12. **Novelty.** `git grep -l 'w25fs' a0a995cbd --
    vmm_smoke/ tools/ kernel/tests/` returns empty (zero
    `w25fs` tokens at the merge base; the distinct `w25fsd`
    prefix belongs to w25-fsync-dir); `syncfs`/`sync_file_range`
    at base appear only as unrelated stage names inside
    w24-fileio-persist -- first syncfs e2e holds.
13. **Bookkeeping.** TRACK-U row `| w25-syncfs |` at file END
    (:1398); lib.rs MODS insert `r_w25_syncfs` sorted
    (:12507), ROWS `| w25-syncfs |` sorted (:13600), END decl
    (:26192); sidecar `w25-syncfs.cmd.txt` present; .gitignore
    +2 negations; "8 tests" matches the committed pin file's
    8 `#[test]` fns; the committed comm-head-only.txt = 16
    (8 stage_span staleness + 8 bookkeeping per its own
    classification) and comm-healed.txt = 0 recompute
    byte-exact; suite base/head lists 883/899 lines consistent
    with the disclosed 2 pre-fix pin reds; all authored files
    ASCII-clean; `successor_admits` holds for both the decl
    and the ledger row.

## Findings

### F-W25FS-REV-1 (nn): the sidecar's ambient-census block records fabricated line offsets

`w25-syncfs.cmd.txt` :118-122 quotes the foreign census rows
as:

    :117619 w14 done:  q_live=1 rsec=2058 wsec=12 ok=53 irq=22
    :117620 w22 done:  img=1 sectors=2176 b2_in=40 b2_rsec=2058
    :117621 w25 done:  img=1 out=6 wsec=12 flush=7 wb=4
    :117622 w14 blk done: en=1 vprog=2 dec=22,0,0,0
                       msi=22,0,0,0,0,0

The committed carrier holds these rows seven lines later:
`w22 done:` is :117627, `w25 done:` is :117628, `w14 blk
done:` is :117629 (the claimed :117620/:117621/:117622 lines
carry w15's blk census, a w22 b2 staging row, and a w22 img
writeback row). The :117619 w14 offset is the only one right.
The census values quoted are verbatim -- only the offsets are
fabricated, so this is a record-honesty defect in an evidence
surface, not a mechanism claim (the nonzeros themselves are
real). FIXED state: the block pairs each census row with its
real offset. Pin: `defect_n_w25fs_rev1_census_offsets_fabricated`.

### F-W25FS-REV-2 (nn): the lane doc's image-geometry literals are falsified three ways

`docs/tracku/W25_SYNCFS.md` :35 records "`disk.img` (1 MiB,
2048 sectors)" and :40-43 describe "partition ... length 1920
sectors" + the filesystem spanning "sectors 128..2047". The
committed `disk.img` member measures 1,114,112 bytes = 2,176
sectors (the "1 MiB" is the inner fs.img member -- ext2
blocks=1024 x 1024 B); the MBR partition entry reads type
0x83, LBA=128, length 2048 sectors (the kernel's own wire
`pz=2048` agrees with the MBR, not the doc); and the fs spans
sectors 128..2175, not 128..2047. FIXED state: the doc names
the true geometry. Pin: `defect_n_w25fs_rev2_disk_geometry_falsified`.

### F-W25FS-REV-3 (nn): the grafted lane clause labels the lane-tip ELF sha "merged-tip"

`init/src/loader.rs` :2804's grafted w25-syncfs clause reads
"FEATURED union ELF re-measured on this merged tree ... 167
PT_LOAD pages (140+16+11) = demand 184, band 3888..4072 ...
merged-tip ELF sha256 e3124bdd3c3db828de8570222a3f6dfcc2c285071dba39293de9649ae8bf2202".

Re-derived three ways on this session: `e3124bdd..` is
byte-exact the union ELF built at the LANE TIP `9d858e44c`
(live rebuild reproduces it); the true merged tip `df29843dd`
rebuilds to `dc9e2373..` = 169 PT_LOAD pages (142+16+11) =
demand 186. Unlike F-W25FA-REV-1 the armed band is NOT wrong
here: the adjacent integrator clause records the merged-tip
measure honestly and arms `limit: 4074` = 3888+186 exactly.
Only the lane clause's provenance labels ("this merged tree",
"merged-tip") are falsified -- the sha is the lane tip's, the
measure correct for that tree. Held nn on the
F-W25FA-REV-1/F-W25UF-REV-1 label facet because the band
holds. FIXED state: the clause names its lane-tip provenance
or is superseded honestly. Pin:
`defect_n_w25fs_rev3_graft_mislabels_lane_tip`.

### F-W25FS-REV-4 (nn): "siblings' persona census rows stay all-zero post-check" -- falsified by w25gr, w25rtc, w25mf

`w25-syncfs.cmd.txt` :127-128: "The siblings' persona census
rows stay all-zero post-check (their personas are absent --
inert)." The same run's wire carries nonzero sibling rows:
`w25gr done:` :117698 (`rqf=2 rqb=128 rqq=2` -- the guest's
real early-boot entropy pulls counted by the getrandom queue),
`w25rtc done:` :117659 (device-ambient counters idx=32 drd=30
dwr=2 uip=6 bcd=19 sts=5), `w25mf done:` :117663 (u64::MAX
never-staged sentinels), and the foreign-feed rows w25fp
:117664 / w25fm :117665 carry `img=1` + `stq=250`/`stq=66`
nonzeros (the stq values are disclosed in the sidecar's
foreign-feeds block; the census-row nonzeros are not). Same
over-general claim class as F-W25SR-REV-3 / F-W25MAD-REV-2 /
F-W25FA-REV-2. FIXED state: the sweep names the ambient
exceptions. Pin: `defect_n_w25fs_rev4_foreign_sweep_ambient`.

### F-W25FS-REV-5 (nn): the merge's own supersession cascade left two foreign pins red on the merged tree

The integrator's post-merge heal `f32819248` re-derived the
w25pp arm-site literals and the 23 'limit: 4073' needles but
missed two pins the w25fs machinery displaced:

(a) `r_rev_w25_mremap::census_machinery_verbatim` still
asserts the pre-merge w25mr arm sites `(18878usize, ...)` /
`25094` (tails `18945`/`25161`); the merge's own w25fs
helpers (`w25fs_dec_field` :11230, twenty decls
:14125-14146) pushed the real sites to `:18966`/`:25243`
(tails `:19033`/`:25310`) -- re-derived on the committed
tree. The lane's own committed
`suite-head-failed.txt` records the pin red at its own tip
(:532) and `comm-head-only.txt` classifies it (:10), but no
heal landed -- the pin is red on the merged tree today.

(b) `r_rev_w10_guest_tick::rev_bookkeeping_end_and_census`
still asserts TRACK-U `|` rows `== 984`; the impl row added
at the merge's END makes 985 on the merged tree (this
review's own END row makes 986). Same cascade class --
red-on-merge, unhealed.

FIXED state: both pins assert merged-tree truth. Pin:
`defect_n_w25fs_rev5_merge_cascade_misses`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile inside
  the r01a-host suite (head leg below).
- FEATURED union ELF rebuild x3 (verbatim RUSTFLAGS,
  `--features w22-virtio-console`): merged tip `dc9e2373..` /
  lane tip `e3124bdd..` / merge base `6a19e8f4..` -- the
  three-body proof behind F-3. Evidence:
  `stage-span-measure.txt`.
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR): base
  (detached `a0a995cbd` worktree, the merge's integration
  parent) 11540/886 vs head (this lane's tree) 11566/890.
  The five `defect_*` pins are EXPECTED-RED at head; the
  two other head-only reds are F-5's own surfaces
  (r_rev_w10_guest_tick's row census -- broken by the
  merge's END row; r_rev_w25_mremap's arm-site literals --
  displaced by the merge's w25fs helpers). The healed set
  (3) is the reviewed merge's own committed heals. See
  suite-comm.txt + suite-failed-diff.txt + suite-healed-diff.txt.
- `bash tools/check-abi-freeze.sh`: verbatim tail in
  abi-freeze.txt.
- `rustfmt --edition 2021` on r_rev_w25_syncfs.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-syncfs/`: evidence-slices.log (verbatim
mark slices + census + foreign state + the falsified offset
window), source-audit.log (persona door sites + census
machinery line numbers + emit-after-check ordering), pack-rerun.txt
(verbatim pack output + measured shas + the disk.img ground
truth), host-probe.txt (the real-kernel door probe),
stage-span-measure.txt (the three-way union ELF rebuild),
sidecar-literals.txt (the falsified literals vs ground truth),
base-failed.txt / base-suite.log / head-failed.txt /
head-suite.log / suite-comm.txt / suite-failed-diff.txt /
suite-healed-diff.txt (the paired suite legs), abi-freeze.txt
(the freeze tail).

## Corrective addendum (corr-w25-syncfs)

Lane `corr/w25-syncfs` (branched off
`origin/wave1/integration` tip `b7ff9f4ed` -- the tip
carrying this review's own merge, so no fuse was needed)
closes the four lane-side findings; F-5 was
integrator-healed at this review's merge and is verified
green at base. The frozen `defect_*_w25fs_rev*` pins
assert the healed states; the four lane-side ones hold at
this lane's head. Closures keyed to the FIXED clauses
verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25FS-REV-1 | CLOSED | the sidecar's ambient-census block pairs each foreign `done:` row with its real carrier offset -- w22 :117627, w25 :117628, w14 blk :117629 -- re-derived against the committed carrier (the recorded pairings were seven lines early and named the w15 blk / w22 b2 staging / w22 img wb rows); the quoted census values were verbatim all along |
| F-W25FS-REV-2 | CLOSED | the lane doc names the true geometry: `disk.img` = 1,114,112 B = 2,176 sectors (the 1 MiB figure is the inner fs.img member, ext2 blocks=1024 x 1024 B), the MBR type-0x83 partition is LBA 128 length 2048 sectors (the kernel's own wire `pz=2048` agrees), the ext2 fs spans sectors 128..2175 -- re-derived live by re-running the pack and decoding the packed member's MBR |
| F-W25FS-REV-3 | CLOSED | the grafted clause's falsified provenance labels are corrected in place: `e3124bdd..` is relabeled the lane-tip `9d858e44c` measure it always was (sha retained verbatim), the contiguous falsified `merged-tip ELF sha256 e3124bdd..` literal is broken, and a `Re-aim (corr-w25-syncfs, F-W25FS-REV-3 heal)` clause records the closure at the mega-line END -- the integrator clause's merged-tip `df29843dd` measure (`dc9e2373..` = 169 PT_LOAD (142+16+11) = demand 186) already stood honest and the armed band covers it, so no re-arm was owed |
| F-W25FS-REV-4 | CLOSED | the sweep scopes its zero-claim to the mark-driven persona counters and names the ambient exceptions verbatim in-window: w25gr :117698 (`rqf=2 rqb=128 rqq=2`), w25rtc :117659 (`idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5`), w25mf :117663 (u64::MAX never-staged sentinels), plus the w25fp/w25fm `img=1`/`stq=250`/`stq=66` staged-stream nonzeros |
| F-W25FS-REV-5 | CLOSED | integrator-healed at this review's merge `b7ff9f4ed`: `r_rev_w25_mremap`'s arm-site literals re-derived to the post-union sites and `r_rev_w10_guest_tick`'s TRACK-U census re-counted 984 -> 990; verified green at base, no lane edit owed. Note: this lane's own +1 END row re-arms the row census to 991 at head -- the same END-row cascade class this finding recorded; the integrator re-heals at this lane's merge |

Defect pins:
`defect_n_w25fs_rev1_census_offsets_fabricated`,
`defect_n_w25fs_rev2_disk_geometry_falsified`,
`defect_n_w25fs_rev3_graft_mislabels_lane_tip`,
`defect_n_w25fs_rev4_foreign_sweep_ambient`,
`defect_n_w25fs_rev5_merge_cascade_misses` in
`kernel/tests/r01a-host/src/r_rev_w25_syncfs.rs` -- the
first four flip green lane-side (paired base-vs-head
suite comm, verbatim under `kernel/logs/corr-w25-syncfs/`);
the fifth is green at base (integrator heal) and re-arms
head-only on this lane's +1 END row -- the same
integrator-owned cascade class, not a lane defect.
