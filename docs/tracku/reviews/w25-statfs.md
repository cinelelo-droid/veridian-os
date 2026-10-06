# REVIEW w25-statfs (hostile review lane)

Scope: the merged `w25-statfs` lane (statfs(2)/fstatfs(2)
filesystem-geometry query path e2e in the guest: the identity
probes "/" initramfs-rootfs TMPFS + /proc + /sys + /dev,
the statfs-vs-fstatfs field-equivalences (dirfd, O_PATH,
mounted dirfd, regular file fd vs its own path), the
size=4m mount readback f_blocks=1024, the tmpfs->ramfs
mount cutover pre=01021994 post=858458f6 blk=0, the
live-write f_bfree -2 delta, the pipe end's PIPEFS
fstatfs, the -ENOENT/-EBADF/-EFAULT refusals, teardown +
the sf/ff/dr/mt ledger; census `w25st`). Merge point:
`24a2a57e35` on `wave1/integration` (parents `1bc1edf82`
integration / `704a7c14d` lane tip; the lane authored
`a167af3b2` on `eadddc2b6` and unioned `6a6351769`).
Review tree: `24a2a57e35` itself. Review-only: no
`vmm_smoke`, `kernel/src`, `init/src`, `tools`, or
impl-pin edits were made by this lane.

VERDICT: **REVISE -- 0C/0M/0m/3nn**

