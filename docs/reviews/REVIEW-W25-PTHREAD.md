# REVIEW: w25-pthread (hostile re-derivation)

Lane under review: `w25-pthread` (`feat/w25-pthread`), merged
into `wave1/integration` at `9a5f0d61d` (PR #424; merge parents
`1e79969eb` main-side + `fc6efa04f` lane-side). The merge
message declares integrator heals folded into the merge commit:
"`Loader carries lane-tip FEATURED measure verbatim (124
PT_LOAD 100+13+11, demand 141, band 4029) in a Re-aim
(w25-pthread) provenance block; union demand already 143 ->
band holds 4031" and "r_w25_pthread pin needle re-aimed
4029 -> 4031". Review base is the merge tip `9a5f0d61d`; this
lane is `rev/w25-pthread`.

Review doc convention: every substantive claim in the impl doc
(`docs/tracku/W25_PTHREAD.md`), the TRACK-U `| w25-pthread |`
row (:1229), the impl sidecar
(`kernel/logs/solo-integration/w25-pthread.cmd.txt`), the impl
pin (`kernel/tests/r01a-host/src/r_w25_pthread.rs`), the lib.rs
END decl comment, and the merge message itself was re-derived
against the committed carrier
`kernel/logs/w25-pthread/carrier-release.host-smp1-m768.log`
(111,378 lines, sha256
`7c79d692684fef6db2654bd00d6fbb83de2779e35ee44f9957eac6a8849e7efd`)
and the merged sources. Evidence extractions:
`kernel/logs/rev-w25-pthread/`.

## VERDICT: REVISE -- 0 critical / 1 major / 4 minor / 1 note

The lane's evidence is genuine: every stage mark is on the
carrier verbatim, in order, exactly once; the mechanism each
mark claims is the real one in the merged persona code; the
leg's census recounts the raw marks exactly; the production
scope is exactly the declared five files with zero
kernel/src/libveridian bytes; and the single-emitter emit
discipline is honest. No fabrication, no impossible evidence.

The one major: the merge's own record is false. Its message
declares two heals -- the `Re-aim (w25-pthread)` provenance
block on loader.rs and the `4029 -> 4031` pin-needle re-aim --
and neither landed: the merge kept the main-side loader line
verbatim (`limit: 4031`, chain ending at w25-file-mmap, no
pthread block) and the impl pin still asserts the lane-side
`limit: 4029`. `stage_span_reaimed` fails at the merge tip
("loader.rs missing limit: 4029"); the merged lane ships a red
pin. Integrator-owned.

Four m-class record defects: the mutex-door header comment
still narrates the disproven sched_yield-inside-lock mechanism
(the hold is a 1ms nanosleep); the doc's det quote carries
child A's tid (375) against the wire's `tid=376`, defeating
its own "distinct" claim; four surfaces miscite the census
exclusion set as crt/jn/det where the leg excludes the
abort-capable map/crt/unm; and the "TLS parity in each child"
/ "verified three ways" claim is unearned for detached child
B, whose fs/fs0/mgc are recorded but never checked or printed.

One n-class imprecision: the doc's wire-order prose inserts a
ghost `leg` mark between crt and jn (no `w25pt leg` stage mark
exists).

A. Carrier identity + teardown -- SOUND
---------------------------------------

