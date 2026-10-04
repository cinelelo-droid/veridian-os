# REVIEW: w25-fileio-persist -- hostile independent re-derivation

Lane `rev-w25-fileio-persist` (branch `rev/w25-fileio-persist`,
cut from `origin/wave1/integration` tip `0145bbc33` -- this
review's worktree HEAD before lane deliverables; the merge under
review IS the tip).
Subject: `w25-fileio-persist` merged on `wave1/integration` at
`0145bbc33` (merge parents `d2bac3491`/`272e6923a`; lane doc
`docs/tracku/W25_FILEIO_PERSIST.md`, 140 lines; impl pin
`kernel/tests/r01a-host/src/r_w25_fileio_persist.rs`, 302 lines,
6 tests; sidecar
`kernel/logs/solo-integration/w25-fileio-persist.cmd.txt`).

Evidence under `kernel/logs/w25-fileio-persist/`:
`carrier-release.host-smp1-m768.log` (1,144,990 lines, sha256
`b33df9acc4c166d9d326452fae34aeef3d598d8942e023ffaf8625357d8bff12`
-- re-hashed verbatim at the committed sha), its `.cmd.txt`
(18 lines), `denied-stage135.log` (226 lines, 13,392 B),
`denied-stage136.log` (229 lines, 13,555 B),
`bksec172-probe-dropped-variants.log` (75,815,193 B),
`marker-hvc0-bound.log` (22,771,552 B),
`carrier-debug-{stockcpio,probes-dropped,packed-v2}.log` +
cmd sidecars.

Merge first-parent diff `0145bbc33^1..0145bbc33`: `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, the lane doc, the impl sidecar,
the carrier + seven companion logs + cmd sidecars,
`init/src/loader.rs` (stage_span `limit: 4027 -> 4024` +
provenance block), `kernel/tests/r01a-host/src/lib.rs` (+30),
`r_audit_merge24.rs`/`r_audit_merge32.rs` (integrator heals),
the impl pin, `tools/linux-guest/pack-w25-fileio-initramfs.sh`
(+183), `vmm_smoke/src/linux_leg.rs` (+312) -- zero
`kernel/src`/`shared`/`libveridian` bytes, matching the
declared [DECISAO]-grade STOP.

Basis: independent re-derivation from the committed log bytes
(`grep -n`/`sed -n`/`awk`/`sha256sum` on the carriers verbatim),
the merged `vmm_smoke/src/linux_leg.rs`,
`init/src/loader.rs` + `init/src/loader/claim_span.rs`,
`tools/linux-guest/pack-w25-fileio-initramfs.sh`, the merge diff
itself, and THREE from-scratch `cargo build -p vmm_smoke
--target x86_64-unknown-none --release` + `readelf -lW`
re-measures of the union ELF (merge tip `0145bbc33`, base
`d2bac3491`, lane solo `272e6923a`), each built BOTH with and
without `--features w22-virtio-console` -- never the lane doc's
own narration. Every line quoted below was extracted from the
committed artifacts; every census figure was re-counted; every
ELF page count was re-measured on the real build products.

## VERDICT: REVISE -- 1 critical / 0 major / 0 minor / 6 notes

The carrier is genuine and the mechanism is real. Every
mechanism claim re-derives verbatim: the marker write rode the
guest's VFS -> ext2 -> bio -> virtio_blk REQ_OUT path (the w11
svc window shows type=1 writes landing on ext2 metadata AND the
payload sector, plus the type=4 flush of `sync`), `bksec=172`
names the sector whose writeback dump contains the needle bytes
verbatim, `bkref=0` is sound, the reset-door chain orders
write < reset < match exactly as claimed, feed pacing and the
w21 door gate are as documented, stq=598 re-counts to the byte,
the probe-drop dead-park claim reproduces verbatim
(exits=6693), and every companion-log sha256 + byte size in the
sidecar matches the committed files.

One finding breaks the merge itself: the stage_span union
re-aim measured the WRONG build artifact and under-provisioned
the band by 4 slots (F-W25FP-REV-1). As committed, every
`VMM_SMOKE_FEATURES=w22-virtio-console` carrier run on the tip
-- the lane's own recorded invocation, and the only build whose
hvc0 door exists -- hits `[loader] staging demand 140 exceeds
declared span 3888..4024; denied` and `vmm_smoke.elf` never
spawns. The canonical carrier was produced on the lane-solo tip
(featured demand 135 vs its declared 136, one page of headroom);
it cannot be reproduced on the merged tree.

## What re-derived clean (checked and waived)

- **Carrier identity.** 1,144,990 lines and sha256
  `b33df9acc4c166d9d326452fae34aeef3d598d8942e023ffaf8625357d8bff12`
  match the sidecar + `.cmd.txt` (`iter1_log_sha256`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`).
