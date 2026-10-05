# REVIEW: w25-seccomp (hostile independent review)

Lane `rev-w25-seccomp`, branched off
`origin/wave1/integration` at review-cut `9848de921` --
which IS the impl self-union (parents `c312b3f2e` lane /
`6eaa8cd49` integration); the merge is the tip, so every
anchor is verified against exactly the bytes that landed.

Subject surfaces re-derived, never trusted:

- `tools/linux-guest/src/w25-seccomp-init.c` -- the
  twelve-stage -nostdlib persona (498 lines).
- `tools/linux-guest/src/w25-seccomp-uart.h` -- the
  lane-local door (seccomp ABI: syscall numbers, cBPF
  opcodes, SECCOMP_RET_* verdicts, siginfo offsets, the
  kernel-layout rt_sigaction).
- `tools/linux-guest/pack-w25-seccomp-initramfs.sh` -- the
  standalone newc cpio packer (93 lines).
- `kernel/tests/r01a-host/src/r_w25_seccomp.rs` -- the
  impl's nine pins.
- `docs/tracku/W25_SECCOMP.md`, the TRACK-U
  `| w25-seccomp |` row, the lane sidecar
  `kernel/logs/solo-integration/w25-seccomp.cmd.txt`, and
  the census arms in `vmm_smoke/src/linux_leg.rs`.
- The carrier
  `kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log`
  (sha256
  `d1242b5bf1e5b2849441d5f352196adb6fde39bb5944b0f71b090e83421641c2`,
  91,195 lines, `iter1_terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`, zero `w25sc fail`
  marks, clean `[vmm_smoke] exiting; teardown via
  SYS_PROCESS_EXIT` tail).
- The `init/src/loader.rs:2804` stage_span mega-line and
  the `lib.rs` admits.

## Verdict: REVISE -- 1 critical / 0 major / 0 minor / 2 notes

The seccomp-BPF evidence itself re-derives verbatim and
is REAL: program A installed through the nr-317
`seccomp(SECCOMP_SET_MODE_FILTER)` door returns
ERRNO|EPERM for getppid (the pid-1 process's unfiltered
getppid would answer 0 -- a -1 can only be the enforced
verdict), ALLOW returns pid 1 for getpid proving the
filter is per-nr, the forked child's prctl-installed
{geteuid -> SECCOMP_RET_KILL_PROCESS} is reaped via
wait4 as WIFSIGNALED/SIGSYS (st=0x001f, sig=31,
coredump bit clear), the parent's SA_SIGINFO|SA_RESTORER
handler on the kernel-layout sigaction decodes the TRAP
frame (si_code=1 SYS_SECCOMP, si_syscall=102,
si_arch=c000003e, si_call_addr=0x401770 -- the
post-syscall rip this review re-derived by rebuilding
and disassembling the persona), and both refusal bounds
answer -EINVAL verbatim while valid programs still load
rc=0 on both doors. Emit-after-check is clean at all
ten verdict arms (the `fail` token sits between prefix
and stage -- aliasing structurally impossible), the cBPF
programs decode to the claimed verdicts with
W25_BPF_RET_K = 0x06 (the recorded 0x16=RET|A bug is
fixed), the merge carries zero kernel/src/shared/
libveridian bytes, the pack reproduces byte-identical
(init `23d099f9..f521`, cpio `6befa6dd..ceecd`), and the
impl's own nine pins are green live on the merged tip.

