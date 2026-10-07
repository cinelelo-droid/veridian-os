# REVIEW w25-membarrier (hostile review lane)

Scope: the merged `w25-membarrier` chain (the first
membarrier(2) nr-324 e2e leg: the QUERY mask readback
m=1023 cp=1023, the refusal taxonomy (-EINVAL on the
flags word for every command except RSEQ, cpu_id silently
ignored without FLAG_CPU, unknown/negative/multi-bit cmd
-EINVAL), GLOBAL_EXPEDITED's missing READY gate (the
real-kernel correction vs the man page's -EPERM shape),
the private family's -EPERM -> register -> 0 cycles, the
RSEQ FLAG_CPU doors (self cpu -> 0, bad cpu a silent
no-op), the GET_REGISTRATIONS mask readback rc=340, the
ordering litmus (CLONE_VM child + futex rendezvous +
PRIVATE_EXPEDITED_SYNC_CORE on --smp 2, `ord crt=374
it=128 forb=0`), the join/munmap teardown, and the
mb=155 it=128 thr=1 call ledger; census `w25mb`). Merge
point: `4588e2cac` on `wave1/integration` (parents
`d92f5989c` integration / `f2aacaffa` lane tip); the
integrator heal `14f74b26f` re-aimed the ambient cascade
and is the review tree tip. Review tree: merged tip
`14f74b26f`. Review-only: this lane authored the review
doc, the `r_rev_w25_membarrier` pin module + its lib.rs
x3 admits, the TRACK-U END row, the `.gitignore`
negations, the `kernel/logs/rev-w25-membarrier/`
evidence dir, and the `kernel/logs/solo-integration/
rev-w25-membarrier.cmd.txt` sidecar. ZERO
kernel/src/shared/libveridian/vmm_smoke/init/src/tools
bytes written.

VERDICT: **REVISE -- 0C/0M/0m/2nn**

Every load-bearing claim re-derives byte-exact on the
merged tree: the carrier's sha256/line-count/mark wire,
the census fields `mb=155 it=128 thr=1`, the persona
call-site ledger (28 `w25mb_mb(` sites = 27 fixed + 1
litmus-loop site), emit-after-check discipline, the
dual-sha stage_span graft (BOTH measures reproduced on
their own trees -- merged tip `2ca05d26..` 180 PT_LOAD
152+17+11 = demand 197 covering armed `limit: 4085`;
merge-P1 base `22c154eb..` 178 PT_LOAD 150+17+11 =
demand 195 covering the recorded prior `limit: 4083`),
zero production-surface bytes in both windows, the nr-324
first (zero membarrier presence on merge-P1 outside
HDRINST build-log noise), and the host-probe verdict set
(30/30 MATCH on this box's 6.8.0-1061-aws). Both
real-kernel corrections verify against v6.6
`kernel/sched/membarrier.c`: `membarrier_global_expedited()`
carries no READY gate (unregistered caller -> 0, the man
page's -EPERM shape is the private family's), and the
cpu_id no-op (`cpu_id >= nr_cpu_ids || !cpu_online ->
goto out -> 0`) exists as named. The two findings are
record-surface nn: the `rqc` bad-cpu record attributes
bc=0 to a path the early return shadows (mm_users==1 at
call time, guest AND host), and the uart.h provenance
comment dates GET_REGISTRATIONS to "6.4" where the uapi
commit landed in v6.3 (544a4f2ecd45). The wire marks
themselves are all honest -- the defects are
provenance/precision-side.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `4588e2cac` parents
   `d92f5989c` + `f2aacaffa`, subject "merge
   w25-membarrier into wave1/integration (chronological
   union)". The merge-side window `d92f5989c..4588e2cac`
   touches exactly 19 files -- all lane surfaces
   (.gitignore, TRACK-U row, lane doc, loader.rs armed
   cell, persona .c + uart .h + pack .sh, pin file,
   lib.rs, sidecar cmd.txt, carrier log + cmd.txt,
   host-probe + paired-suite + failed/comm evidence,
   linux_leg.rs census machinery); the P2-side graft
   content (33 files f2aacaffa..4588e2cac) is the other
   merged lanes' committed work (corr-w25-sendfile,
   rev-w25-copy-file-range), zero
   kernel/src/shared/libveridian/pm +
   vmm_smoke/init/tools bytes in BOTH windows (`git diff`
   == 0 lines on those paths). Evidence: `scope.diffstat`.
