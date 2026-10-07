# REVIEW w25-copy-file-range (hostile review lane)

Scope: the merged `w25-copy-file-range` chain (the first
copy_file_range(2) nr-326 kernel-side file-to-file copy e2e
leg: the six-argument door (r10/r8/r9 via `w25cf_sc6`), the
NULL-offset door advancing BOTH fd positions (nul 64/64/64),
the explicit-offset door freezing f_pos while the passed
pointers advance (ofx 8->24/4->20 rc=16), the EOF clamp
(par off-48 len-4096 -> rc=16) + the eof/len-0 no-ops, the
same-inode trio (second O_RDWR OFD grow rc=32 / overlap
-EINVAL / same-fd NULL-NULL -EINVAL), the twelve-refusal
taxonomy (-EOVERFLOW/-EINVAL flags/-EFAULT/-EBADF x4/
-EINVAL pipe+chardev x3/-EISDIR x2), the -EXDEV superblock
bound across a fresh tmpfs mount, and the cf/io/mt call
ledger; census `w25cf`). Merge point: `c2af6b0d6` on
`wave1/integration` (parents `d866f50de` integration /
`322944675` lane union tip; the lane's own content rides
the single commit `53b271b04` on `58a78787d`, 13 files,
plus union `e7adc5cfe` + re-arm `322944675`). Review tree:
merged tip `c2af6b0d6`. Review-only: this lane authored the
review doc, the `r_rev_w25_copy_file_range` pin module +
its lib.rs x3 admits, the TRACK-U END row, the `.gitignore`
negations, the `kernel/logs/rev-w25-copy-file-range/`
evidence dir, and the `kernel/logs/solo-integration/
rev-w25-copy-file-range.cmd.txt` sidecar. ZERO
kernel/src/shared/libveridian/vmm_smoke/init/src bytes
written.

VERDICT: **REVISE -- 0C/0M/0m/4nn**

