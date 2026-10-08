# Review: w25-kcmp (merge 9493ffe59 into wave1/integration)

Hostile independent review of the w25-kcmp impl delivery
(PR #646). Merge: 9493ffe59 "Merge w25-kcmp into
wave1/integration" (parents 758225bc2 + aa6264cee, 22 files
+114530/-3). Reviewer: rev/w25-kcmp leg, branched AT the
merge tip. Method: every impl number re-derived from source,
evidence, and live re-runs -- nothing taken on trust.

VERDICT: REVISE -- 0C/2M/3m/0nn

The machinery is sound: the ELF measure is byte-exact, the
carrier ledger reproduces, the kcmp semantics re-run true on
6.8.0-1061-aws, the bzImage config claim is byte-exact, and
the census graft is honest code. The defects are narrative
and evidence-integrity: two surfaces ship a falsified
counter type, the doc attributes a test case to the wrong
stage, the probe log fabricates a per-family strace
decomposition and narrates evidence content that does not
exist, and the committed strace is a filtered artifact
presented as the raw envelope output.

## Re-derived TRUE (verified, not trusted)

- FEATURED ELF measure: rebuilt with the verbatim RUSTFLAGS
  recipe (`--features w22-virtio-console`,
  nightly-2026-09-02). sha256
  `7f6b463fc23a0ea2f7be973542f0a8df162ccc1600b4e7484119249f5d4402a4`
  matches the loader clause byte-exact. PT_LOAD pages
  161+17+11 = 189; demand 189+18+1 = 208 == armed 3888..4096
  band exactly. (elf-remeasure.txt)
- Carrier log: sha256 cf8756a2.. == recorded
  iter1_log_sha256; all 32 `w25kp` marks singleton ok=1;
  `w25pk done:` :109821 -> `w25kp done:` :109822 strictly
  after; cnt ledger kc=37 ep=2 op=2 ch=2.
  (evidence-slices.log)
