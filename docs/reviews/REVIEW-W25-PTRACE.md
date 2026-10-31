# REVIEW: w25-ptrace (hostile independent review)

Lane reviewed: `feat/w25-ptrace`, merged onto
`wave1/integration` at merge `dba411232` (parents
`4fc4e7a4d` main-side / `d0e5c6f84` lane-side). This
review lane cut from the same tip `dba411232` -- the
merge commit itself is the head this PR targets, so
every anchor below is verified against the exact tree
being reviewed, with no intermediate integrator commits.

Carrier:
`kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.log`
(sha256
`0fd6d0c30e34159304f831d5f4837d28258492c2a6654af6272e38ea30ea1be3`,
122,146 lines -- recomputed on this tree, byte-identical
to the sidecar's recorded claim), invocation
`kernel/logs/w25-ptrace/carrier-release.host-smp1-m768.cmd.txt`
(`iter1_terminal_marker=observed`, `marker_misses=0`,
`exit_status=0`; the identical
`timestamp_start`/`timestamp_end` fields are the runner's
own convention, shared verbatim by every sibling carrier
record).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the eighteen `w25pt`/`w25px` wire
marks was re-extracted at its own line number and traced
to its emitter literal in the committed
`w25-ptrace-init.c` (44 emit sites total; every counted
mark sits inside its ok-branch, every `w25pt fail`/
`w25px fail` rides the else). The persona's syscall
numbers (ptrace 101, wait4 61, kill 62, fork 57, pipe 22,
nanosleep 35, getpid 39, exit_group 231) and every
PTRACE_*/signal/errno constant were re-checked against
the x86_64 uapi table; the 216-byte `w25_user_regs`
mirror was re-derived field-by-field against the real
x86_64 `user_regs_struct` (27 u64s, orig_rax@120,
rip@128, cs@136). The emit-then-check ordering of every
counted stage was read line by line, not inferred from
the census arms. The eighteen census counters were
audited at both uart scan sites (THR live-line arm
:15896..:15947 + tail-flush mirror :20486..:20537) --
each `+= 1` present exactly twice. The byte-exact claims
were re-decoded off the wire: the canary address the
child self-reports over its ctl pipe
(`0x0000000000405000`) is the committed ELF's `w25_canary`
symbol verbatim (`.data` @0x405000, `nm`-verified), the
peeked word `0x50ba5ec0ffee1122`, the poked word
`0xdead5eedc0de7744` re-read byte-exact both by the
tracer (`rb=`) and by the resumed tracee itself (`obs
v=`). `grg`'s `rip=0x4014f2` sits inside the persona's
`.text` [0x401000..0x4022c5) and inside `w25_main`
[0x4011e6..0x4022a8); `orx=62` is the kill(62) nr the
stopped child just issued -- the GETREGS snapshot is a
real tracee register state, not a fabricated record. The
`st=0x137f`/`st=0x057f`/`st=0x0700`/`st=0x0600` wait
statuses re-decode (stopped iff `(st&0xff)==0x7f`,
sig=`(st>>8)&0xff`; exited iff `(st&0x7f)==0`,
xst=`(st>>8)&0xff`) to sig=19/sig=5/xst=7/xst=6 exactly
as claimed. The gcc gate claim was re-run both ways
(`-fsyntax-only` emits zero diagnostics as recorded; the
real `-Os -Wall -Wextra` build warns on exactly the two
shared `w25-proc-uart.h` helpers, `w25_execve` and
`w25_dup2` -- the sidecar's own parenthetical names this
honestly). The persona + pack rebuild was re-run twice:
byte-identical, `/init` 17960 bytes sha256 `3bb001d3..`,
cpio 18944 bytes sha256 `50718a41..` -- matching the
recorded figures. The FEATURED union ELF was rebuilt with
the run-w3 agent.ld RUSTFLAGS and re-measured: three
PT_LOAD segments 0x72000->114 + 0xd998->14 + 0xa958->11
= 139 pages, +16 stack +DDENV = demand 156, live
`limit: 4044` in `init/src/loader.rs`, ELF sha256
`776698ebf6269824d5b2832d37cfbc6855e1ad2e0fd3d1deace555e7203960ab`
-- byte-identical to the sidecar's recorded build. The
merge window `dba411232^1..dba411232` was enumerated
file-by-file: thirteen files, zero
kernel/src/shared/libveridian bytes, init touched only
at the loader.rs re-aim. The carrier was negative-scanned:
zero `w25pt fail`/`w25px fail` marks, zero
panic/Oops/BUG/vec=0xd. Foreign censuses audited: every
sibling persona-mark census prints all-zero (w25rtc's
nonzero fields are hardware-read counters that fire on
every boot; w25fp/w25fm `stq=` are config echoes; w25mf
prints its -1 sentinel fill) -- the inertness claim
holds as recorded.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 5 notes

The substantive claim is TRUE and pinned: the first
ptrace debugging end-to-end ran inside the real
buildroot linux 7.1.13 guest -- `PTRACE_TRACEME` (rc=0)
+ self-SIGSTOP reaped by the parent's wait4 as
`st=0x137f sig=19`; `PTRACE_PEEKDATA` at the child's
pipe-reported `&canary` returning `0x50ba5ec0ffee1122`
byte-exact; `PTRACE_POKETEXT` installing
`0xdead5eedc0de7744` with a live re-peek (`rb=`)
confirmed AND the resumed tracee's own readback riding
the ctl pipe (`obs v=0xdead5eedc0de7744` -- the poke
observed by the tracee, the strongest single proof in
the run); `PTRACE_GETREGS` filling the real 216-byte
user_regs_struct (`rip=0x4014f2` in-text, `orx=62` the
kill behind rip, `cs=0x33`); `PTRACE_CONT` resuming to
a reaped exit 7 and post-exit -ESRCH; `PTRACE_ATTACH`
seizing the free-running child B with the group-stop
notification `sig=19`; `PTRACE_SINGLESTEP` walking one
instruction to SIGTRAP `st=0x057f`; DETACH + fresh
re-ATTACH rc=0 with the stop notification consumed
before the second DETACH (the sequencing hazard the
doc names); the released child free-running to exit 6
(`dtc st=0x0600 xst=6`); PEEKDATA on the reaped pid
answering -ESRCH (`esr`/`esx` both); ATTACH on pid 2
(kthreadd) answering -EPERM. The census machinery
honestly recounts all eighteen raw marks at both uart
scan sites; the emit-after-check contract holds on
every counted stage (each `ok` branch's emit inside
the check, the `fail` token between prefix and stage
making fail-line aliasing structurally impossible --
verified, zero fail-guards needed and present). None
of the six findings falsifies a recorded claim: one is
a latent census-needle aliasing defect against a
committed sibling persona, five are disclosure/rigor
gaps.

## Claim-by-claim re-derivation

### The wire marks are verbatim and emitter-consistent

All eighteen marks re-extracted at their own line
numbers, verbatim, in wire order, each counted stage
exactly once:

```
:46625 w25pt init pid=1 ppid=0
:48891 w25px tme rc=0 a=0x0000000000405000 v=0x50ba5ec0ffee1122
:50464 w25pt tme st=0000137f sig=19 ok=1
:52688 w25pt pek a=0x0000000000405000 v=0x50ba5ec0ffee1122 ok=1
:55551 w25pt pok a=0x0000000000405000 w=0xdead5eedc0de7744 rb=0xdead5eedc0de7744 ok=1
:58088 w25pt grg rip=0x00000000004014f2 orx=62 cs=0x0000000000000033 ok=1
:59249 w25pt cnt rc=0 ok=1
:60758 w25pt xit st=00000700 xst=7 ok=1
:62395 w25pt obs v=0xdead5eedc0de7744 ok=1
:63579 w25pt esx rc=-3 ok=1
:64841 w25px lup pid=47 it=50
:66593 w25pt att rc=0 st=0000137f sig=19 ok=1
:68285 w25pt stp rc=0 st=0000057f sig=5 ok=1
:69415 w25pt rat rc=0 ok=1
:71758 w25pt dtc rc=0 st=00000600 xst=6 ok=1
:72941 w25pt esr rc=-3 ok=1
:74123 w25pt epm rc=-1 ok=1
:77551 w25pt all tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 ok=1
:122138 [vmm_smoke] w25pt done: ini=1 tme=1 pek=1 pok=1 grg=1 cnt=1 xit=1 obs=1 esx=1 att=1 stp=1 rat=1 dtc=1 esr=1 epm=1 all=1 xtm=1 xlp=1 (18 fields, all 1)
:122146 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Stale-log class disproven: every mark's text is
produced by a committed emitter literal in
`w25-ptrace-init.c` (44 sites enumerated; the doc's
verbatim block at `W25_PTRACE.md`:127-147 byte-matches
the carrier lines). The pid chain cross-checks: `w25px
tme` and `w25px lup` report the children's own getpid
(46/47 implied by the `w25pt`/wait4 flow; child pids
are consistent between the arm marks and the parent's
wait4 reaps).

### The byte-exact claims re-decoded

- `pek a=0x405000 v=0x50ba5ec0ffee1122`: the address is
  the child's self-report over the ctl pipe -- AND it is
  the built init ELF's `w25_canary` symbol verbatim
  (`nm`: `0000000000405000 d w25_canary`, .data). The
  peeked value is the source's initializer.
- `pok w=0xdead5eedc0de7744 rb=0xdead5eedc0de7744`: the
  write word and the re-peeked word both byte-exact.
- `obs v=0xdead5eedc0de7744`: the RESUMED CHILD's own
  re-read, riding the pipe post-CONT -- the poke seen
  from inside the tracee.
- `grg rip=0x4014f2`: inside .text [0x401000..0x4022c5)
  and inside `w25_main` [0x4011e6..0x4022a8);
  `orx=62` = SYS_kill (the SIGSTOP the child just
  raised); `cs=0x33` the user code segment.
- Wait statuses: `st=0x137f` -> stopped sig=19;
  `st=0x057f` -> stopped sig=5 (SIGTRAP, the step);
  `st=0x0700` -> exited xst=7; `st=0x0600` -> exited
  xst=6. All re-decode per the wait-status layout.
- Errno doors verbatim: `esx rc=-3` and `esr rc=-3`
  (-ESRCH, GETREGS/PEEKDATA on the reaped child A);
  `epm rc=-1` (-EPERM, ATTACH on kthreadd).

### Emit-after-check contract

Every counted stage emits inside its `if (<stage>_ok)`
branch only; the else emits `w25pt fail <stage>` /
`w25px fail <stage>` -- the `fail` token sits BETWEEN
prefix and stage so a counted needle can never alias a
fail line. Verified on all sixteen counted stages plus
the `all` aggregate (whose every field derives from a
recorded `*_ok`). The two banner marks (`w25pt init`,
`w25px lup`) are events, not checks -- consistent with
the doc's own enumeration. Zero `w25pt fail`/`w25px
fail` marks on the wire.

### Sequencing facts (code-level)

- The rat leg (:567-576): `DETACH(c2)` -> `ATTACH(c2)`
  -> `wait4` consuming the re-seize's stop notification
  -> conditional second `DETACH` -- the pending-SIGSTOP
  hazard the doc names is sequenced around exactly as
  claimed; `rat rc=` prints the re-attach rc verbatim.
- The PEEK out-pointer fact (`data=0` -> -EFAULT) is a
  bring-up record, framed as such; the carrier never
  sends data=0. Kernel-true and honestly framed.
- `esr`'s comment "the attach check fires before the
  data pointer is used" matches
  `ptrace_check_attach`/`ptrace_access_vm` ordering.

### Census machinery

18 counters in `vmm_smoke/src/linux_leg.rs`, each
armed at both scan sites exactly twice (THR live-line
+ tail-flush mirror), `w25pt done:` printed after the
w25sm block (:22143 vs pthread's `w25pt done: map=`
:21619 -- see F-1), zero fail-exclusion guards. Every
field equals its raw carrier mark count (1 each).

### Merge window scope

`git diff dba411232^1..dba411232 --name-only` = thirteen
files: the three persona/pack surfaces, the pin file,
doc, sidecar, carrier log+cmd, TRACK-U, lib.rs admits,
.gitignore, `init/src/loader.rs` (the stage_span re-aim
only), and `vmm_smoke/src/linux_leg.rs` (the census
machinery -- test domain). ZERO kernel/src/shared/
libveridian bytes. Verified file-by-file.

### stage_span re-aim (independent re-measure)

FEATURED union ELF rebuilt on this tree (`agent.ld`,
`--features w22-virtio-console`, run-w3 RUSTFLAGS):
sha256 `776698eb..` byte-identical to the sidecar's
recorded run-root ELF. readelf -lW: LOAD memsz
0x72000/0xd998/0xa958 -> page spans 114+14+11 = 139
PT_LOAD; +16 stack +DDENV = demand 156; live
`limit: 4044`; band 3888..4044 inside fence
4044..4096. All totals and the live literal verified.
(The sidecar's recorded intermediate byte figures are
stale -- F-5.)

## Findings

### F-W25PT-REV-1 (m): the census `ini`/`all` arms alias a committed sibling persona

The `w25pt` wire prefix is already taken by the
w25-pthread persona: `tools/linux-guest/src/
w25-pthread-init.c` emits `veridian-ldd guest: w25pt
init pid=` (:453) and `veridian-ldd guest: w25pt all
map=` (:759). Two of the eighteen ptrace census arms
-- `uart.line(n).contains("w25pt init ")` (linux_leg.rs
:15896, mirror :20486) and `.contains("w25pt all ")`
(:15941, mirror :20531) -- match those foreign emit
literals verbatim. A carrier booting the pthread
persona under this union leg feeds `ini=1 all=1` on
the ptrace census with zero ptrace stages run: the
foreign-census-falsification class, present and
runnable. The recorded run is honest (one persona per
carrier; no pthread marks on this wire) -- the defect
is in the machinery's lane-distinctness invariant,
not in the evidence. FIXED: every `w25pt`/`w25px`
census needle matches no committed foreign-persona
emitter literal (e.g. the `all` arm needles
`w25pt all tme=`, the `ini` arm a lane-distinct
string, or the foreign marks renamed -- corr's choice).

### F-W25PT-REV-2 (n): the torn first hush mark is undisclosed on every surface

The persona's `hush()` emits three marks in order --
`w25nz printk-mute rc=` (init.c :109), `w25nz echo-off
rc=` (:122), `w25nz mounts=` (:131). On the wire the
FIRST of them landed at carrier :43184 mangled worse
than the disclosed echo-off tear:

```
:43184 [guest] ?veridian-ldd guest:e w25ncz prhintk-omute  rc=1w
```

-- the uncounted prefix itself shredded to `w25ncz`,
the keyword to `prhintk-omute`, a stray `w` after the
rc. The sidecar's GOAL EVIDENCE opens the enumeration
at :44356 (echo-off, itself mangled `ver1idian`) and
:45345 (mounts) and never names :43184; the doc names
no hush marks at all; the TRACK-U row names none. The
mute DID land (rc=1 legible inside the mangle), so no
evidence claim is falsified -- the defect is
disclosure. Identical class to F-W25MSQ-REV-1 (n):
same torn `printk-mute` shape, same omission from the
records. FIXED: the claims surfaces (sidecar, doc,
TRACK-U row) enumerate the full three-mark uncounted
hush chain in emit order (printk-mute :43184 ->
echo-off :44356 -> mounts :45345) with :43184's own
mangled wire form recorded verbatim.

### F-W25PT-REV-3 (n): the `att` gate accepts any nonzero stop signal

`att_ok = rc == 0 && stopped && sig != 0`
(init.c :505). The doc and TRACK-U claim the wait4
reaps the group-stop notification `sig=19`
(SIGSTOP). The gate passes on ANY nonzero stop signal
-- a hypothetical SIGTSTP/SIGURG stop would still emit
`ok=1`. The `tme` leg pins `sig == W25_SIGSTOP` and
`stp` pins `sig == W25_SIGTRAP`; `att` is the only
signal-decode leg that does not pin its signal. The
recorded wire shows sig=19 verbatim (the field is
printed from the decode, not a literal), so the claim
holds on the evidence -- the gate is weaker than it.
FIXED: `att_ok` requires `sig == W25_SIGSTOP`.

### F-W25PT-REV-4 (n): `w25px lup`'s `it=50` is a literal never tied to the loop

child_b emits `" it=50"` (init.c :219) while the loop
it bounds is a separate statement (`for (i = 0; i <
50; i++)` :220). The field presents as a measured
quantity beside the live `pid=` (which IS measured via
getpid) but nothing re-derives it: every other printed
figure in the persona is either verbatim-decoded or a
literal pinned by its `*_ok` check (sig=19, sig=5,
xst=7, xst=6, rc=-3, rc=-1). `it=50` is the single
ungated numeric on the wire -- a bound edit would
silently falsify the mark. FIXED: the `it=` field is
emitted from the loop bound itself (or the field is
dropped -- the mark's substance is the armed-loop
event, not the bound).

### F-W25PT-REV-5 (n): the sidecar's recorded PT_LOAD byte figures misquote the ELF they cite

The sidecar's GATES record reads "readelf -lW
per-segment page-span: 0x70000 -> 114 + 0xd7c0 -> 14 +
0xa958 -> 11 = 139 PT_LOAD" on the ELF whose sha256 it
records. That ELF was rebuilt byte-identically on this
tree (sha256 `776698eb..` verified): its real LOAD
memsz values are 0x72000 / 0xd998 / 0xa958. The first
recorded figure is also arithmetically inconsistent --
0x70000 spans 112 pages, not 114 (0x72000 -> 114 is
the true pair). Totals (139), demand (156), the live
`limit: 4044`, and the ELF sha are all correct and
verified -- only the recorded intermediates are stale.
FIXED: the sidecar records the real figures
(0x72000 -> 114 + 0xd998 -> 14 + 0xa958 -> 11).

### F-W25PT-REV-6 (n): the unexercised ptrace surface is named nowhere

Negative space honestly scoped: the lane proves the
trace lifecycle -- TRACEME/PEEKDATA/POKETEXT/GETREGS/
CONT/ATTACH/SINGLESTEP/DETACH plus the -ESRCH/-EPERM
doors -- but the write/inject/events side never runs:
PEEKTEXT and POKEDATA (the symmetric variants),
PEEKUSER/POKEUSER, SETREGS (register WRITE is never
proven -- GETREGS is read-only), GETFPREGS,
GETSIGINFO/SETSIGINFO, resume-time signal injection
(CONT/SINGLESTEP/DETACH with `data != 0` -- every
resume sends data=0), the SYSCALL/SYSGOOD/SYSEMU
stops, the modern SEIZE/INTERRUPT/LISTEN family and
the PTRACE_O_* event stops (FORK/EXEC/EXIT), the -EIO
unmapped-PEEK door, and GETREGS on a running (not
stopped) tracee. No surface over-claims this coverage
-- the docs name only what ran -- so the defect is
that the negative space is implicit rather than
named; the next lane inherits the gap invisibly.
FIXED: a claims surface (the lane doc's own section)
enumerates the unexercised ops verbatim.

## Dispositions

All six findings are corr-lane work; none requires
re-running the carrier. F-1 is machinery (needle
rename or foreign-mark rename -- either satisfies the
asserted invariant). F-2 is records-only on the three
claims surfaces. F-3/F-4 are single-line persona
tightenings that change no wire semantics. F-5 is a
sidecar correction. F-6 is a doc paragraph.

Re-derived independently in
`kernel/tests/r01a-host/src/r_rev_w25_ptrace.rs`:
sixteen green re-derivation pins + six `defect_*` pins
asserting the FIXED states (expected-red until corr).
Evidence: `kernel/logs/rev-w25-ptrace/`.

## Corrective addendum (corr-w25-ptrace)

Written after the findings above; nothing in them was
edited. Lane `corr/w25-ptrace` off `wave1/integration`
tip `a35fee92f`; pin file
`kernel/tests/r01a-host/src/r_corr_w25_ptrace.rs`; corr
doc `docs/tracku/CORR_W25_PTRACE.md`.

| Finding | Status | How |
|---|---|---|
| F-W25PT-REV-1 | CLOSED | The frozen census needles (`leg.contains("w25pt init ")`/`"w25pt all "`) leave only the foreign side movable: the w25-pthread persona's `w25pt init`/`w25pt all` banner emits renamed onto the uncounted `w25pz` prefix (the personas' own uncounted-aux namespace -- hush marks and dbg lines already ride it; no census arm on any lane counts `w25pz`). The `w25px`/`w25th` renames offered above are either already the ptrace lane's own aux prefix or foreign to the pthread persona's convention; `w25pz` is the convention-true choice. Persona rebuilt (init sha256 `53b68cbf..`, cpio sha256 `9e356bad..`), the pthread carrier re-emitted on the merged tip under the verbatim invocation -- new carrier 111,388 lines sha256 `9b776d5271ab57fd9710c19da819630f7ce5a8242c9748ad465adae8c6d3c42a`, marker_misses=0, the union leg's ptrace census printing `ini=0 ... all=0 xtm=0 xlp=0` at :111380 (the foreign feed gone). Every pinned cite re-aimed: `r_w25_pthread.rs`, the `r_rev_w25_pthread.rs` green pins, `r_corr_w25_pthread.rs`, `W25_PTHREAD.md`, the impl/rev/corr sidecars, three TRACK-U rows. Consequence honestly classified: `defect_m_w25pt_rev3_det_quote_wrong_tid`'s own log re-anchor cites the superseded wire's `tid=376` (the re-emit's tids are the new run's own, 374/375) -- that frozen re-anchor is unsatisfiable post-heal; the finding itself is verified-cured (the doc quotes the live wire verbatim). The frozen defect assertions were never edited. |
| F-W25PT-REV-2 | CLOSED | The impl sidecar (`kernel/logs/solo-integration/w25-ptrace.cmd.txt`), the lane doc (`docs/tracku/W25_PTRACE.md`), and the `| w25-ptrace |` TRACK-U row each enumerate the three-mark uncounted hush chain in emit order -- :43184 printk-mute (persona init.c :109, torn worst, verbatim `[guest] ?veridian-ldd guest:e w25ncz prhintk-omute  rc=1w`), :44356 echo-off (`ver1idian` mangle), :45345 mounts (clean). |
| F-W25PT-REV-3 | CLOSED | `att_ok = rc == 0 && stopped && sig == W25_SIGSTOP` (init.c :511); the any-nonzero acceptance is gone, the wire's `sig=19` still satisfies the tightened gate -- run-exercised emit bytes unchanged, no carrier re-run owed. |
| F-W25PT-REV-4 | CLOSED | `w25px lup`'s `it=` field emits `W25_LUP_ITERS` (`#define W25_LUP_ITERS 50`, init.c :166), the same constant the nanosleep loop bound reads (:226) -- one value, one source; the wire's ` it=50` unchanged. |
| F-W25PT-REV-5 | CLOSED | The impl sidecar's GATES record now cites the real LOAD memsz intermediates of the cited ELF (sha256 `776698eb..`): `0x72000 -> 114 + 0xd998 -> 14 + 0xa958 -> 11`; the `0x70000 -> 114`/`0xd7c0` figures are gone. |
| F-W25PT-REV-6 | CLOSED | `docs/tracku/W25_PTRACE.md` carries a "## Not exercised (the door's negative space)" section enumerating the full surface verbatim: PEEKTEXT/POKEDATA/PEEKUSER/POKEUSER, SETREGS, GETFPREGS, GETSIGINFO/SETSIGINFO, resume-time signal injection (data != 0 never sent), the SYSCALL/SYSGOOD/SYSEMU stops, the SEIZE/INTERRUPT/LISTEN family + PTRACE_O_* event stops, the -EIO unmapped-peek door, GETREGS on a running tracee. |

Paired gates in `kernel/logs/corr-w25-ptrace/`; verbatim
tails in `kernel/logs/solo-integration/corr-w25-ptrace.cmd.txt`.
The ptrace carrier itself was not re-run: F-3/F-4 keep
every run-exercised emitted byte identical and F-1/F-2/
F-5/F-6 touch no emitted bytes on this persona.
