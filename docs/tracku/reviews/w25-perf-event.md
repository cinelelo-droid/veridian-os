# rev-w25-perf-event -- hostile review of `feat/w25-perf-event`

Review of the w25-perf-event lane as merged into
`wave1/integration` at `1a721ca83` (merge parents
`31e81804e` prior integration tip / `387e13462` lane tip
"w25-perf-event: paired-suite evidence"; lane merge-base
`2801ec324` = the recorded branch point; PR #617).
Review tree = the merge itself (`rev/w25-perf-event` cut at
`1a721ca83`).

**VERDICT: REVISE -- 0C/0M/0m/7nn.** Every wire-level claim
re-derives byte-exact: merge identity + 19-file lane window
with zero kernel/src/shared/libveridian/pm bytes (the only
init/src delta is the loader.rs armed literal + clause), the
carrier sha256 `d2dce679..` and its 101,964 lines, all 22
`w25pe` marks singletons in wire order at their recorded
offsets, the `pe=13 ioc=5 rd=5` census decodes, the census
machinery form (fn-scoped static AtomicU64 counters, not
frame locals -- the frame-pressure fix is real and
disclosed), the nr-298 persona wiring, every kernel
semantic vs v6.6/v6.8 `kernel/events/core.c`, the host-probe
re-read, the pack determinism (init `7289eae5..` + cpio
`e98cc6ea..` byte-exact), the FEATURED union ELF rebuild
byte-exact at `4ae386ad..`, nr-298 firstness, and US-ASCII
on all authored lines. Seven record-surface findings, all
nn-class: falsified literals and a phantom door the records
attribute to the persona, plus a one-page over-measure in
the stage_span clause (safe direction -- the armed band
still covers the true demand inside the fence). Zero
production-byte defects.

## What the lane is

The first dedicated perf_event_open(2) surface as the
measured object in the guest: a single-process -nostdlib
static init (`tools/linux-guest/src/w25-perf-event-init.c`,
door header `w25-perf-event-uart.h` over the frozen
`w25-proc-uart.h` + `w25-pt-uart.h` layers) emits 22 counted
`w25pe <stage>` marks over UART inside the carrier;
`vmm_smoke`'s census arms tally them. nr 298 had zero
callers anywhere in the corpus before this lane.

## Falsification ledger (all failed to falsify)

| Claim | Method | Result |
|---|---|---|
| Merge identity + parents | `git log -1 --format=%H %P 1a721ca83`, `git merge-base 31e81804e 387e13462` | parents `31e81804e`/`387e13462`; merge-base `2801ec324` == recorded branch point |
| 19-file lane window, zero production bytes | `git diff --name-status 2801ec324 387e13462` | exactly 19 files, +167466/-1; no kernel/src, shared/, init/ except `loader.rs` armed cell `4088 -> 4091` + Re-aim clause; vmm_smoke = test domain |
| diff3/conflict residue | grep `<<<<<<<` over the merge window | zero residue |
| Carrier log is the recorded run | sha256 + line count + cmd.txt fields | sha `d2dce679..` byte-exact vs `iter1_log_sha256`; 101,964 lines; exits=17891; marker_misses=0; exit_status=0; teardown at :101964 (last line); zero panic/BUG/Oops; zero `w25pe fail` |
| 22 marks + done, offsets verbatim | per-line needle match at recorded offsets | all 22 singletons in strict order ini :33064 .. all :56742; cnt :53329 `pe=13 ioc=5 rd=5`; census `w25pe done:` :101956 all 22 fields =1 + ledgers; hush `w25xz` :30187/:31102/:31874 |
| Field decodes | independent parse of every mark | all verbatim: szl/szb -7 (E2BIG pair), typ -2, flg/pcc/cpb -22, gfb/gnp -9, swn -2, opn fd=3, idr id=4, ioc -25, cex fd=4 cx=1, ena v1=1015661, dis fz=1, rst zv=0, grp rc=40 nr=2, mmp doff=4096 dsz=32768 ver=0 mun=0 |
| Emit-after-check / alias-impossibility | persona source audit (675 lines) | every mark emits its computed `v_<stage>` then `fail()` parks on miss; `w25pe fail` cannot alias a stage needle (unguarded arms needle the trailing space); `all` ok=1 reachability-guaranteed |
| Census machinery honest | count decls/arms/sites in merged linux_leg.rs | 25 fn-scoped `static AtomicU64` (NOT frame locals -- the disclosed freeze fix) + 22 unguarded `contains("w25pe <stage> ")` arms x2 disjoint feed sites (:20883 drain + :27954 flush) + `w25pe_dec_field` x2 + cnt ledger parses + `w25pe done:` :31826 strictly after `w25mc done:` :31777 |
| Persona door ledger | recount call sites | 13 `w25pe_pe(` (szl szb typ flg pcc cpb gfb gnp swn opn cex grp-leader grp-child) + 5 `w25_ioctl` perf doors (idr, 0x2460, ena, dis, rst) + 5 `w25_read` on perf fds == wire pe=13/ioc=5/rd=5 |
| nr-298 wiring + errno literals | read uart.h vs x86_64 uapi | `W25PE_SYS_perf_event_open 298` via `w25_sc5` arg order attr,pid,cpu,group_fd,flags == SYSCALL_DEFINE5; ENOENT2/E2BIG7/EBADF9/EINVAL22/ENOTTY25; FLAG_CLOEXEC=8; MMAP_PAGES=9 |
| Kernel semantics | re-derive every door vs upstream `kernel/events/core.c` v6.6 (13,810 lines) + v6.8 (13,891 lines) | all honest: err_size -E2BIG for BOTH size bounds (:12054 -- man page's EINVAL is not what the code answers; host probe measured -7/-7), `flags & ~0xf -> -EINVAL` :12371, perf_event_alloc cpu gate `!task \|\| cpu != -1` :11832 (pid=-1 makes ANY cpu -EINVAL), perf_fget_light -EBADF both ways :5807, idr miss -ENOENT :11696, swevent table bound -ENOENT :9976, _perf_ioctl default -ENOTTY :5931, O_CLOEXEC latch :12425, group image `values[0]=1+nr_siblings` :5534 = 40 bytes, `data_offset=PAGE_SIZE` :6040; v6.8 parity :5860/:5978/:10056/:11901 |
| Host probe | re-read `host-probe.log` (6.8.0-1061-aws, paranoid=4, sudo) | every guest verdict reproduced on the host kernel; hwd rc=3 + trc rc=-22 context-only (not counted stages); iocg rc=-9 is the probe-only bad-fd ioctl; shipped-persona parity run all ok=1 |
| Frame-pressure witness | read sidecar disclosure vs merged linux_leg.rs + ELF deltas | honest: run-1 froze at exits=4712 with the +320B frame growth past the pop_avail floor probe; fix = the 25 fn-scoped statics (2856B re-measured); ELF deltas corroborate the machinery's real size (+200B .data = 25x8B statics, +320B .rodata = the needles/literals) |
| stage_span FEATURED re-measure | verbatim RUSTFLAGS rebuild on `1a721ca83` AND merge-P1 `31e81804e` | sha `4ae386ad..` byte-exact at tip == clause; `87fd4b09..` at P1 (== the rev-w25-mincore-recorded union sha -- graft-attach masking ruled out). BUT the recorded arithmetic is wrong by one page -- see F-7 |
| Pack determinism | rerun pack script, sha both outputs | init `7289eae5..` + cpio `e98cc6ea..` byte-exact (gcc 11.4.0, newc fixed-metadata entries) |
| nr-298 firsts | grep `298`/`perf_event_open` over base tree | zero non-lane callers; no ` nr 298` substring artifacts |
| Paired suite comm | fresh legs merge-P1 vs merge tip | see `kernel/logs/rev-w25-perf-event/` -- counts below |
| abi-freeze | `bash tools/check-abi-freeze.sh` | PASS (regen provenance verified) |
| ASCII | LC_ALL=C non-ASCII scan of every added line | clean on all authored lines (legacy files' pre-existing non-ASCII elsewhere untouched) |

## Findings

All seven are record-surface nits; zero touch a production
byte. The persona, the census machinery, the wire, and the
armed literal all behave as the lane intended -- only the
prose around them misdescribes them.

### F-W25PE-REV-1 (nn): `typ` literal falsified as `0x7fffffff`

`docs/tracku/W25_PERF_EVENT.md`:53 and the sidecar :117 both
record "`typ` -- attr.type 0x7fffffff misses the PMU idr".
The persona arms `0xdeadbeef` (w25-perf-event-init.c:278,
header comment :24). Same door either way (idr miss ->
-ENOENT; the wire carries -2) -- but the recorded literal is
wrong. (TRACK-U is clean here; it names no literal.)

### F-W25PE-REV-2 (nn): `gfb` literal falsified as `group_fd 77`

The doc :59 ("group_fd 77 (bad descriptor)") and the sidecar
:gfb record `77`; the persona passes `9999` (:335). Same
door, same -9 on the wire. (TRACK-U says only "a bad
descriptor" -- clean.)

### F-W25PE-REV-3 (nn): the `ioc` "bad-fd ioctl" call does not exist

Doc :66, sidecar :~138, and the TRACK-U row all claim "a
bad-fd ioctl -> -EBADF folded into the same stage's own
checked calls". The persona issues exactly five ioctls --
idr, 0x2460, ENABLE, DISABLE, RESET -- matching the wire's
ioc=5. A folded sixth would read ioc=6. The probe log's
`iocg rc=-9` is a probe-only call that never shipped in the
persona; the records describe it as if it did.

### F-W25PE-REV-4 (nn): the cnt decomposition invents a "grp straggler", omits `cex`

Doc :87, sidecar :157, and the impl pin's own comment
(:286-288) all decompose pe=13 as "szl szb typ flg pcc cpb
gfb gnp swn opn + grp leader/child/straggler". There is no
straggler open in the persona: the 13th `w25pe_pe(` call is
`cex`'s PERF_FLAG_FD_CLOEXEC open at :427 -- a stage every
record's wire-order listing prints (`cex fd=4 cx=1` :45363)
but the call ledgers never name. (TRACK-U's "13 w25pe_pe
call sites" stays vague -- clean.)

### F-W25PE-REV-5 (nn): "9 tests" miscounts the committed pins

Doc :153 and the TRACK-U row both record "9 tests"; the
committed `r_w25_perf_event.rs` carries 8 `#[test]` fns --
and the lane's own sidecar correctly records 8.
F-W25BWP-REV-4 class.

### F-W25PE-REV-6 (nn): sidecar maps `mmp` "on the leader fd"

Sidecar :159-160: "mmap(9 pages: 1 metadata + 8 data) on the
leader fd". The code mmaps the MAIN fd (`w25_mmap(..., fd,
0)` :565) after the leader `gl` was already closed in-stage
(:538). The lane doc gets it right ("on the counter fd"
:81); only the sidecar is wrong.

### F-W25PE-REV-7 (nn): the stage_span clause over-measures by one page (safe direction)

The loader clause (:2804), doc :147, sidecar :188, and the
TRACK-U row all record "186 PT_LOAD pages (157+18+11) =
demand 203" and a "second LOAD 17 -> 18" growth. The ELF is
sha-byte-exact (`4ae386ad..` reproduced on `1a721ca83`), but
under the loader's own `elf_load_pages` arithmetic
(align_up(vaddr+memsz) - align_down(vaddr) per segment) the
byte-identical binary measures **185 (157+17+11) = demand
202**: LOAD2 grew +320 bytes inside its existing 17-page
span, never crossing a boundary. The real growth is +2
pages (LOAD1 .text 155 -> 157). The armed `limit: 4091` is
consequently one slot above the true minimum 4090 -- still
inside the declared fence headroom 4091..4096, still
strictly over-covering the real demand, so the production
byte is safe; only the derivation record is falsified.
Mirror-image of F-W25FA-REV-1 (which was critical because it
ran the OTHER direction -- armed below true demand).

## Paired-suite comm (this review's own legs)

merge-P1 `31e81804e` vs merge tip `1a721ca83`, identical
invocation on detached worktrees: base 11966p/933f/19i,
head 11925p/982f/19i; comm on LAST `^failures:$` blocks
yields 50 head-only + 1 base-only. Every head-only name is
an ambient integrator-cascade class: 41 stage_span/chain
re-arm pins (the union ELF grew, so every prior lane's
band needle re-arms), 1 merge_identity drift
(`r_rev_w25_mincore` -- its window needles moved), 6
defect_* supersession breaks (the three `stage_span
under_armed` pins whose recorded heal chains the armed
literal just superseded past, plus three record-needle
drifts), 2 corr provenance pins. The single base-only is
`r_rev_w20_pdptr_shadow::zero_unowned_production_bytes` --
a heal AT head (the union restored the purity the pin
measures; correct direction). **LANE-CAUSED: ZERO** --
grep `w25pe|w25_perf_event` over the comm = 0 hits; the
impl lane's 8 `r_w25_perf_event` pins are green at tip.
See `kernel/logs/rev-w25-perf-event/
paired-suite-{base,head}.log`, `failed-{base,head}.txt`,
`headonly-comm.txt`. (The lane's own branch-point comm --
base 11945p/932f, head 11893p/992f, 60 head-only /
0 base-only -- measures the lane-base->lane-tip window;
same ambient classes, different window.)

## Non-defects examined and ruled out

- `all` ok=1 is a literal -- honest under emit-after-check
  (fail() parks; `all` is unreachable on any miss).
- The probe's extra doors (hwd/trc/iocg) are honestly
  labelled context-only in the probe log and absent from the
  wire ledgers -- the dishonesty is in the DOCS describing
  iocg as persona-shipped (F-3), not in the probe.
- `ini par=2` (guest Alpine kernel.perf_event_paranoid) vs
  host `par=4` -- recorded verbatim on both sides, an honest
  documented divergence.
- Armed `limit: 4091` itself: safe over-provision (F-7 is
  the record, not the literal's functional effect).
- `w25xz` hush marks uncounted by construction -- verified
  present at their recorded offsets.

## Files

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_perf_event.rs`
  (green re-derivation/bookkeeping pins + 7 `defect_*`
  asserting FIXED states, expected-red until corr)
- Evidence: `kernel/logs/rev-w25-perf-event/`
  (`elf-remeasure.txt`, `source-audit.log`,
  `kernel-semantics.txt`, `evidence-slices.log`,
  `paired-suite-{base,head}.log`, `failed-{base,head}.txt`,
  `headonly-comm.txt`)
- Sidecar:
  `kernel/logs/solo-integration/rev-w25-perf-event.cmd.txt`

## Corrective addendum (corr-w25-perf-event)

Lane `corr/w25-perf-event` (branched off
`origin/wave1/integration` tip `33f451b28` -- the tip
carrying this review's own merge, so no fuse was needed)
closes all seven findings. Every finding was record-surface
prose -- nothing in the measured contract was falsified
(the 22 marks at their recorded offsets, the `pe=13 ioc=5
rd=5` ledger, the armed `limit: 4091`, and the sha-exact
`4ae386ad..` ELF all stand verbatim on the committed
carrier). The frozen `defect_n_w25pe_rev*` pins assert the
healed states and all seven hold at this lane's head.
Closures keyed to the FIXED clauses verbatim.

| id | status | closure |
|----|--------|---------|
| F-W25PE-REV-1 | CLOSED | `docs/tracku/W25_PERF_EVENT.md` :53 and the impl sidecar `typ` gloss (:117) now record the armed literal `0xdeadbeef` (the persona's `w25pe_pe(w25pe_attr, 0xdeadbeef, ...)` at init.c:278, header comment :24); same idr-miss door, wire `typ rc=-2` unaffected |
| F-W25PE-REV-2 | CLOSED | the doc `gfb` gloss (:58) and the sidecar `gfb` entry (:123) now record `group_fd 9999` -- the persona's verbatim call `w25pe_pe(w25pe_attr, 0, -1, 9999, 0)` (:335); same door, same -9 on the wire |
| F-W25PE-REV-3 | CLOSED | the doc `ioc` bullet (:66-70), the sidecar `ioc` gloss (:135-141), and the `| w25-perf-event |` TRACK-U row all retract the phantom call -- the persona ships exactly five ioctls (idr, bogus 0x2460, ENABLE, DISABLE, RESET) matching the wire's `ioc=5`; the extra bad-descriptor ioctl is attributed to the host probe (`iocg rc=-9` in host-probe.log) where it actually lives |
| F-W25PE-REV-4 | CLOSED | the doc `cnt` decomposition (:87-91) now names `cex` (the 13th `w25pe_pe(` call -- the PERF_FLAG_FD_CLOEXEC open at init.c:427, `cex fd=4 cx=1` :45363) and drops the invented third grp call; the sidecar `grp` gloss (:156-163) and the impl pin's `//` comment (:283-287) agree |
| F-W25PE-REV-5 | CLOSED | the doc (:153) and the `| w25-perf-event |` TRACK-U row now record the true 8 `#[test]`s carried by `r_w25_perf_event.rs` (the impl sidecar always said 8) |
| F-W25PE-REV-6 | CLOSED | the sidecar `mmp` gloss (:164-168) now names the main fd -- the code mmaps `fd` (`w25_mmap(0, W25PE_MMAP_PAGES*4096, 3, 0x01, fd, 0)` :565) after the grp leader was closed in-stage (:538); the doc's "counter fd" (:83-85) was already right |
| F-W25PE-REV-7 | CLOSED | the loader mega-line's `Re-aim (w25-perf-event` clause now records the true measure -- 185 PT_LOAD pages (157+17+11) = demand 202 under elf_load_pages' per-segment arithmetic on the sha-identical `4ae386ad..` ELF (the second LOAD's +320B stayed inside its 17-page span; the real growth is the first LOAD's +2 = 155 -> 157) -- with a grafted `/* heal (corr-w25-perf-event, F-7) */` clause; the doc (:147-156), the sidecar (:193-205 + :247), the impl TRACK-U row, and the impl pin's re-aimed `stage_span_reaimed` agree; armed `limit: 4091` NOT re-armed -- it sits one slot above the true minimum 4090 inside fence 4091..4096, still strictly over-covering the real demand (safe direction) |

Defect pins:
`defect_n_w25pe_rev1_typ_literal`,
`defect_n_w25pe_rev2_gfb_literal`,
`defect_n_w25pe_rev3_ioc_badfd_phantom`,
`defect_n_w25pe_rev4_cnt_straggler`,
`defect_n_w25pe_rev5_test_count`,
`defect_n_w25pe_rev6_mmp_fd`,
`defect_n_w25pe_rev7_stage_span_overmeasure` in
`kernel/tests/r01a-host/src/r_rev_w25_perf_event.rs`
-- all seven flip green lane-side (paired base-vs-head
suite comm, verbatim under `kernel/logs/corr-w25-perf-event/`).