One critical: the stage_span band is under-provisioned
for the shipped member by one slot on the merged tip --
the prov records the lane-tree measure (142 PT_LOAD,
demand 159, band HELD) while the real union ELF demands
160; the preflight belt refuses staging
(F-W25RL-REV-1's class, unhealed here). Two notes: the
TRACK-U row's "8 tests" falsified by the nine `#[test]`s
committed, and the persona header's kil bullet naming
SCMP_ACT_KILL + predicting st=0x9f where the wire
carries st=0x1f.

## Claim-by-claim re-derivation

### The mark chain is verbatim, ordered, and singleton

Every `w25sc <stage>` mark sits at its own carrier line,
in the claimed wire order, each emitted exactly once:

```
:32954  w25sc ini pid=1 ppid=0
:33836  w25sc nnp rc=0 ok=1
:34717  w25sc flt rc=0 ok=1
:35621  w25sc epm rc=-1 ok=1
:36502  w25sc alw rc=1 ok=1
:37985  w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1
:38867  w25sc sig rc=0 ok=1
:39749  w25sc fl2 rc=0 ok=1
:41775  w25sc trp rc=102 hit=1 cd=1 nr=102 ar=c000003e
        ad=0000000000401770 ok=1
:42701  w25sc ivm rc=-22 ok=1
:43626  w25sc bad rc=-22 ok=1
:45719  w25sc all nnp=1 flt=1 epm=1 alw=1 kil=1 sig=1
        fl2=1 trp=1 ivm=1 bad=1 ok=1
:91186  [vmm_smoke] w25sc done: ini=1 nnp=1 flt=1 epm=1
        alw=1 kil=1 sig=1 fl2=1 trp=1 ivm=1 bad=1 all=1
```

Each `contains("w25sc <stage> ")` needle matches the log
exactly once; `w25sc done:` once; `w25sc fail` zero;
`w25nz ` three (the uncounted hush marks :30319/:31235/
:32006); the shared `w25sc` prefix carries zero
w25-sysv-shm marks (cat/chk/wr/cdt all zero -- the
disclosed prefix share is disjoint in practice);
panic/Oops/BUG:/vec=0xd all zero.

### (a) Emit-after-check: all ten verdict arms gated

Verified in the persona source, not just the log order:
every stage computes its `<stage>_ok` BEFORE
`sc_emit(&ln, "<stage>", <stage>_ok)` -- nnp (rc==0), flt
(rc==0), epm (rc == -EPERM), alw (rc==1), kil (rc == c
&& (st & 0x7f) == SIGSYS), sig (rc==0), fl2 (rc==0), trp
(hits==1 && code==SYS_SECCOMP && nr==102 &&
arch==X86_64), ivm (rc == -EINVAL), bad (rc < 0,
disclosed). The helper itself inserts `fail` between
prefix and stage when !ok, so `w25sc <stage> ` can never
alias `w25sc fail <stage>` -- and every failure path
parks. The `all` aggregate derives every printed field
from a `<stage>_ok` with zero literals -- the w25rl
F-2/F-W25EFD-REV-1 violation shape is absent. Twelve
`sc_emit` call sites total (ten gated stages + `frk`
fork-failure fail + `all`).

`ini` is the one unconditional counted mark -- a stamp,
not a verdict: it prints `pid=<getpid> ppid=<getppid>`
verbatim with no ok bit, and the `all` aggregate does
not include it (no `ini_ok` exists). Waived: the printed
fields ARE the evidence and the pins bind `pid=1
ppid=0`; /init is pid 1 by construction.

### (b) The cBPF programs decode to the claimed verdicts

All three enforcement programs share the 4-insn shape
`{LD_W_ABS nr@0; JEQ_K <nr> jt=1 jf=0; RET_K ALLOW;
RET_K verdict}` -- verified against uapi
(linux/bpf_common.h: LD|W|ABS = 0x20, JMP|JEQ|K = 0x15,
RET|K = 0x06, JMP|JA = 0x05; linux/seccomp.h verdicts:
ALLOW 0x7fff0000, TRAP 0x00030000, ERRNO 0x00050000 +
data, KILL_PROCESS 0x80000000). The JEQ polarity is
right: jt=1 skips one insn to the verdict on match,
jf=0 falls through to ALLOW -- inverted jumps would
filter everything else (falsified by alw rc=1).
`W25_BPF_RET_K` is `(0x06)` -- the documented 0x16
(RET|A, "return the accumulator" = the nr) bug is fixed;
a 0x16 filter would have returned nr-as-verdict ~action
0 for every syscall, i.e. KILL, not ERRNO|EPERM.

Program A: getppid (110) -> ERRNO|EPERM (0x00050001 --
ERRNO 0x00050000 + data EPERM=1). Program K: geteuid
(107) -> KILL_PROCESS. Program B: getuid (102) -> TRAP.
bad_prog: a single JA k=5 in a len-1 program -- the
classic checker's last-insn-is-jump / out-of-range jump
refusal.

### (c) The verdicts are real, not fabricated

- epm rc=-1: a pid-1 process has no parent -- an
  unfiltered getppid would return 0. Only the ERRNO
  verdict can produce -1 = -EPERM.
- alw rc=1: getpid answers the real pid under a loaded
  filter that only tests getppid -- per-nr enforcement
  proven, and the inverted-polarity failure mode
  excluded.
- kil st=0000001f: the raw wait4 status re-decodes --
  low 7 bits 0x1f = 31 = SIGSYS, so WIFSIGNALED; bit 7
  (0x80) CLEAR, so no coredump flag. The child installs
  program K through the prctl door (legal: NNP rides
  fork), calls geteuid, and KILL_PROCESS kills it
  outright -- the parent reap IS the verdict (a missed
  kill would print exit status 0x6300 from the
  `exit_group(99)` fallback, not a signal reap). The
  KILL-vs-KILL_PROCESS scope gap is disclosed in the
  lane doc's negative space (single-threaded child).
- trp rc=102: TRAP is a rollback verdict -- rax still
  holds the nr. hit=1 cd=1 nr=102 ar=c000003e are the
  _sigsys fields verbatim; this review rebuilt the
  persona with the recorded gcc line and disassembled:
  `mov $0x66,%eax` at 0x401769, `syscall` at 0x40176e,
  next insn 0x401770 -- si_call_addr `ad=0000000000401770`
  is the post-syscall rip exactly.
- ivm/bad rc=-22: seccomp(255) names no operation ->
  -EINVAL; the len-1 JA-out-of-range program -> -EINVAL.
  And BOTH doors still load valid programs rc=0 (flt via
  seccomp() nr 317, fl2 via prctl nr 157) -- the
  refusals are honest, not a blanket-dead door.

### (d) Census discipline + the shared-prefix share

Twelve `w25sc_<stage>` counters declared once each
(linux_leg.rs :12706-12717), each incremented at
exactly two scan sites (the THR-fed arm ~:16474-16508
and the tail-flush mirror ~:21383-21416), each matching
`contains("w25sc <stage> ")`; the teardown prints
`w25sc done:` once with all twelve fields (:23275+).
The `fail` token between prefix and stage makes
exclusion guards unnecessary -- none exist. The hush
marks ride the uncounted `w25nz` prefix. The `w25sc`
prefix share with w25-sysv-shm's cat/chk/wr/cdt stages
is disclosed (init.c header, lane doc, sidecar) and
disjoint in practice: zero sysv marks in this carrier.

### (e) Persona wiring + single-writer contract

hush() runs before the first counted mark (devtmpfs +
proc mounts, printk-mute write, console echo-off -- all
on `w25nz`). The kill child prints nothing (COM1 is the
parent's single writer); it installs K via
prctl(PR_SET_SECCOMP, MODE_FILTER) then calls geteuid.
The rt_sigaction uses the kernel layout {handler,
flags, restorer, mask} with sigsetsize 8 -- verified
field order in w25-seccomp-uart.h -- and the naked
SA_RESTORER trampoline invokes rt_sigreturn (nr 15),
without which the trapped SIGSYS could not return. The
handler itself is memory-only (five globals copied; no
syscalls inside). _start is naked asm that realigns rsp
(`andq $-16`) before calling w25_main.

### (f) stage_span: prov entry verbatim at END -- and the
### band is FALSIFIED on the merged tip

The `Re-aim (w25-seccomp, FEATURED re-measure)` entry is
verbatim-appended at the END of the loader mega-line's
oldest-first chain and `limit: 4047` is live. But the
entry records "142 PT_LOAD pages (117+14+11) = demand
159, band 3888..4047 HELD" as a union "re-measured on
this tree" fact -- and on the merged tip it is stale.

This review rebuilt the FEATURED union ELF on the
merged tip with the recorded invocation
(`--features w22-virtio-console`, agent.ld-linked,
pinned nightly-2026-09-02): sha256
`f2cd16e379a2b6aa64705cd8226f1d9e4a2d86d98d4d27ac5e31b9ac4da3b2d5`,
readelf per-segment page-span 0x76000 -> 118 + 0xdf70 ->
14 + 0xa970 -> 11 = 143 PT_LOAD pages + 16 stack + 1
DDENV = demand 160. `claim_span::stage_demand_fits`
(loader.rs:4075) denies `3888 + 160 > 4047` -> "[loader]
staging demand 160 exceeds declared span 3888..4047;
denied". The merge tip refuses vmm_smoke staging for the
shipped member.

Root cause: the lane's 142/159 measure was true on the
LANE tree -- the carrier's own census proves the run ELF
predated the union (zero `w25un done` census lines in
it; the w25-unshare census arms +187 linux_leg lines
entered via the wave1 merge-in at c312b3f2e). Each
lane's arms fit the shared 117th first-LOAD page alone;
together they overflow to 118 -> demand 160. The
union-supersession re-derivation the sibling prov
entries record ("union supersession re-derived at
merge") was not performed and no integrator heal
landed. Same class as F-W25RL-REV-1 (critical there,
under-provisioned by one, belt trips identically) and
F-W25FP-REV-1 -- except here it ships unhealed.

### (g) Merge scope + pack reproduction + negative space

`git diff 6eaa8cd49..9848de921` touches exactly the 13
sanctioned files (persona, uart header, pack, linux_leg
census, loader prov line, carrier pair, sidecar, lane
doc, lib.rs, pin file, TRACK-U, .gitignore);
`-- kernel/src shared libveridian` is empty; init/src
touched only at loader.rs and the loader delta is
comment-only (zero `-` non-header lines). The pack
script reproduces byte-identical on this review's own
run: init sha256
`23d099f995cb75a2ed259d7f75fa5942bb27967d410bd894b865a5251bb9f521`,
cpio sha256
`6befa6dd38764f40b93f03b983de27de7e201bec8e534da27ce829d5805ceecd`
-- both matching the sidecar's recorded values. The
persona compiles clean under the recorded gcc line.
The impl's own 9 pins are green live on the merged tip.

### (h) Paired diff classification (impl's own claim)

The impl sidecar's SECOND PASS records head 10709/819
vs base@ce49b875d 10730/789, 0 healed + 30 newly-red --
every listed name the committed-delta-window
production-scope class (corr_scope_*/zero_*/impl_scope/
lane_scope pins trip on ANY lane's own
tools/linux-guest + vmm_smoke + init bytes).
Classification verified honest; none are the lane's own
pins bleeding. This lane's own paired diff is recorded
in `kernel/logs/rev-w25-seccomp/suite-failed-diff.txt`.

## Findings

### F-W25SC-REV-1 (C) -- the union band denies the shipped member

The stage_span prov entry records the lane-tree measure
"142 PT_LOAD pages (117+14+11) = demand 159, band
3888..4047 HELD" verbatim as a union "re-measured on
this tree" fact. The real merged union measures 143
PT_LOAD (118+14+11) = demand 160 against the committed
band's 159 slots -- `stage_demand_fits` denies
`3888 + 160 > 4047` at preflight, so the merge tip
refuses vmm_smoke staging for the shipped
`--features w22-virtio-console` member
("[loader] staging demand 160 exceeds declared span
3888..4047; denied"). The w25-unshare census block
(+187 linux_leg lines via the wave1 merge-in) plus this
lane's own arms overflow the shared 117th first-LOAD
page -> 118; the carrier proves the run predated the
union (zero `w25un done` census lines). No integrator
heal landed and the prov carries no supersession caveat.
Same class as F-W25RL-REV-1 (critical there, also
under-provisioned by one) -- live here.

FIXED: `limit: 4048` (band 3888..4048 = 160 slots
inside fence headroom 4048..4096) plus the w25-seccomp
prov entry rewritten to the real union measure
(143 PT_LOAD = demand 160) with a supersession note.
Pin: `defect_C_w25sc_rev1_stage_span_band_denies` --
asserts `limit: 4048` live and the prov records demand
160, never the stale held-159.

### F-W25SC-REV-2 (n) -- TRACK-U records "8 tests", the pin file has 9

The TRACK-U `| w25-seccomp |` row ends "...scope
zero-frozen + US-ASCII; 8 tests" but the committed pin
module `r_w25_seccomp.rs` carries nine `#[test]` fns --
and the lane's own sidecar agrees with the file ("all 9
`r_w25_seccomp::` tests green"). The ledger's pin-count
claim is falsified by one.

FIXED: the row records 9 tests.
Pin: `defect_n_w25sc_rev2_tracku_test_count`.

### F-W25SC-REV-3 (n) -- the kil header comment is falsified twice

`tools/linux-guest/src/w25-seccomp-init.c`'s header kil
bullet labels the leg `SCMP_ACT_KILL/SIGSYS` -- the
libseccomp name for 0x00000000 thread-kill -- where
program K encodes SECCOMP_RET_KILL_PROCESS (0x80000000,
the whole-process kill every other surface names,
including the same bullet's own parenthetical "(geteuid
107 -> SECCOMP_RET_KILL_PROCESS)"). It also predicts
"on this guest the coredump bit comes too -> st=0x9f"
where the committed wire records st=0000001f crd=0 --
the coredump bit did NOT come. Both misstatements sit
in one bullet; a reader trusting the header carries
away the wrong verdict action and a status the wire
never printed.

FIXED: the bullet names KILL_PROCESS and records the
wire's real status (0x1f, coredump clear).
Pin: `defect_n_w25sc_rev3_kil_comment_falsified`.

## Dispositions

F-1 is the load-bearing defect: the union band is one
slot short on the merged tip and the shipped member is
refused at preflight -- the fix is the documented
one-slot re-aim (limit 4048) plus the prov rewrite.
F-2/F-3 are claims-surface nits that falsify facts a
reader carries away but do not touch the evidence
chain. The defect_* pins assert the FIXED states and
stay expected-red until corr lands.

## Corrective addendum (corr-w25-seccomp)

Lane `corr-w25-seccomp`, branched off
`origin/wave1/integration` tip `e84a710c5` (the
rev-w25-sched merge; this review's own merge is
`6e1dc64f5`). Closure:

| id | status | closure |
|---|---|---|
| F-W25SC-REV-1 | CLOSED | Integrator-owned, healed before this lane's base: `init/src/loader.rs` carries `limit: 4051` live and the prov chain's END entry (`Re-aim (integrator, rev-w25-ipv6 F-1)`) records the merged tip's real FEATURED union measure -- 146 PT_LOAD pages (120+15+11) + 16 stack + DDENV = demand 163, band 3888..4051 inside fence headroom 4051..4096 -- so the band holds the union (3888 + 163 = 4051). Verified, not touched. Caveat: `defect_C_w25sc_rev1_stage_span_band_denies` froze the intermediate heal (`limit: 4048` / `demand 160`) that this re-aim superseded -- the pin reads red at both ends of this lane's paired diff and is untouched per the zero-edits rule; the integrator owns any re-aim. |
| F-W25SC-REV-2 | CLOSED | The TRACK-U `\| w25-seccomp \|` row now records the true "9 tests" -- `kernel/tests/r01a-host/src/r_w25_seccomp.rs` carries nine `#[test]` fns (re-derived in `corr_rev2_tracker_test_count`). |
| F-W25SC-REV-3 | CLOSED | `tools/linux-guest/src/w25-seccomp-init.c`: the header's kil bullet and the kil section banner now name SECCOMP_RET_KILL_PROCESS (0x80000000 -- the verdict program K encodes for geteuid/107, re-anchored in `corr_rev3_kil_comment_records_wire`), and the bullet records the wire's real status -- SIGSYS=31 WIFSIGNALED with the coredump bit clear, the committed carrier's `w25sc kil st=0000001f wif=1 sig=31 crd=0 ok=1` at :37985. |

Defect pins:
`defect_C_w25sc_rev1_stage_span_band_denies`,
`defect_n_w25sc_rev2_tracku_test_count`,
`defect_n_w25sc_rev3_kil_comment_falsified` -- all three
assertions untouched. The two nit pins flip green on
their own re-derivations; `defect_C` reads red at both
ends on the intermediate heal literal it froze (the
integrator heal went to 4051/163, past its asserted
4048/160) -- integrator-owned supersession, re-aim not
owed by this lane.