- Host re-probe on 6.8.0-1061-aws (the same kernel):
  persona rebuilt with the documented dry patch, run under
  the documented strace envelope; all 32 stage verdicts and
  the 37/2/2/2 ledger reproduce. Ordering rcs rotate 1<->2
  between runs exactly as the doc discloses ("rc>0 class
  only") -- the committed dry-run.out is an authentic
  different-boot capture. (host-reprobe.{out,strace})
- kcmp(2) semantics: self rc=0 / fork ordering / CLONE_*
  flips / -ESRCH -EINVAL -EBADF -ENOENT -EFAULT classes all
  re-verified live; wait4 ECHILD for the non-waitable clone
  sibling reproduced; `epc rc=0 st=0` is literal-honest
  (st initialized 0). (kernel-semantics.txt)
- bzImage kallsyms: gzip stream at byte offset 16057,
  33,856,000B decompressed, __x64_sys_kcmp +
  __x64_sys_epoll_create1 + __x64_sys_epoll_ctl all present.
  KERNEL CONFIG DELTA = NONE claim verified. Alpine
  6.6.14-0-virt provenance labeled honestly everywhere --
  no 'buildroot' fabrication. (kernel-semantics.txt)
- Firstness: zero `kcmp` mentions anywhere in
  tools/linux-guest/src + vmm_smoke/src +
  kernel/tests/r01a-host/src at base 758225bc2 -- first
  dedicated nr-312 surface claim TRUE.
- Wire tag divergence `w25kp` (not `w25kc`): collision with
  merged w25-keyctl census, disclosed in TRACK-U + pin
  header + sidecar. Honest.
- Census graft: `[AtomicU16;36]` counters, `#[unsafe(
  link_section=".data")] [u8;127]` packed stage blob, shared
  `w25kp_arm` prefix-scan called bare at both uart sites,
  `w25qc_dec_field` reuse for kc=/ep=/op=/ch= into
  CTRS[32..35], loop-driven `w25kp done` after `w25pk done:`.
  Counting correctness: every counted mark emits only after
  its own rc check; `w25kp fail <s>` can never alias a stage
  (prefix+space match against the blob tokens).
- Bookkeeping shape: `pub mod r_w25_kcmp;` at lib.rs END,
  sorted MODS + sorted ROWS `| w25-kcmp |`, TRACK-U END row,
  .gitignore +2 negations, loader arm-hold cell grafted on
  the frozen mega-line. Zero kernel/src/shared/libveridian/pm
  bytes. No diff3 residue.
- strace syscall skeleton: the committed dry-run.strace's
  kcmp x37 / epoll pair / fork / clone / pipes / dup2s /
  wait4-ECHILD / exit_group reproduce line-for-line under
  normalization -- the skeleton is genuine (the defect is
  what was stripped around it, F-4).

## Findings

### F-W25KP-REV-1 [M] Census counter type falsified in doc + TRACK-U

docs/tracku/W25_KCMP.md:168 and the TRACK-U row
(TRACK-U-NATIVE-USERLAND.md:1493) both describe the graft as
`static W25KP_CTRS: [AtomicU64; 36]`. The merged code
(vmm_smoke/src/linux_leg.rs:15073) is `[AtomicU16; 36]` --
and the impl's own pin file (r_w25_kcmp.rs:170) asserts
AtomicU16. The falsification is not cosmetic: the lane's
headline is the fence arithmetic, and the .data budget only
works with U16 -- blob 127B + counters 72B = 199B+pad fits
the 216B headroom; U64 counters alone would be 288B and the
graft would NOT fit the segment that holds demand at 208.
The doc's byte story is internally consistent only because
the code disagrees with it.

Pin: `defect_F_w25kp_rev1_ctrs_atomic_width` (expected-red
until corr flips the doc/row to AtomicU16).

### F-W25KP-REV-2 [m] Doc claims `slf` sweeps all eight types

docs/tracku/W25_KCMP.md:98-99: "the same-pid self battery:
all eight types against itself must be rc=0 except
EPOLL_TFD against a NULL slot pointer, which is -EFAULT".
The persona's slf loop is `for (i = 0; i < 7; i++)` -- seven
types (0..6); the wire mark `w25kp slf t=0000000` carries
seven zeros, and EPOLL_TFD cannot take a NULL slot in a
same-pid self battery anyway (a NULL slot there would be a
different shape). The EPOLL_TFD/NULL -EFAULT case the doc
describes exists -- at stage `epz` (init.c), not `slf`.
Coverage is real; the attribution is falsified.

Pin: `defect_F_w25kp_rev2_slf_eight_types` (expected-red).

### F-W25KP-REV-3 [m] Probe log's strace family decomposition falsified

kernel/logs/w25-kcmp/host-probe.log:194-196: "37 lines in
strace == cnt kc=37 (slf battery 8 + fork family 6 + fdl 3 +
clone family 6 + ded 2 + bty 2 + bix 2 + EPOLL_TFD 8 = 37)".
The strace itself (and my re-run) shows: dck 1 + slf 7 +
fork-family 6 + clone-family 6 + fdl 3 + ded 1 + bty 2 +
bix 2 + EPOLL_TFD 9 = 37. Two cells are wrong (ded 2->1,
EPOLL 8->9) and "slf battery 8" silently folds the dck
arming call into the slf count. The total survives only
because two errors cancel -- the decomposition a reader
would recount does not match the file it cites.

Pin: `defect_F_w25kp_rev3_strace_family_decomposition`
(expected-red).

### F-W25KP-REV-4 [M] Committed strace is filtered; probe log narrates absent content

kernel/logs/w25-kcmp/dry-run.strace is presented as the raw
output of `strace -f -e trace=kcmp,epoll_create1,epoll_ctl,
openat,open,clone,fork,dup2,pipe,wait4,write,exit_group`.
My re-run of the same source under that envelope shows every
`open(`/`write(` line stripped from the committed file:
open("/proc/sys/kernel/printk") + write(3,"0") (the mute),
open("/dev/ttyS0"), open("/dev/null") x3, dup2(1,300) kept
but all 41 write(300,...) mark emits gone, pipe protocol
bytes 'R'/'K'/'O'/'X'/fd-write gone. Decisive internal
inconsistency: :93 records `dup2(7, 20)` which presupposes
`open("/dev/null") = 7` -- absent. The skeleton is genuine
(normalized diff clean modulo pids; see
strace-skeleton-diff.txt) but the artifact is filtered and
presented as raw.

Compounded by host-probe.log:198-202, which narrates the
stripped content as present: "the strace's /dev/null lines
include the persona's open plus namespace startup noise" --
the file contains ZERO /dev/null lines. Same passage
fabricates the op=2 attribution as "the fdl child's served
open + the epe non-epoll door": the child's served open is
raw `w25_open` (init.c:399, untallied) and no open call
exists in the epoll family; op=2 is init.c:384 (frk d0) +
init.c:509 (fdl pf).

Pin: `defect_F_w25kp_rev4_strace_filtered_and_narrated`
(expected-red).

### F-W25KP-REV-5 [m] TRACK-U misnarrates `epc` as an epoll_ctl door

TRACK-U row :1493 calls epc the "cross-pid epoll_ctl
cooperation proof". No epoll_ctl executes at epc -- the
ledger's ep=2 is entirely eph (epoll_create1 + epoll_ctl at
init.c:629/:637). epc is a pure cross-pid
kcmp(sp,self,EPOLL_TFD,tp[0],&sl) compare whose rc=0 works
because the clone sibling shares FILES (the parent's efd
registration resolves in the sibling's table). The shipped
source comment (:79) states the honest mechanism; the row's
phrase invents a call that never happens.

Pin: `defect_F_w25kp_rev5_epc_epoll_ctl_misnarration`
(expected-red).

## Evidence tree (kernel/logs/rev-w25-kcmp/)

  elf-remeasure.txt        FEATURED ELF rebuild record --
                           189 PT_LOAD / demand 208 / sha256
                           byte-exact vs the loader clause.
  host-reprobe.txt         re-probe narrative + verdicts.
  host-reprobe.out         persona marks, this re-run.
  host-reprobe.strace      raw strace of the re-run
                           (unfiltered envelope).
  strace-skeleton-diff.txt normalized diff: committed
                           dry-run.strace vs re-run -- the
                           committed file minus every
                           open/write line.
  source-audit.log         stage-by-stage call audit with
                           line refs; census graft audit.
  kernel-semantics.txt     kcmp semantics table re-verified;
                           bzImage kallsyms byte-exact.
  evidence-slices.log      carrier slice map (line numbers).
  failed-base.txt /
  failed-head.txt          paired r01a-host FAILED lists,
                           base 758225bc2 detached vs this tip.
  headonly-comm.txt /
  healed-comm.txt          comm -13 / comm -23 of the above.
  paired-suite-base.log /
  paired-suite-head.log    suite tails for both legs.

## Paired suite comm

(base = detached first-parent 758225bc2; head = this review
tip; `cd /tmp && RUST_MIN_STACK=16777216
R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
cargo test --manifest-path <wt>/kernel/tests/r01a-host/
Cargo.toml --lib`)

base: 12217 passed / 1007 failed / 19 ignored (269.96s)
head: 12234 passed / 1014 failed / 19 ignored (299.65s)

Head-only reds (comm -13, 8 lines as executed):
  * r_rev_w25_kcmp::tests::defect_F_w25kp_rev1..5 -- this
    review's five authored expected-reds (corr targets).
  * r_corr_w25_bpf::tests::
    corr_rev1_statics_port_and_userfault_attribution --
    merge-owned frozen-surface drift: the reviewed graft
    edited the shared
    `use core::sync::atomic::{AtomicU64, Ordering}` line to
    `{AtomicU16, AtomicU64, Ordering}` (linux_leg.rs) and
    the corr-w25-bpf pin froze the old literal.
    Integrator-owned re-aim class, attributable to the
    merge content itself, not this review.
  * r_corr_w15_exception_delivery::tests::
    corr_rev3_bound_numbers_rederived +
    r_rev_w15_exception_delivery::tests::
    defect_n_w15ed_rev3_bound_numbers_rederived -- two
    foreign-lane stale-literal scans of the shared TRACKER
    file banning `"33,856"`: this review's own
    | w25-kcmp-rev | row recorded the real decompressed
    bzImage size "33,856,000B" and substring-tripped both.
    Not a merge defect; the row now reads 33856000B (same
    number, no false-positive collision) and both pins
    re-verified green after the reword. The comms/logs
    record the run as executed before the reword.

Base-only reds (comm -23, 1 line):
  r_rev_w20_pdptr_shadow::tests::
  zero_unowned_production_bytes -- the ambient merge-window
  pin: on a detached first-parent worktree, `git diff
  origin/wave1/integration..HEAD` exposes the reviewed
  merge's own window (the same trip the rev-w25-pkeys
  sibling recorded verbatim; not attributable).