Every load-bearing claim re-derives byte-exact on the
merged tree: the carrier's sha256/line-count/mark wire, the
census fields `cf=22 io=51 mt=2`, the persona call-site
ledger (22 `n_cf++` / 51 `n_io++` / 2 `n_mt++` sites),
emit-after-check discipline, the dual-sha stage_span graft
(BOTH measures reproduced on their own trees -- lane
`f06d3b92..` 175 PT_LOAD/192 at 4080, union `22c154eb..`
178 PT_LOAD/195 at 4083), zero production-surface bytes,
and the host-probe verdict set (all 21 doors reproduced
field-for-field on this box's 6.8.0-1061-aws, EXDEV
superblock bound under `sudo unshare --mount
--map-root-user`). The four findings are all record-surface
literals: the "w25 family's FIRST six-argument door"
headline is falsified by thirteen prior committed
`*_sc6` doors (the lane's own uart.h credits
w25pv_sc6 as the shape's precedent), the fixture list names
two phantom paths (`pmix`, `pmpt`) and a pipe that fix
never creates, the ofx record transposes post-call pointer
values into pre-call inputs and invents a clamp that never
ran, and the par record mislabels the NULL-offset clamp
door as a second explicit window with a fabricated len-32,
while the neg record names off_out where the persona feeds
off_in=-8. The wire marks themselves are all honest -- the
defects are prose-side.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `c2af6b0d6...` parents
   `d866f50de` + `322944675`, subject "merge
   w25-copy-file-range into wave1/integration". The
   merge-side window `d866f50de..c2af6b0d6` touches exactly
   13 files -- all lane surfaces (.gitignore, TRACK-U row,
   lane doc, init/src/loader.rs armed cell, persona .c +
   uart .h + pack .sh, pin file, lib.rs, sidecar cmd.txt,
   carrier log + cmd.txt, linux_leg.rs census machinery);
   the union commits `e7adc5cfe` + `322944675` touch only
   loader.rs + the pin file inside that set. Zero
   kernel/src/shared/libveridian/pm bytes in BOTH the
   lane-authored window `58a78787d..53b271b04` and the
   merge window (`git diff` == 0 lines on those paths).
   Evidence: `kernel/logs/rev-w25-copy-file-range/
   scope.diffstat`.
2. **Carrier identity.** `kernel/logs/w25-copy-file-range/
   carrier-release.host-smp1-m768.log` sha256
   `58f92f5753ad35c120fb18344785c5e43354aec7897a0ff17149eba7ec27f2bb`
   = 106,254 lines; the `.cmd.txt` records
   `iter1_log_sha256` = the same sha,
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`, the QEMU/OVMF invocation verbatim.
3. **Wire order + field-exactness.** All 26 counted marks
   are singletons at their recorded offsets in order:
   `w25cf ini` :32930 -> fix :34053 -> nul :35221 -> ofx
   :36763 -> par :37799 -> eof :38681 -> zln :39694 -> sam
   :40708 -> ovl :41634 -> snf :42560 -> neg :43485 -> efl
   :44411 -> efa :45356 -> app :46259 -> rir :47163 -> row
   :48066 -> clo :48970 -> pin :49896 -> pou :50821 -> nre
   :51747 -> dir :52673 -> dro :53598 -> xdv :54792 -> cls
   :55674 -> cnt :56820 -> all :60761 -> `w25cf done:`
   census :106245. Field decodes verbatim (nul rc=64
   pa=64 pb=64; ofx rc=16 oi=24 oo=20 eq=1; par rc=16
   pa=64; sam rc=32 eq=1; ovl/snf -22; neg -75; efl -22;
   efa -14; app/rir/row/clo -9; pin/pou/nre -22; dir/dro
   -21; xdv mrc=0 rc=-18 xr=8; cls u=10; cnt cf=22 io=51
   mt=2; all 26-field ok=1). Zero `w25cf fail ` occurrences.
   The three `w25xz` hush marks ride clean at
   :30185/:31100/:31872 (printk-mute rc=1, echo-off n/a,
   mounts=0) -- zero wire damage, uncounted by any census
   arm. Evidence: `wire-slices.txt`.
4. **Census machinery (merged tip).**
   `vmm_smoke/src/linux_leg.rs`: `w25cf_dec_field` :11357;
   29 counter decls (26 stage + cf/io/mt) :14508-14538; 26
   unguarded `contains("w25cf <stage> ")` arms at BOTH the
   THR-line drain (:20273-20352) and the tail-flush
   pending-line mirror (:26964-27043); the ` cf=`/` io=`/
   ` mt=` dec_field parses inside the cnt arm at both
   sites; `w25cf done:` print :30516 strictly after
   `w25tx done:` :30319 in source order -- the census tail
   position, matching the log's :106245.
5. **Persona wiring.** `tools/linux-guest/src/
   w25-copy-file-range-init.c` carries exactly 22
   `n_cf++` sites (one per `w25cf_cfr(` call: nul/ofx/par/
   eof/zln/sam/ovl/snf goods + neg/efl/efa/app/rir/row/clo/
   pin/pou/nre/dir/dro/xdv refusals == cf=22), 51 `n_io++`
   sites (lseek/open/close/read/write/unlink/mkdir/umount2
   io-class doors == io=51), 2 `n_mt++` sites (mount_tmpfs
   :630 + umount2 :670 == mt=2). Emit discipline verified
   line by line: every `w25cf <stage>` mark's
   `w25_ln_flush` follows its rc/verdict computation;
   abort `w25cf fail <stage>` emits after the counted mark,
   fail token between prefix and stage (alias-impossible);
   `w25xz` hush marks uncounted; single COM1 writer, no
   fork. `w25-copy-file-range-uart.h` carries the real
   x86_64 nrs (lseek 8 / pread64 17 / mkdir 83 / rmdir 84 /
   unlink 87 / umount2 166 / copy_file_range 326) over the
   frozen `w25-proc-uart.h` shared doors, and errno
   literals (EBADF 9 / EFAULT 14 / EXDEV 18 / EISDIR 21 /
   EINVAL 22 / EOVERFLOW 75). Evidence:
   `call-sites.txt`.
6. **stage_span dual-sha graft honest on BOTH trees.**
   Lane tree `53b271b04` FEATURED rebuild:
   sha256 `f06d3b92e73b679d6df6ac10a4c6bf77bb776075d6c8c6992350a5d229c82fac`,
   175 PT_LOAD pages (148+16+11) = demand 192, band
   3888..4080 == the lane clause verbatim. Merged tree
   `c2af6b0d6` FEATURED rebuild: sha256
   `22c154eb76221355eb94f024d8c9f33f705823014d3a1334c4a635dad1cdf5e8`,
   178 PT_LOAD pages (150+17+11) = demand 195, band
   3888..4083 == the union clause verbatim. Armed cell
   `init/src/loader.rs:2804` `SlotSpan{base: 3888,
   limit: 4083}` -- demand 195 == armed limit 4083 ==
   base 3888 + 195, exact cover. Evidence:
   `elf-remeasure.txt`.
7. **Host-kernel probe** (this box's 6.8.0-1061-aws,
   probes in `/tmp/w25cf-probe/`): every door field-for-field
   the guest wire -- nul rc=64 pa=64 pb=64; ofx rc=16
   pa=64 pb=64 oi=24 oo=20 eq=1; par rc=16 pa=64 (lseek 48
   + len 4096 -> 16, the clamp); eof/zln rc=0; sam rc=32
   eq=1 (second-OFD grow 128->160); ovl -22; snf -22;
   neg -75 (off_in=-8; off_in=-1 also -75 -- the wrap check
   precedes rw_verify_area, persona comment honest); efl
   -22; efa -14 (off_in (long*)1; off_out bad also -14);
   app -9 (O_APPEND out); rir/row/clo -9; pin/pou/nre -22;
   nro -22; dir/dro -21; fi-samefd-explicit -9. EXDEV bound
   under `sudo unshare --mount --map-root-user`: tmpfsA ->
   tmpfsB cross-sb -18, same-sb inside +8 both directions.
   Evidence: `host-probe.txt`.
8. **Persona + pack rebuild.** gcc `-static -nostdlib
   -ffreestanding -fno-stack-protector -fno-pie -no-pie
   -Os -Wall -Wextra` compiles clean (only shared-header
   unused-function warnings); the verbatim pack rerun
   reproduces BOTH recorded shas byte-exact: init
   `cd635a8d899a60f9f86d12414894928e4df32fcda9415308e6101335eafc80fe`,
   cpio `6c8a3d0492bd8f850bd2f67f81382021a16b8640c198be7227904c1046b55979`.
   Evidence: `pack-rerun.txt`.
9. **w18 window consistent.** :44423 `w18 new nr=326
   ip=0x401c67 di=0x3 si=0x1 dx=0x4 r10=0x7fffb12fe7c0` --
   the syscall sampler observes nr 326 (first call, the
   nul door) at the persona stub's ip with the six-arg
   register head; :106249 `w18 nr=326 seen=1 done=1
   err=0`. Zero prior carriers log nr=326 -- the "first
   copy_file_range" claim stands (see F-1 for what does
   not).
10. **Foreign census disclosure honest.** The sidecar's
    sweep is correctly scoped ("mark-driven censuses
    zeroed") and names both ambient exceptions verbatim:
    `w25rtc done:` :106185 (`idx=21 ... ram=0`, device
    counters) + `w25mf done:` :106189 (u64::MAX sentinels,
    `marks=0`). Every w25* mark-driven done line in the
    block IS all-zero -- verified by sweep
    (`host-probe.txt` adjacency + the wire slice). The
    F-W25SND-REV-3 foreign-overclaim class does not recur.
11. **Impl pins: 8/8 green at merged tip** (`cargo test
    --lib r_w25_copy_file_range` -- 8 #[test] fns; the
    paired suite's head leg shows zero
    `r_w25_copy_file_range::` failures).
12. **Paired suite comm-diff classification holds at the
    merged tip.** Base `d866f50de` (P1): 11791 passed /
    926 failed. Head `c2af6b0d6`: 11749 passed / 976
    failed. comm: **52 head-only, 2 base-only** (the
    sidecar measured 54/0 on its own base-vs-lane-tip pair
    `58a78787d`/`53b271b04`; the count drift is the
    different pair). Every head-only entry is a sanctioned
    ambient class, none w25cf-caused: (a) 38 stage_span
    armed-literal supersessions (`stage_span_reaimed` /
    `stage_span_chain_verbatim` / armed-literal defect pins
    re-keyed by the 4081->4083 union re-arm); (b) census
    machinery line-drift (`r_rev_w25_mremap`/`r_rev_w25_ppoll`
    `census_machinery_verbatim` -- their pinned arm line
    numbers shifted with the new w25cf decls/arms) +
    live-derived site pins (`corr_rev5_integrator_healed_at_base`);
    (c) own-ROW cascade (`r_w10_guest_tick` +
    `r_rev_w10_guest_tick` -- TRACK-U | rows 1008 -> 1009);
    (d) merge-cascade/graft bookkeeping (the corr_rev*/
    defect_n_* merged-frame provenance pins). The 2
    base-only entries (`r_rev_w20_pdptr_shadow::
    zero_unowned_production_bytes`, `r_rev_w25_sched::
    impl_bookkeeping_verbatim`) are pins HEALED at the
    merged tip -- correct direction. Zero
    `r_w25_copy_file_range` or `w25cf`-implicated failures.
    Evidence: `suite-comm.txt`, `base-failed.txt`,
    `head-failed.txt`, `base-suite.log`, `head-suite.log`.

## Findings

### F-W25CF-REV-1 (nn): "the w25 family's FIRST six-argument door" is falsified by thirteen prior committed `*_sc6` doors -- the lane's own header credits one

The lane doc (`W25_COPY_FILE_RANGE.md:23-26` "It is also
the FIRST six-argument syscall any w25 lane doors on"),
the TRACK-U row (:1423 "the w25 family's FIRST
six-argument door"), the sidecar LANE section (:21), the
commit body (`53b271b04`), and the impl pin's own header
comment (`r_w25_copy_file_range.rs:7-8` "its six-argument
register shape rode no persona door") all assert the same
novelty literal. It is false. Thirteen committed w25
persona headers carry the same r10/r8/r9 `*_sc6` door, all
merged before this lane (Oct 4-6 vs the lane's Oct 7):

- `w25-mmap-uart.h:71` `w25_sc6` -- invoked at :89 for
  mmap(9), a real six-arg call (committed 2026-10-04);
- `w25-splice-uart.h:71` -- invoked at :90 for splice(275)
  (2026-10-05);
- `w25-pt-uart.h:111` -- :129 mmap (2026-10-05);
- `w25-rlimit-uart.h:139` -- :161 mmap (2026-10-05);
- `w25-memfd-uart.h:78` -- :141 mmap (2026-10-05);
- `w25-ipv6-uart.h:112` `w25v6_sc6` -- invoked :270+ for
  sendto(44)/recvfrom(45) (2026-10-05);
- `w25-process-vm-uart.h:61` `w25pv_sc6` -- invoked
  :82/:92 for process_vm_readv/writev (310/311)
  (2026-10-06);
- `w25-ppoll-uart.h:113` `w25pp_sc6` -- invoked :142 for
  pselect6(270) (2026-10-06);
- `w25-madvise-uart.h:83` `w25mad_sc6` -- :101 mmap
  (2026-10-06);
- `w25-mremap-uart.h:75` `w25mr_sc6` -- :93 mmap
  (2026-10-06);
- `w25-userfaultfd-uart.h:182` `w25uf_sc6` -- :213 mmap
  (2026-10-06);
- `w25-io-uring-uart.h:119` -- :138 mmap (2026-10-06);
- `w25-netlink-route-uart.h:165` `w25nl_sc6` -- :316
  sendto (2026-10-06);

plus `ext-smp-concurrency-init.c:16`'s own `sc6` driving
mmap(9) + futex(202). The falsifier is self-contained in
the lane's own committed door header:
`w25-copy-file-range-uart.h:22-24` reads "the same shape
the w25-process-vm persona's w25pv_sc6 carries" -- the
lane knew the shape had precedent and recorded it in code
while the prose surfaces claimed FIRST. The honest claim
(which the wire fully supports) is first-as-syscall:
copy_file_range nr 326 itself was never called anywhere in
the corpus before (zero `nr=326` in every prior committed
carrier; only a comment mention in
`w25-sendfile-init.c:353`), and never the measured object.
Same class the sendfile review charged for its own FIRST
gloss. Expected-red pin:
`defect_n_w25cf_rev1_first_six_arg_door`. Evidence:
`prior-doors.txt`.

### F-W25CF-REV-2 (nn): the ofx record transposes post-call pointer values into pre-call inputs and invents a clamp that never ran

The doc (`:70-73`) records: "`ofx` passes explicit
offsets oi=24/oo=20: rc=16 (clamped at psrc's 64-byte EOF
-- from off_in 24, request 40 returns 16)". The committed
persona (`init.c:278-290`) does `oi = 8; oo = 4;
w25cf_cfr(fi, &oi, fo, &oo, 16, 0)` -- a len-16 copy from
off_in 8, NO clamp (8+16=24 < 64-byte EOF); the pointers
then ADVANCE to 24/20, which is exactly what the wire's
`ofx rc=16 ... oi=24 oo=20` field prints record --
post-call state, not call inputs. The record's
"from off_in 24, request 40 returns 16" is doubly wrong:
oi=24 was never passed, and a real off_in=24 len=40 call
on a 64-byte file lands exactly at EOF -- host probe
returns 40, not 16. The clamping stage of this lane is
`par`, not `ofx`. The wire verdict is honest; the prose
inputs are fabricated. Expected-red pin:
`defect_n_w25cf_rev2_ofx_inputs_transposed`. Evidence:
`record-mislabels.txt`.

### F-W25CF-REV-3 (nn): the par record mislabels the NULL-offset clamp door ("the second explicit window", "len 32") and names a phantom fixture `pmix` + a wrong path `pmpt` + a pipe fix never created

The doc (`:63-64`, `:74-75`), sidecar (`:32`, `:99`,
`:113-114`), and TRACK-U row (:1423) record the fix stage
as laying "psrc + pdst + pmix + pmpt mount point + pipe
pf[]" and par as "the second explicit window: off 48 len
32 into pmix -> rc=16". Against the committed persona:

- `pmix` appears in ZERO committed surfaces -- init.c,
  uart.h, and pack.sh all grep clean; the path table
  (`init.c:169-174`) is exactly pdir/psrc/pdst/pmnt/pxf/pxg.
  `pmix` is a phantom fixture name;
- the mount target is `pmnt` ("/w25cf.x"), never `pmpt` --
  wrong literal on every surface that names it
  (doc:63/92/97, sidecar:32/48/99/148, TRACK-U:1423);
- `pipe pf[]` is created at `init.c:540` inside the `pin`
  refusal stage, not by `fix` (fix does the two mkdirs +
  the two file mints, w=64);
- par itself is a NULL-offset door -- `init.c:312-318`
  does `w25cf_lseek(fi, 48, SEEK_SET)` then
  `w25cf_cfr(fi, 0, fo, 0, 4096, 0)` into pdst: len 4096
  clamped to rc=16 at the 64-byte EOF (48+4096->64-48).
  "The second explicit window" mislabels the door class,
  "len 32" is fabricated, "into pmix" names a fixture
  that does not exist. The wire's `par rc=16 pa=64` is
  honest -- pa=64 is the lseek'd f_pos advanced to EOF.
  Expected-red pin:
  `defect_n_w25cf_rev3_par_fixture_phantoms`. Evidence:
  `record-mislabels.txt`, `call-sites.txt`.

### F-W25CF-REV-4 (nn): the neg record names the wrong operand AND the wrong mechanism -- persona feeds off_in=-8 (uint64 wrap), not "off_out beyond the inode ceiling"

The doc (`:45-46` "off_out beyond the inode ceiling is
-EOVERFLOW", `:84-85` "`neg` -EOVERFLOW (off_out beyond
ceiling)"), sidecar (`:42-43` "neg -75 EOVERFLOW off_out
ceiling", `:129-130` "neg -- off_out beyond the
inode-size ceiling"), and TRACK-U refusal list ("off_out
ceiling -EOVERFLOW") all name fd_out's offset as the
armed operand and the inode ceiling as the mechanism. The
committed persona (`init.c:415-424`) feeds `oi = -8` -- a
negative **off_in** -- with `oo = 8`; its own comment is
honest: "a negative off_in: the uint64 wrap check
(pos_in + count < pos_in in unsigned domain) fires before
rw_verify_area's own signed check". Host probe confirms
the persona's mechanism on 6.8.0-1061-aws: off_in=-8 ->
-EOVERFLOW, off_in=-1 -> -EOVERFLOW. The wire's
`neg rc=-75` is honest; the record names the wrong input
operand (off_out vs off_in) and the wrong bound (ceiling
vs wrap-around). Expected-red pin:
`defect_n_w25cf_rev4_neg_operand_mislabeled`. Evidence:
`record-mislabels.txt`, `host-probe.txt`.

## Carrier-evidence caveat (disclosed, integrator-owned -- not a finding)

The tip wedge `F-IRQ-7` (vcpu_kick early-return starving
the guest before /init) is integrator-owned and under
separate repair; the carrier was produced under a local
uncommitted vm.rs experiment. The w25cf verdicts are
guest-executed copy_file_range results over UART --
independent of WHEN the backend runs -- and the w23
window (`due=7036 fires=7036 nmi=1 ipi=1` at :106xxx)
drains cleanly under it. Per the dispatch's scope limit,
recorded but not charged.

## Corrective addendum (corr-w25-copy-file-range)

Lane `corr/w25-copy-file-range` (branched off
`origin/wave1/integration` tip `d92f5989c` -- the tip
carrying this review's own merge `c2af6b0d6` plus the
integrator heals, so no fuse was needed) closes all four
findings. Every finding was record-surface prose drift --
nothing in the measured contract was falsified. The frozen
`defect_n_w25cf_rev*` pins assert the healed states and all
four hold at this lane's head. Closures keyed to the FIXED
clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25CF-REV-1 | CLOSED | `docs/tracku/W25_COPY_FILE_RANGE.md`, the `| w25-copy-file-range |` TRACK-U row, the impl sidecar's LANE section, and the impl pin's `//!` header comment now scope the first claim to the syscall itself -- nr 326 was never called corpus-wide -- and name the door-shape precedents: thirteen prior committed `*_sc6` persona doors (w25-mmap/splice/pt/rlimit/memfd/ipv6, process-vm's `w25pv_sc6` which the lane's own uart.h:22 credits, ppoll/madvise/mremap/userfaultfd/io-uring/netlink-route) plus ext-smp-concurrency's `sc6`; the merged commit body stands as history, disclosed |
| F-W25CF-REV-2 | CLOSED | the ofx record now carries the true call inputs verbatim -- `oi = 8; oo = 4; w25cf_cfr(fi, &oi, fo, &oo, 16, 0)`, a full len-16 copy (8+16=24 < the 64-byte EOF, no clamp) -- the wire's `oi=24 oo=20` are named as the post-call pointer values, and `par` is named the lane's clamp stage |
| F-W25CF-REV-3 | CLOSED | the surfaces name `pmnt` (the real mount target) + `pdst`, drop the phantom `pmix`/`pmpt`, record par's true NULL-offset shape (`w25cf_lseek(fi, 48, SEEK_SET)` + `w25cf_cfr(fi, 0, fo, 0, 4096, 0)` -> 16 into pdst), and credit `pipe pf[]` to the `pin` stage where init.c creates it (:540), not `fix` |
| F-W25CF-REV-4 | CLOSED | the neg record names the real operand -- `oi = -8`, a negative off_in feeding the uint64 wrap check (pos_in + count < pos_in, before rw_verify_area's own signed check) with `oo = 8` -- never off_out |

Defect pins:
`defect_n_w25cf_rev1_first_six_arg_door`,
`defect_n_w25cf_rev2_ofx_inputs_transposed`,
`defect_n_w25cf_rev3_par_fixture_phantoms`,
`defect_n_w25cf_rev4_neg_operand_mislabeled` in
`kernel/tests/r01a-host/src/r_rev_w25_copy_file_range.rs`
-- all four flip green lane-side (paired base-vs-head
suite comm, verbatim under
`kernel/logs/corr-w25-copy-file-range/`).
