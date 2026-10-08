# REVIEW -- w25-mempolicy-home (rev-w25-mempolicy-home)

Hostile independent review of the merged `feat/w25-mempolicy-home`
lane: merge `e1adbd4d9` ("w25-mempolicy-home: x1 -- first
set_mempolicy_home_node surface"), a two-parent merge with
parents `580f72c15` (wave1/integration carrying the
fix/w25-boot-deposit heal @03fc8a1f0) and `0e079cb97` (lane
tip); merge-base `580f72c15`. Reviewed tree: `rev/w25-mempolicy-home`
cut AT the merge tip -- the merged tree is the lane tip's
tree, a clean graft onto the healed integration. Every claim
below was re-derived from committed bytes, a fresh host
re-probe, and a three-way ELF rebuild -- none of the lane's
recorded numbers were trusted.

**VERDICT: REVISE -- 0C/0M/0m/2nn.** Every substantive claim
re-derives byte-exact: the wire is honest (37/37 marks
singleton ok=1, all rc=-38), the door ledger is exact
(`hn=32 mb=11 mm=10 gp=1 sp=2` three ways), the pack is
byte-exact deterministic, the union ELF measure reproduces
the grafted clause's figures verbatim on all three commits,
firstness holds, abi-freeze passes, the impl's own 8 pins are
honest. What fails is the lane's *narrative surface*: the
doc's census-graft paragraph is the pre-heal snapshot
(superseded ELF figures + a predecessor census that no longer
sits adjacent), and the doc's "wire order" chain seats `prc`
one bullet early.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `e1adbd4d9` parents
  `580f72c15` + `0e079cb97`; merge-base `580f72c15`; merged
  tree == lane tip tree. Merge-side file set == the lane
  window, 18 files: `.gitignore` (+2), `TRACK-U` (+1),
  `docs/tracku/W25_MEMPOLICY_HOME.md` (+130),
  `init/src/loader.rs` (clause-only), 8 files under
  `kernel/logs/w25-mempolicy-home/` + the solo-integration
  sidecar, `lib.rs` x3 + `r_w25_mempolicy_home.rs` (+419),
  the persona init.c (+574), uart.h (+159), pack.sh (+91),
  `vmm_smoke/src/linux_leg.rs` (census graft). ZERO
  kernel/src, shared/, libveridian/, pm/, or other init/src /
  tools/ bytes -- re-measured with `git diff --stat/name-only
  580f72c15 0e079cb97`.
- **Carrier identity + clean run.** `kernel/logs/w25-
  mempolicy-home/carrier-release.host-smp1-m768.log` is
  116,924 lines, sha256 `143d0a4e038ddcced4ae4aaa0e03404d
  468b5e66a64b088fb3a4542454bbc39d` == `iter1_log_sha256` in
  the carrier cmd.txt (`exit_status=0`, `marker_misses=0`,
  terminal marker observed, smp 1 / m768 / cpu host /
  nested-VMX-KVM). Teardown `:116924 [vmm_smoke] exiting;
  teardown via SYS_PROCESS_EXIT`.
- **All 37 marks singleton, in W25HN_STAGES_B order, every
  one ok=1.** First counted mark `:32907 w25hn ini pid=1
  ppid=0 ok=1`; ledger `w25hn cnt hn=32 mb=11 mm=10 gp=1
  sp=2 ok=1`; presence `w25hn all <36 names> ok=1`; zero
  `w25hn fail`, zero `ok=0`. `w25hn done:` :116916 strictly
  after `w25pw done:` :116915 (the immediate predecessor
  census on the committed tree).
- **Hush preamble uncounted.** Three `w25xz` lines
  (:30162/:31077/:31849) precede the first mark and carry no
  `w25hn ` prefix -- the arm never sees them.
- **Door ledger exact, three ways.** Recount of committed
  `w25-mempolicy-home-init.c`: 32 `w25hn_hn` + 11 `w25hn_mb`
  + 10 `w25hn_mm` + 1 `w25hn_gp` + 2 `w25hn_sp` call sites ==
  the wire ledger == the dry-run strace tally on the persona
  pid (32 `syscall_0x1c2` + 11 mbind + 10 mmap + 1
  get_mempolicy + 2 set_mempolicy; the surplus mmap/munmap
  rows in the committed strace belong to the unshare/strace
  parent, not the persona).
- **Field decodes verbatim.** ENOSYS family: every measured
  door `rc=-38`; `hol s=0,-76` (munmap ok, two mbind -38s);
  `loc/ilv/prf/pmy/prc s=-38,0` (set_mempolicy/get readback
  pair); `dfl/lz1/nd1/n99/nmx/nbg/mix s=-38,-38`; `pmyr
  pol=-1` (the -38 leaves the init sentinel); `ini pid=1
  ppid=0`.
- **uapi grammar honest.** nr 450 = set_mempolicy_home_node
  `(start, len, home_node, flags)` -- a 4-arg sc4 door, NO
  pid handle. Taxonomy EINVAL (unaligned/bad flags/node
  range/len-wrap) / ENOENT (unmapped/never-policy'd) /
  EOPNOTSUPP (non-BIND/PREFERRED_MANY policy) / ENOSYS
  (stubbed). ESRCH/EPERM are not in this door's refusal
  classes on 6.8. The persona's uart.h grammar
  (sc3/sc4/sc5/sc6 wrappers, errno magnitudes, MPOL modes,
  F_NODE/F_ADDR, MAX_NUMNODES 1024) matches uapi headers
  verbatim.
- **Guest stub byte-exact.** vmlinux extracted from the
  committed Alpine bzImage (gzip @0x3eb9, 33,856,000 B ELF,
  stripped): `__x64_sys_set_mempolicy_home_node` at vaddr
  `ffffffff810d0000` = `f3 0f 1e fa` endbr64 + `48 c7 c0 da
  ff ff ff` mov rax,-38 + `e9 40 f8 91 00` jmp rel32 ->
  `ffffffff819ef850` = `c3 cc` __x86_return_thunk. The WEAK
  -ENOSYS stub is confirmed disassembled, not asserted.
  !CONFIG_NUMA double-proven: kallsyms carries the stub name
  but no mpol_dup/mbind_range machinery, AND the wire shows
  every door answering -38 live.
- **Own host re-probe.** This review wrote its own probe
  (raw inline-asm sc3/sc4/sc5/sc6 -- glibc's `syscall()`
  masks -errno as -1) under `sudo -n unshare --fork --pid
  --mount-proc -Urn` on 6.8.0-1061-aws: every lane verdict
  reproduces byte-exact (fl1/fl2/flh, nd1/n99/nmx/nbg,
  lwf/lov -EINVAL not ENOMEM, ual -EINVAL, unm/nop/dfl/prc/nul
  -ENOENT not EFAULT, loc/ilv/prf/mix -EOPNOTSUPP, pmy rc=0,
  pmyr pol=0, hol/prt/led rc=0, ord/ofl/ond/onu -EINVAL).
  Evidence: `kernel/logs/rev-w25-mempolicy-home/
  host-reprobe.{c,log}`.
- **Census machinery honest.** `W25HN_CTRS [AtomicU8; 42]`
  (:15535; 37 stage slots + 5 ledger fields, biggest field
  hn=32 < 256) + `#[unsafe(link_section=".data")]
  W25HN_STAGES_B [u8; 148]` (:15537, all 37 names in wire
  order) + ONE `fn w25hn_arm` (:15541) bare-called at both
  uart sites (:22044 after w25pw_arm THR-line, :29453
  tail-flush) + `w25qc_dec_field` ledger reuse (no private
  twin) + loop-driven `w25hn done:` print :33851 strictly
  after `w25pw done:` :33822.
- **Emit-after-check + fail non-aliasing.** Line-by-line:
  every door call precedes its `w25hn_mark_rc*` emit; `ok`
  computed inside the mark helper; `w25hn fail <s>` parks and
  cannot alias a stage (fail sits between prefix and stage
  name; the arm matches only a leading stage token + space).
- **Pack byte-determinism re-run x3.** gcc static -nostdlib
  init sha `42693024..` (18392 B), python newc cpio sha
  `6a89e541..` (19968 B) -- byte-identical on three runs,
  matching the sidecar's records.
- **Three-way FEATURED union ELF re-measure.** Verbatim
  RUSTFLAGS recipe + readelf ceil page-span + 18 stack + 1
  DDENV: merge base `580f72c15` sha `1da3267bf8f6ad589d74ce
  988cc694f6202b9dfbb75ec25b3c6b6696ac4685f1` LOADs
  163+18+12 = 193 PT_LOAD demand 212; lane tip `0e079cb97`
  AND merged tip `e1adbd4d9` sha `1db528cadce8a92cd0b52eb8
  4149c60c63bca1552ceb3acd43387c6121b72167` LOADs 164+18+12
  = 194 demand 213. The grafted clause's figures reproduce
  byte-exact; band 3840..4096 = 256 slots covers demand 213
  with +43 headroom; armed literals untouched.
- **FEATURED convention honored.** Both the elf-measure
  recipe and the carrier invocation build with
  `--features w22-virtio-console`.
- **Firstness.** `set_mempolicy_home_node`/`home_node`/`nr
  450`/`0x1c2` zero hits at merge base `580f72c15` across
  tools/ vmm_smoke/ kernel/tests shared/ libveridian/
  kernel/src docs/tracku -- the FIRST nr-450 measured
  surface claim holds.
- **Foreign census ambient nonzeros disclosed.** Every
  foreign w25 census `done:` reads all-zero on this wire
  except `w25rtc done:` (idx=21 ird=0 drd=19 dwr=2 uip=4
  bcd=11 sts=4 ram=0 -- RTC device boot traffic) and `w25mf
  done:` (u64::MAX = -1 sentinel fields). Neither pollutes
  the w25hn census (prefix + leading-token match).
- **Denial record superseded.** F-BOOT-1 (776/2326
  pre-owned panic at bootloader/src/main.rs:132 on pre-heal
  base 7219eae5b) exists only as recorded prose in
  host-probe.log + the lane sidecar; no denial log is
  committed; the landed carrier log is the proof.
- **No diff3 residue** on any lane-authored surface; the
  carrier's `|||` runs are guest-UART kallsyms noise
  (sibling precedent).
- **abi-freeze PASS** at bound proof `3553a7e24ba7`;
  authored files US-ASCII; fmt clean on the pin file.
- **Impl's own 8 pins honest** (`r_w25_mempolicy_home.rs`):
  machinery-intact + guest-init-wired + host-probe-verdicts +
  carrier-log proof + census-honest + stage-span-held +
  bookkeeping + ascii/admit -- 8/8 green on this box
  (paired-suite-head.log is the committed landed run).

## Findings -- narrative surfaces (all nn class; none touch
the wire's honesty or kernel semantics)

- **F-W25MH-REV-1 (nn) -- the doc's census-graft paragraph
  is the pre-heal snapshot.** `docs/tracku/
  W25_MEMPOLICY_HOME.md` :97-113 presents the SUPERSEDED
  7219eae5b-tip measure as "the FEATURED union ELF
  re-measure on this lane's tip": BASELINE `b2c17f4f..` (the
  w25-faccessat2 grafted tip) -> GRAFTED `2fd1f03f..`, 193->
  193 PT_LOAD, "demand 212 -> 212", "+44 headroom". The
  landed tip's true measure is `1da3267b..` -> `1db528ca..`,
  193 -> 194 PT_LOAD, demand 212 -> 213, +43 headroom --
  recorded correctly in the loader clause (:2941-2954), the
  TRACK-U impl row, and elf-measure.txt (which labels the
  pre-heal pair "superseded on rebase"). The doc paragraph
  was never updated at rebase. Same paragraph: "bare-called
  at both uart sites after `w25ft_arm`" and "a loop-driven
  `w25hn done:` print strictly after `w25ft done:`" name the
  w25ft census the graft's predecessor -- on the committed
  tree the w25pw census sits immediately before (arm
  :22043 -> :22044; print :33822 -> :33851; wire :116915 ->
  :116916). TRACK-U's impl row repeats both stale phrasings
  ("x2 sites after w25ft_arm", "strictly after w25ft's").
- **F-W25MH-REV-2 (nn) -- `prc` seated ahead of `mix` in the
  "wire order" chain.** The doc's stage chain claims wire
  order but seats `prc` inside the ENOENT bullet (:60,
  before the EOPNOTSUPP family); the wire and the STAGES_B
  blob emit `prc` after `mix` (position 30 of 37). The
  family grouping is right; the claimed ordering is not.

## Evidence tree

`kernel/logs/rev-w25-mempolicy-home/`:

- `elf-remeasure.txt` -- three-way FEATURED union ELF
  rebuild (base `1da3267b..` 193/212; lanetip + merged
  `1db528ca..` 194/213; byte-exact vs the grafted clause).
- `source-audit.log` -- merge window recount, mark census,
  ledger three-way recount, emit discipline, firstness,
  conflict-marker audit, ambient census disclosure.
- `kernel-semantics.txt` -- uapi numbers/grammar vs
  syscall_64.tbl + mempolicy.c order, the stub disasm
  evidence, the !CONFIG_NUMA two-oracle proof, wire uname.
- `evidence-slices.log` -- line-numbered carrier slices
  (hush preamble, mark run, ledger, census pair, teardown).
- `pack-rerun.txt` -- init `42693024..` + cpio `6a89e541..`
  byte-exact x3.
- `host-reprobe.c` / `host-reprobe.log` -- this review's own
  raw-asm probe + verbatim run output.
- `paired-suite-base.log` / `paired-suite-head.log` /
  `failed-base.txt` / `failed-head.txt` / `headonly-comm.txt`
  / `healed-comm.txt` -- paired r01a-host suite, base at the
  merge tip `e1adbd4d9` vs the review tip.

## Paired suite comm

Paired `r01a-host` runs (cd /tmp, `RUST_MIN_STACK=16777216`,
`R01A_HOST_REPO_ROOT=<wt>`, per-leg `CARGO_TARGET_DIR`):
base = detached `e1adbd4d9`; head = this review's tip.
Head-only reds (comm -13, 16): this review's two `defect_*`
expected-red pins plus the ambient committed-delta family
that trips on any new authored surface -- 13 `corr_scope_*`
pins + `r_rev_w16_unsafe_docs::bookkeeping`; see
`headonly-comm.txt`. Base-only reds (comm -23): zero; none
new attributable to the merge. The green
re-derivation pins all pass; the 2 `defect_*` pins are
expected-red, asserting the FIXED state -- they go green
only when a corr leg lands the heals. Zero impl-pin reds.

## Non-defects checked and cleared

- `features=` in the carrier cmd.txt omits
  `w22-virtio-console` -- the runner's fixed kernel-feature
  metadata string (sibling convention), not
  VMM_SMOKE_FEATURES (the env var carries it). Not a
  finding.
- Foreign `w25*` census `done:` lines all-zero -- their
  personas were not booted this run; honestly zero. The two
  disclosed ambient nonzero lines (w25rtc device stats,
  w25mf -1 sentinels) are non-polluting. Not a finding.
- The dispatch's own grammar sketch ("pid handle, first_node,
  last_node, ESRCH, EPERM/EPFNOSUPPORT") belongs to a
  different door family -- the lane's own grammar is the
  correct (start,len,home_node,flags) surface. Not a lane
  defect; noted for the record.
- `w25hn arm` is a counted stage name AND `w25hn_arm` is the
  census fn -- no aliasing: the arm scans the mark's leading
  stage token, never code names. Not a finding.

## Corrective addendum (corr-w25-mempolicy-home)

Corrective lane `corr/w25-mempolicy-home` closing both
findings, branched off `origin/wave1/integration` tip
`b8e1c55b3` (this review's own merge). Both were
narrative-surface defects on the lane's own record
surfaces; the wire, the ledger, the census machinery, the
ELF fence measure, and every production byte stand
untouched. Zero edits to the findings above.

| id | status | closure |
| --- | --- | --- |
| F-W25MH-REV-1 (nn) | CLOSED | The lane doc's census-graft paragraph, the impl sidecar's FENCE block and the TRACK-U impl row now record the healed-tip measure -- BASELINE sha256 `1da3267b..` 193 PT_LOAD (163+18+12) demand 212 -> GRAFTED sha256 `1db528ca..` 194 PT_LOAD (164+18+12) demand 213, DELTA +1 page via the LOAD1 chain push, +43 headroom inside the frozen 3840..4096 band -- and name the w25pw census the graft's true immediate predecessor (bare-called after `w25pw_arm`, `w25hn done:` print strictly after `w25pw done:`). The pre-heal measure is marked superseded provenance only (it lives verbatim in `kernel/logs/w25-mempolicy-home/elf-measure.txt` under "Prior measures (superseded on rebase)"); no superseded literal is carried forward on the lane doc as current. |
| F-W25MH-REV-2 (nn) | CLOSED | `prc` re-seated in true wire order strictly after `mix` on every surface that enumerates the marks: the lane doc gives `prc` its own bullet immediately after `mix` (position 30 of 37 in W25HN_STAGES_B order, matching the carrier wire order) and the TRACK-U impl row's chain re-seats the `mix`/`prc` pair. The impl sidecar's probe block and `host-probe.log` already listed `prc` after `mix` -- verified, untouched. |

Defect pins flipped green: `defect_F_w25mh_rev1_stale_graft_narrative`
and `defect_F_w25mh_rev2_prc_wire_seat` in the frozen
`kernel/tests/r01a-host/src/r_rev_w25_mempolicy_home.rs` (the
review module itself is byte-identical). The corr module
`kernel/tests/r01a-host/src/r_corr_w25_mempolicy_home.rs`
re-derives the healed states host-side; evidence under
`kernel/logs/corr-w25-mempolicy-home/`.