2. **Carrier identity.** `kernel/logs/w25-membarrier/
   carrier-release.host-smp2-m768.log` sha256
   `9928d5830572f58f...` = 107,274 lines; the `.cmd.txt`
   records `iter1_log_sha256` = the same sha,
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`, smp=2 m=768 in the QEMU invocation.
   Alpine `6.6.14-0-virt` SMP banner in wire.
3. **Wire order + field-exactness.** All 28 counted marks
   are singletons at their recorded offsets in order:
   `w25mb ini` :32942 -> qry :34043 -> ufl :34969 -> unk
   :36049 -> mlt :36975 -> glb :37966 -> glf :38892 ->
   gxp :39774 -> rge :40655 -> gxe :41537 -> pxf :42462
   -> pxp :43366 -> rpe :44248 -> pxe :45129 -> sxp
   :46033 -> rsc :46915 -> sxs :47796 -> rqp :48700 ->
   rrs :49581 -> rqx :50463 -> rqf :51389 -> rqc :52380
   -> grg :53306 -> grf :54232 -> ord :55499 -> cls
   :56358 -> cnt :57570 -> all :61776 -> `w25mb done:`
   census :107266 -> teardown :107274. Field decodes
   verbatim (qry m=1023 cp=1023; ufl/unk/nb/mlt/glf/pxf/
   rqf/grf -22; glb/gxp/rge/gxe/rpe/pxe/rsc/sxs/rrs/rqx
   rc=0; pxp/sxp/rqp -1 EPERM; rqc rc=0 bc=0; grg 340;
   ord crt=374 it=128 forb=0; cls u=3; cnt mb=155 it=128
   thr=1; all 26-field ok=1). Zero `w25mb fail `
   occurrences. The three `w25xz` hush marks ride clean
   at :30197/:31112/:31884 (printk-mute rc=1, echo-off
   n/a, mounts=0) -- zero wire damage, uncounted by any
   census arm. Evidence: `wire-slices.txt`.
4. **Census machinery (merged tip).**
   `vmm_smoke/src/linux_leg.rs`: `w25mb_dec_field` :11375;
   31 counter decls :14561-14591; 28 unguarded
   `contains("w25mb <stage> ")` arms at BOTH the THR-line
   drain (:20407-20492) and the tail-flush pending-line
   mirror (:27185-27270); the ` mb=`/` it=`/` thr=`
   dec_field parses inside the cnt arm at both sites;
   `w25mb done:` print :30813 strictly after `w25cf
   done:` :30743 in source order -- the census tail
   position, matching the log's :107266 (the w25cf line
   :107265 immediately precedes).
5. **Persona wiring.** `tools/linux-guest/src/
   w25-membarrier-init.c` carries exactly 28
   `w25mb_mb(` call sites -- 27 fixed doors (:267..:575,
   including the two-call contrast stages qry/unk/glb/
   rqc) + 1 litmus-loop site :631 -- 27 + 128 =
   `mb=155`; `it`/`thr` incremented at the loop/thread
   doors (`it=128`, `thr += rc_ord > 0`). Emit
   discipline verified line by line: every `w25mb
   <stage>` mark's `w25_ln_flush` follows its rc/verdict
   computation; abort `w25mb fail <stage>` emits after
   the counted mark with the fail token between prefix
   and stage (alias-impossible vs `contains("w25mb <s> ")`);
   `all` re-derives every v_* verdict (the trailing
   `ok=1` literal is honest -- `fail()` parks any
   failing stage before `all` can emit).
6. **Door table real.** nr 324; ten single-bit cmds
   0..512; W25MB_FLAG_CPU 1; EPERM 1 / EINVAL 22; the
   three-arg `w25mb_mb` inline-syscall door.
7. **Kernel semantics vs v6.6 source** (fetched
   torvalds/linux v6.6 `kernel/sched/membarrier.c`):
   flags!=0 -> -EINVAL for every command except RSEQ
   (which accepts FLAG_CPU only); flags==0 -> cpu_id
   forced -1; GLOBAL_EXPEDITED has NO READY gate ->
   0 unregistered (the lane's real-kernel correction of
   the man page's -EPERM shape is TRUE); private doors
   gate on per-family READY bits -> -EPERM; bad/offline
   cpu_id -> `goto out` -> silent 0 (never -EINVAL);
   GET_REGISTRATIONS returns mm->membarrier_state masked
   to the four REGISTER_* bits (4|16|64|256 = 340);
   SYNC_CORE skips the mm_users==1/UP early return and
   on_each_cpu_mask's ipi_sync_core including self.
   Evidence: `kernel-semantics.txt`.
8. **Ordering litmus structure.** `w25mb_child` :196-215:
   volatile shared words + `__sync_synchronize()` full
   barrier between r1=y and r2=x -- the barrier cannot
   be compiled out (volatile + asm + real syscall);
   strict futex rendezvous per iteration (parent
   publishes go=1 + FUTEX_WAKE_PRIVATE; child samples,
   releases go=0 + wake; parent FUTEX_WAIT_PRIVATEs on
   go==1); `w25mb_dispatch` noinline landing pad for the
   fresh-stack child; clone =
   CLONE_VM|FS|FILES|SIGHAND|SYSVSEM|THREAD|
   PARENT_SETTID|CHILD_CLEARTID; two-phase CAS publish
   (-1 -> tid, fails if the kernel already wrote 0 at
   exit); join rides FUTEX_WAIT (shared) on the CLEARTID
   slot + munmap; `v_ord` requires `forb == 0`. The
   child is a real concurrent mm-sharer on the 2-vCPU
   guest and 128 real SYNC_CORE calls run inside the
   window.
9. **Firstness.** `git grep -i membarrier` on merge-P1
   `d92f5989c` = 6 hits, ALL `HDRINST usr/include/linux/
   membarrier.h` lines inside kernel build logs; zero
   persona/leg/census surfaces, zero `nr=324` in any
   prior committed carrier. First-as-syscall stands.
   Evidence: `firstness.txt`.
10. **stage_span dual-sha.** Merged-tip FEATURED rebuild
    (verbatim RUSTFLAGS recipe) reproduces sha256
    `2ca05d2636af0d556f86c882ebf55365112bc15b53d0b52e35
    9152f4916ddec1` byte-exact -- 180 PT_LOAD
    (152+17+11) = demand 197; armed `limit: 4085` =
    3888+197 exact cover. Base `d92f5989c` rebuild
    reproduces `22c154eb7622..` -- 178 PT_LOAD
    (150+17+11) = demand 195 -> prior armed 4083.
    Payload growth 150->152 = the w25mb census
    machinery; the graft-attach masking class is ruled
    out (the base measure independently reproduces the
    recorded prior sha). Evidence: `elf-remeasure.txt`.
11. **Pack determinism + persona rebuild.** The pack
    script on the merged tip reproduces init sha256
    `e5a8a782..` and cpio sha256 `a12006b9..` byte-exact
    vs the lane record; the cpio listing mirrors the
    stock payload shape (init + dev/console, dev/null,
    dev/ttyS0, dev/zero + proc/sys/dev dirs).
    Evidence: `pack-rerun.txt`.
12. **Host probe.** `kernel/logs/w25-membarrier/
    host-probe.log` on 6.8.0-1061-aws: 30/30 MATCH
    field-for-field with the guest wire (mask 1023,
    flags->-EINVAL tax, GEXP 0 unregistered, private
    -EPERM->register->0, RSEQ FLAG_CPU self/bad-cpu 0,
    GETREG 340, cpu_id-ignored contrasts).
13. **Lane bookkeeping.** TRACK-U END row at :1427
    (`| w25-membarrier |` with the full wire record);
    lib.rs x3 admits (sorted MODS :12504, sorted ROWS
    :13582, END decl :26979 with lane comment);
    .gitignore negations :1896-1897; sidecar
    `w25-membarrier.cmd.txt` VERDICT GREEN with
    line-numbered evidence consistent with every
    independent grep above.
14. **Impl pins: 8/8 green at merged tip** -- the head
    leg's stream shows all eight `r_w25_membarrier::tests::*`
    ok (census_honest, docs_hold_mechanism, guest_init_wired,
    lane_bookkeeping, sidecar_holds_invocation,
    stage_span_reaimed, carrier_log_membarrier_proof,
    machinery_intact_at_tip).
15. **Paired suite comm-diff: zero w25mb-caused newly-reds.**
    Fresh legs on this review's own pair -- base `d92f5989c`
    (merge-P1): 11825 passed / 932 failed; head `14f74b26f`
    (merged tip incl. heal): 11834 passed / 931 failed
    (verbatim result line). comm: **0 head-only, 1
    base-only** -- `r_rev_w20_pdptr_shadow::
    zero_unowned_production_bytes`, a pin red at merge-P1
    healed at the merged tip (correct direction; the same
    classification rev-w25-copy-file-range recorded).
    Count cross-check is exact: +9 pass = 8 new impl tests
    + 1 healed; -1 fail = the same healed pin. The lane's
    own 50 head-only ambient classes were recorded on a
    ~30-merge-wide pair (`7fc26d3e7` -> lane tip); they
    predate `d92f5989c`, are red on both legs of this pair,
    and none is w25mb-implicated (grep over the lane's
    `headonly-comm.txt` -> 0 hits). Evidence:
    `suite-comm.txt`, `base-failed.txt`, `head-failed.txt`,
    `/tmp/w25mbrev-head-leg.log` (uncommitted stream).

## Checked and waived (not findings)

- **Litmus discriminating power.** `forb=0` is honest
  but carries no discrimination on x86: the forbidden
  outcome r1==1 && r2==0 requires observing a store-store
  reorder, which TSO makes architecturally impossible;
  and the child's sample point is uncontrolled -- the
  futex wake typically lands after the parent's y=1, so
  the child usually samples post-window (r1=1,r2=1). The
  litmus's real contribution is proving the SYNC_CORE
  door runs concurrently with a live CLONE_VM peer with
  real IPI fan-out on smp2 + a clean rendezvous/join.
  The doc bounds the claim correctly ("the guest's own
  observation, not a doc's promise") -- recorded for
  evidence-weight, not charged.
- **`pxe`/`rqx` register->0 outcomes** also ride the
  mm_users==1 early return (no IPI issued) -- but the
  doc claims only the rc values, not a mechanism, so
  nothing is mislabeled. The `rqf` -EINVAL on flags=3
  proves the FLAG_CPU bit IS parsed (the flag-vs-noflag
  door distinction is exercised).
- **`all` trailing `ok=1` literal** -- honest by
  construction (per-stage `v_*` re-derived; `fail()`
  parks a failing stage).
- **`w25mf done:` u64::MAX sentinels** (:107207) -- the
  memfd persona never ran; standard inert-feed shape,
  ambient, disclosed in the sidecar.
- **The tip wedge F-IRQ-7 (vcpu_kick).** Integrator-owned,
  fix in flight; the carrier ran under the sanctioned
  local kick-consume patch. Per the dispatch's scope
  limit, recorded but not charged -- w25mb itself is not
  implicated (verdicts are guest-executed over UART;
  the patch gates only WHEN the backend runs).

## Findings

### F-W25MB-REV-1 (nn): the `rqc` bad-cpu record rides the mm_users==1 early return -- the named `goto out` no-op path is never exercised in guest or host

The doc (:96-97) records "`rqc` rc=0 on cpu 0 (self);
bc=0 on cpu 9999 -- the bad-cpu no-op, silent and
valid"; the TRACK-U row (:1427) records "RSEQ FLAG_CPU
self -> 0 and bad cpu a silent no-op"; the uart.h door
comment names the mechanism "cpu_id >= nr_cpu_ids or an
offline cpu -> silent 0 (never -EINVAL)". The kernel
mechanism is real (v6.6
`membarrier_private_expedition`'s `cpu_id >= nr_cpu_ids
|| !cpu_online -> goto out; return 0`) -- but it is
never reached by either wire: the persona's two
FLAG_CPU calls sit at init.c:544/:546, before `ord`'s
clone at :606, so `mm_users==1` at call time, and the
dispatch's
`flags != MEMBARRIER_FLAG_SYNC_CORE &&
 (mm_users==1 || num_online_cpus()==1)` early return
answers 0 BEFORE cpu_id is consulted. The host probe's
rqc/rqcn rows ride the same shadow (single-threaded on
6.8.0-1061-aws). The wire's rc=0/bc=0 confirms only
the silent-0-vs--EINVAL contrast (the bit that matters)
-- the evidence would be identical if the kernel never
read cpu_id at all. FIXED: the record either qualifies
the mechanism (the observed 0 comes via the single-mm
early return; the cpu_id gate is unexercised) or the
persona re-stages a FLAG_CPU call inside the
clone-live window where mm_users==2. Expected-red pin:
`defect_n_w25mb_rev1_flag_cpu_early_return_shadow`.
Evidence: `kernel-semantics.txt`, `call-sites.txt`.

### F-W25MB-REV-2 (nn): uart.h:18 records "GET_REGISTRATIONS (bit 9) joined the uapi at 6.4" -- the uapi commit landed in v6.3

`tools/linux-guest/src/w25-membarrier-uart.h:18`
comments "GET_REGISTRATIONS (bit 9) joined the uapi at
6.4". The uapi commit `544a4f2ecd45` ("sched/membarrier:
Introduce MEMBARRIER_CMD_GET_REGISTRATIONS") merged
into tip/sched/core 2023-01-07 and shipped in v6.3
(kernelnewbies Linux_6.3 changelog + ChangeLog-6.3);
v6.4 carried no membarrier uapi change. Single-site
provenance mislabel, zero wire impact (the guest's
6.6.14 advertises bit 9 either way). FIXED: the comment
reads the correct version. Expected-red pin:
`defect_n_w25mb_rev2_getreg_uapi_version`.

## Carrier-evidence caveat (disclosed, integrator-owned -- not a finding)

The tip wedge `F-IRQ-7` (vcpu_kick early-return
starving the guest before /init) is integrator-owned
and under separate repair; the carrier was produced
under the sanctioned local kick-consume patch. The
w25mb verdicts are guest-executed membarrier results
over UART -- independent of WHEN the backend runs.
Per the dispatch's scope limit, recorded but not
charged.

## Corrective addendum (corr-w25-membarrier)

Lane `corr/w25-membarrier` (branched off
`origin/wave1/integration` tip `324ae98b2` -- the tip
carrying this review's own merge `77dd5c285` plus the
integrator heal, so no fuse was needed) closes both
findings. Both were record-surface nn -- nothing in the
measured contract was falsified. The frozen
`defect_n_w25mb_rev*` pins assert the healed states and
both hold at this lane's head. Closures keyed to the
FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25MB-REV-1 | CLOSED | the record now qualifies the mechanism on every named surface: `docs/tracku/W25_MEMBARRIER.md` (the corrections intro, the FLAG_CPU bullet, the `rqc` stage record), the `| w25-membarrier |` TRACK-U row (both rqc glosses), the impl sidecar `kernel/logs/solo-integration/w25-membarrier.cmd.txt` (LANE/VERDICT/stage/takeaway glosses), and the `tools/linux-guest/src/w25-membarrier-{uart.h,init.c}` door comments plus the impl pin's `//!` header all record that the observed bc=0 lands on the dispatch's single-mm early return (`flags != SYNC_CORE && (mm_users==1 || num_online_cpus()==1)` -- both FLAG_CPU calls precede the ord clone, so mm_users==1; the single-threaded host probe rides the same shadow) before cpu_id is consulted; the cpu_id no-op path is real in the 6.6 dispatch but unexercised by this wire, and the wire proves only the silent-0-vs--EINVAL contrast |
| F-W25MB-REV-2 | CLOSED | `tools/linux-guest/src/w25-membarrier-uart.h` now reads "GET_REGISTRATIONS (bit 9) joined the uapi at 6.3" (uapi commit `544a4f2ecd45` shipped in v6.3); zero wire impact |

Defect pins:
`defect_n_w25mb_rev1_flag_cpu_early_return_shadow`,
`defect_n_w25mb_rev2_getreg_uapi_version` in
`kernel/tests/r01a-host/src/r_rev_w25_membarrier.rs`
-- both flip green lane-side (paired base-vs-head
suite comm, verbatim under
`kernel/logs/corr-w25-membarrier/`).