Three nits, all record-surface prose drift -- nothing in
the measured contract is falsified. The pack script's
header comment describes the cutover with backwards magics
and a wrong blk/size ("pre=858458f6 post=01021994 blk=512
under size=2m") where the wire and the persona both say
pre=01021994 post=858458f6 blk=0 (the size=4m option rides
the .t tmpfs, not the .sw ramfs cutover); the lane doc's
mark-discipline paragraph claims "on failure the stage
mark is skipped" where the persona emits the mark
unconditionally with ok=0 BEFORE firing `w25st fail
<stage>` and parking (emit-then-fail -- and the first
carrier pass's own `w25st fail roo` is preceded by the
`w25st roo ... ok=0` mark the census did count); the impl
pin's cnt comment states flatly "15 namespace ops" while
the same block's assert requires dr=13 (the lane's own
TRACK-U row already disclosed the 15->13 correction).
Every load-bearing claim re-derived clean: merge identity
+ exact 43-file window (12 lane files + 31 integrator
heals), zero kernel/src/shared/libveridian/pm bytes, all
twenty sidecar needle offsets byte-exact plus done and
teardown, every mark field decode verbatim (including the
cnt ledger recomputed from source call sites -- sf=14
ff=7 dr=13 mt=4), emit-after-check line by line, the
census machinery (24 decls / 20 unguarded arms x2 sites /
4 dec_field parses x2 / done print strictly after
w25fu's), pack re-run byte-exact on both recorded shas,
the host-kernel probe reproduced field-for-field on this
box's 6.8.0-1061-aws under `sudo unshare -Urmpf
--mount-proc`, both stage_span clause figures byte-exact
(lane-head sha 46c50715 = 171 pages + merged-tip sha
088a0fa9 = 172 pages, armed 4077 = 3888 + 189 exact
cover), the novelty headline honest (statfs rides only
w25-mount-api's `w25ma rw` witness; fstatfs nr 138 has
zero call sites), and the F-W25VL-REV-6 merge-cascade
class does NOT recur -- the integrator healed all ~30
foreign `"limit:"` pins + the w10 census to 4077/998.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `24a2a57e35` gives parents `1bc1edf82` + `704a7c14d`;
   subject `merge: w25-statfs -- statfs(2)/fstatfs(2)
   fs-geometry query e2e`. The lane's own content is one
   commit `a167af3b2` authored on `eadddc2b6` (matching the
   TRACK-U row's "branched off tip eadddc2b6"), then the
   union merge `704a7c14d` absorbed integration tip
   `6a6351769`. The merge-side window `1bc1edf82..
   24a2a57e35` touches exactly 43 files: the twelve lane
   surfaces (.gitignore, TRACK-U, lane doc, loader.rs
   armed-cell clause, sidecar, carrier .log+.cmd.txt,
   lib.rs, impl pin file, pack script, persona .c, door
   .h, linux_leg.rs) plus 31 integrator heal files (foreign
   pin files re-anchored for the 4076->4077 / 997->998
   cascade). Zero `kernel/src`/`shared/`/`libveridian/`/
   `pm/` bytes in the window.
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   103,699 lines, sha256
   `6c0a252b492a22f4ef5581d1fc8190e010e56f1e70f9f3c3d9dea4aa01aa4142`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is
   the last line (:103699); `marker_misses=0`,
   `exit_status=0`, `iter1_terminal_marker=observed`;
   carrier host record is this box's own kernel class
   (`6.8.0-1061-aws`, nested-VMX-Intel, `-accel kvm -cpu
   host -m 768M -smp 1`).
3. **All twenty sidecar needle offsets byte-exact.** The
   `w25sz` hush preamble (:30331 printk-mute rc=1, :31247
   echo-off n/a, :32018 mounts=0 -- a separate prefix,
   uncounted) then the twenty counted marks in wire order
   -- :33076 `ini pid=1 ppid=0` -> :34574 `roo` -> :35742
   `prc` -> :36910 `syf` -> :38078 `dev` -> :39179 `fdr` ->
   :40457 `opf` -> :41757 `mkd` -> :43501 `mnt` -> :44603
   `fmn` -> :45790 `gwr` -> :47178 `ffi` -> :48808 `cut` ->
   :49976 `pip` -> :50880 `eno` -> :51783 `ebf` -> :52943
   `eft` -> :53803 `cls` -> :55059 `cnt` -> :58208 `all`
   -> `w25st done:` :103689 -> teardown :103699. Every mark
   a singleton on the wire; zero `w25st fail` occurrences.
4. **Every field decode verbatim.** ini pid=1 ppid=0; roo
   rc=0 typ=01021994 bs=4096 nl=255; prc typ=00009fa0; syf
   typ=62656572; dev typ=01021994; fdr fd=3 rc=0 eq=1; opf
   fd=3 rc=0 typ=01021994; mkd rc=0 rc2=0 pre=01021994;
   mnt mrc=0 typ=01021994 blk=1024 bs=4096 nl=255; fmn fd=3
   rc=0 eq=1; gwr fd=4 w=8192 dfb=2; ffi fd=4 rc=0
   typ=01021994 eq=1; cut mrc=0 pre=01021994 post=858458f6
   blk=0; pip rc=0 typ=50495045; eno rc=-2; ebf rc=-9; eft
   sfr=-14 ffr=-14; cls u=7; cnt sf=14 ff=7 dr=13 mt=4;
   all-ones aggregate; `w25st done:` carries all twenty
   stage counts + the four-field ledger verbatim.
5. **Emit-after-check, line by line.** Every counted mark
   flushes AFTER its `v_*` verdict is computed (e.g.
   init.c:187 flush -> :189 `if (!v_ini) fail`); the emit
   appends `ok=<v>` so a failed stage prints `ok=0` as
   itself (this is what F-2's doc prose gets wrong -- the
   mark is NOT skipped on failure). `fail()` emits `w25st
   fail <stage>` and parks; the fail token sits between
   the prefix and the stage name so a fail line can never
   alias a counted `w25st <stage> ` mark. Persona never
   forks (pid 1, single COM1 writer).
6. **Census machinery.** `w25st_dec_field` :11284
   (space-prefixed fields -- " sf="/" ff="/" dr="/" mt="
   cannot alias stage fields); 24 `let mut w25st_` decls
   :14283.. (20 stage counters + sf/ff/dr/mt); 20
   unguarded `contains("w25st <stage> ")` arms at BOTH the
   THR-line drain (:19643..:19705) AND the tail-flush
   pending-line mirror (:26092..:26154); the four ledger
   dec_field parses at both sites (:19699..:19702 +
   :26148..:26151); `w25st done:` print :29365 strictly
   after `w25fu done:` :29240 in source order.
7. **Persona door ledger.** Call sites == the cnt mark's
   ledger, recomputed from source: 14 statfs calls (roo +
   prc + syf + dev + fdr-ref + mkd-pre + mnt + fmn-ref +
   gwr pre/post + ffi-ref + cut + eno + eft); 7 fstatfs
   calls (fdr + opf + fmn + ffi + pip + ebf + eft); 13
   namespace ops (open/close pairs fdr opf ebf + mkdir x2 +
   fmn open + gwr open + unlink + rmdir x2 -- cls's
   ffd/tfd closes ride u_ok, not the dr ledger); 4
   mount/umount2 calls (mnt + cut + cls x2). `all` parks
   unconditionally after printing the aggregate.
8. **uapi constants.** The door header binds the real
   x86_64 numbers: mkdir=83 rmdir=84 unlink=87 statfs=137
   fstatfs=138 umount2=166; O_DIRECTORY 00200000 / O_PATH
   010000000 / O_CREAT 0100 / O_TRUNC 01000; TMPFS_MAGIC
   01021994 / PIPEFS_MAGIC 50495045 / RAMFS_MAGIC 858458f6
   / PROC 00009fa0 / SYSFS 62656572; ENOENT 2 / EBADF 9 /
   EFAULT 14; the uapi-exact 120-byte `struct
   w25st_statfs` (`int f_fsid[2]` @56 + `long f_spare[4]`
   tail @88..119).
9. **Pack script.** The verbatim re-run on this tree
   reproduces BOTH recorded shas byte-exact: init ELF
   `56edc8c44fd8d836db362f17c2458340917ae298a7685f62f2279c9c914c9374`
   and initramfs.cpio
   `4db262eafcc52ccf4e83a6174d8af034b8e1d6aa767c982484944c6eac126b8b`
   (evidence: pack-rerun.txt). The deterministic newc
   writer emits the /sys mountpoint entry the second pass
   needed.
10. **Host-kernel probe** (this box, real Linux
    6.8.0-1061-aws, `sudo -n unshare -Urmpf --mount-proc`
    -- the `-r` root-map is required; `-Umpf` alone maps
    nobody and every mount leg EPERMs): tmpfs `size=4m`
    reads f_blocks=1024 at bs=4096 nl=255; an 8192-byte
    write drops f_bfree exactly 2 pages; fstatfs on a pipe
    end returns PIPEFS_MAGIC rc 0; fstatfs on an O_PATH fd
    returns rc 0; statfs==fstatfs field-equal on the same
    superblock (fsid included); statfs(nonexistent)
    -ENOENT; fstatfs(closed) -EBADF; both doors on a bad
    pointer -EFAULT; ramfs cutover reports post=858458f6
    blk=0 -- every leg field-for-field the guest's wire
    (evidence: host-probe.txt).
11. **stage_span.** The armed cell on the merged tree is
    `base: 3888` / `limit: 4077` (the integrator clause
    records the 4076 -> 4077 re-arm). This review rebuilt
    the FEATURED union ELF twice with the recorded
    RUSTFLAGS + `--features w22-virtio-console` (evidence:
    stage-span-measure.txt): at lane head `a167af3b2`
    sha256 `46c50715bc8c696be9e114fcfdba1c042b6e527bde6e6e7cf2b76f13c08f0b92`
    BYTE-EXACT the lane clause's "lane-tip" record (171
    PT_LOAD pages 144+16+11, demand 188, band 3888..4076);
    at merged tip `24a2a57e35` sha256
    `088a0fa90488fbcfd1c42e7ec35a5c8d7bd2ebe6d66f58fc2d8b2d0b09e38c91`
    BYTE-EXACT the integrator clause (172 PT_LOAD pages
    145+16+11, demand 189; 3888 + 189 = 4077 exact cover).
    The union merge `704a7c14d` already carries the
    grown-census vmm_smoke tree -- its vmm_smoke is
    byte-identical to the merge's, so its ELF is also
    088a0fa9/172. The F-W25FA-REV-1 critical class does
    NOT recur: both recorded shas reproduce.
12. **Novelty.** At merge P1 `1bc1edf82` the only statfs
    call site anywhere is w25-mount-api's `w25ma_statfs`
    (nr 137) used once as the `w25ma rw` mount-probe
    witness, plus a comment mention in w25-acct-init.c;
    fstatfs nr 138 has zero call sites. The geometry
    QUERY, the two doors' equivalence, the O_PATH answer,
    the size= readback, the live-write delta, the cutover
    witness, and the refusal taxonomy are all true firsts
    -- the doc + TRACK-U novelty headline is honest
    (discloses the w25ma witness explicitly instead of
    hiding it).
13. **Foreign census disclosed honestly.** The sidecar's
    w25-family sweep names exactly the non-zero lines in
    window: `w25rtc` device counters (:103632) and `w25mf`
    u64::MAX sentinels (:103636), plus the ambient w18
    census (:103690) -- verified against the carrier.
14. **Suite records.** `base-failed.txt` 871 records at
    merge P1 `1bc1edf82` (11719 passed / 871 failed / 23
    ignored); the head leg + comm are in the rev sidecar;
    the lane's own pin module `r_w25_statfs` is green at
    head and this review's re-derivation pins are green
    with the three defect_* pins expected-red by design.
15. **Bookkeeping.** TRACK-U `| w25-statfs |` END row at
    :1412; lib.rs MODS insert sorted (`r_w25_statfs`
    between r_w25_splice/r_w25_syncfs at :12518) + ROWS
    insert sorted (`| w25-statfs |` between
    w25-signalfd/w25-syncfs at :13621) + END decl with the
    lane comment block at :26598; `.gitignore` +2
    negations at :1810-1811; all authored files US-ASCII.
    The TRACK-U row's re-aim cell records the lane union's
    own graft (`limit 4075 -> 4076` + 171 + 46c50715) as
    historical record -- the same shape the healed
    vfs-links row keeps; the integrator's 4076 -> 4077
    re-arm lives in the loader mega-line clause.
16. **Merge-cascade completeness.** At merged tip zero
    foreign pin files bind a stale `"limit: 4076"`
    executable needle; 30 files already assert
    `"limit: 4077"`; `r_rev_w10_guest_tick` asserts the
    live `|` row count 998 == TRACK-U's live 998; the
    mremap (:19128/:25597, tails :19195/:25664) and ppoll
    (:19270/:25735, tails :19335/:25800) THR-site re-anchors
    point at the right lines. The F-W25VL-REV-6 miss class
    does not recur -- the integrator's own heal ran.

## Findings

### F-W25ST-REV-1 (nn): pack script header comment falsified -- backwards cutover magics + wrong blk/size

`tools/linux-guest/pack-w25-statfs-initramfs.sh:14-15`
describes the cutover leg as "(the same path pre=858458f6
post=01021994 blk=512 under size=2m)".

Re-derived: the wire's `w25st cut` mark (:48808) and the
persona both say pre=01021994 post=858458f6 blk=0 -- the
comment inverts the magics (858458f6 is RAMFS, the POST
mount; 01021994 is TMPFS, the pre state), invents blk=512
(ramfs reports zero blocks), and invents size=2m (the
size= option is `4m` and it rides the OTHER mount, the
.t tmpfs at `mnt`; the .sw ramfs cutover mount takes no
size option at all -- init.c's `w25st_mount_ramfs` call
passes no data). This is the F-W25FS-REV-2/F-W25VL-REV-4
class: stale template prose in a comment that never got
re-derived.

FIXED state: the pack script's comment names the wire
truth (pre=01021994 post=858458f6 blk=0; size=4m belongs
to the .t mount). Pin:
`defect_n_w25st_rev1_pack_comment_falsified`.

### F-W25ST-REV-2 (nn): the doc claims "on failure the stage mark is skipped" -- falsified (emit-then-fail)

`docs/tracku/W25_STATFS.md:107-109` records: "emitted
AFTER each stage's own rc check -- on failure the stage
mark is skipped, a `w25st fail <stage>` abort line emits,
and the persona parks".

Re-derived: the persona emits the mark unconditionally --
`w25_ln_flush(&ln)` precedes `if (!v_*) fail(&ln, ...)`
for every stage (e.g. init.c:187->:189). On failure the
stage mark prints with ok=0, THEN `w25st fail <stage>`
emits and parks; the census arm counts the failed mark
(the alias-impossibility is real but it protects the FAIL
line from being counted AS a stage mark, not the other
way). The sidecar's own honest phrasing -- "verified live
on the first carrier pass when `w25st fail roo` did not
increment roo" -- is only consistent because it describes
the fail line, not the mark: that first pass DID emit
`w25st roo ... ok=0` and the census DID count it. The
doc's "skipped" inverts the mechanism.

FIXED state: the doc records the true emission order
(mark emits ok=<v> always; the fail line is additional).
Pin: `defect_n_w25st_rev2_doc_fail_skip_falsified`.

### F-W25ST-REV-3 (nn): impl pin cnt comment carries the stale predicted ledger "15 namespace ops"

`kernel/tests/r01a-host/src/r_w25_statfs.rs:553-556`
comments: "7 fstatfs calls (...), 15 namespace ops, 4
mount/umount2 calls" -- flat text, no "predicted"
qualifier -- while the asserts two lines below require
dr=13.

Re-derived: the true ledger is 13 namespace ops (the
lane's own TRACK-U row discloses the correction: "the cnt
ledger proved `dr=13` over the predicted 15 -- cls's
ffd/tfd closes ride u_ok, not the dr ledger"). The comment
carries the pre-wire prediction as truth; the wire and
the assert both say 13.

FIXED state: the comment names 13 (optionally keeping the
predicted-15 provenance explicitly as prediction). Pin:
`defect_n_w25st_rev3_pin_comment_stale_15`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile
  inside the r01a-host suite (head leg below).
- FEATURED union ELF rebuild x2 (verbatim RUSTFLAGS,
  `--features w22-virtio-console`): lane head `a167af3b2`
  -> `46c50715..` = 171 pages (144+16+11) demand 188;
  merged tip `24a2a57e35` -> `088a0fa9..` = 172 pages
  (145+16+11) demand 189 -- both byte-exact their clause
  records, grounding the armed-cell verification.
  Evidence: stage-span-measure.txt.
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR):
  base (detached `1bc1edf82` worktree, the merge's
  integration parent) vs head (this lane's tree) --
  verbatim tails and the comm in the rev sidecar;
  defect_* pins EXPECTED-RED by design.
- `bash tools/check-abi-freeze.sh`: verbatim tail in
  abi-freeze.txt -- final `PASS: frozen surface identical`.
- `rustfmt --edition 2021` on r_rev_w25_statfs.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-statfs/`:
- `evidence-slices.log` -- carrier identity + the mark
  chain singleton counts + hush marks + zero fail + the
  done/teardown lines.
- `source-audit.log` -- merge identity/scope + census
  machinery line anchors.
- `sidecar-literals.txt` -- sidecar needle offsets vs
  live carrier line numbers.
- `pack-rerun.txt` -- both recorded pack shas reproduced.
- `stage-span-measure.txt` -- both FEATURED ELF rebuilds
  with LOAD tables + demand math.
- `host-probe.txt` -- the 16 host-kernel legs
  field-for-field the guest wire (6.8.0-1061-aws under
  `sudo -n unshare -Urmpf --mount-proc`).
- `w25st-marks.txt` -- the grep -n mark ledger.
- `abi-freeze.txt` -- the abi gate tail.
- `base-suite.log` + `base-failed.txt` + `head-suite.log`
  + `head-failed.txt` + `suite-comm.txt` -- the paired
  r01a-host run at merge P1 `1bc1edf82` vs this review
  tree.

## Corrective addendum (corr-w25-statfs)

Lane `corr/w25-statfs` (branched off
`origin/wave1/integration` tip `eca5e3054` -- the tip
carrying this review's own merge `6f4871481` plus the
integrator heal, so no fuse was needed) closes all three
findings; every finding was record-surface prose drift --
nothing in the measured contract was falsified. The frozen
`defect_n_w25st_rev*` pins assert the healed states and all
three hold at this lane's head. Closures keyed to the
FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25ST-REV-1 | CLOSED | `tools/linux-guest/pack-w25-statfs-initramfs.sh`'s header comment now names the wire truth verbatim -- `cut mrc=0 pre=01021994 post=858458f6 blk=0`, a same-path remount tmpfs -> ramfs on /w25st.sw, with the `size=4m` option on the /w25st.t tmpfs mount where the persona passes it (`w25st_mount_ramfs` takes no data at all); the backwards magics and the invented `blk=512`/`size=2m` literals are gone |
| F-W25ST-REV-2 | CLOSED | `docs/tracku/W25_STATFS.md`'s mark-discipline paragraph now records the true emission order -- the stage mark emits unconditionally carrying ok=<v> (on failure it prints ok=0), then a `w25st fail <stage>` abort line emits and the persona parks; the emit-then-fail structure is re-derived host-side at all 18 `fail(&ln, ...)` sites in `w25-statfs-init.c`, and the counted `w25st roo ... ok=0` mark of the first carrier pass stands as the wire proof the doc already quoted |
| F-W25ST-REV-3 | CLOSED | `kernel/tests/r01a-host/src/r_w25_statfs.rs`'s cnt comment now names the proved ledger `13 namespace ops` (recomputed from the persona's call sites and matching the wire's `cnt sf=14 ff=7 dr=13 mt=4`) and marks the predicted 15 as the pre-wire prediction it was -- cls's ffd/tfd closes ride u_ok, not the dr ledger |

Defect pins:
`defect_n_w25st_rev1_pack_comment_falsified`,
`defect_n_w25st_rev2_doc_fail_skip_falsified`,
`defect_n_w25st_rev3_pin_comment_stale_15` in
`kernel/tests/r01a-host/src/r_rev_w25_statfs.rs` -- all
three flip green lane-side (paired base-vs-head suite
comm, verbatim under `kernel/logs/corr-w25-statfs/`).
