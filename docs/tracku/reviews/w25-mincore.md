# rev-w25-mincore -- hostile review of `feat/w25-mincore`

Review of the w25-mincore lane as merged into
`wave1/integration` at `275b1abad` (merge parents
`afb1cf66b` integration / `c1865189e` lane tip; integrator
heals `918366ebe` stale-literal 4086 -> 4088 in the impl pin
and `7e9a70e66` held-4088 loader clause + census pins).
Review cut at `8f858235b`. Doc lanes `x1`.

**VERDICT: SOUND -- 0 critical / 0 major / 0 minor /
0 notes.** Every load-bearing claim re-derived byte-exact
or re-probed live on this box's own 6.8.0-1061-aws -- the
same kernel the lane probed. No defect pins authored.

## What the lane is

The first dedicated mincore(2) surface as the measured
object in the guest: a single-process -nostdlib static init
(`tools/linux-guest/src/w25-mincore-init.c`, door header
`w25-mincore-uart.h` over frozen `w25-proc-uart.h` +
`w25-pt-uart.h`) emits sixteen counted `w25mc <stage>` marks
over UART inside the carrier; `vmm_smoke`'s census arms
tally them. nr 27 had zero callers anywhere in the corpus
before this lane.

## Falsification ledger (all failed to falsify)

| Claim | Method | Result |
|---|---|---|
| Merge identity + parents | `git log -1 --format=%H %P 275b1abad`, `git merge-base c1865189e afb1cf66b` | parents afb1cf66b/c1865189e; lane merge-base 4b1ba78c5 == recorded branch point |
| 19-file merge window, zero production bytes | `git diff --name-status afb1cf66b 275b1abad` | exactly 19; no kernel/src, shared, libveridian, pm; loader delta = armed literal + clause; vmm_smoke = test domain |
| diff3/conflict residue | grep `<<<<<<<\|||\|` over the window | zero residue; only `|||` hits are shredded serial bytes in a pre-existing corr-w18 carrier log |
| Carrier log is the recorded run | sha256 + line count + cmd.txt fields | sha e6ec58ea.., 97,241 lines, exits=17026, marker_misses=0, exit_status=0, terminal marker at last line |
| 16 marks + done, offsets verbatim | per-line needle match at recorded line numbers | all 16 singletons, strict order :32948..:51744; done :97232; w18 live nr=27 stamp :97240 |
| Field decodes | independent parse of every mark | all verbatim; frd rd=4096 rb=0 v=0b rs=3; enm -12 rv=0 sv=0f srs=4; cnt 13/4/5 |
| Emit-after-check / alias-impossibility | persona source audit (595 lines) | each mark emits computed verdict then fail() parks; `w25mc fail` cannot alias; `all` ok=1 reachability-guaranteed |
| Census machinery honest | count decls/arms/sites in merged linux_leg.rs | 19 decls + 16 unguarded arms x2 disjoint sites + space-prefixed ledger parses + done after w25mb |
| Door ledger | recount call sites | 13 w25mc_mc + 4 mmap + 5 munmap == wire cnt mark |
| UAPI nrs + errno literals | read uart.h vs x86_64 uapi | mincore 27, ftruncate 77, unlink 87; ENOMEM 12 / EFAULT 14 / EINVAL 22 |
| Host probe verdicts | re-probe every verdict via ctypes on this 6.8.0-1061-aws box (`kernel/logs/rev-w25-mincore/evidence/host_reprobe.log`) | ALL reproduced incl. the two subtle doors: straddle into adjacent live vma -> 0, len=-1 wrap -> -ENOMEM; split read door re-proved (pread hole stays absent; shared-map read-fault instantiates) |
| Probe used real faults | evidence code read | volatile loads via `*(volatile unsigned char*)`; the lane's own disclosed dead-code correction holds |
| stage_span armed literal | THREE-way FEATURED union rebuild (lane tip / merged tip / merge-P1) | f61fc45e.. 181/198 lane tip; 87fd4b09.. 183/200 merged tip; e8b3843e.. 183/200 base -- graft-attach masking ruled out; LOAD2 0x10520->0x10618 == heal clause |
| Pack determinism | rerun pack script, sha both outputs | init c54b4e93.., cpio c3362b25.. byte-exact; gcc 11.4.0 |
| nr-27 firsts | ` nr 27` grep on merge base | every hit is a ` nr 27x` artifact (splice 275, tee 276, sync_file_range 277, pselect6 270, ppoll 271, unshare 272) |
| Impl pins green | scoped run at review cut | 8 passed, 0 failed |
| Paired suite classification | fresh comm diff afb1cf66b vs 7e9a70e66 | base 11910p/933f; head 11918p/933f (+8 = the impl tests); 1 head-only + 1 base-only, both ambient classes; ZERO w25mc-caused |
| Live re-run | `tools/run-qemu-linux-kvm.sh --linux-guest-carrier --release --memory 768 --run-timeout 600 --vendor intel` on this box | all 16 marks + census done BYTE-EXACT vs the committed carrier; first attempt wedged pre-marks (F-IRQ-7 residual, integrator-owned, not charged); retry clean to teardown |
| abi-freeze | `bash tools/check-abi-freeze.sh` | PASS |
| Bookkeeping | TRACK-U row, lib.rs x3, gitignore, sidecar, ASCII | all present, US-ASCII clean |

## Non-defects examined and ruled out

- `all` mark hardcodes `ok=1`: honest because `fail()` parks
  before it can emit on any stage failure (sibling
  convention).
- Census counts `ok=0` marks: marks emit only after their
  own pass, so a failed stage produces no counted mark --
  the count IS the evidence.
- `features=` vs `VMM_SMOKE_FEATURES=` env name mismatch in
  sidecar prose: sibling convention, informational.
- `nmp` mints a hole (5th munmap is counted): ledger
  verified.
- ext4 DONTNEED probe lines in host-probe.log: reproduced.
- TIMEOUT DISCLOSURE honest: sidecar records the 300s
  first-pass kill and the 600s rerun verbatim.

## Findings

None.

## Files

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_mincore.rs`
  (15 green re-derivation/bookkeeping pins; zero defect_*)
- Evidence: `kernel/logs/rev-w25-mincore/`
  (`elf-remeasure.txt`, `evidence-slices.log`,
  `source-audit.log`, `suite-failed-diff.txt`,
  `evidence/host_reprobe.{py,log}`)
- Sidecar: `kernel/logs/solo-integration/rev-w25-mincore.cmd.txt`
