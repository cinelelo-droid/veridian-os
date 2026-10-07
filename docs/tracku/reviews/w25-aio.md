# rev-w25-aio -- hostile independent review of the w25-aio merge

Reviewed object: merge `92f0d7169` (parents `04de32af2` prior
tip / `f74265a09` lane tip) plus the two integrator heals
`2f6d68ed3` (TRACK-U) and `0aafb47e7` (lib.rs) -- i.e.
`wave1/integration` tip `0aafb47e7`. Lane merge-base
`f08df0d8d` == the recorded branch point. Lane doc
`docs/tracku/W25_AIO.md`; lane sidecar
`kernel/logs/solo-integration/w25-aio.cmd.txt`.

Dispatch note: the dispatched brief file
(`/home/ubuntu/brief_rev_w25_aio.txt`) was absent on this
box; the contract was reconstructed from the api dispatch
text plus the merged sibling review shape
(`docs/tracku/reviews/w25-perf-event.md`). Disclosed here,
in the sidecar, and in the PR.

## VERDICT: REVISE -- 0 critical / 0 major / 1 minor

Every load-bearing claim in the lane doc, TRACK-U row, and
sidecar was re-derived from primary sources on this box --
the committed carrier re-hashed and re-parsed field-by-field,
the pack script re-run twice (byte-identical), the FEATURED
union ELF rebuilt from source at both tip and merge-P1, the
persona call-ledger recomputed from increment sites, and the
kernel semantics re-proved against upstream `fs/aio.c` v6.8.
All wire-level claims held byte-exact. The one finding is
record-integrity: committed diff3 merge residue the
integrator healed in two sibling files and missed in a third.

## What the lane is

The FIRST dedicated libaio-era Linux AIO surface as the
measured object in the guest: `io_setup` (206), `io_destroy`
(207), `io_getevents` (208), `io_submit` (209), `io_cancel`
(210) -- never called anywhere else in the corpus. A
fork-capable `-nostdlib` static init persona drives 14 stages
(ini/stp/edg/sub/bat/cnc/ein/efd/ect/etm/efa/dst/cnt/all) over
the shared `w25-proc-uart.h` COM1 door via the lane-local
`w25-aio-uart.h`; a standalone newc cpio packs it; vmm_smoke's
linux_leg carries the per-stage census machinery; the
committed FEATURELESS carrier run is the evidence base, with
the wedged FEATURED r1 frozen beside it.

## Falsification ledger

| Claim | Re-derivation | Result |
|---|---|---|
| Merge identity + heals | `git log -1 --format=%P 92f0d7169`, `merge-base`, post-merge log | parents + merge-base + heals verbatim |
| 22-file window, zero production bytes | `git diff --name-only f08df0d8d f74265a09` | 22 files; only init/ delta = loader.rs clause graft; no kernel/src/shared/libveridian/pm bytes |
| FIRST-surface | corpus grep for all five names | hits only inside the lane's own files (init.c, uart.h, r_w25_aio.rs, W25_AIO.md, lib.rs lane comment) |
| nr table 206..210 | vs `/usr/include/x86_64-linux-gnu/asm/unistd_64.h` | byte-exact, table order confirmed |
| Correction 1: nr permutation | host-probe strace `io_getevents=208 io_submit=209 io_cancel=210` | verified -- sketch had it wrong, probe wins |
| Correction 2: `*ctxp==0` gate | fs/aio.c v6.8 `io_setup`: `get_user` then `-EINVAL if (ctx \|\| nr_events == 0)` | verified; probe -EINVAL on nonzero |
| Carrier identity | sha256sum + wc -l + cmd.txt fields | `8524fa02..`, 98,454 lines, marker_misses=0, exit_status=0, teardown at :98454 |
| exits=17210, guest_bytes=2191 | `w4 run done` at :98331 | verbatim |
| 15 marks, wire order, offsets | line-indexed re-parse | all singletons at :30087..:53209, done at :98438 |
| PREAD res=26 | `sub` mark + `aoprobe/data.txt` 26B | verified |
| Over-capacity rc=12 | fs/aio.c: `if (nr > ctx->nr_events) nr = ctx->nr_events`; `nr_events = max(nr,ncpu*4)*2` = 16 | verified -- the 12-on-8 submit is legal, not an error the lane glossed |
| Cancel taxonomy | ki_cancel / lookup_ioctx paths | -EINPROGRESS pending-poll (event still lands), -EINVAL completed/never/bad-ctx, -EFAULT NULL iocb |
| cross-mm xit=68 | forked-child probes all four doors -EINVAL | verified (pv=1 parent viability) |
| pipe-poll res=65 | POLLIN\|POLLRDNORM = 0x41 | verified |
| EFAULT lattice | copy_from_user sites | se/ui/ub/ue/ut all -14; dr=1 = the empty-ring no-fault case (source-verified subtlety) |
| Ledger su=6 ds=5 sb=20 cn=8 ge=23 | recount `n_*++` sites in init.c | 6/5/20/8/23 exact; forked-child calls correctly uncounted |
| Pack determinism | ran pack-w25-aio-initramfs.sh twice | init `6f7b60dc..` 19872B, cpio `3b2bf754..` 21504B, byte-identical |
| stage_span clause | rebuilt FEATURED union ELF at tip AND merge-P1 | tip sha `9d9fa470..` byte-exact, 186 PT_LOAD (158+17+11) demand 203 HELD 4091; P1 `f497ac2b..` 185 (157+17+11) -- honest under both arithmetics |
| Struct layouts | re-checked packed offsets vs `<linux/aio_abi.h>` | iocb 64B / io_event 32B byte-for-byte |
| Census machinery | linux_leg.rs grep census | dec_field + 19 decls + 14 unguarded arms x2 + done after w25bp done |
| Wedge r1 vs w25-bpf r1 | side-by-side | same #PF-EMERG cr2==rsp, same rip 0x406a97 (SplitQueue::pop_avail), same stall exits=4713, zero guest marks -- payload-independent |
| Paired comm 38/0 | the lane's committed comm files | 38 head-only names, all ambient classes; 0 base-only (review's own fresh pair below) |
| US-ASCII | byte scan of authored files | clean |
| abi-freeze | `bash tools/check-abi-freeze.sh` | PASS (one ambient cite-resolution FAIL inside the provenance walk, terminal verdict PASS -- same as sibling reviews) |

