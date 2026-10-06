# REVIEW w25-mremap (hostile review lane)

Scope: the merged `w25-mremap` chain (userland lane 48 --
the first `mremap(2)` e2e leg: a 4 MiB PROT_NONE reservation
+ head-carve mints a deterministic hole at
`0x600000000000`, an 8 KiB anon map grows in place
(grown half zero-fill on first touch), a blocker VMA forces
the decision, growth without MAYMOVE earns `-ENOMEM`,
MREMAP_MAYMOVE relocates byte-exact with the old VA proven
unmapped by `read(/dev/zero)` probes, an in-place shrink
releases the tail, MREMAP_DONTUNMAP same-size move
relocates with the old VMA re-faulting zeros, then five
`-EINVAL`/`-EFAULT` refusal doors and a five-munmap
teardown; census `w25mr` + `mr`/`mm`/`um`/`ef` call
ledgers). Merge point: `5594a01d4` on `wave1/integration`
(parents `5ead24b39` integration side + `daf789df1` lane
tip; lane base `01bb2e5c8`); review tree: `5594a01d4`
itself (the tip at review time IS the reviewed merge).
Review-only: no `kernel/src`, `shared`, `libveridian`,
`vmm_smoke`, `init/src`, or `tools` edits were made by
this lane.

VERDICT: **REVISE -- 0C/0M/2m/1nn**

Zero critical, zero major: every load-bearing claim
re-derived byte-exact -- all twenty-two `w25mr` stage marks
verbatim at their own line numbers in wire order, the three
FNV-1a checksums recomputed and matching the wire, every
field decode honest (real relocation with byte-exact 16 KiB,
-ENOMEM/-EINVAL/-EFAULT doors verbatim, DONTUNMAP old-VMA
zero-refault), the census machinery counts each stage once
at both scan sites plus the call ledgers, the persona and
the pack artifacts rebuild byte-identical to the recorded
shas, the stage_span armed cell is `limit: 4068` with both
clause shas verbatim, and the merge scope is exactly the
declared 17 files with zero
kernel/src/shared/libveridian bytes. Two minors (the
paired-suite record files the true head-only set under the
"healed" direction and the sidecar's host-verification
claim cannot be true on a real Linux kernel) and one nit
(the unqualified sibling-census all-zero claim) -- all
committed-record falsities; no mechanism or evidence byte
damaged.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `5594a01d4` = merge of
   `5ead24b39` (integration side, the corr-w25-ept-fixes
   merge) + `daf789df1` (lane tip). `git diff --name-only
   5ead24b39 5594a01d4` = exactly the declared 17 files:
   .gitignore, TRACK-U row, docs/tracku/W25_MREMAP.md,
   init/src/loader.rs (the armed-cell line), the solo-
   integration + carrier .cmd.txt records, the carrier log,
   comm-head-only.txt (0B), comm-healed.txt, both suite
   failed lists, lib.rs, r_w25_mremap.rs, pack script,
   w25-mremap-init.c, w25-mremap-uart.h,
   vmm_smoke/src/linux_leg.rs. Zero kernel/src/, shared/,
   libveridian/ bytes.
2. **Carrier identity.** `kernel/logs/w25-mremap/carrier-
   release.host-smp1-m768.log`: 105,970 lines, sha256
   `6a846a4d74b141bc1ade2985f395a15a5a922319f088cdea32791d77b989820d`
   == its `.cmd.txt` `iter1_log_sha256`;
   `iter1_terminal_marker=observed`, `marker_misses=0`,
   `exit_status=0`, `mode=linux-guest-carrier`, QEMU
   `-accel kvm -cpu host -m 768M -smp 1 -serial stdio`,
   host `6.8.0-1061-aws`. Teardown :105970 `[vmm_smoke]
   exiting; teardown via SYS_PROCESS_EXIT`. Zero `w25mr
   fail`, zero panic/Oops/BUG: lines.