`.cmd.txt` record: `iter1_terminal_marker=observed`,
`iter1_log_sha256=7c79d692...a9e7efd`, `marker_misses=0`,
`exit_status=0`, `mode=linux-guest-carrier`, `smp=1`,
`memory_mib=768`, `backend=nested-VMX-KVM-Intel`, features
`r02b-i1-logical-topology,pci-program,iommu-program-confirm,
hypervisor`. The log itself is 111,378 lines and closes with
the teardown census `[vmm_smoke] w25pt done: map=1 tl0=1
crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1` (:111370) and
`[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` (last
line). The shipped member is the FEATURED VMM build (the
loader provenance's `--features w22-virtio-console`):
the hvc0 door's census `[vmm_smoke] w24hvc0 done: cmdst=34`
is on the wire (:41336, :111355). Zero kernel faults/BUG/
panic marks (the only `fail`/`fault`/`BUG` substrings in the
log are named stages and dictionary words, checked one at a
time).

B. Mark chain + wire order -- VERIFIED VERBATIM
---------------------------------------------

Eleven persona stage marks, each exactly once, in the doc'd
order, all `[guest] veridian-ldd guest:`-prefixed:

    :32974 w25pt init pid=1 ppid=0
    :34670 w25pt map stk=00007f72c97dd000 shm=00007f72c97dc000 ok=1
    :37291 w25pt tl0 set=0000000000405130 got=0000000000405130 fs0=0000000000405130 mgc=4d41494e5f544c53 ok=1
    :38448 w25pt crt tid=375 ptid=375 ok=1
    :56315 w25pt jn waits=1 woke=1 ctid=0 ret=90 done=1 ok=1
    :58144 w25pt mtx waits=111 waitr=111 wakes=600 waker=111 ctr=600 ok=1
    :60456 w25pt tls tid=375 fs=0000000000405120 fs0=0000000000405120 mgc=a110cacedf000001 ok=1
    :61898 w25pt det done=1 ctid=0 tries=0 tid=376 ok=1
    :63506 w25pt shm a=00000000a5a5a5a5 b=000000005b5b5b5b ok=1
    :64278 w25pt unm rc=0
    :66216 w25pt all map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1 ok=1
    :111370 [vmm_smoke] w25pt done: map=1 tl0=1 crt=1 jn=1 mtx=1 tls=1 det=1 shm=1 unm=1

init < map < tl0 < crt < jn < mtx < tls < det < shm < unm <
all < census -- increasing byte offsets, verified. Exactly 11
`w25pt ` marks and 12 `w25pz ` diagnostics (printk-mute,
echo-off, mounts, legP arm/gate/i=x5/done, dbg tid=). Zero
`w25pt fail` marks; zero `w25pt leg` marks (see
F-W25PT-REV-5 for the doc's ghost entry).

C. Clone door -- VERIFIED
-------------------------

`w25_clone(W25_CLONE_PTHREAD_FLAGS, child, sp, &ptid, &ctid,
tls)` rides uart.h's five-arg wrapper (rdi flags, rsi
child_stack, rdx parent_tidptr, r10 child_tidptr, r8 tls --
the doc's ptid@rdx ctid@r10 tls@r8 layout). The flag set is
the NPTL create set verbatim: VM|FS|FILES|SIGHAND|SYSVSEM|
THREAD|SETTLS|PARENT_SETTID|CHILD_CLEARTID = 0x3d0f00. Both
children clone with the SAME flag set (kind dispatched off
`w25pt_pend`, sequential creates -> race-free). The
split-ctid door: the kernel's PARENT_SETTID store fills ptid
at create (wire `crt tid=375 ptid=375` -- identical values,
verified); ctid starts -1 and the parent CAS-publishes the
tid into it (`__sync_val_compare_and_swap(&ta->ctid, -1,
rc)`), keeping ptid as create-side evidence while the join
slot stays a live value until the kernel's exit clear.

D. Futex mutex -- VERIFIED, and really contended
------------------------------------------------

`w25pt_mtx_lock`: cmpxchg fast path (`__sync_val_compare_
and_swap(&w25pt_mtx_word, 0, 1)`), kernel
`FUTEX_WAIT_PRIVATE` when held, `waits` counting every issued
wait and `waitr` the slept-and-woke (rc==0) subset.
`w25pt_mtx_unlock`: store 0 + `FUTEX_WAKE_PRIVATE`, `wakes`
every wake call, `waker` the rc>0 hits. The load-bearing
mechanism is the 1ms `w25_nanosleep(0, W25PT_HOLD_NS)` INSIDE
the critical section: the holder leaves the runnable set, so
the peer provably runs inside the hold, fails the cmpxchg,
and parks on the futex word for real. The persona's own
comment records that a sched_yield in the same spot let the
running leg race all 300 iterations before the peer was
scheduled (waits=0) -- the yield mechanism was disproven
before the carrier shipped (see F-W25PT-REV-2 for the stale
header surface). The gate puts both threads inside the leg
before iterating. Carrier: `mtx waits=111 waitr=111 wakes=600
waker=111 ctr=600 ok=1` -- 111 real park/wake pairs, exact
2*300 counter, zero lost updates on UP. The `w25pz legP
i=0 c=72 slp=71 wt=0 wrd=1` line (:41291) shows the child
inside the parent's first hold -- the asymmetric alternation
the doc describes.

E. Join rendezvous -- VERIFIED
------------------------------

Child A parks on `w25pt_join_in` (shared `FUTEX_WAIT`) until
the parent publishes; the parent polls `ta->ctid` with
`FUTEX_WAIT` (shared) -- the kernel's exit wake on
CLONE_CHILD_CLEARTID is issued mm-shared-keyed, which the
code documents verbatim ("a private wait sleeps through the
exit wake forever"); the child's 200ms exit tail holds the
slot live until the parent's first wait registers. Carrier:
`jn waits=1 woke=1 ctid=0 ret=90 done=1 ok=1` -- one real
registered futex sleep released by the kernel's clear+wake;
the recorded ret is the child's 0x5a.

F. Detached drain -- VERIFIED
------------------------------

Child B clones with the same flag set (det=1 via kind), never
joined: it writes shm[8], sets `w25pt_det_done`, FUTEX_WAKEs
the rendezvous, exits. The parent waits the rendezvous
(shared WAIT on the same word) then bound-polls `tb->ctid`
(100000 yields -- yield OUTSIDE any critical section, fine).
`ok_det` requires the kernel-drained slot, not just the wake:
`rc > 0 && ptid == rc && det_done == 1 && ctid == 0 && tid ==
ptid && done == 0` (B's record done flag deliberately unset;
the rendezvous word carries the signal). Carrier: `det done=1
ctid=0 tries=0 tid=376 ok=1` -- the clear had already landed
when polled (tries=0), tid 376 distinct from A's 375.

G. TLS parity -- VERIFIED WHERE CLAIMED, with one overclaim
-----------------------------------------------------------

Main thread: `ARCH_SET_FS(&w25pt_tls_main)` then
`ARCH_GET_FS` readback + inline `fs:0` self-word + `fs:8`
magic, all three conjuncted into `ok_tl0`; carrier
`tl0 set= got= fs0= mgc=4d41494e5f544c53` ("MAIN_TLS").
Child A: the same three-way proof -- `ta->fs` (GET_FS),
`ta->fs0` (inline load), `ta->mgc` (fs:8 magic) verified
`== &w25pt_tls_a`/`W25PT_MAGIC_A`; carrier
`tls tid=375 fs= fs0= mgc=a110cacedf000001`.
Child B: `t->fs`, `t->fs0`, `t->mgc` are RECORDED
(init.c:405-408) but never verified -- `ok_det` checks clone
rc + ptid/tid/done/ctid only -- and never printed (the det
mark has no fs/mgc fields). See F-W25PT-REV-6.

H. MAP_SHARED + munmap -- VERIFIED
-----------------------------------

One `MAP_SHARED|MAP_ANONYMOUS` page: child A stores
`shm[0] = 0xa5a5a5a5`, child B stores `shm[8] = 0x5b5b5b5b`;
the parent reads both back byte-exact after both threads
provably exited. `unm rc=0` (both regions). Carrier verifies.

I. Census machinery -- VERIFIED
--------------------------------

Nine `w25pt_*` counters (map..unm; `init` and `all` are not
counted stages), each scanned in the THR-line arm AND the
tail-flush mirror (`w25pt_map += 1` x2 sites, same for the
others). The `w25pt done:` print names every counter once;
the teardown census recounts the raw marks exactly (1/1 per
stage). The exclusion set is the three ABORT-capable marks --
`map fail`, `crt fail` (which also fires from the detached
clone's failure path), `unm fail` -- excluded at both
counting sites; `jn`/`det` never emit fail marks. See
F-W25PT-REV-4 for the four miscited surfaces.

J. Emit discipline -- VERIFIED
------------------------------

Single-emitter is real: child A writes `w25pt_dbg_a[]` +
record fields and never calls an emit; child B records
tid/fs/fs0/mgc + shm[8] + det_done and never emits; every
COM1 line is parent-rendered (the `w25pz legP i=` lines quote
the child's `dbg_a[0]` as `c=`). `w25pz` is the uncounted
diagnostic prefix; the census counts only `w25pt ` marks.

K. Impl record surfaces + scope -- VERIFIED
--------------------------------------------

Doc `docs/tracku/W25_PTHREAD.md`; sidecar
`kernel/logs/solo-integration/w25-pthread.cmd.txt` (VERDICT +
runner record); impl pin 8 tests; TRACK-U `| w25-pthread |`
row; lib.rs sorted MODS/ROWS + END decl; `.gitignore`
`!kernel/logs/w25-pthread/**/*.{log,txt}` carveouts; loader
arm cell `"init/src/loader.rs" => 5_246` (zero loader line
growth this lane -- true). P1..P2 (`eb86f8ab9..fc6efa04f`)
production-path delta is exactly `init/src/loader.rs` +
`vmm_smoke/src/linux_leg.rs` + the persona trio
(pack/uart.h/init.c): ZERO kernel/src/libveridian bytes.

L. Findings
-----------

F-W25PT-REV-1 (M): merge dropped the lane's loader.rs
    `Re-aim (w25-pthread)` provenance + never re-aimed the
    impl pin's stage_span needles. The lane tip @fc6efa04f
    carried `limit: 4029` + the inline `/* Re-aim
    (w25-pthread): ... 124 PT_LOAD (100+13+11), demand 141,
    band 3888..4029 ... */` chain entry; the merge kept the
    main-side line verbatim (`limit: 4031`, chain ending at
    w25-file-mmap, NO pthread block). The merge message
    declares both heals as done -- neither landed:
    `r_w25_pthread::stage_span_reaimed` fails at the merge
    tip ("loader.rs missing limit: 4029"). Committed tree
    red + false merge record; integrator-owned.
    FIXED: loader.rs carries a `Re-aim (w25-pthread)`
    provenance block AND the impl pin asserts `limit: 4031`.

F-W25PT-REV-2 (m): stale yield-mechanism claim on two
    surfaces -- `w25-pt-uart.h`'s mutex-door comment says the
    contended waits are "real sleeps because each holder
    sched_yields inside the critical section", and the lib.rs
    END decl comment narrates "the first yield-inside-lock
    handoff". The mechanism the carrier measured is
    `w25_nanosleep(0, W25PT_HOLD_NS)` inside the CS; init.c's
    own comment records the yield path was disproven (running
    leg raced all 300 iterations, waits=0). FIXED: both
    surfaces name the nanosleep mechanism.

F-W25PT-REV-3 (m): doc proves-prose quotes `det done=1
    ctid=0 tid=375` -- the wire's actual line is `det done=1
    ctid=0 tries=0 tid=376 ok=1`. The quoted tid is child A's
    own (375 == crt tid == tls tid), so the quote offered as
    evidence for "distinct" names the wrong child and drops
    the tries/ok fields. FIXED: the quote matches the wire.

F-W25PT-REV-4 (m): exclusion-set miscite on four surfaces.
    The lane doc's census section narrates "the three
    rc/verdict-carrying stages (crt/jn/det ...) each exclude
    their crt fail/jn fail/det fail abort marks in BOTH
    counting sites"; the impl sidecar says "crt fail/jn
    fail/det fail abort marks excluded"; the TRACK-U impl
    row says "crt/jn/det fail-mark exclusions x2"; the
    lib.rs END decl comment says "each rc-carrying stage's
    `fail` mark excluded". The leg excludes the abort-
    capable `map fail`/`crt fail`/`unm fail` at both sites;
    jn/det never emit fail marks. FIXED: every carrying
    surface names the real set.

F-W25PT-REV-5 (n): doc wire-order prose inserts a ghost
    `leg` mark ("init < map < tl0 < crt < leg < jn < ...").
    No `w25pt leg` stage mark exists (the leg is census
    machinery); the impl pin's own order comment is correct.
    FIXED: the order names only the eleven real marks.

F-W25PT-REV-6 (m): TLS-verification overclaim for detached
    child B. The impl pin docstring claims "installed
    per-thread through clone's arg5 and verified three
    ways"; the doc claims "TLS parity in each child" and
    goal-prose "on both kinds of thread". B's fs/fs0/mgc are
    recorded (init.c:405-408) but never verified (`ok_det`
    checks rc/ptid/tid/done/ctid only) and never printed --
    a corrupted clone-installed fs in B changes no verdict
    and no wire field. FIXED: B's TLS is checked, or the
    claim is scoped to the verified threads.

M. Checked and waived
---------------------

- `w25pz dbg tid=375 itr=300 gate=2 wrd=0 ctr=600 wts=111
  ctid=375 jin=0` (:54673): parent-side debug print BEFORE
  the join publish (jin=0) -- consistent with the emission
  order, not a defect.
- doc's "mmap a 64KiB child stack": each child stack IS
  64KiB (W25PT_STACK_LEN 65536); the mapping is one 128KiB
  private arena (2*W25PT_STACK_LEN) covering both. The doc
  under-describes the arena shape but the claim it makes is
  true; not pinned.
- `ok_det`'s `tb->done == 0` conjunct: B's record done flag
  is intentionally unset (the `w25pt_det_done` rendezvous
  word carries the signal); consistent by design.
- `w25pt unm rc=` prints 0/1 not errno -- documented shape,
  consistent.
- uart.h "the child proves it two ways" vs the doc/pin
  "three ways": the header's TLS comment folds fs:8 into
  the inline-load way; the reads named are the same three.
  Waived as phrasing.
- Host `taskset -c 0 waits=599` / "carrier: waits=0
  waker=0" yield-run numbers: recorded narrative of prior
  runs, identical across doc/init.c/tracker; not
  re-derivable from this carrier, not contradicted.
- `det tries=0` semantics: bound-poll counted zero because
  the clear had already landed when first read -- consistent
  with the code.
- `.cmd.txt` features name the kernel-side set
  (`r02b-i1-logical-topology,pci-program,...`); the FEATURED
  VMM member is evidenced in-log by the w24hvc0 census.
- Merge-heal bookkeeping (`Loader arm stays 5_246`):
  verified true -- zero loader line growth.
- Carrier log is the same run the sidecar records (sha256,
  terminal marker, misses=0, exit 0).

N. Defect pins
--------------

Six `defect_*` expected-red pins in
`kernel/tests/r01a-host/src/r_rev_w25_pthread.rs` assert the
FIXED states above; they stay red until a corr lane heals
the impl surfaces. The thirteen green pins re-derive every
verified claim above and stay green on the unfixed tree.

Verdict: REVISE -- 0 critical / 1 major / 4 minor / 1 note.

## Corrective addendum (corr-w25-pthread)

All six findings are addressed on `corr/w25-pthread`
(branched off `1e5819442`, the `wave1/integration` tip
that is this review's own merge). Finding text above is
unchanged; the rows name where each correction landed.
Every fix is record-text on the declared surfaces -- a
comment on the persona door header, lane-doc prose, the
impl sidecar gloss, the TRACK-U impl row, and lib.rs
END-decl comments -- so no corrective carrier re-run is
owed: the emitted wire bytes on every exercised path are
byte-identical and the committed carrier stays the
runtime evidence under the frozen pins. Zero
`kernel/src`/`shared`/`init`/`libveridian` bytes and zero
`vmm_smoke` bytes; the `tools` delta is exactly the
w25-pt-uart.h comment fix.

| id | status | closure |
| --- | --- | --- |
| F-W25PT-REV-1 | CLOSED | Verified, integrator-owned: heal `d0d93906c` landed both halves the merge dropped -- `init/src/loader.rs` carries the `Re-aim (w25-pthread)` provenance block with the lane-tip FEATURED measure verbatim (124 PT_LOAD pages (100+13+11), demand 141, band 3888..4029, `band holds 4031`), and `r_w25_pthread::stage_span_reaimed` asserts the live union literal (`"limit: 4033"` at this tip). The defect pin itself stays red-by-shape: its re-anchors froze the review-time union literals (`limit: 4031` on the loader, `"limit: 4029"`/`"limit: 4031"` on the pin) and the w25-fifo-pipe union heal (`528b8c25d`) superseded the live band to 4033 (demand 145) -- every frozen literal is superseded and the pin's fixable surfaces sit outside the corr record domain. Re-derived in `corr_rev1_heal_verified` (the loader's live `limit:` literal extracted and required verbatim in the pin). |
| F-W25PT-REV-2 | CLOSED | `tools/linux-guest/src/w25-pt-uart.h` narrates "each holder nanosleeps 1ms inside the critical section (W25PT_HOLD_NS)" and records the yield variant as disproven ("a sched_yield in the same spot was disproven -- the running leg raced all 300 iterations before the peer was ever scheduled"); the w25-pthread lib.rs END decl says "nanosleep-inside-lock handoff" and the rev decl's defect narration reads "the in-CS sched_yield mechanism the 1ms nanosleep replaced". Re-derived in `corr_rev2_nanosleep_mechanism_named` (init.c `W25PT_HOLD_NS 1000000ul` + `w25_nanosleep(0, W25PT_HOLD_NS);` re-anchored unchanged; no yield-inside-lock narration remains on lib.rs). |
| F-W25PT-REV-3 | CLOSED | `docs/tracku/W25_PTHREAD.md` quotes the wire line verbatim -- `det done=1 ctid=0 tries=0 tid=376 ok=1` (tid 376 = detached child B, `tries=0` carried) -- and the surrounding prose names child B by tid. Re-derived in `corr_rev3_det_quote_wire_verbatim` (the carrier's det line and `crt tid=375 ptid=375` each occur exactly once). |
| F-W25PT-REV-4 | CLOSED | All four carrying surfaces name the real exclusion set: the lane doc's census section reads "`map fail`, `crt fail`, `unm fail` ... excluded in BOTH counting sites (jn/det never emit fail marks at all, and `crt fail` also fires from the detached clone's failure path, so the exclusion is per-mark, not per-stage)"; the impl sidecar carries the same gloss; the TRACK-U impl row names "`map fail`/`crt fail`/`unm fail` abort-mark exclusions x2"; the w25-pthread lib.rs END decl names "the abort-capable `map`/`crt`/`unm` `fail` marks excluded at both sites" and the mmap-fault sibling decl's identical phrasing was reworded "each" -> "every" to clear the flat-checked literal. Re-derived in `corr_rev4_exclusion_set_named` (the leg's three exclusions re-anchored at both counting sites). |
| F-W25PT-REV-5 | CLOSED | `docs/tracku/W25_PTHREAD.md` wire order names only the eleven real stage marks -- init < map < tl0 < crt < jn < mtx < tls < det < shm < unm < all < census. Re-derived in `corr_rev5_wire_order_real_marks` (`w25pt leg ` occurs zero times on the carrier and in the persona). |
| F-W25PT-REV-6 | CLOSED | The claim is scoped to the verified threads on both surfaces: the doc's goal line reads "TLS parity on the threads the leg verifies (the main thread and joinable child A)" and its parity paragraph discloses "Detached child B's fs/fs0/mgc are recorded into its shared task struct but not checked by the leg (`ok_det` gates on the clone rc, ptid/tid/done/ctid)"; the impl pin docstring reads "verified three ways on the threads the leg checks -- the main thread and joinable child A (... detached child B's fs/fs0/mgc are recorded but unchecked)". Verification code unchanged -- the closure is claim scope; `corr_rev6_tls_claim_scoped` re-anchors the record-only writes (`t->fs0 = w25_fs0();`, `t->mgc = w25_fs8();`) and the absence of `tb->mgc`/`tb->fs` verifies. |

Defect pins: `defect_M_w25pt_rev1_loader_provenance_lost`,
`defect_m_w25pt_rev2_yield_mechanism_stale`,
`defect_m_w25pt_rev3_det_quote_wrong_tid`,
`defect_m_w25pt_rev4_exclusion_set_miscite`,
`defect_n_w25pt_rev5_wire_order_leg_mark`, and
`defect_m_w25pt_rev6_tls_b_unverified` assert the corrected
states. Rev2 through rev6 flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_pthread.rs`; rev1
stays red-by-shape -- its frozen review-time literals were
superseded by the w25-fifo-pipe union re-aim and its
fixable surfaces (the frozen pin file, `init/src`) sit
outside the corr record domain; the finding's semantic
obligation is verified cured per the row above.

## Carrier supersession note (corr-w25-ptrace)

Written after the findings and the corrective addendum
above; nothing in them was edited. The committed carrier
cited throughout this review (111,378 lines, sha256
`7c79d692684fef6db2654bd00d6fbb83de2779e35ee44f9957eac6a8849e7efd`)
was re-emitted by `corr-w25-ptrace` closing
`F-W25PT-REV-1` of `rev-w25-ptrace`: the ptrace union
leg's census `ini`/`all` needles (`w25pt init `/`w25pt
all `) aliased this persona's banner emits verbatim, and
the frozen defect pins fixed the needles, so the foreign
emits moved -- `w25pz init pid=` / `w25pz all map=`
(the personas' own uncounted-aux prefix; no census arm
counts `w25pz`). The re-emitted carrier is 111,388 lines,
sha256 `9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a`,
with the new run's own tids (374/375, not 375/376) and
mmap addresses (`00007fb56568*` not `00007f72c97d*`);
every counted mark is verbatim at shifted line numbers,
and the ptrace census prints `ini=0 ... all=0` on this
carrier now (:111380). Consequence recorded in that
lane's addendum: this file's `defect_m_w25pt_rev3`
re-anchor cites the superseded wire's tid=376 literal --
unsatisfiable post-heal, red at both paired ends; the
finding it carries is verified-cured (the lane doc quotes
the live wire). The mark quotes above describe the
review-time carrier faithfully; the live cites moved in
`docs/tracku/W25_PTHREAD.md` and
`kernel/logs/solo-integration/w25-pthread.cmd.txt`.
