# REVIEW -- w25-mount-api (rev-w25-mount-api)

Hostile independent review of the merged `feat/w25-mount-api`
lane: merge `b5f338c20` ("Merge remote-tracking branch
'origin/feat/w25-mount-api' into wave1/integration"), parents
`d588a472d` (the integration side) and `c16e73f60` (the lane
tip; the lane back-merged integration at `d68593b40` and
re-derived stage_span on its own merged-tip tree). Reviewed
tree: `review/w25-mount-api` cut at `b5f338c20` itself -- the
wave1/integration tip. Every claim below was re-derived from
committed bytes and the carrier log -- none of the lane's
recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/5nn.**

## Re-derived TRUE (the lane's substantive claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-mount-api/
  carrier-release.host-smp1-m768.log` is 113,095 lines, sha256
  `539e373b4c3f2615ed68bfa1b7c6a7cb7b045ec28df4a979b55436ff69c461d0`
  (byte-identical to `.cmd.txt` `iter1_log_sha256`), tail
  :113095 = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`, `smp=1`/`memory_mib=768`,
  the verbatim qemu command line (`-accel kvm -cpu host -m
  768M -smp 1`). Zero real panic/BUG:/Oops/`vec=0xd` lines
  (the three `BUG` substring hits are `[TIMER DEBUG]` at
  :207/:209/:211).
- **All fifteen census marks byte-exact at their own line
  numbers, in wire order, singleton.** `w25ma ini pid=1
  ppid=0 clk=0` :46535 -> `dir t=0 c=0 s=0 tg=2 ok=1` :48053
  -> `fso fd=3 ok=1` :49214 -> `fsb rc=-19 ok=1` :50419 ->
  `cfg rc=0 ok=1` :51579 -> `cre rc=0 ok=1` :52740 -> `seq
  c2=-16 s2=-16 ok=1` :54161 -> `fsm fd=4 ok=1` :55322 ->
  `mov rc=0 ok=1` :56452 -> `rw wr=2 typ=01021994 blk=1024
  sz=2 n=2 ok=1` :58490 -> `otr rc=5 fb=-1 fd=5 ok=1` :59955
  -> `cln rc=0 st=0 ino=6 sz=10984 ok=1` :61712 -> `um2 u1=0
  u2=0 neg=-2 cl=0 ok=1` :63341 -> `cnt mounts=2 umounts=2
  files=1 ok=1` :65141 -> `all ini=1 ... cnt=1 ok=1` :68547
  -> census `w25ma done: ini=1 ... all=1 mounts=2 umounts=2
  files=1` :113088. Every `w25ma <stage> ` needle is a
  singleton; zero `w25ma fail` marks; the `w25ma bnd `
  refusal mark never fired (bnd=0).
- **Field-exact decodes.** `ini`: pid 1 / ppid 0, `clk=0` is
  the clock_gettime syscall's return code (0 = success) --
  recorded, never asserted (see F-4 for the sidecar's
  wrong gloss). `dir`: t/c/s are the three mkdir rcs,
  `tg=2` the seeded tag.txt write. `fso fd=3` = the
  fs_context fd. `fsb rc=-19` = fsopen("w25ma-nosuch")
  refused -ENODEV verbatim. `cfg`/`cre` rc 0 = SET_STRING
  size=4m lands, then CMD_CREATE builds the superblock.
  `seq c2=-16 s2=-16`: the wrong-stage pair both answered
  -EBUSY on this wire (the persona's bound tolerates
  -EBUSY/-EINVAL each -- the kernel's own sequence
  enforcement, honestly recorded). `fsm fd=4` = the
  detached-mount fd minted while fsfd=3 stays open. `mov
  rc=0` = move_mount(F_EMPTY_PATH) attach. `rw`: probe.txt
  write 2 bytes + statfs `typ=01021994` (TMPFS_MAGIC) +
  `blk=1024` = the size=4m config verbatim (4 MiB in 4 KiB
  blocks -- a number only a configured tmpfs can report) +
  stat sz=2 + read n=2 byte-exact. `otr rc=5 fb=-1 fd=5` =
  open_tree("/", CLOEXEC|CLONE) minted fd 5 directly; the
  /w25ma-src fallback armed but unfired. `cln`: clone attach
  rc 0 + the witness stat through the clone reads
  /w25ma-cln/init rc 0 ino=6 sz=10984 -- the persona's own
  binary verbatim (the recorded init ELF is 10,984 B).
  `um2`: u1=0 u2=0 umounts clean, `neg=-2` = post-umount
  stat -ENOENT (the negative leg a fake attach cannot
  produce), `cl=0` = the three minted-fd closes summed rc 0.
  `cnt`: mounts=2 (tmpfs attach + clone attach), umounts=2,
  files=1 (probe.txt on the mounted tmpfs; tag.txt lives on
  the cpio rootfs and is correctly not counted).
- **Census machinery intact at the merged tip.** Sixteen
  `let mut w25ma_<s> = 0u64;` decls (:13478-13493, after the
  w25kc block) + three ledger decls (:13497-13499), sixteen
  `contains("w25ma <s> ") {` trailing-space UNGUARDED arms at
  BOTH the THR-line site (:17907-17962) and the tail-flush
  mirror (:23445-23500), ledger parses
  `w25ma_mounts/umounts/files +=` fed by the ungated
  `w25nl_dec_field` reading the `w25ma cnt ` mark at both
  sites, and the `w25ma done:` print at :25873 strictly
  after `w25nl done:` (:25743), `w25pv done:` (:25788), and
  `w25kc done:` (:25825) -- chronological lane order in
  source.
- **stage_span prov chain verified at every hop.** The armed
  spec is a single `base: 3888, limit: 4061` row at :2804
  with the chronological `/* Re-aim ... */` chain on the
  same line. This review rebuilt the merged-tip ELF with the
  verbatim RUSTFLAGS recipe (`-Tagent.ld --entry=_start -z
  max-page-size=4096 -C relocation-model=static -C
  code-model=small -static --no-dynamic-linker`,
  `--features w22-virtio-console`) and reproduced sha256
  `559838ced9ebd116e75b9a71e7e37a773baa4fd3396362f1eacca53e614f755c`
  BYTE-EXACT -- the union clause's "156 PT_LOAD pages
  (130+15+11) = demand 173, band 3888..4061; limit 4060 ->
  4061" is literal truth. The lane clause's own numbers
  (154/171/4059, sha `7a879fdbac9b..`, "on this tree") are
  the lane-tip measure and are also correct as recorded in
  loader.rs -- it is the TRACK-U row that mislabels them
  (F-1).
- **Merge scope clean.** `git diff --name-only b5f338c20^1
  b5f338c20` = the declared thirteen files (.gitignore,
  TRACK-U, lane doc, `init/src/loader.rs` prov line, sidecar,
  carrier log + .cmd.txt, lib.rs + `r_w25_mount_api.rs`,
  pack script + two persona sources,
  `vmm_smoke/src/linux_leg.rs`) -- zero
  kernel/src/shared/libveridian/pm bytes; init touched only
  at the loader prov comment.
- **Persona rebuild byte-exact.** Rebuilt this session via
  `pack-w25-mount-api-initramfs.sh`: `init` ELF 10,984
  bytes sha256
  `eac1fb5dd7737a7339e7cb7a1e4f48224ad7d92b961a8fe521ecc3ed1d3ccd88`,
  `initramfs.cpio` 12,288 bytes sha256
  `c9d16dc71c56875277ea044a2736489c1fbf4fdaf0ea6f6c86d15c18f8282264`
  -- both byte-exact vs the sidecar's recorded shas (all
  cpio mtime/uid/gid fields zeroed). The cln witness's
  `sz=10984` is the same artifact.