3. **All twenty-two stage marks, byte-exact at their own
   line numbers, in wire order**: :33058 ini -> :34424 rsv
   -> :35658 map -> :36889 fil -> :38387 gip -> :39832 zfi
   -> :41066 blk -> :41991 enm -> :43511 mov -> :44610 old
   -> :46108 shr -> :47022 sht -> :48713 dmm -> :50353 dtm
   -> :51279 eif -> :52205 eib -> :53130 eiu -> :54056 eid
   -> :54982 eum -> :55841 unm -> :57075 cnt -> :60488 all
   -> :105961 `w25mr done:` census (all-1s + `mr=10 mm=4
   um=6 ef=3`) -> :105970 teardown. Every mark a singleton.
4. **Field decodes.** rsv `ptr=0000600000000000 uhr=0`
   (reservation lands exactly, head-carve munmap rc 0); map
   same VA; fil `ck=9dd1080e82d90383`; gip `same=1 pv=1`
   (in-place grow, first 8 KiB preserved); zfi `z=1 wr=1
   ck=22a58e916c7a4383` (grown half reads zero-fill); blk
   `ptr=0000600000004000`; enm `rc=-12` (-ENOMEM against
   the blocker); mov `ptr=00007fde554ec000 moved=1 pv=1`
   (real relocation, byte-exact 16 KiB); old `p0=-14
   p1=-14` (both `read(/dev/zero, dead_va, 1)` probes earn
   -EFAULT); shr `same=1 pv=1` (in-place shrink); sht
   `p=-14`; dmm `ptr=00007fde554f2000
   ck=a507f9ed4c78c383`; dtm `ptr=00007fde554f0000 moved=1
   pv=1 zr=1` (DONTUNMAP same-size move: new VA carries
   contents, old VMA re-faults zeros); eif/eib/eiu/eid
   `rc=-22` x4 (-EINVAL doors: FIXED-without-MAYMOVE, flag
   0x8, unaligned old_address, DONTUNMAP grow); eum
   `rc=-14` (never-mapped old_address); unm `u=5`; cnt
   `mr=10 mm=4 um=6 ef=3`.
5. **FNV-1a checksums recomputed.** The persona fills
   `b[i] = (i*0x9e + 0x3d) ^ salt`: fil (salt 0x00, 8 KiB)
   = `9dd1080e82d90383`, zfi (second half salt 0xff, 16
   KiB) = `22a58e916c7a4383`, dmm (salt 0x5a, 8 KiB) =
   `a507f9ed4c78c383` -- all byte-exact against the wire
   values.
6. **Census machinery.** 26 `let mut w25mr_*` decls
   (:13803.. -- 22 stage counters + mr/mm/um/ef ledgers);
   44 unguarded `contains("w25mr <stage> ")` arms = 22
   needles at BOTH the completed-line scan (:18647..) and
   the pending tail-flush mirror (:24607..);
   `fn w25mr_dec_field` :11113 fed by `uart.line(n)` /
   `uart.line(uart.pending())` on the cnt mark at both
   sites; `w25mr done: ini=` print :27384 sits after
   `w25sr done:` :27332 (the lane's own frame had it after
   `w25it done:` :27259 -- scm-rights merged in between,
   chronological order holds).
7. **Persona source honest.** Call ledger from source: 10
   `w25mr_mremap(` (gip enm mov shr dtm eif eib eiu eid
   eum) + 4 `w25mr_mmap(` (rsv map blk dmm) + 6
   `w25mr_munmap(` (rsv head-carve + unm x5) + 3
   `w25mr_probe_efault(` (old x2 + sht) -- matching the
   cnt mark exactly. Emit-after-check per stage: each mark
   flushes after its `v_*` verdict is computed, then
   `fail()` parks on !v (the mark flushes first,
   honestly labeled ok=0, and nothing after it emits);
   a primitive-failure bail before the verdict emits no
   mark at all -- both honest. The w25rz hush marks
   ride outside the census by prefix.