- **The write rode REQ_OUT, not dd.** The `w11 svc` window in
  the gen-0 write interval (:332971-333124) shows the ext2
  driver's REQ_IN metadata reads (type=0 sectors 0x82, 0x84,
  0x8a, 0x8c, 0x8e, 0x90, 0x92, 0x88, 0x86) interleaved with
  REQ_OUT writes (type=1: 0x82 at :333014, then 0xac + 0x82 +
  0x84 + 0x86 at :333121-:333124) and the `sync` REQ_FLUSH
  (type=4 at :333022). The closing `w22 img wb` delta dump
  (:1144936-:1144944) lists 8 written sectors spanning
  superblock/GDT, block+inode bitmaps, inode table, the root dir
  block (`lost+found`/`f` dirents visible in the hex), and the
  payload block -- the signature of a real filesystem write
  path, not a single-sector dd. `w22 b1 out=9 wsec=18 flush=2`
  (:333667) is the gen-0 aggregate; b2 (:617645) and b3
  (:879725) keep `out=9 wsec=18 flush=2` identical while
  `in`/`rsec` grow -- gen-1/2/3 issued ZERO further writes,
  consistent with the ro mount.
- **`bksec=172` is verbatim.** The delta dump's sector 0xac
  (:1144943) contains hex `57323546502d46494c452d4d41524b45522d
  32653964346338663031353761620a` = ASCII
  `W25FP-FILE-MARKER-2e9d4c8f0157ab\n` -- the needle on the live
  W11 backing at exactly the sector the census names.
- **`bksec`/`bkref` semantics are sound.** `bksec` =
  `w25fp_find(W11_DISK_VA, w22_img_len)/512` gated on
  `w11_present && w22_img_len != 0` (loader.rs-adjacent census,
  linux_leg.rs:18572); `bkref` loops the same needle over the
  pristine staged-member copy `w22_img_ref_va` and counts hits
  (0 = absent). bksec cannot find a staged stale copy: the W11
  frames are written only through REQ_OUT servicing, and the
  packed fs.img never contained `f` (mke2fs output has no data
  file). bkref=0 can pass falsely only if the pristine member
  were missing -- guarded by `img=1` (`w22_img_len != 0`).
- **Ordering write < reset < match, verbatim.** `w25fp fed
  gen=0` :113739 -> `w25fp-mnt-rc=0 w25fp-wr-done` :333159 ->
  `w17r reset req cf9` :333657 -> `SYS_VM_RESET gen=1` :333665
  -> `commit n=1` :333666 -> `fed gen=1` :418891 -> marker on
  hvc0 :616896 -> `w25fp-mnt-rc=0 w25fp-file-match=1
  w25fp-rd-done` :617156 -> `req kbd` :617635 -> `commit n=2`
  :617644 -> `req triple` :879721 -> `commit n=3` :879724 ->
  `w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2
  refused=0 gen=3 pending=0 script=90/90` :1144968 -> `w25fp
  done:` :1144975 -> teardown :1144990. Three doors exercised,
  each committed.
- **Feed pacing + door gate.** Both feed sites (:13189 main
  loop, :1450-ish park service) carry `rdai_armed && rx_claimed
  && wire_pending()==0 && LSR_DR==0` -- one byte per poll
  window; the w21 door waits on `w25fp_script_off ==
  w25fp_script.len()` before firing, so a generation's file
  work provably precedes its reset request. No feed/reset race.
- **stq=598 re-counts.** `W25FP_GEN_SCRIPTS` gen-0 = 250 B,
  gen-1 = 348 B, gen-2/3 empty; 250 + 348 = 598, matching the
  census byte-exact.
