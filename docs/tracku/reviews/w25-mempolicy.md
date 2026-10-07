# REVIEW -- w25-mempolicy (rev-w25-mempolicy)

Hostile independent review of the merged `feat/w25-mempolicy`
lane: merge `0db9fce9b` ("w25-mempolicy: x1 -- first NUMA
memory-policy surface"), a squash-style single-parent commit on
`a742a967d`. Reviewed tree: `rev/w25-mempolicy` cut at the
wave1/integration tip `2dcf8d5df` -- the reviewed merge plus the
landed w25-inj-fixes / w25-cfg8-fixes heals; nothing in
`0db9fce9b..2dcf8d5df` touches the reviewed lane's files or
vmm_smoke/init.rs, so the review reads the merge's bytes as
landed. Every claim below was re-derived from committed bytes
and the carrier log -- none of the lane's recorded numbers were
trusted.

**VERDICT: REVISE -- 0C/0M/0m/5nn.** The lane's substantive
claims all re-derive clean: the wire is honest (43/43 marks,
all `rc=-38 ok=1`), the door ledger is exact
(`mp=22 sp=23 mb=15 ch=1` matches call-site count AND host
strace), the pack is byte-exact deterministic, the union ELF
shrank by one page and the 3888..4096 fence holds at demand
207, firstness holds, abi-freeze passes, the impl's own 8 pins
are honest. What fails is the lane's *provenance and
narrative surfaces*: the guest-kernel identity is falsified
with two contradictory labels on four surfaces, ~17 of 43
stage narratives are scrambled across three surfaces, the
impl row is parked inside the memfd-seal trio in the ROWS
table, and the header/persona comments carry stale or
unasserted claims.

## Re-derived TRUE (the lane's substantive claims all hold)

- **Merge identity + window.** `0db9fce9b` is a single-parent
  squash-style merge on `a742a967d`; `git diff --stat` on the
  merge measures exactly the recorded 22 files / +189666/-2:
  `.gitignore` (+6), `TRACK-U-NATIVE-USERLAND.md` (+1),
  `docs/tracku/W25_MEMPOLICY.md` (+175), `init/src/loader.rs`
  (+1/-1 one-line graft), `kernel/logs/solo-integration/
  w25-mempolicy.cmd.txt` (+179), 9 files under
  `kernel/logs/w25-mempolicy/`, `kernel/tests/r01a-host/src/
  lib.rs` (+5/-1) and `r_w25_mempolicy.rs` (+422),
  `tools/linux-guest/pack-w25-mempolicy-initramfs.sh` (+94,
  mode 100755), `tools/linux-guest/src/w25-mempolicy-init.c`
  (+943), `tools/linux-guest/src/w25-mempolicy-uart.h` (+164),
  `vmm_smoke/src/linux_leg.rs` (+63/-0). ZERO kernel/src,
  shared/, libveridian/, pm/, init/src beyond the graft, and
  zero other tools/ bytes. The loader graft re-aims
  `stage_span` to `{base:3888, limit:4096}` with the Re-aim
  clause comment -- byte-exact as recorded.
- **Carrier identity + clean run.** `kernel/logs/w25-mempolicy/
  carrier-release.host-smp1-m768.log` is 125,414 lines, sha256
  `961a1e753e99089a2396d8b25e67dddef725b7a3306730fa908c00eb6e414028`
  == `iter1_log_sha256` in the carrier cmd.txt
  (`iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, smp 1, mem 768, nested-VMX-KVM, cpu host,
  `-accel kvm -cpu host -m 768M -smp 1` on the command line).
  Teardown `:125414` = `[vmm_smoke] exiting`.
- **All 43 marks present, singleton, in W25MP_STAGES order,
  every rc=-38 ok=1.** The wire: `:32941 w25mp ini pid=1
  ppid=0 ok=1` ... `:75441 w25mp cnt mp=22 sp=23 mb=15 ch=1
  ok=1` ... `:79911 w25mp all <42 names> ok=1`; uniq -d over
  the mark stream finds zero duplicates; zero `w25mp fail`
  lines. The census arm consumed them all: `:125406
  [vmm_smoke] w25mp done: ini=1 ... all=1 mp=22 sp=23 mb=15
  ch=1`, strictly after the still-armed all-zero `:125405
  w25qc done:` tail (the quotactl persona was not in this
  boot -- its counters honestly read zero).
- **Door ledger exact, three ways.** Recount of the committed
  `w25-mempolicy-init.c`: 22 `w25mp_get` call sites (10
  detector/param stages + 6 set-stage read-backs + 4 mbind
  read-backs + mbd's dual F_ADDR/F_NODE pair), 23 `w25mp_set`
  sites, 15 `w25mp_mb` sites, 1 pipe report -- matching the
  guest's own `cnt mp=22 sp=23 mb=15 ch=1` AND the host
  dry-run strace (get_mempolicy x24 = 22 parent + the inh
  child's 2 via `w25mp_get_mempolicy`, set x23, mbind x15).
- **-ENOSYS refusal taxonomy consistent on the wire.** Every
  door call returns -38, including the F_ADDR|F_MEMS_ALLOWED
  -EINVAL edges, the mode-6 (-EINVAL) stages, the bad-flag
  window (bit 16/12/17) and the -EFAULT pointer stages -- the
  ni_syscall blanket refusal swallows the per-door
  distinctions, exactly what a !CONFIG_NUMA guest guarantees.
- **Guest kernel really is a !NUMA build.** Functional proof:
  the full 62-call ledger answers -38 with zero live verdicts.
  Config proof: Alpine linux-virt x86_64 published configs for
  the 6.6.x series carry `# CONFIG_NUMA is not set`
  (6.6.31-0-virt and 6.6.76-0-virt both checked). The lane's
  kallsyms-absence provenance could not be re-derived (the
  committed bzImage exposes no extractable compression stream
  on this box) -- the substance holds via the two independent
  oracles; the kallsyms claim itself is recorded as
  unverifiable-here, not falsified.
- **Persona determinism byte-exact.** gcc rebuild of
  `w25-mempolicy-init.c` sha256
  `40522e06f3ade469d3212a2f270ad3e742e81477d492ba97a3cf6874b0964247`
  and `pack-w25-mempolicy-initramfs.sh` output sha256
  `dab5e5ccc2828623c939995ae8d89275768695320508439f64de39c3801a6f85`
  -- both byte-exact vs the sidecar's records.
- **Three-way union ELF re-measure.** With the dispatch
  RUSTFLAGS verbatim: reviewed tip sha256
  `bfbd4049b4d4c2501a48d02836f68bbbf27300367d09d2607d41f5908de6fa0d`,
  LOADs 160+17+11 = 188 PT_LOAD -> demand 207 <= 208-slot
  armed window `3888..4096`; merge parent `a742a967d` sha
  `732b61d4..` measured 189 -> 208 == fence-exact. The merge
  SHRINKS the union by one PT_LOAD page (+63 lines absorbed
  in existing slack). `linux_leg.rs` is unchanged through
  `2dcf8d5df`; the measure at review tip reproduces
  `bfbd4049` byte-exact.
- **Census machinery honest.** `W25MP_STAGES` (:15027) is the
  43-name blob in wire order; `W25MP_CTRS` is a 47-entry
  AtomicU64 array; both arm sites (:21442 THR-line,
  :28799 tail-flush) run `rest.starts_with(name) &&
  rest.as_bytes().get(name.len()) == Some(&b' ')` -- no
  prefix aliasing among the 43 names or against `w25qc`;
  the `cnt ` dec_field path reuses `w25qc_dec_field` (:11582)
  for the four ledger fields; the done-print (:32899) is a
  loop that emits the armed counters strictly after the qc
  block. +63/-0 measured.
- **Firstness verified.** No `mempolicy|mbind|MPOL_` in the
  pre-merge tree outside the merge's own files -- corpus-virgin
  claim holds.
- **Host probe corrections are real.** `host-probe.log`
  (280 lines, 6.8.0-1061-aws `unshare -Urn`) documents the
  mode-5-legal correction (PREFERRED_MANY staged as smn/mny
  with live read-backs `pol=5` in dry-run) and the bad-flag
  window fix (bit15 = MPOL_F_STATIC_NODES legal -> edge moved
  to bit16); MOVE_ALL honestly recorded -EPERM under -Urn and
  left unstaged. The F-W25MP-1 bisect story (mode-5 probe
  series) is internally consistent.
- **Conflict-marker audit clean.** No diff3 residue in the 22
  files; `|||||||` hits inside the carrier log are guest-UART
  7-bit noise, not markers.
- **abi-freeze PASS** at bound proof `3553a7e24ba7`;
  fmt-check clean on the lane's pin file; authored files are
  US-ASCII.
- **Impl's own 8 pins are honest** (r_w25_mempolicy.rs):
  version-free "Alpine bzImage" provenance needle, correct
  census/stage/ledger needles, the leading-space `field()`
  parse that disambiguates `mp=` vs `smp=`. 8/8 green on this
  box.

## Findings -- falsified surfaces (all nn class; none touch the
kernel semantics or the wire's honesty)

- **F-W25MP-REV-1 (nn) -- guest-kernel provenance falsified,
  two contradictory identities on four surfaces.** The wire's
  own uname reads `Linux version 6.6.14-0-virt ... #1-Alpine`
  (carrier :7240 banner + the :80107-:80147 dump echoes; the payload is
  `kernel/payloads/linux/bzImage`, the committed Alpine
  6.6.14-0-virt image). The lane's authored surfaces claim:
  `docs/tracku/W25_MEMPOLICY.md` :6 and :97 "Alpine 7.1.13";
  `kernel/logs/solo-integration/w25-mempolicy.cmd.txt` :35
  "Alpine 7.1.13"; `tools/linux-guest/src/w25-mempolicy-init.c`
  :25-26 "buildroot 7.1.13"; `kernel/logs/w25-mempolicy/
  host-probe.log` :17 and :180 "buildroot 7.1.13". Two
  different wrong labels -- "7.1.13" is the tools/
  linux-guest/build.sh buildroot kernel the *block-device*
  lanes carry; this persona needs no disk and rode the
  committed stock payload. The uname never says 7.1.13 and
  the payload is not buildroot. (The impl's pin file carries
  version-free "Alpine bzImage" -- the honest needle.)
- **F-W25MP-REV-2 (nn) -- stage narrative scrambled ~17/43
  across three surfaces.** `docs/tracku/W25_MEMPOLICY.md`
  :40-70 narrate the stages against the committed persona;
  `kernel/logs/solo-integration/w25-mempolicy.cmd.txt` repeats
  the same narrative; the TRACK-U row echoes it. Re-checking
  each against `w25-mempolicy-init.c` shows ~17 slips:
  `gnz` narrated "maxnode=0" (it is maxnode=1 -- the
  zero-window edge); `gpu`/`gpe` swapped; `gpx` mis-narrated;
  `spi`/`sil` swapped; `sbl` narrated NULL where the code
  passes an empty mask; `ebm` narrated `nr_node_ids` where the
  call passes N_MEMORY; the `mb0`/`mny`/`ml0` triple swap;
  `mbs` narrated STRICT|MOVE-own-mm vs the staged STRICT-
  unmapped; `mem` narrated "mode 5" vs the staged mode 6;
  `mfl` narrated `1<<3` where the call passes `1<<8`; `mmv`
  narrated MOVE_ALL where the stage calls MOVE|STRICT; `mef`
  narrated unmapped where the stage passes a nodemask. The
  staged code is right; the narrative is not.
- **F-W25MP-REV-3 (nn) -- the impl ROWS row sits inside the
  memfd-seal trio.** `kernel/tests/r01a-host/src/lib.rs`
  `:13635 "| w25-mempolicy |"` is wedged between
  `| w25-memfd-seal-rev |` (:13634) and `| corr-w25-memfd-seal |`
  (:13636) -- the established seat discipline is a contiguous
  impl->rev->corr block per family. The w25-mempolicy trio
  needs to be sorted out of the memfd-seal block. (My own rev
  row lands pair-adjacent at :13636 regardless.)
- **F-W25MP-REV-4 (nn) -- stale EINVAL prose in the header.**
  `tools/linux-guest/src/w25-mempolicy-uart.h` :27 still says
  "(>= 5 is -EINVAL)" while :88-90 define `MPOL_PREFERRED_MANY
  5` and `MPOL_MAX 6` and the persona stages smn/mny at mode 5
  -- the comment contradicts the header's own constants.
- **F-W25MP-REV-5 (nn) -- init.c comment slips + TRACK-U
  numstat.** `w25-mempolicy-init.c` :617 claims the mbd
  readback verifies "pol 2 + mask {node0}" but the `nd` F_NODE
  call at :627 overwrites `w25mp_pol` before the :629 capture
  -- the live family never asserts pol==2 for mbd (the
  dry-run pol happens to be correct but unasserted). :771
  calls `1UL << 8` "MPOL_MF_LAZY" -- uapi has no such name;
  `MPOL_MF_LAZY` would be 1<<3. TRACK-U claims linux_leg.rs
  "+65/-0"; numstat measures "+63/-0".

## Evidence tree

`kernel/logs/rev-w25-mempolicy/`:

- `elf-remeasure.txt` -- three-way FEATURED union ELF rebuild
  (tip sha bfbd4049 -> 188 pages demand 207; parent a742a967d
  sha 732b61d4 -> 189 demand 208 fence-exact; byte-exact vs
  lane record).
- `source-audit.log` -- merge window/diffstat recount,
  door-ledger recount (mp=22 sp=23 mb=15 ch=1 three ways),
  emit discipline, firstness, conflict-marker audit, the
  four-surface provenance scan, fmt/ASCII.
- `kernel-semantics.txt` -- uapi numbers/constants vs
  syscall_64.tbl + mempolicy.h, mm/mempolicy.c edge
  re-derivation, !CONFIG_NUMA two-oracle proof, wire uname.
- `evidence-slices.log` -- line-numbered carrier slices
  (uname :7240 + dump echoes, mark run :32941..:79911,
  ledger :75441, census :125405-:125406, teardown :125414),
  dry-run + strace recounts, host-probe correction notes.
- `pack-rerun.txt` -- init sha 40522e06 + cpio sha dab5e5cc
  byte-exact re-derivation.
- `paired-suite-base.log` / `paired-suite-head.log` /
  `failed-base.txt` / `failed-head.txt` / `headonly-comm.txt`
  / `healed-comm.txt` -- paired r01a-host suite, base at the
  review tree's own base `2dcf8d5df` (the reviewed merge as
  landed plus the subsequent heals) vs the review tip.

## Paired suite comm

Paired `r01a-host` runs (cd /tmp, `RUST_MIN_STACK=16777216`,
`R01A_HOST_REPO_ROOT=<wt>`, per-leg `CARGO_TARGET_DIR`):
base = detached `2dcf8d5df`; head = this review's tip.
Head-only reds (comm -13): this review's five `defect_*`
expected-red pins plus the ambient committed-delta
`corr_scope_*`/bookkeeping family that trips on any lane's
own files -- see `headonly-comm.txt`. Base-only reds
(comm -23): none new attributable to the merge; the ambient
red wall class is unchanged. The green re-derivation pins
(10) all pass; the 5 `defect_*` pins are expected-red,
asserting the FIXED state -- they go green only when a corr
leg lands the heals. Zero impl-pin reds.

## Non-defects checked and cleared

- `features=` in the carrier cmd.txt omits
  `w22-virtio-console` -- same fixed metadata string on every
  sibling carrier cmd.txt; it records kernel-feature flags,
  not `VMM_SMOKE_FEATURES`. Not a finding.
- `w25qc done:` all-zero -- the quotactl persona was not
  booted this run; the counters are honestly zero. Not a
  finding.
- The `mp=`/`smp=` needle ambiguity in the impl pin is
  neutralised by the leading-space `field()` parse -- the pin
  is honest. Not a finding.
- The kallsyms-absence provenance (F-W25MP-REV-1's supporting
  claim) is unverifiable on this box -- the bzImage's payload
  has no extractable stream -- but two independent oracles
  confirm !CONFIG_NUMA. Recorded as unverifiable-here, not
  falsified.

## Corrective addendum (corr-w25-mempolicy)

The corrective lane `corr/w25-mempolicy` closed all five
findings; the `defect_F_w25mp_rev{1..5}_*` pins now stand
green at head.

| id | status | closure |
|----|--------|---------|
| F-W25MP-REV-1 | CLOSED | All four surfaces (lane doc x2, impl sidecar, init.c header, host-probe.log x2) now name the committed Alpine 6.6.14-0-virt payload the wire booted; the "Alpine 7.1.13"/"buildroot 7.1.13" split is gone. |
| F-W25MP-REV-2 | CLOSED | Doc stage bullets, impl sidecar chain, and the TRACK-U impl row now narrate the true verdicts: `gnz` maxnode=1 zero-bit window, `gpu` unmapped -EFAULT, `gpx` over-bound maxnode, `gpe` faulting nodemask, `spi` PREFERRED/`sil` INTERLEAVE read-backs, `sbl` NULL-mask, `mb0` DEFAULT clear, `mny` PREFERRED_MANY{node0}, `ml0` len-0 no-op, `mbs` MF_STRICT unmapped, `mem` mode-6, `mfl` internal flag bit 8, `mmv` MOVE|STRICT own-mm, `mef` nodemask fault. |
| F-W25MP-REV-3 | CLOSED | `| w25-mempolicy |` re-seated out of the memfd-seal trio; the mempolicy family's own impl->rev->corr block sits after `| corr-w25-memfd-seal |`, pair-adjacent. |
| F-W25MP-REV-4 | CLOSED | uart.h now reads ">= MPOL_MAX=6 is -EINVAL" beside its own MPOL_PREFERRED_MANY=5 constant. |
| F-W25MP-REV-5 | CLOSED | init.c's mbd block captures `long pv = w25mp_pol` between the F_ADDR and F_NODE readbacks and asserts `pv == W25MP_MPOL_BIND` on the live family; bit 8 is kernel-internal/unnamed on every lane surface; TRACK-U reads the measured +63/-0. |

Defect pins: `defect_F_w25mp_rev1_guest_provenance`,
`defect_F_w25mp_rev2_stage_narrative`,
`defect_F_w25mp_rev3_rows_seat`,
`defect_F_w25mp_rev4_uart_stale_prose`,
`defect_F_w25mp_rev5_persona_and_tracker` -- all flipped
green in the paired base-vs-head suite (evidence
`kernel/logs/corr-w25-mempolicy/`); corr pin file
`kernel/tests/r01a-host/src/r_corr_w25_mempolicy.rs`
re-derives each healed state.