8. **Persona rebuild byte-exact.** Re-running
   `tools/linux-guest/pack-w25-mremap-initramfs.sh` (mode
   100755, gcc `-static -nostdlib -ffreestanding
   -fno-stack-protector -fno-pie -no-pie -Os -Wall
   -Wextra`, python newc 13-field entries) on this
   worktree yields init ELF sha256
   `7779da5238e40417c3f7ddd73cbe8cfff2d171339a7830ca3cf871bcf41c11b8`
   + cpio sha256
   `8b21e94a1bfaeefae811d57f198dc069f350176d5a539306e76b38e05d742c82`
   -- identical to the sidecar's recorded pair.
   kernel/logs/rev-w25-mremap/pack-rerun.txt.
9. **stage_span chain.** Armed cell on the merged tip:
   `base: 3888` + `limit: 4068` (init/src/loader.rs
   :2804). The lane clause records verbatim `162 PT_LOAD
   pages (135+16+11) = demand 179`, `limit 4066 -> 4067`,
   ELF sha `f80e69ac..`; the integrator clause records
   `163 PT_LOAD pages (136+16+11) = demand 180`,
   `limit 4067 -> 4068`, ELF sha `83b30ca2..`. Armed
   literals re-derived at all three points: base
   `01bb2e5c8` `limit: 4066`, lane head `daf789df1`
   `limit: 4067`, merged tip `limit: 4068`. The lane's own
   `stage_span_reaimed` pin was healed by the integrator
   at merge (`limit: 4067` -> `limit: 4068` + heal
   comment) and is green at the merged tip.
10. **Novelty.** Zero `w25mr`/`w25-mremap`/`w25mr_dec_field`
    machinery bytes at parent `5ead24b39` (git grep over
    tools/linux-guest, vmm_smoke, kernel/tests, init/src).
11. **Lane records honest where checkable.** The sidecar's
    carrier identity claims (105,970 lines, sha 6a846a4d,
    marker_misses=0) all match the committed log; the
    recorded suite tails (base 863 / head 875 failed)
    match the committed failed lists' line counts; the
    lane doc's stage-tag order is the wire order; the
    TRACK-U row text matches the merge diff.

## Findings

### F-W25MR-REV-1 (m): the paired-suite attribution is inverted -- comm directions swapped, "ZERO head-only" false, "proven flake" circular

`w25-mremap.cmd.txt` :235-258 records: "the comm -3 names
ZERO head-only lines -- this lane introduces no newly-red
test at all" and "The opposite comm direction names 12
'healed' lines (comm-healed.txt): 8 x review_bookkeeping +
4 x stage_span-family pins ... ALL 12 re-run serially on
the SAME base worktree pass ... they are parallel-suite
flake, not lane effect". The committed files implement the
same claim: `comm-head-only.txt` is 0 bytes,
`comm-healed.txt` carries 12 lines.

The truth from the lane's own committed suite files: the
12 lines in `comm-healed.txt` ARE the head-only set -- each
is present in `suite-head-failed.txt` and absent from
`suite-base-01bb-failed.txt` (recomputed `comm -23` =
exactly those 12; `comm -13` = empty). Both committed comm
files record the wrong direction, and the narrative
inverts the attribution:

- The 4 stage_span-family pins (`r_w25_itimer::
  stage_span_reaimed`, `r_rev_w25_userfaultfd::
  stage_span_chain_verbatim` + `defect_C_w25uf_rev1_
  stage_span_under_armed`, `r_corr_w25_userfaultfd::
  corr_rev1_stage_span_healed`) all assert the armed
  literal `limit: 4066` -- green at base (armed 4066),
  deterministically red at the lane head (armed 4067).
  This is the sanctioned "foreign stage_span family trips
  on the lane's own armed re-aim" class -- head-only, not
  healed, and a lane effect rather than flake.