## Findings

**F-W25AO-REV-1 (minor, record-integrity)** --
`.gitignore:1997` carries the committed diff3 base-marker
line `||||||| f08df0d8d`. Provenance: absent at both parents
(`04de32af2` grep count 0, `f74265a09` grep count 0), present
at merge `92f0d7169` and live at tip `0aafb47e7` -- authored
by the merge's union splice. The integrator healed the
identical residue in TRACK-U-NATIVE-USERLAND.md (`2f6d68ed3`)
and kernel/tests/r01a-host/src/lib.rs (`0aafb47e7`) but
missed this third copy: a partial heal. Same class as
F-W25EF-REV-1's TRACK-U:1375 marker. Inert to tooling (the
line parses as a gitignore pattern that matches nothing) but
it is committed conflict residue in a tracked file. The
expected-red defect pin
`defect_F_w25ao_rev1_gitignore_base_marker` asserts the FIXED
state: no `^|||||||` line in `.gitignore` (and none in
TRACK-U or lib.rs, keeping the healed siblings clean).

## Paired-suite comm

The review's own paired r01a-host legs ran merge-P1
`04de32af2` vs the reviewed tip `0aafb47e7` under identical
invocation and isolated CARGO_TARGET_DIRs (fresh worktrees,
`cd /tmp`, RUST_MIN_STACK=16777216): base 11,965 passed /
983 failed, head 11,969 passed / 987 failed. Comm diff:
**5 head-only / 1 base-only** (committed at
`kernel/logs/rev-w25-aio/`). All five head-only reds are
pre-existing ambient "no conflict markers" audit pins that
catch exactly F-1's `.gitignore` residue -- independent
corroboration by five earlier lanes' pins
(`r_audit_merge17_w1`, `r_audit_merge18`, `r_audit_merge37`
gitignore-markers, `r_rev_w17_cfg_decode_garbage`
merge_leaked_diff3, `r_rev_w25_cap_prctl`
gitignore_markers). The single base-only red
(`r_rev_w20_pdptr_shadow::zero_unowned_production_bytes`)
flips GREEN at head -- the merge healed what it caught;
ambient, not a regression. The lane's own recorded 38/0
comm classification is ambient in class on its own window
(merge-base..lane-head, a different window than this
review's merge-P1..tip). This review's own defect pin lands
red at tip by design (unhealed F-1); it is not part of the
merge's comm diff since the merge does not carry it.

## Non-defects examined (no finding)

- The "over-capacity" wording: `bat ov=12 og=12` submits 12
  iocbs on a context declared `io_setup(8)`. fs/aio.c sizes
  the ring `max(nr, ncpu*4)*2` and io_submit only clamps nr
  to the effective `ctx->nr_events` -- so rc=12 is the kernel
  truth, not a persona gloss. The mark records the real
  verdict.
- `nl=-14` in `cnc` is NULL-iocb -EFAULT while `nr=-22` is the
  NULL-result/-bad-ctx EINVAL arm; the doc's
  "completed/never-submitted/NULL-result -EINVAL vs
  NULL-iocb -EFAULT" matches the code paths (copy_from_user
  on the iocb vs the `!result` EINVAL check).
- The `wd` field on the wire marks `ud=1`/`ob=1`/`ver=1`:
  user-data echo, obj (iocb address) echo, and the payload
  verify flag -- all present in `sub`.
- Featureless-vs-featured disclosure: the accepted run is
  FEATURELESS (cmd.txt carries no VMM_SMOKE_FEATURES); the
  FEATURED r1 wedge is frozen beside it with the bpf-r1
  signature comparison. Honest disclosure, carrier-side
  verified.
- Persona emit-after-check discipline and the `w25ao fail`
  token ordering hold in source; single-writer wire (forked
  children emit nothing) holds.

## Files

Review-side only: this doc, `kernel/tests/r01a-host/src/
r_rev_w25_aio.rs` (17 tests), lib.rs x3 admits, TRACK-U END
row, `.gitignore` +2 negations, sidecar
`kernel/logs/solo-integration/rev-w25-aio.cmd.txt`, evidence
dir `kernel/logs/rev-w25-aio/` (elf-remeasure.txt,
source-audit.log, kernel-semantics.txt, evidence-slices.log,
paired-suite-{base,head}.log, failed-{base,head}.txt,
headonly-comm.txt). Zero edits to the reviewed lane's files;
zero kernel/src/shared/libveridian/vmm_smoke/init/src/tools
bytes authored.
