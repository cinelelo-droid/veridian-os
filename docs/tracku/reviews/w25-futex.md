# REVIEW w25-futex (hostile review lane)

Scope: the merged `w25-futex` chain (the first futex(2)
wait/wake path e2e in the guest: the solo doors -- wrong-
expected -EAGAIN, empty-queue WAKE rc 0, 50ms -ETIMEDOUT --
then mmap + clone(CLONE_VM|FS|FILES|SIGHAND|SYSVSEM|THREAD|
PARENT_SETTID|CHILD_CLEARTID) of the waker thread on the
shared mm, the three rendezvous proofs -- the shared bump +
F_WAKE(1) on exactly the 1 parked waiter, the
FUTEX_*_PRIVATE pair, and the kernel's own clear_child_tid
clear+wake join -- then drained-queue re-wake + munmap +
the w/e/t/z/k/n/pw/thr cnt ledger + the all-ones aggregate;
census `w25fu` + the 8-field ledger). Merge point:
`a404731f9` on `wave1/integration` (parents `6aa9cb563`
integration / `df6e20640` lane tip; the lane authored on
`578590baf`, the corr-w25-fadvise union tip). Review tree:
healed tip `64700c0dc` (the review tree carries the
integrator's own post-merge heal -- armed-literal re-anchored
4074 -> 4075, ppoll dup clause dropped, itimer clause
annotated -- no lane claim under review is touched by it;
the merge itself is reviewed at `a404731f9`). Review-only:
no `vmm_smoke`, `kernel/src`, `init/src`, `tools`, or
impl-pin edits were made by this lane.

VERDICT: **REVISE -- 0C/0M/0m/1nn**