- The 8 review_bookkeeping pins trip on the suite's dirty
  pre-commit working tree: their read-only scope guard
  diffs `git diff --name-only HEAD` and at suite time the
  lane's uncommitted tools/ + vmm_smoke/ bytes were still
  in the working tree. Green at the clean detached base,
  red at head -- again head-only.
- "ALL 12 re-run serially on the SAME base worktree pass"
  is circular evidence: on the base worktree the
  stage_span pins' asserted literal `limit: 4066` still
  holds and the bookkeeping pins see a clean tree -- they
  cannot but pass there. The serial re-run says nothing
  about why they were red at head; it cannot classify
  them as "parallel-suite flake".

The reds themselves are sanctioned classes (armed-literal
displacement + dirty-tree scope trips -- the same classes
the itimer review's own comm whitelists), so the lane's
mechanism is undamaged; the defect is that the committed
record files the true head-only set under "healed" and
fabricates "ZERO head-only ... no newly-red test at all".

FIXED state: `comm-head-only.txt` carries the 12 true
head-only lines, `comm-healed.txt` is empty, and the
sidecar records the honest direction + classification
(armed-literal displacement + dirty-tree scope trips, not
flake). Pin: `defect_m_w25mr_rev1_comm_direction_swapped`.

### F-W25MR-REV-2 (m): the host-verification claim is impossible -- same-size MREMAP_MAYMOVE does not relocate on real Linux

`w25-mremap.cmd.txt` :156-163: "Persona design was
additionally host-verified before the guest run: the same
binary's mark chain on the 6.8 host kernel produces every
verdict the guest later printed (the reservation/hole
scheme, blocked -ENOMEM, real MAYMOVE relocation, both
-EFAULT probes, DONTUNMAP same-size move + old-VMA
zero-refault, all refusal doors)".

On a real Linux host a same-size
`mremap(p, L, L, MREMAP_MAYMOVE)` returns the old VA --
the kernel only attempts relocation when a grow cannot
extend in place; `MREMAP_DONTUNMAP` is the only flag that
forces a same-size move. The persona's `mov` stage calls
`mremap(map, 16384, 16384, MAYMOVE)` and its verdict
requires `nva != map` -- so on a real host the call
returns `map`, `v_mov = 0`, `fail("mov")` parks the
persona, and the remaining 13 stage marks never emit. The
claimed full mark chain cannot be produced on a real 6.8
host kernel.

Reproduced directly: this box runs `6.8.0-1061-aws` --
the same kernel family the carrier's `.cmd.txt host=`
line records. Re-running the persona's exact syscall
chain on it: same-size MAYMOVE returns the same VA
(mov would fail), while the DONTUNMAP same-size move DOES
relocate with the old VMA re-faulting zero pages
(matching the guest's `dtm` verdict) and the
reservation/hole/ENOMEM/EINVAL doors all match the
guest's verdicts. kernel/logs/rev-w25-mremap/
host-verify.txt.

Veridian's same-size relocation is a legitimate kernel
choice -- the persona correctly tests the guest's actual
behavior (`mov ptr=00007fde554ec000` on the wire is a
real relocation). The defect is the recorded claim that a
real Linux host produced every one of those verdicts.

FIXED state: the claim is corrected -- either scoped to
the verdicts a real host can reach (mov parks under real
Linux) or the host-verification step is dropped. Pin:
`defect_m_w25mr_rev2_host_verify_overclaimed`.

### F-W25MR-REV-3 (nn): "the sibling lanes' censuses print all-zero on this run" -- falsified by w25rtc and w25mf

`w25-mremap.cmd.txt` :170-175: "the sibling lanes'
censuses print all-zero on this run (the `[vmm_smoke]
w25** done:` lines zeroed; e.g. `w25it done: ini=0 ...`,
`w25uf done: ini=0 ...`) -- honest zeros".

The committed carrier carries nonzero sibling censuses:
`w25rtc done:` :105912 (idx=32 drd=30 dwr=2 uip=6 bcd=19
sts=5 -- the rtc leg's ambient probe counters, populated
by the loader wall-clock reads every boot) and `w25mf
done:` :105916 (twenty `18446744073709551615` = u64::MAX
never-ran sentinels + marks=0). The cited examples
(w25it, w25uf) do print honest zeros, but the unqualified
claim is false. Same over-general claim class as
F-W25IT-REV-5 / F-W25XA-REV-4. (`w25sr done:` is absent
from this log because the lane's build predates the
scm-rights merge -- consistent, not a defect.)

FIXED state: the claim scopes to the persona-driven
censuses or names the exceptions. Pin:
`defect_n_w25mr_rev3_sibling_census_zeroed`.

## Non-findings (checked and cleared)

- `fil`'s `ck8 != 0 && ck8 == w25mr_fnv(map, 8192)` and
  `zfi`'s `ck16 == w25mr_fnv(map, 16384)` read as
  tautological self-comparisons (`fnv(x) == fnv(x)` --
  they verify stable readability, not that the fill
  landed). Not a live hole: a faulting fill would
  SIGSEGV the persona before any mark, breaking the
  ledger count; and the checksums DO bind real pattern
  bytes -- the mov/dtm legs compare them across
  relocation (different VAs, real checks).
- `zfi`'s `wr=1` is a printed literal, not a computed
  field -- honest: the write cannot fail silently (a
  fault kills the persona) and the pattern is verified
  downstream by mov's relocation checksum.
- The persona asserts veridian-specific behavior
  (same-size MAYMOVE relocation) that real Linux does
  not perform -- legitimate: the kernel under test IS
  veridian; the wire records the actual guest verdict.
  The sidecar's confusion of that with host-verifiable
  equivalence is F-2, not a persona defect.
- The `eiu` door passes `nva + 1` as old_address -- the
  unaligned address earns -EINVAL before any range
  arithmetic; correct door for the flag checks.
- `unm`'s fifth munmap covers the whole reservation --
  munmap over partially-unmapped ranges still rc 0;
  `u=5` honest.
- Merge `.gitignore` tail clean: the w25-mremap
  negation pair lands last after the w25-scm-rights
  pair; no diff3 conflict markers anywhere in the
  merged tree's text files (binary fuzz-corpus hits
  are raw bytes, not residue).
- The impl pin asserts the healed `limit: 4068` +
  both clause shas -- all verified true; no stale
  armed literal is pinned.
- TRACK-U row is correct on `rc=-22`/`rc=-14`/the
  `u=5` teardown and the `w25sr`-after-`w25it` census
  order; the F-1/F-2/F-3 falsities live only in the
  sidecar + comm files, not shared.
- `w25mf`'s u64::MAX fields are sentinel ledgers by
  convention (never-ran == !0), not corruption -- the
  falsity is the "all-zero" claim, not the values.
- `sys_mmap` nr 9 / `sys_mremap` nr 25 / `sys_munmap`
  nr 11 / `sys_read` nr 0 / MREMAP flags 1|2|4 /
  errno 12/14/22 all match the box's real x86_64 uapi
  headers.

## Gate state

- `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib` paired
  base-vs-head: base (detached `5ead24b39`) 11367 passed /
  874 failed; head (review tip `2f58ba232`) 11374 passed /
  893 failed. Head-only reds = this review's three
  defect_* pins + the suite pin's self-referential
  bootstrap + 16 foreign committed-delta trips (11
  corr_scope guards + the itimer/scm-rights stage_span
  pins displaced by the merge's armed 4066 -> 4068
  re-aim + unsafe_docs/ept-fixes/virtq bookkeeping-
  scope trips on the review's own new committed
  files); base-only
  reds = 1 ambient committed-delta heal
  (r_rev_w20_pdptr_shadow). Zero
  `r_w25_mremap::tests::*` reds; zero impl-module reds;
  every green re-derivation pin passes. See
  `kernel/logs/rev-w25-mremap/{base,head}-failed.txt` +
  `suite-comm.txt`. (The first measured run also carried
  this lane's own merge_scope_verbatim red -- a HEAD==
  MERGE assert a committed tip can never satisfy --
  fixed to rev-list --parents on the recorded object and
  the comm re-measured.)
- `bash tools/check-abi-freeze.sh`: PASS.
- `cargo +nightly-2026-09-02 check -p vmm_smoke
  --target x86_64-unknown-none`: clean.
- Persona rebuild + stage_span armed literals:
  `kernel/logs/rev-w25-mremap/{pack-rerun.txt,
  stage-span-measure.txt}` -- byte-exact.
- Host reproduction of the mov verdict limit:
  `kernel/logs/rev-w25-mremap/host-verify.txt`.
- US-ASCII: all authored files scan zero non-ASCII
  bytes.

Expected-red pins this lane adds:
`defect_m_w25mr_rev1_comm_direction_swapped`,
`defect_m_w25mr_rev2_host_verify_overclaimed`,
`defect_n_w25mr_rev3_sibling_census_zeroed` -- all
asserting the FIXED states above, red until the
corrective lane lands them.

## Corrective addendum (corr-w25-mremap)

The corrective lane `corr/w25-mremap` (PR `corr-w25-mremap:
x3`) closed all three findings. The findings above stand
verbatim -- they describe the record as it existed at
review time; the closures below describe the committed
state after corr-w25-mremap landed.

| id | status | closure |
|----|--------|---------|
| F-W25MR-REV-1 | CLOSED | The comm direction is honest: `kernel/logs/w25-mremap/comm-head-only.txt` carries exactly the 12 true head-only lines (recomputed `comm -23` of the two committed suite failed lists, asserted line-equal in-pin) and `comm-healed.txt` is empty (the `comm -13` direction names nothing). The impl sidecar's SECOND PASS records the honest direction, files the 12 under their two true classes (4 stage_span-family armed-literal displacements + 8 review_bookkeeping dirty-tree scope trips), and discloses the earlier serial base re-run as circular evidence. The inverted record's literals are gone from the sidecar. |
| F-W25MR-REV-2 | CLOSED | The host-verification claim is scoped to the verdicts a real Linux host can reach: a same-size `mremap(.., MREMAP_MAYMOVE)` returns the old VA on the 6.8 host kernel (re-verified by the corr lane's re-compiled in-pin probe; `MREMAP_DONTUNMAP` same-size still relocates with the old VMA zero-refaulting), so the persona's `mov` verdict (`nva != map`) cannot print on the host -- the persona parks there, and the wire's `mov` relocation is recorded as a veridian-specific kernel choice. |
| F-W25MR-REV-3 | CLOSED | The census sweep is scoped to mark-driven censuses and names both exceptions verbatim: `w25rtc done:` carries device-ambient nonzero counters (idx=32 drd=30 dwr=2 uip=6 bcd=19 sts=5) and `w25mf done:` carries u64::MAX sentinel ledgers -- both re-parsed off the frozen carrier in-pin. |

Defect pins: the three `defect_*_w25mr_rev*` pins in
`kernel/tests/r01a-host/src/r_rev_w25_mremap.rs` asserted
the FIXED states and were red on the integration tip;
corr-w25-mremap flips all three green without touching
the review pin file or this report's findings. The corr
lane's own pin file `r_corr_w25_mremap.rs` re-derives
each healed state host-side (comm sets recomputed from
the committed suite failed lists; the mremap host probe
re-compiled and re-run; the carrier census lines
re-parsed) and guards the corr delta to record surfaces.
Corr doc: `docs/tracku/CORR_W25_MREMAP.md`; sidecar:
`kernel/logs/solo-integration/corr-w25-mremap.cmd.txt`.