- **Census field -> evidence mapping.** `img=1` <- `w22 img
  staged bytes=196608 sectors=384` :12727; `gen=3` <- three
  commits; `mnt=2` <- the two `w25fp-mnt-rc=0` lines (:333159,
  :617156); `wr=1`/`rd=1`/`ok=1`/`mk=1` <- one each of
  `wr-done`, `rd-done`, `file-match=1`, and the needle hvc0
  line (:616896). `bksec=172`/`bkref=0` above.
- **Negative check is live.** The stockcpio control log ends
  `w25fp done: img=0 gen=3 stq=664 mnt=0 wr=0 rd=0 ok=0 mk=0
  bksec=none bkref=0` -- absent the image, every verdict field
  is 0 and bksec renders `none` (the u64::MAX sentinel); a
  stubbed leg provably changes fields.
- **Probe-drop dead-park reproduces.** The all-5-dropped
  companion stalls at `w4 run done: exits=6693` / `w19sb done:
  ... exits=6693` verbatim -- the claimed ~6693 bound is exact.
- **Companion artifacts verify.** Every sha256 + byte size in
  the sidecar matches the committed file (denied135 2bea4b64/13,392;
  denied136 b70abe58/13,555; packed-v2 91c122e3/75,815,193;
  stockcpio dc2adfef/80,860,017; probes-dropped 9336058/3,906,171;
  marker-hvc0-bound 07a9238c/22,771,552). Denial lines verbatim:
  `staging demand 135 exceeds declared span 3888..4022; denied`
  (denied135:216), `staging demand 136 exceeds declared span
  3888..4023; denied` (denied136:219).
- **Gen scripts verbatim in source.** `W25FP_GEN_SCRIPTS`
  (linux_leg.rs:12070-12075): gen-0 mounts via
  `mount -t ext2 ... || mount -t ext4 ... || mount`, writes the
  marker + `sync`, emits `w25fp-mnt-rc=$rc w25fp-wr-done`;
  gen-1 mounts `-o ro`, `cat`s `f` onto hvc0, byte-compares via
  `$(cat ...)` = needle, emits `file-match=$M`; gen-2/3 empty.
  The `never dd` / `no umount rides the path` comments match the
  shipped bytes.
- **`.cmd.txt` invocation matches.** Sidecar's
  `VMM_SMOKE_FEATURES=w22-virtio-console tools/run-w3-linux-guest-r2.sh
  --linux-guest-carrier --cpu host --smp 1 --memory 768 --release
  --timeout 3600 --run-root .../w25fp-canon4` matches the carrier
  cmd.txt's `mode=linux-guest-carrier`, `smp=1`, `memory_mib=768`,
  `timeout_s=3600`, and the `w25fp-canon4` run-root paths.
- **Loader census arm honest.** `init/src/loader.rs` arm
  re-aimed 5_183 -> 5_194; `wc -l` = 5,194 at the tip.
  `r_audit_merge24`/`r_audit_merge32` integrator heals are
  consistent (one `limit: 4024` literal, no stale 4025/4027
  rows).
- **lib.rs admits + .gitignore.** Sorted MODS insert, sorted
  ROWS insert, END decl + comment block, two `.gitignore`
  negations -- all present and correctly placed.
- **Merge scope.** Production delta = `init/src/loader.rs`,
  `vmm_smoke/src/linux_leg.rs`, `tools/linux-guest/
  pack-w25-fileio-initramfs.sh` -- zero kernel/src/shared/
  libveridian bytes.

## Findings

### F-W25FP-REV-1 (critical): the union stage_span band is under-provisioned for the shipped member -- merge tip denies vmm_smoke staging

The merge sets `stage_span` `limit: 4024` on the provenance that
"the fused union ELF re-measures SMALLER than either solo tip
... 119 PT_LOAD pages (96+13+10) + 16 stack + DDENV = demand
136" (loader.rs:2730-2739). That figure describes the
**featureless** build -- and the lane's own recorded invocation
does not build that.

The sidecar records `VMM_SMOKE_FEATURES=w22-virtio-console
tools/run-w3-linux-guest-r2.sh ...`; the script passes the env
straight to `cargo build --features` (run-w3-linux-guest-r2.sh
:239-241, :271); and the entire virtio-console device model +
`[VMM][hvc0]` door is `#[cfg(feature = "w22-virtio-console")]`
in linux_leg.rs (83 gate sites) -- the canonical carrier is full
of hvc0 traffic, so the shipped member was necessarily the
featured build.