One nit, zero substantive defects. Every load-bearing claim
re-derived clean and byte-exact: merge identity + parents +
the exact 17-file merge file-set (zero kernel/src/shared/
libveridian bytes), the carrier sha256 + all seventeen
sidecar needle offsets at their own line numbers (the 13
`w25fu` counted marks + 4 uncounted `w25fw` hush marks, every
mark a singleton, zero `w25fu fail ` occurrences, zero
panic/BUG/Oops), every field decode verbatim (including the
kernel's own wkr=1 waiter counts on both rendezvous legs and
the cnt ledger w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1 recomputed
from persona source), the census machinery (21 decls, 13
unguarded arms x2 sites, 8 dec_field ledger parses x2, done
print strictly after `w25fs done:`), emit-after-check line
by line, the uapi constants against real x86_64 numbers,
pack byte-exact (init `2590e28c..` + cpio `8e07e6f0..`
reproduced), the three-way FEATURED union ELF re-measure
(lane base `dc9e2373..` 142 first LOAD / lane tip
`dc2b8661..` / merged tip `dc2b8661..` -- lane tip and merged
tip byte-identical, both recorded shas honest, the "142 ->
143" antecedent TRUE this time, armed 4075 = 3888+187
exactly; neither the F-W25PP-REV-1 mislabel class nor the
F-W25FSD-REV-2 miscount class recurs), the host-kernel
probe reproduced on this box (6.8.0-1061-aws: the full
verdict taxonomy re-derived live -- -EAGAIN, empty-wake 0,
-ETIMEDOUT ~50ms, the parked parent's F_WAKE hit at the
kernel's own waiter count wkr=1, the _PRIVATE pair at
wkr=1, and the CAS-published ctid join resumed by the
kernel's exit clear+wake), the novelty claim in the narrow
sense (zero `w25fu` anywhere at merge P1 `6aa9cb563`;
futex rode only as persona-internal machinery --
w25-pthread's ctid join / w25-pt-uart's mutex /
w25-process-lifecycle's gates / the userfaultfd pin's
W25UF_FUTEX_WAIT), foreign census disclosure verbatim
(w25fs all-zero :95900, w25rtc ambient :95845, w25mf
u64::MAX sentinels :95849, w22 sectors :95813, w14 blk cfg
:95815, w24 m fed :4497), and the suite/bookkeeping records
(873/904/31/0 committed lists, the 882/917 raw tails
honestly explained, head-only taxonomy 20+10+1 exact, zero
`r_w25_futex` reds in the committed lists).

The nit: the lane doc's and sidecar's failure-path prose
misdescribe the persona's own emit discipline (F-W25FU-REV-1).
Both surfaces claim a failed stage suppresses its mark
("the stage mark is skipped"; the fail line "IS the stage's
terminal line") -- falsified by w25-futex-init.c: every
stage mark flushes unconditionally with ok=0, and only
three of the thirteen stages (map/crt/unm) carry a fail +
park at all; the unguarded `contains("w25fu <stage> ")`
census arm would count an aborted stage TWICE (the ok=0
mark + the fail line), defeating the singleton rationale
both surfaces lean on. The recorded run is green so the
evidence is untouched -- a wording defect in the failure
contract, nothing in the counted wire.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `a404731f9` gives parents `6aa9cb563` + `df6e20640`;
   subject `merge: w25-futex -- first futex(2) wait/wake
   e2e`. The lane window `578590baf..df6e20640` touches
   zero kernel/src/shared/libveridian bytes; the merge-side
   window `6aa9cb563..a404731f9` adds exactly the seventeen
   sanctioned files, byte-for-byte the lane-authored set
   (.gitignore, TRACK-U, lane doc, loader.rs armed-cell
   clause, sidecar, carrier .log+.cmd.txt, comm + suite
   lists, lib.rs, impl pin, pack script, persona .c, door
   .h, linux_leg.rs). The lane's only init/src edit is the
   armed-cell mega-clause (comment text + the `limit:`
   literal 4074 -> 4075).
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   95,909 lines, sha256
   `ee36061c7a0166dc3705d53add20052e8b3804244f0cadea42325e16a73ca609`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is
   the last line (:95909); `marker_misses=0`,
   `exit_status=0`; zero panic/BUG/Oops lines.
3. **All seventeen sidecar needle offsets byte-exact.** The
   `w25fw` uncounted hush preamble (:30336 printk-mute rc=1,
   :31252 echo-off n/a -- the honest TCSETS fallback, :32023
   mounts=0, :43361 dbg kid=375 arm=1 arm2=1 ca=1 cb=1
   ctid=375 w=4 k=3) then the thirteen counted marks in
   wire order -- :33081 `ini pid=1 ppid=0` -> :34007 `ega
   rc=-11` -> :34888 `ewk rc=0` -> :36300 `tmo rc=-110
   ms=50` -> :37534 `map stk=00007f383f85d000` -> :38691
   `crt tid=375 ptid=375` -> :40167 `wak waits=1 woke=1
   val=1 wkr=1` -> :41643 `prv waits=1 woke=1 val=1 wkr=1`
   -> :45036 `ext waits=1 woke=1 ctid=0 kid=375` -> :45918
   `zro rc=0` -> :46800 `unm rc=0` -> :48342 `cnt w=5 e=1
   t=1 z=2 k=5 n=2 pw=1 thr=1` -> :50698 `all` ones ->
   `[vmm_smoke] w25fu done:` :95901 -> teardown :95909.
   Every mark a singleton (13 `guest: w25fu ` lines total);
   zero `w25fu fail ` occurrences.
4. **Every field decode verbatim.** The marks carry the
   persona's own computed verdicts -- the refusal doors
   carry their real errnos (rc=-11 EAGAIN, rc=-110
   ETIMEDOUT at ms=50), the crt mark's tid=375/ptid=375
   matches the ext mark's kid=375 and the dbg mark's
   kid=375/ctid=375, the cnt ledger is the verbatim
   per-call count, `ok=1` everywhere, and the all-mark is
   the all-ones aggregate. The census done line carries all
   thirteen stage counts plus the w/e/t/z/k/n/pw/thr
   ledger verbatim.
5. **Emit-after-check, line by line.** Every stage's
   `ok_<stage>` verdict is computed before its own mark
   flushes (verified per stage in source: ini :260 -> mark
   :261-266; ega :278 -> :279-283; ewk :292 -> :293-297;
   tmo :314 -> mark; map :327 -> :328-332; crt :360 ->
   :361-367; wak :391 -> mark; prv :424 -> mark; ext :479
   -> mark; zro :500 -> mark; unm :510 -> :511-515; cnt
   :528 -> :529-549; all :553 -> mark). The three abort
   sites (map/crt/unm) emit the ok=0 mark FIRST, then
   `w25fu <stage> fail` + park -- see F-1 for what the
   prose gets wrong about this. Only three stages have
   abort sites at all: a failed non-abort stage emits
   ok=0 and the persona continues.
6. **Census machinery.** `w25fu_dec_field` :11248; 21
   counter decls :14177-14199 (13 stage + 8 ledger);
   13 unguarded `contains("w25fu <stage> ") {` arms at BOTH
   the THR-line drain (:19414..:19458) AND the tail-flush
   mirror (:25733..:25764) -- 26 arm sites, each closing
   `) {` on the needle line (no dead fail guards); the 8
   space-prefixed ledger dec_field parses at both sites
   (:19449-:19456 + :25768-:25775 -- " w="/" k="/" n=" ride
   a leading space so they never suffix-collide pw=/ok=/
   thr=); `w25fu done:` print :28864 strictly after
   `w25fs done:` :28803 in source order; zero `w25fw`
   arms (the hush prefix is truly uncounted).
7. **Persona door counts.** 15 `w25fu_futex(` call sites +
   1 `w25_clone(` site; the ledger self-check
   `w25fu_w == 5 && w25fu_e == 1 && w25fu_t == 1 &&
   w25fu_z == 2 && w25fu_k == 5 && wkr_n == 2 &&
   w25fu_pw == 1 && w25fu_thr == 1` reproduces the wire
   fields exactly (w=5 = ega+tmo+the three parent wait
   loops; k=5 = ewk+arm+arm2+join_in+zro; n=2 = the child's
   recorded wkr_a+wkr_b; z=2 = ewk+zro empty wakes).
8. **uapi constants.** All the real x86_64 numbers:
   futex=202 clone=56 gettid=186 mmap=9 munmap=11
   exit_group=231 clock_gettime=228; FUTEX_WAIT=0
   FUTEX_WAKE=1 FUTEX_PRIVATE=0x80 (WAIT_PRIVATE=128,
   WAKE_PRIVATE=129); CLONE_VM 0x100 / FS 0x200 / FILES
   0x400 / SIGHAND 0x800 / THREAD 0x10000 / SYSVSEM 0x40000
   / PARENT_SETTID 0x100000 / CHILD_CLEARTID 0x200000
   (SETTLS 0x80000 correctly absent from the persona's
   flag word); CLOCK_MONOTONIC=1; EAGAIN=11 ETIMEDOUT=110;
   the 4-arg `w25fu_futex` door passes the timeout pointer
   on r10.
9. **Pack script.** git index mode 100755; the verbatim
   re-run on this tree reproduces BOTH recorded shas
   byte-exact (init `2590e28c..`, cpio `8e07e6f0..`; the
   12,288-byte newc archive: dev/ proc/ init dev/console
   dev/null dev/ttyS0 TRAILER).
10. **Host-kernel probe (this box, real Linux
    6.8.0-1061-aws, sudo unshare --fork --pid
    --mount-proc).** The full verdict taxonomy re-derived
    live: WAIT wrong-expected -> -EAGAIN(11); WAKE on an
    empty queue -> 0; 50ms CLOCK_MONOTONIC WAIT ->
    -ETIMEDOUT(110) at ms=50; clone under the persona's
    NPTL flag set (minus SETTLS) -> tid=2 ptid=2; the
    parked parent's wait resumed rc 0 by the child's bump +
    FUTEX_WAKE(1) with the kernel's own waiter count
    wkr=1; the FUTEX_WAIT_PRIVATE park resumed by
    WAKE_PRIVATE with wkr=1; the CAS-published ctid
    (CHILD_CLEARTID does NOT populate the slot on this
    kernel -- the persona's CAS publish is the right
    contract) joined by the kernel's exit-side clear+wake,
    ctid draining to 0 with kid==create tid; drained-queue
    re-wake rc 0; munmap rc 0.
11. **stage_span chain.** The armed cell `base: 3888` /
    `limit: 4075` covers the true merged-tip demand 187
    exactly (3888+187=4075); the lane clause's "first LOAD
    142 -> 143" antecedent is TRUE -- the unioned-upon tip
    (lane base `578590baf`, the corr-w25-fadvise union)
    rebuilds byte-exact to sha `dc9e2373..` = first LOAD
    0x08e000 = 142 pages (169 PT_LOAD, demand 186); the
    lane tip `df6e20640` AND the merged tip `a404731f9`
    BOTH rebuild byte-exact to the recorded sha
    `dc2b8661..` = first LOAD 0x08f000 = 143 pages (170
    PT_LOAD 143+16+11, demand 187). The graft changed no
    ELF input (comment + rows only), so lane-tip ==
    merged-tip sha is honest, not mislabeled.
12. **Novelty in the narrow sense.** Zero `w25fu`
    anywhere at merge P1 `6aa9cb563`; futex previously
    rode only as persona-internal machinery (w25-pthread's
    mm-shared ctid FUTEX_WAIT join, w25-pt-uart's mutex
    WAIT_PRIVATE/WAKE_PRIVATE doors, w25-process-lifecycle's
    gates, the w25-userfaultfd pin's W25UF_FUTEX_WAIT
    needle) -- never the measured object. The doc's own
    hedge ("previously rode only as persona-internal
    machinery ... never the measured object") is TRUE.
13. **Foreign census state.** The run's wire carries the
    disclosed ambient nonzeros verbatim: `w25rtc done:
    idx=32 ird=0 drd=30 dwr=2 uip=6 bcd=19 sts=5 ram=0`
    :95845 (device ambient, not mark-driven), `w25mf
    done:` u64::MAX sentinels marks=0 :95849, `w22 done:
    sectors=16384` :95813, `w14 blk done: cfg=175,25
    bar=6,10` :95815, `w24 m fed` :4497; the sibling
    mark-driven censuses print honest all-zero (`w25fs
    done:` :95900).
14. **Suite records.** Committed lists recompute:
    suite-base-57859-failed.txt 873 lines,
    suite-head-failed.txt 904 lines, comm-head-only.txt 31,
    comm-healed.txt 0; the sidecar's quoted raw tails
    (882/917) are the un-dedup'd FAILED-section counts it
    honestly labels; head-only taxonomy checks exact
    (20 stage-span staleness + 10 bookkeeping drift + 1
    integrator audit pin = 31); zero `r_w25_futex` reds in
    either committed list (the lane's pre-sidecar pins were
    fixed + re-verified 8/8 as recorded).
15. **Bookkeeping.** TRACK-U `| w25-futex |` END row at
    :1402; lib.rs sorted MODS `"r_w25_futex"` between
    `r_w25_fsync_dir`/`r_w25_getrandom`, sorted ROWS
    `"| w25-futex |"` pair-adjacent, END decl + lane comment
    block; .gitignore +2 negations `!kernel/logs/w25-futex/
    **/*.{log,txt}`; authored files ASCII; the impl pin
    file carries 8 #[test] fns and the row records "8
    tests"; zero diff3 residue outside corpus blobs.

## Findings

### F-W25FU-REV-1 (nn): the failure-path prose misdescribes the persona's emit discipline -- the stage mark is NOT skipped, and only three stages can abort at all

docs/tracku/W25_FUTEX.md :87-89 claims the counted marks are
"emitted AFTER each stage's own rc check -- on failure the
stage mark is skipped, a `w25fu <stage> fail` abort line
emits, and the persona parks; every counted mark is a
singleton on the wire". The sidecar's GATES section makes
the same claim in different words: a fail line "IS the
stage's terminal line -- aborts park the persona ... the
census counts it as the stage it aborted on".

Falsified by tools/linux-guest/src/w25-futex-init.c, three
separate ways:

- The stage mark is never skipped: every stage's
  `w25fu <stage> <fields> ok=N` line flushes unconditionally
  (map :328-332, crt :361-367, unm :511-515 -- the same
  shape as all ten non-aborting stages). On failure the
  wire carries the ok=0 mark AND THEN `w25fu <stage> fail`
  (`if (!ok_map) { w25_mark("... map fail"); park(); }`
  :333-335 and identically for crt/unm). The abort's real
  wire shape is mark-then-fail, not mark-skipped.
- Only three of the thirteen stages carry an abort site at
  all (map :333, crt :368, unm :516). For ini/ega/ewk/tmo/
  wak/prv/ext/zro/cnt/all there is no `fail` emit and no
  park -- a failed rc check emits the ok=0 mark and the
  persona CONTINUES to the next stage (the `all` aggregate
  would carry the 0). "the persona parks" is false for ten
  of thirteen stages.
- Consequence the prose gets wrong twice: the unguarded
  `contains("w25fu <stage> ")` census arm fires on the fail
  line (stage prefix then "fail" -- the deliberate aliasing
  the sidecar names) AND on the already-emitted ok=0 mark,
  so an aborted stage counts TWICE, not once -- the "each
  stage exactly once" / "singleton" rationale both surfaces
  rest on holds only because the run went green.

The recorded evidence is untouched (zero fails, every mark
a singleton, green wire) and the impl pin is honest -- it
pins exactly the three real fail sites and the unguarded
arms. The defect is prose-only, in the failure contract's
description.

FIXED state: the doc + sidecar describe the true wire shape
-- the mark emits with ok=0 BEFORE any fail line; fail +
park exist only at map/crt/unm; a failed stage's census
count is 2 under the deliberate alias, not 1. Pin:
`defect_n_w25fu_rev1_fail_mark_not_skipped`.

## Gates

- `bash tools/check-abi-freeze.sh` rc=0 (ambient
  A-IPC5-1-ABSOLUTE-DEADLINE wording FAIL line identical to
  the sibling lane's record; the gate's own verdicts PASS:
  all 74 manifest-touching transitions amendment-covered,
  frozen surface identical).
- `cargo +nightly-2026-09-02 check -p vmm_smoke --target
  x86_64-unknown-none` clean (pre-existing warnings only);
  `cargo +nightly-2026-09-02 check -p init --target
  x86_64-unknown-none` clean.
- FEATURED union ELF verbatim rebuild clean at all three
  tree states (see stage-span-measure.txt).
- The review's own scoped pin suite: green on the
  re-derivation pins; the `defect_n_w25fu_rev1_*` pin is
  expected-red until a corr lane heals the prose.
- `rustfmt --edition 2021` on this lane's authored pin file
  only; US-ASCII on every authored file.

## Evidence

`kernel/logs/rev-w25-futex/`:
- `evidence-slices.log` -- carrier sha/lines/teardown, all
  seventeen needle offsets verbatim, the hush marks, the
  13-singleton census, zero fails, zero panics, the foreign
  census lines.
- `source-audit.log` -- emit-after-check per stage, the
  three abort sites, door call-site counts, the census
  machinery (decls/arms/dec_field/print order), zero w25fw
  arms, the uapi constants.
- `pack-rerun.txt` -- mode 100755 + both shas byte-exact.
- `host-probe.txt` -- the probe source + the PASS output
  (wkr=1 / wkr2=1 kernel waiter counts; the CAS-published
  ctid join resumed by the exit clear+wake).
- `stage-span-measure.txt` -- the three-way FEATURED ELF
  rebuild (base dc9e2373 142 / lane dc2b8661 / merged
  dc2b8661) + the demand arithmetic.
- `sidecar-literals.txt` -- 17/17 declared offsets verbatim,
  all four shas byte-exact.
- `abi-freeze.txt` -- the gate output.

Sidecar: `kernel/logs/solo-integration/rev-w25-futex.cmd.txt`.

## Corrective addendum (corr-w25-futex)

Lane `corr/w25-futex` (branched off
`origin/wave1/integration` tip `287bcffe5` -- the tip
carrying this review's own merge `da24abf2e`, so no fuse
was needed) closes the review's single finding. The frozen
`defect_n_w25fu_rev1_fail_mark_not_skipped` pin asserts the
healed state; it holds at this lane's head. Closure keyed
to the FIXED clause verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25FU-REV-1 | CLOSED | the lane doc's and impl sidecar's failure-path prose now describes the persona's true emit discipline: every stage mark flushes carrying ok=0 BEFORE any `w25fu <stage> fail` line (mark-then-fail, never mark-skipped); fail + park exist only at the map/crt/unm stages -- the other ten stages carry no abort site and continue past a failed check; and under the deliberate `contains("w25fu <stage> ")` census alias an aborted stage counts TWICE (the ok=0 mark plus the fail line), so the singleton/each-once rationale is scoped to the green wire -- re-derived live against `tools/linux-guest/src/w25-futex-init.c` (the three abort sites sit after their mark flushes) and the 26 unguarded census arms in `vmm_smoke/src/linux_leg.rs` |

Defect pins:
`defect_n_w25fu_rev1_fail_mark_not_skipped` in
`kernel/tests/r01a-host/src/r_rev_w25_futex.rs` -- flips
green lane-side (paired base-vs-head suite comm, verbatim
under `kernel/logs/corr-w25-futex/`).
