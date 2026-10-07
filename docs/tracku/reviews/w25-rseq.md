# rev-w25-rseq: hostile independent review of `feat/w25-rseq`

The merge under review is `c2f5983e4` ("merge w25-rseq into wave1/integration
(chronological union) -- first rseq(2) nr-334
e2e; demand 200 re-armed 4088 (183 PT_LOAD sha e8b3843e); heals
swept"), parents `c58b9028c` (integration, the paired-suite BASE)
and `2d8b4a51f` (lane tip). Review tree tip: `c2f5983e4` itself --
no integrator heals landed after this merge inside the review
window (origin/wave1/integration has since advanced to
`918a20999`, corr-w25-membarrier; the review tree intentionally
stays at the merge).

- lane doc `docs/tracku/W25_RSEQ.md`; carrier
  `kernel/logs/w25-rseq/carrier-release.host-smp1-m768.log`;
  impl pins `kernel/tests/r01a-host/src/r_w25_rseq.rs` (9
  tests); sidecar
  `kernel/logs/solo-integration/w25-rseq.cmd.txt`.
- Review-only surfaces: this doc,
  `kernel/tests/r01a-host/src/r_rev_w25_rseq.rs`, the lib.rs
  x3 admits (sorted MODS + sorted ROWS + END decl), the
  TRACK-U `| w25-rseq-rev |` END row, `kernel/logs/rev-w25-rseq/`
  evidence, `kernel/logs/solo-integration/rev-w25-rseq.cmd.txt`,
  and two .gitignore negations. ZERO production bytes
  (kernel/src, shared, libveridian, vmm_smoke, init/src,
  tools) -- the pins read them, never write them.

## VERDICT: REVISE -- 0C / 0M / 0m / 4nn

Every substantive claim re-derives byte-exact: merge identity,
carrier identity and wire, census machinery, persona call-site
count vs the on-wire ledger, kernel semantics vs upstream v6.6,
three-way FEATURED stage_span rebuild, pack determinism,
firstness, lane bookkeeping. Four record-surface mechanism
mislabels found; all nn (the wire verdicts they annotate are
themselves honest; each is a comment/doc-level misattribution
of what the kernel or the man page says). None touches the
carrier evidence, the census machinery, or the armed
stage_span cell.

## Re-derived TRUE (verified, not trusted)

### Merge identity + scope

`c2f5983e4` parents `c58b9028c` + `2d8b4a51f` (subject verbatim
above). The merge-side window `c58b9028c..c2f5983e4` = exactly
**64 files**, all lane surfaces: .gitignore, TRACK-U, W25_RSEQ.md,
init/src/loader.rs (the 4088 armed literal + the lane's clause),
the .cmd.txt sidecar + the carrier pair + the lane's own paired-
suite logs, host-probe.log, lib.rs, r_w25_rseq.rs (+792), the
integrator's stage_span needle sweeps on the earlier impl pins
(the `limit: 4088` re-arm chain, one +line each), pack script,
persona init.c + uart.h, and linux_leg.rs +210.

`git diff c58b9028c..c2f5983e4 -- kernel/src/ shared/ libveridian/
pm/` = **0 bytes**. init/src is loader.rs alone (1+/-1 line -- the
armed literal re-aim clause, the legit merge surface). The
linux_leg.rs +210 is exactly the w25rq census graft:
`w25rq_dec_field` fn (:11406), the 22-name decl block
(:14659-14681), 19 unguarded `contains("w25rq <stage> ")` arms at
BOTH parse sites (:20678-20736 THR-line drain + :27627-27685
tail-flush mirror), the rq=/crq=/ch= dec_field ledger parses
inside the cnt arm at both sites (:20731-20733, :27680-27682),
and the `w25rq done:` print (:31378) strictly after w25ha's
(:31304) and w25mb's (:31228). The remaining added lines are the
dec_field body, `print(" <name>=")` fragments, and braces -- zero
functional non-census lines.

The P2-side graft `2d8b4a51f..c2f5983e4` (98 files) is the
chronological union carrying the OTHER lanes merged in the same
window: w25-handle-at (persona + census graft +317), the
rev-w25-handle-at records, and the integrator heals.

Evidence: `kernel/logs/rev-w25-rseq/scope.diffstat`.

### Carrier identity + wire

Carrier log re-measured on `c2f5983e4`: **98,371 lines**, sha256
`07a8fece312af8d3d345b87023d80a0a19af310ea1a4850fdd1aac61a236d4fb`
-- identical to the `.cmd.txt` `log sha256` record; cmd.txt
verdicts `iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`, smp=1 m=768, QEMU/KVM + OVMF verbatim in the
command line.

All nineteen counted marks singletons at their recorded offsets
in stage order -- `w25rq ini pid=1 ppid=0 ok=1` :32950 ->
`w25rq all ...` :52871 -> `w25rq done:` :98360 -> teardown
:98371 `exiting; teardown via SYS_PROCESS_EXIT`. Every field
decodes verbatim:

- nul rc=0 (guest's NULL-area register -- the recorded
  kernel-version divergence: upstream defers the writeback so
  the inert register succeeds, pid-1 swallows the later fault;
  the Ubuntu host tree faults synchronously -14. The wire's
  rc=0 is itself a guest-vs-upstream provenance proof: only
  upstream's deferred-writeback dispatch answers that door
  with 0).
- lnl/flf/unb/-22 (len<32, non-unregister flags 0x10,
  unregister-before-register), unbb -22 on the host probe
  (UNREG|0x10 composite flags) matches the doc's flag-mask
  contract.
- bsg rc=0 (register under sig 0xdeadbeef -- sig is a stored
  cookie, not the ABI constant), ubd rc=0 rst=-1 (unregister
  under the stored cookie + cpu_id reset observed).
- reg rc=0, cpu st=0 cp=0 nid=0 cid=0 gc=0 (kernel writeback
  read back verbatim vs getcpu).
- dbs rc=-16 (same ptr+len+sig -EBUSY), dbd rc=-22 (different
  ptr -EINVAL).
- usg rc=-1 (unregister wrong sig -EPERM), unr rc=0 rst=-1,
  uag rc=-22 (unregister-again on cleared state).
- rrg rc=0 cp=0 (re-register, live cpu_id writeback).
- frk inh=0 un=0 g64=0 pk=-16 (plain fork: child inherits,
  unregisters, re-registers len-64; parent stays registered).
- cls rc=0; cnt rq=15 crq=2 ch=1 -- the persona's own ledger
  matches the 17 `w25rq_rseq(` call sites (15 parent + 2
  child) exactly.
- `w25rq fail ` count = 0; `w25xz` hush marks ride clean and
  uncounted.

The w18 syscall-live-walk stamps record nr=57 (fork) and nr=0
(read) in flight at :46493/:46521/:98251/:98252 -- rseq doors
are instantaneous and never sat in flight for the periodic
walker to catch; no nr=334 stamp exists, and the lane record
never claimed one. The w18 frame at :98249 (`pid=1 nr=34`) and
the done ledger (samples=9, ovf=0) are consistent.

Evidence: `kernel/logs/rev-w25-rseq/wire-slices.txt`.

### Census machinery

`w25rq_dec_field` :11406; 22 counter decls (:14659-14681); 19
unguarded `contains("w25rq <stage> ")` arms at BOTH parse sites
(:20678-20736 THR-line drain, :27627-27685 tail-flush mirror);
the ` rq=`/` crq=`/` ch=` ledger parses inside the cnt arm at
both sites; `w25rq done:` print :31378 strictly after w25ha's
:31304 (and w25mb's :31228) -- census print order chronological.

Evidence: `kernel/logs/rev-w25-rseq/call-sites.txt`.

### Kernel semantics vs upstream v6.6 (the measured object)

Audited against torvalds/linux v6.6 `kernel/rseq.c` (fetched this
session; byte-identical to v6.8 upstream, sha256
`264ee15b37ddc70bb832b47a90ab5493a80d251dbf9213df575b740cb7cc03f2`
both -- the lane's v6.6==v6.8 claim re-derived literally), plus
`kernel/sys.c` (getcpu), `kernel/sys_ni.c`, `init/Kconfig`,
`kernel/fork.c`, `kernel/signal.c`:

- Dispatch order re-derived: flags mask -> align-gate ->
  access_ok -> store current->rseq -> deferred writeback at
  notify_resume (:416-425). len==32 needs 32-align;
  **len!=32 needs only `__alignof__(*rseq)`=8 alignment and
  len>=offsetof(end)=28** (:417-419) -- see F-1.
- Already-registered re-register: -EINVAL ptr-or-len mismatch
  (:371-377), -EPERM sig mismatch (:379), -EBUSY identical
  (:403) -- all three wire-verified (dbs -16, dbd -22) and
  host-verified (dbs2 -16, dbd2 -22, lenmis -22, epr -1).
- Unregister: -EINVAL ptr/len (:394-399), -EPERM sig (:401) --
  wire usg rc=-1, host usg -1.
- cpu_id reset to -1 (RSEQ_CPU_ID_UNINITIALIZED) + the other
  three fields to 0 (:119-131) -- wire rst=-1 twice.
- rseq_fork copies on a plain fork, NULLs under CLONE_VM --
  wire frk (inh=0 un=0 g64=0 pk=-16) + host cvm probe
  (CLONE_VM child sees the shared inherited cpu byte but its
  own unregister answers -EINVAL -- registration NULLed).
- getcpu's third arg is literally named `unused`
  (kernel/sys.c:2730) -- see F-4.
- `unhandled_signal` + pid-1 swallow: the deferred NULL writeback
  fault surfaces SIGSEGV which pid-1 ignores -- consistent with
  nul rc=0 and the persona continuing unharmed.
- Host-probe verdicts re-derived field-for-field on
  6.8.0-1061-aws with an INDEPENDENT -nostdlib probe binary
  written for this review (not the lane's source): nul32 -14,
  nul0 -22, badptr -22, len16 -22, len0a -22, fl10 -22, unb -22,
  unbb -22, badsg 0, dbs2 -16, dbd2 -22, usg -1, epr -1,
  lenmis -22, uregln -22, unr 0, tc 0, fork child inh/un/g64 =
  cpu/0/0, pk -16, cvm flag 0x18000. The record's every
  claimed verdict field holds on the host.

Evidence: `kernel/logs/rev-w25-rseq/kernel-semantics.txt`,
`host-probe.txt` (+ `host-probe.c`).

### stage_span: three-way FEATURED union rebuild

Verbatim recipe per loader clause: `RUSTFLAGS="-C link-arg=
-Tagent.ld ..." cargo build -p vmm_smoke --target
x86_64-unknown-none --release --features w22-virtio-console`.

| tree            | sha256     | PT_LOAD (p1+p2+p3) | demand | armed | cover |
|-----------------|------------|--------------------|--------|-------|-------|
| tip c2f5983e4   | e8b3843e.. | 183 (155+17+11)    | 200    | 4088  | exact |
| lane 2d8b4a51f  | 12b02e41.. | 181 (153+17+11)    | 198    | 4086  | exact |
| P1 c58b9028c    | f780087f.. | 182 (154+17+11)    | 199    | 4087  | exact |

All three sha256s reproduce byte-exact against their records
(tip = the merge subject's `e8b3843e`, lane = the lane clause's
`12b02e41`; P1's `f780087f` is identical to the rev-w25-handle-at
heal-tip's recorded sha -- the rev pins' kernel/tests files never
enter the ELF). The w25rq graft's +1-page first-LOAD growth is
visible on the union line (P1 154 -> union 155). Three DISTINCT
demands (198 < 199 < 200) -- no lane-vs-base demand coincidence
exists to mask a graft-attach miss; each armed literal covers its
own tree's measured demand exactly (3888+198/199/200).

Evidence: `kernel/logs/rev-w25-rseq/elf-remeasure.txt`.

### Pack determinism + persona rebuild

`bash tools/linux-guest/pack-w25-rseq-initramfs.sh` at the review
tip emits init sha256 `4dbb6ebbfe646392e6d3c59f7427c06b2766abe46806247595626fb23421b1c5` + cpio sha256
`d5d47dea250602e3a78de5120c4d50986d376a283d85463f880652ee07d8a4c5`
-- byte-exact vs the sidecar-recorded pair. The cpio listing
mirrors the stock payload shape (init + dev/console, dev/null,
dev/ttyS0, dev/zero + the dev/proc/sys dirs).

Evidence: `kernel/logs/rev-w25-rseq/pack-rerun.txt`.

### Firstness (nr 334)

On merge-P1 `c58b9028c`: `git grep -il 'rseq'` = 20 hits -- all
w25-membarrier lane surfaces (its `MEMBARRIER_CMD_*_RSEQ` command
names, docs, review records), build/run logs, TRACK-U/lib.rs
prose, and the stock payload cpio's embedded libc symbol
strings. Zero door headers, persona call sites, census arms, or
`w25rq` tokens (0 hits). The row's claim "the only `*RSEQ*`
hits anywhere were the membarrier lane's `*_RSEQ` command
names" is verbatim-true of the uppercase grep; the lowercase
extras are all logs/binary artifacts. "First rseq(2) persona in
the guest" stands.

Evidence: `kernel/logs/rev-w25-rseq/firstness.txt`.

### Paired r01a suite (fresh, both legs on this box)

- base `c58b9028c` (merge first parent, detached
  worktree): **11884 passed / 932 failed / 19 ignored**.
- head `c2f5983e4` (the merge itself, detached
  worktree): **11893 passed / 932 failed / 19 ignored**.
- FAILED-name comm: **0 head-only, 0 base-only** -- the
  failed-name sets are identical (932 names both legs).
- `+9 pass / +0 fail` = exactly the 9 new
  `r_w25_rseq::*` impl tests the merge admits, all green
  at tip (verified in the head leg stream).
- **Zero w25rq-caused newly-reds.** The lane's own 81
  head-only ambient classes lived on its ~25-merge-wide
  pair; they are red on both legs here (or already
  healed upstream of the base) and do not appear.

Evidence: `kernel/logs/rev-w25-rseq/suite-comm.txt`,
`base-failed.txt`, `head-failed.txt`.

## Checked and waived

- **TRACK-U `| w25-rseq |` stage_span cell records the lane-tip
  measure verbatim** (181 PT_LOAD / demand 198 / band
  3888..4086 / sha 12b02e41) while the merge armed 4088 on the
  union -- the same "lane measure recorded verbatim,
  supersession recorded on the loader chain + impl pin heal
  note, not a defect" convention the w25-pthread/handle-at
  rows follow; the loader clause + `r_w25_rseq.rs` heal
  comment carry the union numbers honestly.
- **The `nul` rc=0 divergence** (guest registers NULL-area
  inertly, host -14 synchronous) is recorded on both sides of
  host-probe.log and the impl pin comment; the guest value is
  the upstream-correct one (deferred writeback, pid-1 swallow)
  and the divergence is attributed to the Ubuntu tree, which
  the lane's own probe discloses.
- **Wire cnt vs call sites**: the ledger counts syscalls
  (rq=15 parent / crq=2 child / ch=1 child count), not marks;
  the 19 marks include ini/cpu/cnt/all which issue no rseq
  door. The counts reconcile exactly.
- **No w18 nr-334 stamp**: rseq doors are instantaneous; the
  periodic walker catches only in-flight (blocking) syscalls
  (nr=57 fork, nr=0 read caught instead). Nothing claimed,
  nothing missing.

## Findings (all nn -- record-surface, not wire)

### F-W25RQ-REV-1 (nn): "len!=32 needs 32-align" overstates the upstream gate

`w25-rseq-init.c` :97-98, `w25-rseq-uart.h` :40-41, and
`host-probe.log` :9-11 all record: "len!=32 needs 32-align AND
len >= offsetof(struct rseq, end)=28" (the init.c clause
attributes it to "kernel/rseq.c on both sides of the staging
pair"). Upstream v6.6 rseq.c :417-419 requires only
`__alignof__(*rseq)`=8 alignment for len!=32 (plus len>=28); a
32-alignment necessity exists only for len==32. Empirical
wrinkle, disclosed for accuracy: the 6.8.0-1061-aws HOST does
return -EINVAL for len64 at +8/+16/+24 (independent probe) --
that tree requires 32-align for len!=32 too, a third kernel-tree
divergence the record does not note; the guest (the measured
object, Alpine 6.6.14-0-virt carrying upstream rseq.c -- its
deferred-EFAULT nul rc=0 wire-proves upstream semantics) needs
only 8-align. The child's g64 register rode a 32-aligned slot
either way, so no wire verdict changes. nn: claim sites are
persona comments + the probe log header + (not charged) the
doc's defensible sufficient-condition phrasing "legal when
32-aligned".

FIXED state: the record names `__alignof__(*rseq)`=8 as the
len!=32 alignment floor and (optionally) attributes the
32-align requirement to the Ubuntu host tree.

### F-W25RQ-REV-2 (nn): "CONFIG_RSEQ is def_bool" -- there IS a config byte

`w25-rseq-init.c` :100-102 records "CONFIG_RSEQ is def_bool
under x86's HAVE_RSEQ -- there is no config byte that can
absent the door; the wire's reg rc=0 is the proof". Upstream
v6.6 `init/Kconfig` :1761-1764 is `config RSEQ bool "Enable
rseq() system call" if EXPERT; default y; depends on HAVE_RSEQ`
-- a real bool config option (visible under CONFIG_EXPERT,
defaulting y), and `kernel/sys_ni.c` :375 `COND_SYSCALL(rseq)`
provides the -ENOSYS fallback when n. The door CAN be compiled
out; the wire's rc=0 proves it was enabled in THIS build (which
is what the evidence needs), but the "def_bool / no config
byte" mechanism claim is falsified twice over. nn: claim site
is persona header comment only.

FIXED state: the comment says `config RSEQ bool ... if EXPERT,
default y` + COND_SYSCALL(ENOSYS), or simply drops the
config-side claim.

### F-W25RQ-REV-3 (nn): the man page does NOT understate usg's EPERM

`docs/tracku/W25_RSEQ.md` :125 "usg -EPERM (wrong sig -- the
errno the man page understates)", `w25-rseq-init.c` :54-55 "the
unregister sig check is the errno one man page understates",
:386-387 "the sig check answers -EPERM, not the -EINVAL the man
page groups it under", and the impl pin comment :532-533 "the
sig check's real errno, not the man page's EINVAL". The rseq(2)
man page ERRORS section documents `EPERM  The sig argument does
not match the sig received on registration` verbatim for the
unregister door -- it neither understates usg's errno nor groups
it under EINVAL. Disclosed nuance: EPERM does fire on a door the
man page genuinely omits (the already-registered wrong-sig
re-register, rseq.c :379; host probe epr=-1) -- but the record
attaches "understates/groups-under-EINVAL" to usg, the door the
man page covers exactly. nn: comment/doc mislabel only.

FIXED state: the record either cites the man page's EPERM entry
correctly or re-scopes the understatement claim to the
already-registered wrong-sig door.

### F-W25RQ-REV-4 (nn): "tcache must be NULL" -- the kernel ignores arg3

`w25-rseq-uart.h` :124-125 "getcpu for the cpu_id-readback
contrast -- tcache must be NULL on the kernels this lane
measures" and `w25-rseq-init.c` :334-335 "(getcpu's tcache arg
must be NULL)". Upstream v6.6 `kernel/sys.c` :2730 declares the
third argument `struct getcpu_cache __user *unused` -- the kernel
ignores it outright; the host probe's tc leg passes
0xdeadbeef and returns 0. No measured verdict changes (the
persona passes NULL anyway). nn: comment mislabel.

FIXED state: the comment names arg3 `unused`/ignored.

## Caveats

- The carrier ran UNPATCHED and there is no local-workaround
  caveat to disclose (the irq-kick-wedge fix landed upstream of
  the lane base `c04064bb5`).
- The review asserts zero production bytes only for the merge
  window; production-surface drift on the P2 graft is the
  sibling lanes' own review surfaces.
- Paired-suite ambient red wall is the merge-cascade backdrop;
  classification lives in suite-comm.txt.

## Corrective addendum (corr-w25-rseq)

Lane `corr/w25-rseq` (branched off
`origin/wave1/integration` tip `39d200e79` -- the tip
carrying this review's own merge `cc060b11e` plus the
integrator heal, so no fuse was needed) closes all four
findings. Every finding was record-surface mechanism
prose -- nothing in the measured contract was falsified
(the child's len-64 register `g64=0`, the `reg rc=0`
door, `usg rc=-1`, and the `cpu` readback stand verbatim
on the carrier). The frozen `defect_n_w25rq_rev*` pins
assert the healed states and all four hold at this
lane's head. Closures keyed to the FIXED clauses
verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25RQ-REV-1 | CLOSED | init.c (:97-98), uart.h (:40-41), and the host-probe.log `#` header (:9-11) now record `__alignof__(*rseq)`=8 as the len!=32 alignment floor (+ len>=offsetof(end)=28) and attribute the stricter 32-align-for-!=32 gate to the Ubuntu host tree (a third kernel-tree divergence, probe-verified on 6.8.0-1061-aws: len64 at +8/+16/+24 all -EINVAL); the falsified literals are gone from all three defect-scanned surfaces; the honest len==32 32-align gate stands untouched |
| F-W25RQ-REV-2 | CLOSED | init.c (:100-102) now names the real config form -- `config RSEQ bool "Enable rseq() system call" if EXPERT; default y` under x86's HAVE_RSEQ -- and the `COND_SYSCALL(rseq)` -ENOSYS fallback when n; the door can be compiled out, and the wire's `reg rc=0` proves it enabled in THIS build; both falsified literals are gone |
| F-W25RQ-REV-3 | CLOSED | `docs/tracku/W25_RSEQ.md` (:124-126), init.c's usg stage gloss (:54-55) + door comment (:385-387), and the impl pin's `//` comment (:532-534) now cite the rseq(2) man page's verbatim EPERM entry for the unregister sig check, and re-scope the undocumented-EPERM nuance to the already-registered wrong-sig re-register door (rseq.c :379, host-probe `epr=-1`) where it is true; all four falsified literals are gone from all three defect-scanned surfaces |
| F-W25RQ-REV-4 | CLOSED | uart.h (:124-125) and init.c (:334-335) now name getcpu's third argument `unused` -- the kernel ignores it outright (the host probe's tc leg passes 0xdeadbeef and returns 0); both falsified literals are gone |

Defect pins:
`defect_n_w25rq_rev1_len_neq32_32align`,
`defect_n_w25rq_rev2_config_rseq_door`,
`defect_n_w25rq_rev3_man_page_eperm`,
`defect_n_w25rq_rev4_getcpu_tcache_null` in
`kernel/tests/r01a-host/src/r_rev_w25_rseq.rs`
-- all four flip green lane-side (paired
base-vs-head suite comm, verbatim under
`kernel/logs/corr-w25-rseq/`).