Re-measured on this tree (toolchain nightly-2026-09-02, the run
script's RUSTFLAGS verbatim, `elf_load_pages`' own per-segment
page-span formula + 16 `domain_stack_pages` + DDENV):

| tree                        | featured PT_LOAD  | demand | featureless PT_LOAD | demand |
|-----------------------------|-------------------|--------|---------------------|--------|
| base `d2bac3491` (pre-merge)| 122 (98+13+11)    | 139    | 118 (96+12+10)      | 135    |
| solo `272e6923a` (lane tip) | 118 (95+12+11)    | 135    | 114 (92+12+10)      | 131    |
| union `0145bbc33` (merge)   | **123 (99+13+11)**| **140**| 119 (96+13+10)      | 136    |

The base measurement reproduces mount-fs's committed claim
(122 = 98+13+11, demand 139) exactly, validating the method.
The union under the real invocation demands **140** slots; the
declared band is 4024-3888 = **136**. `stage_demand_fits`
returns false (`3888 + 140 = 4028 > 4024`; claim_span.rs:186) ->
`[loader] staging demand 140 exceeds declared span
3888..4024; denied` -> the domain never mints (the identical
shape the lane's own `denied-stage135/136` companions record).

The claim "re-measures SMALLER than either solo tip" is false
under both build configs: featured union 123 > solo 118 and >
base 122; featureless union 119 > base 118 and > solo 114. The
union grew the featured member +5 PT_LOAD pages over the lane
solo (mount-fs's machinery), while the solo's own margin was
one page (135 <= 136).

Also in the same block: the provenance comment's `(95 + 13 +
11)` split matches no build on this tree (solo featured is
95+12+11; union featured 99+13+11; union featureless 96+13+10)
-- a stale intermediate-build figure left adjacent to the
integrator's `(96+13+10)` line.

FIXED: re-aim `limit` so `limit - 3888 >= 140` (e.g. 4028 + a
few pages of headroom) and make the provenance name the
**featured** union re-measure (123 PT_LOAD = 99+13+11, demand
140).

### F-W25FP-REV-2 (note): stale `umount` claim propagated into the impl pin header + lib.rs END comment

`kernel/tests/r01a-host/src/r_w25_fileio_persist.rs` :9-10 and
the lib.rs END-decl comment block both describe the shipped
gen-0 script as `echo > f` + `sync` + `umount`. The shipped
`W25FP_GEN_SCRIPTS[0]` has no umount -- the leg's own comment
says "the cf9 reset door is a machine reset, not a fs-aware
shutdown, so no umount rides the path" (:12069). The umount
existed only in the earlier variant recorded in
`marker-hvc0-bound.log` (which the doc correctly scopes). Two
authored surfaces carry the stale step.
FIXED: both surfaces describe the shipped script (`sync` only,
no umount).

### F-W25FP-REV-3 (note): doc's "verbatim landmarks" collapse fields out of two quotes

Under "Verbatim landmarks, all present in the committed log"
the doc quotes `w17r done: reqs=3 kbd=1 cf9=1 triple=1
commit=3 gen=3` and `w17r reset commit n=1 gen=1`. Neither
string appears verbatim: the real lines are `w17r done:
reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3
pending=0 script=90/90` (:1144968) and `w17r reset commit n=1
@exits=58907 gen=1` (:333666). The same elisions ride the
TRACK-U impl row's landmark chain.
FIXED: quote the lines verbatim (or mark the elision).

### F-W25FP-REV-4 (note): payload-window arithmetic contradicts the carrier's own loader print

Doc :45 and TRACK-U claim the packed window is "3,545 kernel
pages + 543 archive pages = 4,088 <= 4,095"; the pack script's
budget line says "kernel 3545 + 543 <= 4095" while its own
header comment says "3540 pages". The committed loader print
says `payload window staged: 4084 pages` (:12432) with the
kernel member = 3,540 pages verbatim (`w4 map_range gpa=0x100000
pages=3540` :12709; `w19sb member snap=3540p` :12722). Real
arithmetic: 3,540 + 544 = 4,084.
FIXED: name the committed figures (3540 + 544 = 4,084).

### F-W25FP-REV-5 (note): TRACK-U impl-row misquotes

The `| w25-fileio-persist |` row contains: `/mnt.data` twice
(real path `/mnt/data`); `staging demand 135 exceeds declared
span 3888..4023` (the committed denied-stage135.log says
`3888..4022` -- 4023 was the second denial's bound); `stage_span
`limit: 4023 -> 4024`` (the lane diff vs its base was
4022 -> 4024; the merge diff on wave1/integration was
4027 -> 4024 -- 4023 existed only inside dev); union split
`95+13+11` (the union is 96+13+10 featureless / 99+13+11
featured); and "all `w22-virtio-console`-gated" overclaims --
the needle const, `w25fp_find`, the tally fields and the census
print are unconditionally compiled (the w25fp strings are
present in the featureless ELF).
FIXED: verbatim values + an honest gating statement.

### F-W25FP-REV-6 (note): the mount arm is presented as `-t ext2`; the shipped chain and the guest .config say otherwise-attributable

Doc :8, the sidecar verdict, and TRACK-U present `mount -t ext2
/dev/vda1 /mnt/data` rc=0 as the mount. The shipped script runs
`mount -t ext2 ... || mount -t ext4 ... || mount ...` -- and the
sibling lane's verbatim .config resolution for the same bzImage
lineage records `# CONFIG_EXT2_FS is not set`
(W25_MOUNT_FS.md:26), so whether `-t ext2` bound it at all
(via EXT4_USE_FOR_EXT2) vs the ext4/plain fallback is not
attributable from `mnt-rc=0`. The partition IS ext2-formatted,
so the mechanism claim stands -- only the command attribution
is loose.
FIXED: name the fallback chain and scope the arm attribution.

### F-W25FP-REV-7 (note): `bksec172-probe-dropped-variants.log` is a byte-identical duplicate of `carrier-debug-packed-v2.log`

sha256 `91c122e3aa3b57f0cbd5a74c6e6a3910e34d56c28e18269d1b80b9fe1f36e374`
and 75,815,193 B on both; `cmp` clean. The doc lists them as
separate evidence records (the dup also doubles the repo
weight). The log itself is genuine -- the earlier-variant
census `stq=664 ... bksec=172 bkref=0` does prove the backing
write host-side as claimed.
FIXED: drop the duplicate or record it as a byte-identical
alias of packed-v2.

## Defect pins (expected-red until a corr lane)

`kernel/tests/r01a-host/src/r_rev_w25_fileio_persist.rs`:
`defect_C_w25fp_rev1_stage_span_band` (C) --
`defect_n_w25fp_rev2_umount_claim` (n) --
`defect_n_w25fp_rev3_verbatim_quotes` (n) --
`defect_n_w25fp_rev4_payload_arith` (n) --
`defect_n_w25fp_rev5_tracku_row` (n) --
`defect_n_w25fp_rev6_mount_arm` (n) --
`defect_n_w25fp_rev7_dup_log` (n).

## Residual bound

The featured-union demand (140) leaves the corr fix exactly four
slots short; a re-aim to `limit: 4028`+ restores the carrier
path. No kernel/src, shared, or libveridian byte was authored by
the impl merge; nothing in the review contradicts the
persistence claim itself -- the file-level mechanism is real
and the evidence is verbatim.

## Corrective addendum (corr-w25-fileio-persist)

(branched off the `wave1/integration` tip carrying this
review's merge, `2382535c6`). Finding text above is
unchanged; the rows name where each correction landed.
F-W25FP-REV-1's kernel-side truth was healed by the
integrator inside this review's own merge (`init/src/
loader.rs` carries `limit: 4028` + the FEATURED re-measure
provenance verbatim -- the defect pin was already green at
the corr base); the corr lane's share of that finding is the
record side (impl sidecar + TRACK-U row now name the honest
split and the heal). The six record-class findings are
corrected on the authored surfaces. Zero `kernel/src`/
`shared`/`libveridian`/`init`/`vmm_smoke` bytes; the only
`tools` delta is the pack script's comment; zero edits to
this file's findings.

| id | status | closure |
| --- | --- | --- |
| F-W25FP-REV-1 | CLOSED | `init/src/loader.rs:2751` carries `stage_span limit: 4028` (band 3888..4028, width 140 >= the featured union demand) with the featured re-measure provenance verbatim (123 PT_LOAD = 99+13+11 + 16 stack + DDENV = 140, FEATURED union ELF) -- the integrator heal inside the review merge `2382535c6`; defect_C was already green at the corr base. The record side lands here: the impl sidecar's "95+13+11" split and the TRACK-U impl row's featureless-only band claim are rewritten to name both measures (96+13+10 featureless / 99+13+11 featured) and the 4025 -> 4028 heal. Re-derived in `corr_rev1_stage_span_featured_band` (band re-parsed, provenance named, both surfaces honest). |
| F-W25FP-REV-2 | CLOSED | The impl pin header (`r_w25_fileio_persist.rs`) drops the backticked `umount` step and names the shipped mount chain; the lib.rs END comment above `pub mod r_w25_fileio_persist;` drops the "umount through VFS" clause. The shipped `W25FP_GEN_SCRIPTS[0]` carries no umount (re-anchored). Re-derived in `corr_rev2_umount_dropped`. |
| F-W25FP-REV-3 | CLOSED | `docs/tracku/W25_FILEIO_PERSIST.md` drops both field-collapsed forms and quotes the committed lines verbatim: `w17r done: reqs=3 kbd=1 cf9=1 triple=1 commit=3 defer=2 refused=0 gen=3 pending=0 script=90/90` (:1144968) and `w17r reset commit n=1 @exits=58907 gen=1` (:333666). Re-derived in `corr_rev3_verbatim_landmarks` against the carrier. |
| F-W25FP-REV-4 | CLOSED | Every authored surface names the committed figures: pack script `3540 + 544 = 4084`, lane doc `3,540 + 544 = 4,084`, TRACK-U impl row `4,084` -- matching the loader's own `payload window staged: 4084 pages` (:12432) and the kernel member's 3,540 pages (:12709 `pages=3540`, :12722 `snap=3540p`). Re-derived in `corr_rev4_payload_arith`. |
| F-W25FP-REV-5 | CLOSED | The `| w25-fileio-persist |` TRACK-U row drops all five misquotes (`/mnt.data`, `3888..4023`, `4023 -> 4024`, `95+13+11`, `all `w22-virtio-console`-gated`) and names the verbatim values: `/mnt/data`, the 135-denial's real bound `3888..4022` (4023 was the 136-denial's), lane diff `4022 -> 4024` + merge diff `4027 -> 4024` + heal `4025 -> 4028`, the honest union split, and the honest gate split (hvc0 door + sink fold `w22-virtio-console`-gated; the w25fp needle/find/tallies/census print unconditional). Re-derived in `corr_rev5_tracku_row_verbatim` (gate re-anchor + verbatim figures). |
| F-W25FP-REV-6 | CLOSED | The lane doc, impl pin header, TRACK-U row and impl sidecar all name the shipped chain `mount -t ext2 /dev/vda1 /mnt/data || mount -t ext4 /dev/vda1 /mnt/data || mount /dev/vda1 /mnt/data` and the scope that `mnt-rc=0` does not attribute the arm (`# CONFIG_EXT2_FS is not set`; `-t ext2` bound at most via the ext4 driver's EXT4_USE_FOR_EXT2 fallback). Re-derived in `corr_rev6_mount_chain_named` (chain verbatim from linux_leg.rs). |
| F-W25FP-REV-7 | CLOSED | `kernel/logs/w25-fileio-persist/carrier-release.host-smp1-m768.bksec172-probe-dropped-variants.log` is deleted; the one surviving byte stream is `carrier-debug-packed-v2.log` (sha256 `91c122e3..`, 75,815,193 B). Every surface that still cites the removed name (lane doc, TRACK-U row, impl sidecar) calls it a byte-identical alias of that path. Re-derived in `corr_rev7_dup_log_deduped`. |

Defect pins: `defect_C_w25fp_rev1_stage_span_band` and
`defect_n_w25fp_rev{2..7}_*` assert the corrected states;
all seven flip green on this branch -- defect_C by the
integrator heal already in-tree, the six defect_n by the
record-side fixes above -- with zero edits to this file's
findings and zero edits to `kernel/tests/r01a-host/src/
r_rev_w25_fileio_persist.rs`'s defect_* fns.