- **Emit-after-check + bound discipline hold.** Every
  `w25ma <stage>` emit follows its own per-stage `ok_`
  compute in source order (byte offsets audited); `all`'s
  ok is the real &&-conjunction; the seven `bnd_and_park`
  call sites (-ENOSYS/-EPERM only -- fsopen/fsconfig x2/
  fsmount/move_mount/open_tree/move_mount-clone) never
  fired on the wire; the three minted fds close BEFORE the
  umount2 pair (the -EBUSY order the sidecar describes is
  the code's real order, not prose).
- **Novelty claim true.** Zero `w25ma`/`fsconfig`/`fsmount`/
  `move_mount`/`open_tree` hits anywhere under tools/,
  vmm_smoke/, kernel/src/, init/, shared/, libveridian/ on
  the parent tree `d588a472d`; `fsopen`'s only parent hits
  are `CC fs/fsopen.o` lines inside kernel build logs -- the
  kernel-side implementation this lane is the first to
  exercise end-to-end.
- **Early-wire hush class honestly disclosed.** The
  uncounted `w25mb` prefix carries it: printk-mute garbled
  worst at :42953 (`?veridian-ldd guest:e w25mcb
  prhintk-omute  rc=1w` verbatim), echo-off at :44125 with
  the `ver1idian` mangle, mounts clean at :45114 -- all
  before `ini` :46535.
- **Foreign staged feed inert.** `w24 hvc0in staged n=34`
  :9577 is delivered-and-unconsumed -- the persona opens
  /dev/ttyS0 only for the echo-off TCSETS and never reads
  the console.
- **`w25pv`/`w25kc` wire absence is the disclosed
  stale-carrier class, not a defect.** The carrier binary
  was built before the lane back-merged integration at
  `d68593b40` (which unioned the pv+kc census arms in), so
  the wire carries no pv/kc bytes while the merged source
  prints them; the loader's own prov chain records exactly
  that provenance.

## Findings

### F-W25MA-REV-1 (nn): the TRACK-U impl row labels the lane-tip stage_span measure as merged-tip

The `| w25-mount-api |` row (:1354) records "stage_span:
FEATURED union ELF re-measure on this merged tip
(128+15+11=154 PT_LOAD, demand 171, band 3888..4059; limit
4057 -> 4059)" and its Re-aim column repeats "FEATURED
re-measure on this merged tip, ELF sha 7a879fdb". Those are
the LANE-tip numbers: the loader prov chain's own
`Re-aim (w25-mount-api)` clause records "154 PT_LOAD pages
(128+15+11) = demand 171, band 3888..4059 ... sha256
7a879fdb..." for "this tree" (the lane tree), and the
`Re-aim (union w25-mount-api, FEATURED re-measure on this
merged tree)` clause right after it records the merged-tip
truth: "156 PT_LOAD pages (130+15+11) = demand 173, band
3888..4061; limit 4060 -> 4061; merged-tip ELF sha256
559838ced9...". This review rebuilt the merged-tip ELF
byte-exact (sha 559838ce reproduced) -- the union clause is
true; the row quotes the wrong measure under "on this merged
tip" wording. A record-surface falsity, same class as
F-W25NL-REV-3's tracker count.

FIXED state: the `| w25-mount-api |` row records the
merged-tip measure (156 PT_LOAD (130+15+11), demand 173,
band 3888..4061, sha `559838ce..`). Pin:
`r_rev_w25_mount_api::tests::defect_n_w25ma_rev1_tracku_stagespan_measure`
(expected-red until corr).

### F-W25MA-REV-2 (nn): `MOVE_MOUNT__MASK` declared 0x177 under a falsified "re-checked" claim

`tools/linux-guest/src/w25-mount-api-uart.h` declares
`W25MA_MOVE_MOUNT__MASK 0x00000177` under a header comment
claiming the flag words were "re-checked against
linux/mount.h / include/uapi"; the sidecar (:143) repeats
the record: "Mount uapi re-checked vs linux/mount.h: ...
MOVE_MOUNT__MASK=0x177". The real uapi value is
`0x00000377`: linux 6.8 added `MOVE_MOUNT_SET_GROUP` =
0x00000100 and `MOVE_MOUNT_BENEATH` = 0x00000200 to the
mask (host 6.8 headers carry 0x377; upstream master still
does; the staged kernel is 7.1.13). 0x177 was the pre-6.8
value. The constant is declared for provenance only -- zero
call sites use it, so no wire byte is wrong -- but the
"re-checked" provenance claim attached to it is falsified:
whoever re-checked did not. A record-surface falsity on the
uapi table.

FIXED state: `W25MA_MOVE_MOUNT__MASK` reads `0x00000377`.
Pin:
`r_rev_w25_mount_api::tests::defect_n_w25ma_rev2_move_mount_mask_stale`
(expected-red until corr).

### F-W25MA-REV-3 (nn): `w25ma_statfs.f_fsid` is declared 16 bytes vs the uapi's 8

The same header declares `struct w25ma_statfs` as the
"x86_64 `struct statfs`" layout -- but its `f_fsid` member
is `long long f_fsid[2]` (16 bytes) where uapi
`__kernel_fsid_t` is `struct { int val[2]; }` = 8 bytes.
Every later field therefore sits 8 bytes high: f_namelen
declared @72 vs real @64, f_frsize @80 vs @72, f_flags @88
vs @80, f_spare @96 vs @88, sizeof 128 vs the real 120. All
three fields the persona actually reads (f_type @0, f_bsize
@8, f_blocks @16) precede f_fsid, so every recorded wire
byte is right and the oversized buffer is harmless at
runtime -- but the declared layout is wrong and any future
read of f_namelen/f_frsize/f_flags/f_spare through this
struct lands shifted garbage.

FIXED state: the fsid member is declared 8 bytes (e.g.
`int f_fsid[2]`), making the declared offsets match uapi.
Pin:
`r_rev_w25_mount_api::tests::defect_n_w25ma_rev3_statfs_fsid_wide`
(expected-red until corr).

### F-W25MA-REV-4 (nn): the sidecar glosses `clk=0` as a clock epoch

`kernel/logs/solo-integration/w25-mount-api.cmd.txt` (:56-59)
glosses the ini mark: "clock_gettime(CLOCK_MONOTONIC) reads
0 ms at wire time (clk=0 -- guest monotonic clock epoch;
recorded, never asserted)". The field prints `crc` -- the
clock_gettime syscall's RETURN CODE bound at init.c :154
(`w25ma_clock_mono(&t0)`) and emitted at :160-161; the lane's
own code comment at :152 calls it "a CLOCK_MONOTONIC read
rc". clk=0 records that the syscall SUCCEEDED, not that the
clock read 0 ms and not any "epoch" -- a field-gloss falsity
of the F-W25NL-REV-1 class.

FIXED state: the ini gloss names `clk` the syscall's return
code. Pin:
`r_rev_w25_mount_api::tests::defect_n_w25ma_rev4_sidecar_clk_gloss`
(expected-red until corr).

### F-W25MA-REV-5 (nn): the init.c fallback comment calls the seeded dir "empty"

`tools/linux-guest/src/w25-mount-api-init.c` :369-370
comments the open_tree fallback: "a userns bound) falls back
to cloning the empty /w25ma-src dir". /w25ma-src is not
empty -- the dir stage creates it at :174 AND seeds
/w25ma-src/tag.txt at :175-178 (wire-verified: `dir t=0 c=0
s=0 tg=2`), and the lane's own :170-172 comment explains the
seeding is load-bearing: "seeded with tag.txt so a cloned
/w25ma-src still carries a stat-able witness inode". The
"empty" wording contradicts the code two hundred lines up
and the lane's own dir-stage comment -- had the fallback
fired, the witness stat at :416 would have needed exactly
the seeded tag.txt.

FIXED state: the fallback comment drops "empty" (the
fallback clones the SEEDED dir). Pin:
`r_rev_w25_mount_api::tests::defect_n_w25ma_rev5_src_comment_empty`
(expected-red until corr).

## Verdict

REVISE -- 0C/0M/0m/5nn. The evidence claims are complete and
true: all fifteen marks byte-exact at their own line numbers
in wire order with every field decode honest (the -ENODEV
bound, the -EBUSY wrong-stage pair, the mounted-tmpfs
TMPFS_MAGIC + f_blocks=1024 + write/stat/read proof, the
open_tree clone + witness-inode chain, and the
close-before-umount + post-umount -ENOENT negative leg are
all the kernel's real verdicts), the census machinery intact
at both arm sites with the ledger parse and the
chronological done print, the merge scope clean, the persona
byte-reproducible, the novelty claim true, and the
merged-tip stage_span clause verified by rebuilding the ELF
byte-exact. The five findings are all record-surface
falsities (a TRACK-U measure mislabel, a stale uapi constant
under a falsified re-check claim, a wrong-width struct
member, a sidecar field gloss, and a stale persona comment)
-- none touching evidence, so the corr lane is a record fix,
not an evidence fix.

## Own-lane record

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs`
  -- 18 tests (13 green incl. own bookkeeping, + 5
  expected-red defect pins).
- TRACK-U `| w25-mount-api-rev |` END row; lib.rs x3
  (sorted MODS insert between `r_rev_w25_mmap_fault` and
  `r_rev_w25_mount_fs`, pair-adjacent ROWS insert after
  `| w25-mount-api |`, END decl append); `.gitignore` +2
  `!kernel/logs/rev-w25-mount-api/**/*.{log,txt}`.
- Sidecar `kernel/logs/solo-integration/rev-w25-mount-api.cmd.txt`;
  evidence `kernel/logs/rev-w25-mount-api/{evidence-slices.log,
  source-audit.log,suite-comm.txt,suite-base.log,suite-head.log,
  base-failed.txt,head-failed.txt,suite-failed-diff.txt}`.
- Paired suite: base = detached `b5f338c20` (the merge under
  review / wave1-integration tip), head = this lane's tip;
  head-only reds = the five defect pins + the ambient
  committed-delta expected-red family; zero base-only.
- Zero kernel/src/shared/libveridian/vmm_smoke/init/tools
  bytes authored by this review. US-ASCII throughout.

## Corrective addendum (corr-w25-mount-api)

Corrective lane `corr/w25-mount-api` closing the five
findings, branched off `origin/wave1/integration` tip
`04632c341` (this review's own merge `0a408d618` already
sits on it). All five record falsities are fixed on this
lane's surfaces; every committed wire byte and the
runtime evidence stand. Zero edits to the findings
above.

| id | status | closure |
| --- | --- | --- |
| F-W25MA-REV-1 (nn) | CLOSED | The TRACK-U `w25-mount-api` impl row's stage_span and Re-aim clauses now record the merged-tip measure verbatim (156 PT_LOAD pages 130+15+11, demand 173, band 3888..4061, limit 4060 -> 4061, ELF sha 559838ce); the lane-tip numbers (154/171/..4059/sha 7a879fdb) ride an explicit "lane-tip verbatim" label disclosing the prior mislabel. |
| F-W25MA-REV-2 (nn) | CLOSED | `W25MA_MOVE_MOUNT__MASK` declares `0x00000377` in w25-mount-api-uart.h and the sidecar literal reads `MOVE_MOUNT__MASK=0x377`, each carrying a re-verification note (linux 6.8 joined MOVE_MOUNT_SET_GROUP 0x100 + MOVE_MOUNT_BENEATH 0x200 into the mask; verified on the box's 6.8 uapi headers -- the same oracle this review audited -- and the staged 7.1.13 kernel). |
| F-W25MA-REV-3 (nn) | CLOSED | `w25ma_statfs.f_fsid` is now `int f_fsid[2]` (8 B -- the uapi `__kernel_fsid_t`); the struct's declared offsets are f_fsid @56, f_namelen @64, f_frsize @72, f_flags @80, f_spare @88, sizeof 120, probe-verified by gcc static_asserts on the persona header and cross-checked against the libc `struct statfs` layout the uapi defines. |
| F-W25MA-REV-4 (nn) | CLOSED | The sidecar's ini gloss now reads `clk=0` as the clock_gettime(CLOCK_MONOTONIC) syscall's return code (0 = success), bound at init.c :154 and emitted at :160-161; the clock-reading/epoch phrasing is gone. |
| F-W25MA-REV-5 (nn) | CLOSED | The init.c :369-371 comment now says the open_tree fallback clones the SEEDED /w25ma-src dir -- its tag.txt rides the clone as the witness inode (dir stage tg=2 wire-verified); no "empty" wording remains. |

Defect pins: `defect_n_w25ma_rev1_tracku_stagespan_measure`,
`defect_n_w25ma_rev2_move_mount_mask_stale`,
`defect_n_w25ma_rev3_statfs_fsid_wide`,
`defect_n_w25ma_rev4_sidecar_clk_gloss`,
`defect_n_w25ma_rev5_src_comment_empty` (all flipped
green by this lane's fixes) in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_mount_api.rs`.
The corr module
`kernel/tests/r01a-host/src/r_corr_w25_mount_api.rs`
re-derives the healed states host-side.