No new red is attributable to w25-kcmp's machinery or to
this review's pins beyond the authored defect set.

## Non-defects checked and cleared

- Loader clause graft: integrator-owned mega-line, clause
  appended only; the clause's 189/208/7f6b463f claims all
  verify byte-exact against my own build. FROZEN surface
  respected -- no grafting by this leg.
- `epc ... st=0`: wait4(3)=ECHILD by design (clone sibling
  has no exit signal); st is the initialized sentinel, the
  wire prints it literally. Honest.
- w25pk zeros in the done line: pkeys persona is not packed
  in this initramfs; zero counters are the honest shape.
- Ordering rc 1-vs-2 drift between committed dry-run.out and
  my re-run: documented design (rc>0 class asserted), and it
  actually PROVES the committed .out is a real capture.
- Firstness: verified at base; mention-level kcmp strings in
  docs/headers correctly not counted.
- TRACK-U/sidecar/pin-file pin inventory vs reality: all 8
  impl tests exist and assert the true (AtomicU16) shape;
  census emit-after-own-check discipline verified in source.

## Corrective addendum (corr-w25-kcmp)

| id | status | closure |
|----|--------|---------|
| F-W25KP-REV-1 | CLOSED | `[AtomicU16; 36]` rewritten on both falsified surfaces (lane doc census paragraph + TRACK-U impl row); the byte-budget sentence re-derived honestly -- the u16 width (72B) is exactly why the blob + counters + pad fit LOAD3's 216B headroom. |
| F-W25KP-REV-2 | CLOSED | `slf` re-narrated as the 7-type sweep (init.c `i < 7`) on the lane doc + impl sidecar + TRACK-U row; the EPOLL_TFD/NULL -EFAULT case attributed to `epz` where it actually lives. |
| F-W25KP-REV-3 | CLOSED | host-probe.log decomposition re-derived from the regenerated raw strace: dck 1 + slf 7 + fork 6 + clone 6 + fdl 3 + ded 1 + bty 2 + bix 2 + EPOLL_TFD 9 = 37. |
| F-W25KP-REV-4 | CLOSED | strace regenerated unfiltered (raw envelope output -- /dev/null opens, dup2(1,300), all write(300,...) emits, exit_group(0) present); probe-log narration rewritten to the re-derived truth: `w25kp_open` tallies op=2 at init.c:384 + :509, the child's served open is raw `w25_open` :399 untallied. |
| F-W25KP-REV-5 | CLOSED | `epc` re-narrated as the pure `w25kp_kc(sp,self,EPOLL_TFD,tp[0],&sl)` cross-pid kcmp compare -- no epoll call runs at `epc`; `w25kp_ectl` fires only at `eph` (init.c:637). TRACK-U row + lane doc + impl pin `//!` header healed. |

Defect pins: `defect_F_w25kp_rev{1,2,3,4,5}_*` in
`kernel/tests/r01a-host/src/r_rev_w25_kcmp.rs` flip green
by the healed record surfaces themselves -- zero edits to
the review pin file, zero edits to this doc's findings
(this addendum is append-only), zero
kernel/src/shared/libveridian/pm/vmm_smoke bytes. Corr pin:
`kernel/tests/r01a-host/src/r_corr_w25_kcmp.rs`; corr doc:
`docs/tracku/CORR_W25_KCMP.md`.
