# REVIEW: w25-mmap-fault (hostile independent review)

Lane reviewed: `feat/w25-mmap-fault`, merged onto `wave1/integration`
at merge `f24404072` (parents `0145bbc33` / `2b52e1879`), plus
integrator heal `35c5a61cc` (union stage_span band 4024->4025 demand
137 + loader arm 5_194->5_206 + r_audit_merge24/r_audit_merge32
needle re-aims).
Carrier: `kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log`
(sha256 `724d561edbafd914578406399186a13821def7f01157d7c09ed23d714d08fa3c`,
93,443 lines -- recomputed on this tree, byte-identical to the
`.cmd.txt`'s `iter1_log_sha256`), invocation
`kernel/logs/solo-integration/w25-mmap-fault.cmd.txt`.

Method: every claim re-derived from the committed carrier bytes and
the merged source, never from the lane's own report or pins. The
si_addr claims were recomputed from the carrier's own `map` mark and
cross-checked against the exception-intercept exit quals, which are
hardware's copy of the same bytes; the #PF path was verified from
kernel source (`vmxrun.rs`), not inferred from the marks.

## Verdict: SOUND -- 0 critical / 0 major / 0 minor / 2 notes

The substantive claim is true and pinned: the guest's first real
page-fault e2e ran -- anonymous mmap, the demand fault that
materialized the page, two PROT_NONE probes each delivering a real
SIGSEGV through the guest's own fault path with si_addr byte-exact,
the re-arm, and munmap. Two record-semantics notes are filed as
`defect_*` pins asserting the FIXED state (expected-red until a
corr lane).

## Claim-by-claim re-derivation

### Claim 1: the chain ran, in order, verbatim

VERIFIED verbatim from the carrier -- every mark is present exactly
as the persona emits it, in causal order on the single COM1 wire:

- `:32978` `[guest] veridian-ldd guest: w25mm init pid=1 ppid=0`
  -- the persona ran as /init (pid 1), behind the `w25mz` hush
  marks (:30321 `printk-mute rc=1`, :31237 `echo-off n/a`,
  :32008 `mounts=0`; a disjoint prefix the census never counts).
- `:33749` `w25mm ins rc=0` -- rt_sigaction(SIGSEGV,
  SA_SIGINFO|SA_RESTORER) installed before any faulting stage.
- `:35182` `w25mm map ptr=00007fb0c733c000 len=4096 ok=1` --
  the kernel-picked 47-bit anonymous private mapping.
- `:36536` `w25mm dmd w0=90 r0=90 w1=165 r1=165 ok=1` -- the
  demand fault materialized the page (0x5a@0, 0xa5@4095 read
  back); the fault's own intercept exit precedes it
  (`reason=0x0 qual=0x7fb0c733c000 rip=0x401607 -> stop` :35192).
- `:37308` `w25mm ptn rc=0` -- mprotect(PROT_NONE) succeeded;
  the probe intercept (`qual=0x7fb0c733c101 rip=0x401733`)
  lands :37318, immediately after.
- `:38927` `w25mm dlv sig=11 sno=11 code=2 addr=00007fb0c733c101`
  -- the first delivery, emitted from inside the SA_SIGINFO
  handler (the mark is a `[guest]` uart emit; vmm code never
  writes it).
- `:40711` `w25mm adr n=0 exp=00007fb0c733c101 got=00007fb0c733c101
  ok=1` -- the parent's si_addr verdict; exp is the runtime map
  pointer + 0x101, got is the handler-recorded CR2.
- `:42331` `dlv ... addr=00007fb0c733c234` (intercept
  `qual=0x7fb0c733c234 rip=0x4017f8` :40721) and `:44115`
  `adr n=1 ... ok=1` -- the second delivery, proving the mask
  restore inside siglongjmp kept SIGSEGV deliverable.
- `:45393` `w25mm rw2 rc=0 wr=60 rd=60 pv=90 ok=1` -- re-arm RW
  succeeded, 0x3c@0x234 wrote and read back, and the demand-fault
  byte persisted (pv=90 == 0x5a: same page, never remapped).
- `:46164` `w25mm unm rc=0`; `:47993` `w25mm all ins=1 map=1
  dmd=1 ptn=1 seg=2 adr=2 rw2=1 unm=1 ok=1` -- every `all` field
  derives from a recorded event in source (rcs, the read-back
  verdicts, the handler's own delivery count, the si_addr
  verdicts); `ok` is their conjunction.
- `:93435` `w25mm done: ins=1 map=1 dmd=1 ptn=1 dlv=2 adr=2
  rw2=1 unm=1` -- the census, immediately after the `w25fx done`
  sibling ledger (:93434, all zeros since this persona emits no
  w25fx marks) and 8 lines before clean teardown :93443.

### Claim 2: si_addr is byte-exact

VERIFIED by independent re-derivation, not by trusting the marks:
the map mark's `ptr=00007fb0c733c000` is parsed, the two expected
probe addresses are computed as `map+0x101`/`map+0x234`, and each
delivery's `addr` field plus each verdict's `exp`/`got` fields all
equal the computed values. Independently, the three exception
intercepts carry the same bytes as their exit quals --
`qual=0x7fb0c733c000` (demand), `c101` (load), `c234` (store) --
which are hardware's CR2 captures, not anything the persona could
print. The persona derives `exp0`/`exp1` from the live mmap return
(`exp0 = map + 0x101`, `exp1 = map + 0x234`), never literals.

### Claim 3: code=2 is SEGV_ACCERR, and ACCERR is the honest class

VERIFIED: both `dlv` marks carry `sig=11 sno=11 code=2`;
`W25_SIGSEGV 11`, `W25_SEGV_MAPERR 1`, `W25_SEGV_ACCERR 2` are the
real ABI values in `w25-mmap-uart.h`; the handler's `si[0]`/
`si[2]`/`sa[2]` decode matches the siginfo layout (si_signo @0 int,
si_code @8 int, si_addr @16 u64). The probes fault INSIDE the
mapped VMA (both addresses in [map, map+4096) checked numerically),
so ACCERR -- a present-but-denied page -- is the only correct code;
a MAPERR claim would have meant the VMA itself was gone. No `code=1`
mark exists anywhere in the carrier.

### Claim 4: the faults took the guest's real #PF path

VERIFIED by mechanism: `reason=0x0` VM-exits are
exception/NMI intercepts, and in `kernel/src/arch/x86_64/vmxrun.rs`
a `VmExit::Exception { vector: 14 }` stashes the raw exit
qualification into `(*vcpu).reported_pf_qual` (the W16 guest-CR2
shadow), `reported_exception` re-arms the vector with its error
code for injection, and the interrupts-off entry window restores
guest CR2 via `vmx::write_cr2(cr2)` before vmlaunch/vmresume. The
guest's own do_page_fault then resolved VMA semantics against the
guest page tables (which is what produced si_code=ACCERR and
si_addr=CR2). `vmm_smoke` contains no SIGSEGV or signal-generation
code -- it only counts the marks the guest emits. The ten other
`reason=0x0` exits in the carrier are innocent guest faults on
kernel/user addresses outside the map page (boot demand faults);
the map-page set is exactly three.

### Claim 5: census field-by-field

VERIFIED: each of the eight `w25mm done` fields equals the counted
marks in this carrier -- ins=1, map=1, dmd=1, ptn=1, unm=1 recount
their single marks; dlv=2 and adr=2 recount both probes. The eight
counters, the eight scans, and the five `<stage> fail` exclusions
are armed at BOTH counting sites (the THR-line arm and the
tail-flush mirror) so a final mark truncated mid-line still counts.

### Claim 6: heal `35c5a61cc` re-aimed only

VERIFIED: `git diff --name-only f24404072 35c5a61cc` is exactly
{`init/src/loader.rs`, `kernel/tests/r01a-host/src/lib.rs`,
`r_audit_merge24.rs`, `r_audit_merge32.rs`} -- the band re-aim to
`limit: 4025` (union demand 137 = 120 PT_LOAD + 16 + DDENV), the
loader census arm to 5_206 (== live recount), and the two audit
needle re-aims. No mechanism bytes moved.

## Bookkeeping re-derivation (all verified)

- Merge scope: `0145bbc33..f24404072` production delta is exactly
  the declared set -- `init/src/loader.rs` (re-aim),
  `tools/linux-guest/pack-w25-mmap-initramfs.sh`,
  `tools/linux-guest/src/w25-mmap-init.c`,
  `tools/linux-guest/src/w25-mmap-uart.h`,
  `vmm_smoke/src/linux_leg.rs` (census machinery). Zero
  kernel/src/shared bytes.
- Impl pins at merged tip: 7/8 green; `stage_span_reaimed` red by
  the sanctioned union-supersession class (it asserts the lane's
  own `limit: 4027` / 122 PT_LOAD / demand 139 literals; the heal
  re-measured the fused union to 4025/120/137).
- TRACK-U row, lib.rs admits, .gitignore negations, lane doc and
  sidecar all present.
- Carrier run record honest: `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`, sha matches the committed
  bytes.

## Findings

### F-W25MM-REV-1 (note): "an aborted leg can never count as its stage" overclaims

`docs/tracku/W25_MMAP_FAULT.md` (:92) and the TRACK-U impl row claim
the `<stage> fail` exclusions make it impossible for an aborted leg
to count as its stage. The mechanism does not do that: each rc
stage's mark emits unconditionally BEFORE the fail check
(`w25mm ins rc=` prints with `rc_act < 0 ? 0` clamped, THEN the fail
mark + park), so an aborted stage's own emit still counts -- the
exclusion only dedups the separate `<stage> fail` line that would
otherwise double-count under the `w25mm <stage> ` prefix. What
actually keeps an abort honest is the park-kill (nothing after it
emits, the census shows partial counts, `all` never prints) plus
the derived verdict fields inside `all`. The production comments in
`linux_leg.rs` state it correctly ("The `<stage> fail` abort marks
never count as their stages" -- the MARKS, not the leg). n-class:
no false-green is possible, but the doc wording mis-describes the
mechanism it just built.

### F-W25MM-REV-2 (note): the `unm fail` census exclusion is dead code

Both counting sites exclude `unm fail`, but the persona never emits
the mark -- `munmap` is the only rc-carrying stage with no fail
emit (its siblings ins/map/ptn/rw2 each park on `w25mm <stage>
fail`, and the w25sg family carries per-stage fails). A failed
munmap would print `unm rc=0` -- verbatim identical to success at
mark level, since `w25_ln_u32` prints the `rc_unm < 0 ? 0` clamp --
and nothing in the census could distinguish it. Only `all`'s
derived `unm=` field (`rc_unm == 0`) catches it. n-class: the
exclusion is harmless dead code and the aggregate still fails
loudly, but the family-parity gap means the wire record of a failed
unmap is silent.

## Checked and waived

- `seg`/`dlv` naming: the `all` line's `seg` is the handler's own
  delivery count and follows the w25sig census family convention
  (`w25sig done: ... seg=`), not a divergence from `dlv`.
- rt_sigreturn unexercised: the restorer is provided for ABI
  parity; the handler siglongjmps over the frame (POSIX-legal) and
  the doc names this honestly.
- The ten non-lane `reason=0x0` exits: innocent guest faults (boot
  demand faults on kernel/user addresses), outside the map page.
- `dmd`/`dlv`/`adr` census marks count their emits outright -- the
  doc discloses this ("count their marks outright"); a suppressed
  fault still shrinks `dlv`/`adr` and a skipped probe still prints
  `adr ok=0`, so no leg can pass stubbed.

## Defect pins

- `defect_n_w25mm_rev1_aborted_leg_overclaim` -- asserts both
  carrying surfaces stop claiming "aborted leg can never count as
  its stage" (or name the emit/dedup semantics bounded).
- `defect_n_w25mm_rev2_unm_fail_dead_exclusion` -- asserts the
  persona gains an `unm fail` abort mark (family parity, making the
  exclusion live) or the unm emit carries a verdict field.

## Sibling drift (expected-red, classified, never chased)

- `stage_span_reaimed` (impl pin): union supersession class -- the
  heal re-measured the fused union (4025) over the lane's own
  measurement (4027). Sanctioned.
- `init/src/loader.rs` head-relative scope pins and the audit
  loader-arm cells (n-AM24-5 / m-AM24-2 classes) move with every
  union re-aim -- sanctioned.
- defect_* pins from sibling rev lanes stay red pending their corr
  lanes -- sanctioned.

## Corrective addendum (corr-w25-mmap-fault)

Both findings are addressed on `corr/w25-mmap-fault`
(branched off `b102a3349`, the `wave1/integration` tip that
is this review's own merge). Finding text above is
unchanged; the rows name where each correction landed.
F-W25MM-REV-1 is a claim-text correction on the two carrying
surfaces (the lane doc's census paragraph + the TRACK-U impl
row); F-W25MM-REV-2 is a machinery correction on the persona
(`tools/linux-guest/src/w25-mmap-init.c` gains the `unm fail`
abort mark + park -- family parity). No corrective carrier
re-run is owed: the new emit rides a failure path the
committed run never took (munmap succeeded, `w25mm unm rc=0`
stands), so the emitted wire bytes on every exercised path
are byte-identical and the committed carrier stays the
runtime evidence under the frozen pins. Zero
`kernel/src`/`shared`/`init`/`libveridian` bytes and zero
`vmm_smoke` bytes (the census machinery was already correct).

| id | status | closure |
| --- | --- | --- |
| F-W25MM-REV-1 | CLOSED | Both carrying surfaces now name the emit/dedup semantics instead of the overclaim. `docs/tracku/W25_MMAP_FAULT.md`'s census paragraph reads "a `<stage> fail` mark can never count as its stage -- the exclusion dedups the fail mark while the aborted stage's own `rc`/`ptr` emit still counts its emit"; the TRACK-U `| w25-mmap-fault |` impl row reads "each exclusion dedups the fail mark while the aborted stage's own rc emit still counts". The mechanism itself was always correct (each rc mark emits unconditionally before the fail check; the exclusion only dedups the separate fail mark; the real abort guards are the park-kill + `all`'s derived verdicts) -- only the wording overclaimed. Re-derived in `corr_rev1_dedup_semantics_named` (emit-before-fail-check order re-verified per stage, both surfaces re-read for the dedup wording, the overclaim literal verified gone). |
| F-W25MM-REV-2 | CLOSED | The persona (`tools/linux-guest/src/w25-mmap-init.c`) now emits `w25mm unm fail` and parks on `rc_unm != 0` -- family parity with ins/map/ptn/rw2, the only rc-carrying stage that lacked a fail mark. The census's `unm fail` exclusion (both counting sites in `vmm_smoke/src/linux_leg.rs`) is live -- it now names a mark the persona can emit -- and a failed munmap's wire record is never silent (previously `unm rc=0` verbatim indistinguishable from success under the `rc_unm < 0 ? 0` clamp; only `all`'s derived field showed 0). Re-derived in `corr_rev2_unm_fail_abort_mark` (emit order rc-emit < fail < `all`, the `rc_unm != 0` guard + park re-read, both exclusion sites re-anchored, the frozen carrier re-read -- `w25mm unm rc=0` stands, `w25mm unm fail` count 0 on the clean run). |

Defect pins: `defect_n_w25mm_rev1_aborted_leg_overclaim` and
`defect_n_w25mm_rev2_unm_fail_dead_exclusion` assert the
corrected states; both flip green on this branch with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_mmap_fault.rs`.
