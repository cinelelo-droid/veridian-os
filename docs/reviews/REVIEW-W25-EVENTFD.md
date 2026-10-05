# REVIEW: w25-eventfd (hostile independent review)

Lane reviewed: `feat/w25-eventfd`, merged onto
`wave1/integration` at merge `81185a94f` (parents
`7accd28ca` / `e912fd8a0`; PR #451). This review lane cut
from `origin/wave1/integration` tip `81185a94f` -- the
eventfd merge itself -- so every anchor below is verified
against the tree a PR merges into today.

Carrier:
`kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.log`
(sha256
`09cca556d609381adc400f58442bb6a9e3b450b1b12b3aa6115e27144196044a`,
114,701 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/w25-eventfd/carrier-release.host-smp1-m768.cmd.txt`
(timeout_s=3600, iter1_terminal_marker=observed,
marker_misses=0, exit_status=0).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the fifteen `w25ef`/`w25ec` wire
marks was re-extracted at its own line number and traced to
its emitter literal in the committed `w25-eventfd-init.c`.
The persona's syscall numbers (poll/clock_gettime/
timerfd_create/timerfd_settime/timerfd_gettime/eventfd2 =
7/228/283/286/287/290), the EFD_*/TFD_* flag values
(NONBLOCK 0x800, CLOEXEC 0x80000, SEMAPHORE 0x01), the
32-byte itimerspec and 8-byte pollfd layouts, and the
kernel's own eventfd/timerfd bookkeeping rules
(ULLONG_MAX-1 bound, ULLONG_MAX write -> -EINVAL, POLLOUT
iff count < ULLONG_MAX-1, EFD_SEMAPHORE read returns 1 per
decrement, fork-shared file description, wait4 status
0x00000e00 -> xst=14) were re-checked against the kernel
semantics rather than trusted. The emit-then-check ordering
of every abort-capable stage was read line by line, not
inferred from the census arms. The fifteen census arms were
audited at both uart scan sites with their `<stage> fail`
exclusions and dead-guard absence. The persona was rebuilt
byte-for-byte from the committed sources and matched the
sidecar's recorded init hash; the initramfs cpio was
repacked and matched the recorded cpio hash byte-for-byte.
The merge window `81185a94f^1..81185a94f` was enumerated
file-by-file for production bytes. The carrier was
negative-scanned for fail marks, vec=0xd/0xe records, and
panic/oops/BUG substrings; the two garbled hush marks were
byte-compared against their emit literals and against the
sidecar's disclosure.

## Verdict: REVISE -- 0 critical / 0 major / 0 minor / 3 notes

The substantive claim is TRUE and pinned: the first
eventfd/timerfd NATIVE end-to-end ran inside the real
buildroot guest -- `eventfd2(0, EFD_NONBLOCK|EFD_CLOEXEC)`
minting fd=3, the 5+7 accumulate draining as ONE read of 12
(`acc v=12 dr=-11`), the poll readiness walk both directions
(`pol e0=4 e1=5 e2=4`), the ULLONG_MAX-1 saturation bound
(`sat w2=-11 dr=18446744073709551614`), the EFD_SEMAPHORE
fd=4 decrementing by exactly 1 per read (`sct r1=1 r2=1
r3=1`), the fork-shared file description carrying the
child's serialized +21 into the parent's 26 (`wr rc=8 v=21`
-> `shr v=26`), `wait4` reaping `st=00000e00 -> xst=14`, and
the timerfd pair: 200ms one-shot `exp=1` with post-drain
-EAGAIN and silent re-poll, 100ms/100ms periodic
accumulating `exp=4`/`ex2=3` across two sleeps with a clean
`dis=0` disarm. The census machinery honestly recounts all
fifteen raw marks at both uart scan sites. Three record and
machinery nits are filed as `defect_*` pins asserting the
FIXED state (expected-red until a corr lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All fifteen persona marks re-extracted from the committed
carrier, each exactly once, each at its own line, in wire
order:

```
:43184  [guest] ?veridian-ldd guest:e w25ecz prhintk-omute  rc=1w
        (hush printk-mute, wire-garbled -- disclosed)
:44356  [guest] ver1idian-ldd guest: w25ez echo-off rc=0
        (hush echo-off, leading-byte shred -- disclosed)
:45345  w25ez mounts=0 (hush mounts, clean)
:46788  w25ef init pid=1 ppid=0 clk=0
:47949  w25ef efd fd=3 rc=1
:49326  w25ef acc v=12 dr=-11 ok=1
:50769  w25ef pol e0=4 e1=5 e2=4 ok=1
:52970  w25ef sat w2=-11 ev=1 dr=18446744073709551614 e2=4 ok=1
:54131  w25ef sem fd=4 rc=1
:55759  w25ef sct r1=1 r2=1 r3=1 dr=-11 ok=1
:57107  w25ef frk rc=46 child=46
:58257  w25ec wr rc=8 v=21
:59603  w25ef shr v=26 dr=-11 ok=1
:61337  w25ef rp rc=46 st=00000e00 xst=14 ok=1
:62467  w25ef tfd fd=9 rc=1
:64573  w25ef one rc=0 ev=1 n=8 exp=1 dr=-11 p0=0 ok=1
:67023  w25ef per rc=0 n=8 exp=4 ex2=3 dis=0 dr=-11 p0=0 ok=1
:70103  w25ef all efd=1 acc=1 pol=1 sat=1 sem=1 sct=1 frk=1
        shr=1 rp=1 tfd=1 one=1 per=1 ok=1
:114694 [vmm_smoke] w25ef done: ini=1 efd=1 acc=1 pol=1 sat=1
        sem=1 sct=1 frk=1 shr=1 rp=1 tfd=1 one=1 per=1 all=1
        wr=1
:114701 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
        (last line of the 114,701-line carrier)
```

Every mark greps back to its literal emitter in
`w25-eventfd-init.c` (init/efd/acc/pol/sat/sem/sct/frk/shr/
rp/tfd/one/per/all emits at :208/:219/:252/:292/:332/:347/
:374/:404/:425/:439/:457/:502/:549/:574; the child's `w25ec
wr` emit at :178 inside `child_run`). No mark is a
constructed host string. `init pid=1 ppid=0` is a real
pid-1 persona (not a busybox shell), and the persona DOES
fork -- the `w25ec wr` child mark is serialized by the
go/ack gate so the wire order is still the causal order
(the child emits only while the parent blocks on the ack
read; `frk` precedes `wr` precedes `shr`/`rp`).

### Claim 2: the eventfd/timerfd path is real syscalls, not stubs

- `w25-eventfd-uart.h` binds `W25_SYS_poll 7`,
  `W25_SYS_clock_gettime 228`, `W25_SYS_timerfd_create 283`,
  `W25_SYS_timerfd_settime 286`, `W25_SYS_timerfd_gettime
  287`, `W25_SYS_eventfd2 290` -- the exact x86_64 syscall
  table entries (verified against the table, not trusted).
  `EFD_NONBLOCK 0x800` / `EFD_CLOEXEC 0x80000` /
  `EFD_SEMAPHORE 0x01`, `TFD_NONBLOCK`/`TFD_CLOEXEC` aliases,
  `CLOCK_MONOTONIC 1`, `POLLIN 0x0001`/`POLLOUT 0x0004`,
  `W25_EAGAIN 11` all match the linux uapi. The 32-byte
  `w25_itimerspec` (it_interval @0, it_value @16) and 8-byte
  `w25_pollfd` layouts match the kernel ABI.
- The semantics cannot be stubbed: `acc v=12` is a single
  read returning the accumulated counter (5+7) with `dr=-11`
  the emptied NONBLOCK EAGAIN; `sat` packs to
  ULLONG_MAX-1 -- the +1 write answers `-EAGAIN` (`w2=-11`)
  and the drain returns the verbatim 20-digit
  `18446744073709551614`; `sct r1=r2=r3=1` is the
  EFD_SEMAPHORE contract (each read returns 1 and decrements
  -- three 1s out of a counter of 3, then `dr=-11`); `shr
  v=26` is the fork-shared file description (5+21=26 -- a
  private copy could only show 5); `rp st=00000e00 ->
  xst=14` is wait4's status-word decode; `per` reads `exp=4`
  then `ex2=3` -- the periodic wheel kept firing between
  reads. A stub door cannot mint any of these.
- The lane-local `ef_ln_u64` printer is the documented fix
  for the shared door's `w25_ln_u32` `t[16]` scratch: the
  20-digit drain does not fit 16 bytes. The shared header
  `w25-proc-uart.h` is byte-identical across the merge
  window (zero hits in `git diff 81185a94f^1..81185a94f`),
  so the lane-local printer was the only legal shape.
  FIRST-ATTEMPT disclosure in the sidecar is honest.

### Claim 3: the census recounts evidence -- with one emit-order caveat on the abort path

The leg's fifteen counters (`w25ef_ini`/`_efd`/`_acc`/
`_pol`/`_sat`/`_sem`/`_sct`/`_frk`/`_shr`/`_rp`/`_tfd`/
`_one`/`_per`/`_all` + `w25ec_wr`) decl at :12357-12371
(after the w25sp block, with the w25sf block between on the
merged tree as the sidecar records) and ride both uart scan
sites (the THR-line arm ~:15543-15594 and the tail-flush
mirror ~:19887-19938); the census prints once at :21363
after `w25sf done` (:21328) which follows `w25sp done`
(:21295). Carrier census :114694 reports all fifteen = 1 --
matching exactly one raw mark each. The `done` print is
host-side, not a uart line, so it cannot self-count.

The census ARM exclusion shape is real: exactly the four
abort-capable stages (efd/sem/frk/tfd -- matching the four
real fail marks in the persona) carry `!contains("<stage>
fail")` on both arms, and the eleven remaining counted
marks (ten w25ef stages + `w25ec wr`) are unguarded at both
sites (no dead guards). BUT the exclusion guards only the
fail LINE on three of the four guarded stages: `w25ef efd
fd=` emits at :219 BEFORE the `if (efd < 0)` -> `efd fail`
branch at :224-225; `w25ef sem fd=` :347-350 precedes `sem
fail` :352-353; `w25ef tfd fd=` :457-460 precedes `tfd
fail` :462-465. Only `frk` is clean (the `c < 0` -> `frk
fail` check :397-398 precedes the emit :404; the
post-child_run `frk fail` at :450 sits on the else path).
On an eventfd2/semaphore/timerfd mint failure the wire
would carry BOTH `w25ef efd fd=0 rc=0` AND `w25ef efd fail`
and the census would still report efd=1 -- the abort
counts. The doc's claim "an abort mark can never count as
its stage" (:90-92) is literally true only for the fail
mark; a failed stage's stage mark still counts. Filed as
F-W25EFD-REV-1 (n) -- the same emit-before-check class as
F-W25SP-REV-2, on three of the four guarded stages here
versus four there; the wording happens to be accurate at
the mark level.

### Claim 4: the persona and cpio reproduce byte-for-byte

`pack-w25-eventfd-initramfs.sh` (gcc `-static -nostdlib
-ffreestanding -fno-stack-protector -fno-pie -no-pie -Os
-Wall -Wextra` + a hand-rolled python newc/070701 cpio
writer; dev, proc, init, dev/console 5,1, dev/null 1,3,
dev/ttyS0 4,64, TRAILER!!!) rebuilt from committed source
produces a byte-identical init (sha256
`8ab0fe56bc6f6d766e084c008656a609d95803d9b9b8da23c102d4bd2a670d5d`,
14888 bytes, verified this lane) matching the sidecar, and
the packed initramfs reproduces byte-identically too
(sha256
`7f58e679766a3c949f707a02b47c1915c474e583a898911c8731abb7c30d6475`,
15872 bytes -- the "the one that ran" cpio). Two warnings
exactly, verbatim as recorded: `w25-proc-uart.h:191
w25_execve` and `:162 w25_dup2`, both pre-existing unused
shared-header helpers. The "~15.9KB" figure sits on the
persona-binary line but is exact for the 15872-byte cpio
that ran (the init itself is 14.9 kB) -- ambiguous
antecedent, numerically correct on the shipped artifact;
waived. The no-disk.img shape is honest: anon-inode
objects need no mounted fs.

### Claim 5: zero production bytes in the merge

`git diff 81185a94f^1..81185a94f` enumerates exactly the
thirteen sanctioned lane surfaces: `.gitignore`,
`TRACK-U-NATIVE-USERLAND.md`, `docs/tracku/W25_EVENTFD.md`,
`init/src/loader.rs` (band literal only), the cmd.txt +
carrier log + sidecar, `kernel/tests/r01a-host/src/lib.rs`
+ `r_w25_eventfd.rs`, the pack script, `w25-eventfd-init.c`
+ `w25-eventfd-uart.h`, `vmm_smoke/src/linux_leg.rs`. Zero
sibling-pin edits this window; zero kernel/src/shared/
libveridian bytes. The only init/ change is the stage_span
band literal `limit: 4039 -> 4040` with the honest
provenance comment chain.

### Claim 6: the FEATURED stage_span demand re-derives

`init/src/loader.rs` :2804 carries `limit: 4040` with the
re-aim chain's appended eventfd block: "the fifteen
w25ef/w25ec census arms + `w25ef done` print unioned on top
of the signalfd union grew the first LOAD one page (109 ->
110) -- ... 135 PT_LOAD pages (110+14+11) = demand 152,
band 3888..4040 ... (lane-tip measure recorded verbatim:
134 PT_LOAD 109+14+11 demand 151 held flat; union
supersession re-derived at merge)". Re-measured on this
tree (agent.ld rustflags + `--features w22-virtio-console`
+ release): LOAD filesz 0x6e000/0xd530/0xa958 =
110+14+11 = 135 PT_LOAD pages, +16 stack +DDENV = demand
152, band 3888..4040 inside fence 4040..4096 -- matches
the loader comment exactly. Honest.

### Claim 7: census totals vs TRACK-U row

The impl row `| w25-eventfd |` (:1258) quotes the verbatim
marks (`efd fd=3`, `acc v=12 dr=-11`, `pol e0=4 e1=5 e2=4`,
`sat w2=-11 dr=18446744073709551614`, `sct r1=1 r2=1 r3=1`,
`wr rc=8 v=21`, `shr v=26`, `rp xst=14`, `one exp=1`,
`per exp=4 ex2=3`, `w25ef done:`) and claims 8 tests;
`r_w25_eventfd.rs` carries exactly eight `#[test]`s. Match
-- except the row also propagates the falsified "sibling
censuses byte-identical in shape (all-zero fields)" claim;
charged under F-W25EFD-REV-2.

### Claim 8: sidecar invocation + record consistency

The sidecar records the runner
(`run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release --timeout 3600`), the base
(`7accd28ca`), verdict FIXED, the carrier sha, the persona
binary + cpio shas (both reproduced byte-identical this
lane), the carrier's own line cites, the staged feeds, the
garbled hush marks verbatim, and the FIRST-ATTEMPT
disclosure (w25_ln_u32 t[16] overflow -> lane-local
ef_ln_u64). Recorded line counts are exact (init.c 623,
uart.h 132). The `--timeout 3600` matches the cmd.txt
`timeout_s=3600`. One internal contradiction and one
unasserted field are filed as F-2/F-3.

## Findings

### F-W25EFD-REV-1 (n) -- three of four guarded stages emit the counted mark before the fail check

`efd`, `sem`, and `tfd` emit their census-armed stage mark
unconditionally BEFORE the mint-failure branch: `w25ef efd
fd=` (:219-223) precedes `if (efd < 0)` -> `efd fail`
(:224-225); `w25ef sem fd=` (:347-350) precedes `sem fail`
(:353); `w25ef tfd fd=` (:457-460) precedes `tfd fail`
(:463). `frk` is clean -- `c < 0` -> `frk fail` (:397-398)
precedes the emit (:404), and the second `frk fail` site
(:450) is on the post-child_run else path, emitting no
stage mark first. The census arm's `!contains("<stage>
fail")` excludes the fail LINE only, so an aborted mint
still posts `=1` in the census. The doc's claim (:90-92)
"an abort mark can never count as its stage" is literally
true at mark level but reads as the falsified stage-level
claim. FIXED: emit the stage marks only on success (an
abort path carries only the fail mark -- the `frk` shape)
or re-scope the doc to say explicitly that a failed stage's
stage mark still counts.
Pin: `defect_n_w25efd_rev1_abort_still_counts_stage`.

### F-W25EFD-REV-2 (n) -- "served sibling censuses ... (all-zero fields)" is falsified by this carrier's own census block

Sidecar :172-173 claims "The served sibling censuses stay
byte-identical in shape (all-zero fields)". The carrier's
own tail census block falsifies it: `w25fp done: img=0
gen=0 stq=250` (:114681) and `w25fm done: ... stq=54`
(:114682) -- the two feeds the sidecar itself cites at
:181-184 -- are nonzero, as are `w25rtc done: ... drd=30
dwr=2 uip=6 bcd=19 sts=5` (:114676), the `w25mf` U64_MAX
sentinel block (:114680), `w18 samples=1 slots=1` /
`seen=1` / `hits=1` (:114695-114699), `w23 done: ipi=28
due=6097 fires=6097` (:114658), `w15net` (:114662),
`w17 blk/rng/con` (:114665/:114666/:114670), `w19sb
exits=19478` (:114672), `w21 efer_ok=2` (:114673), and the
`w15 blk` delta line (:114645). The sidecar contradicts
itself within ten lines: it discloses stq=250/stq=54 two
paragraphs after claiming all-zero. The same falsified
phrase propagated into the impl's TRACK-U row (:1258).
FIXED: scope the claim to the genuinely all-zero sibling
set (or drop the parenthetical) on both surfaces.
Pin: `defect_n_w25efd_rev2_sibling_censuses_not_all_zero`.

### F-W25EFD-REV-3 (n) -- the `one` leg's "spent spec all-zero" record is half unasserted

The `one` leg presets `cur.it_interval = {1,1}` before
`w25_timerfd_gettime` (:493-497) so a gettime failure
cannot silently pass -- good. But `one_ok` (:499-501) then
verifies only `cur.it_value.tv_sec == 0 &&
cur.it_value.tv_nsec == 0`; the it_interval half of the
spec is never re-checked after the call. The mark and the
record surfaces claim "gettime reports the spent spec
all-zero" -- the interval field is unverified, so a kernel
regression returning a nonzero it_interval on a spent
one-shot would still post `ok=1`. (The `per` leg needs no
such check -- its record is exp/dis/dr/p0 only.) FIXED:
extend `one_ok` with `cur.it_interval.tv_sec == 0 &&
cur.it_interval.tv_nsec == 0`, or re-scope the record to
the it_value level.
Pin: `defect_n_w25efd_rev3_one_interval_unverified`.

## Checked and waived

- Census ARM-level `!contains("<stage> fail")` exclusions
  are present and correct on exactly the four real fail
  marks at both scan sites -- the defect is the persona
  emit order on three stages (F-1), not the arm shape.
  Eleven unguarded needles verified unguarded at both
  sites (no dead guards).
- The eventfd/timerfd semantics themselves are genuine:
  the 20-digit drain `18446744073709551614` is the verbatim
  ULLONG_MAX-1 bound, `sct`'s three 1s are the
  EFD_SEMAPHORE decrement contract, `shr v=26` proves the
  fork-shared file description, `rp xst=14` is wait4's
  0x0e00 decode, `per exp=4 ex2=3` proves the wheel kept
  firing between reads. No mark is persona-echo.
- The persona DOES fork (`w25_fork` :396) and the go/ack
  emit gate serializes the child's `w25ec wr` between the
  parent's `frk` and `shr` marks -- wire order is the
  causal order; `w25ec wr` is uncensused elsewhere as a
  counted prefix and cannot collide with the `w25ecz`
  garble (no space can form `w25ec wr ` inside `w25ecz`).
- The hush marks ride the wire verbatim WITH their damage
  AND the damage is disclosed: `?veridian-ldd guest:e
  w25ecz prhintk-omute  rc=1w` (:43184, byte 0x3f + CRLF)
  and `ver1idian-ldd guest: w25ez echo-off rc=0` (:44356)
  are named verbatim in the sidecar :34-42 with the
  pre-mute byte-loss class and the non-collision argument.
  `w25ez mounts=0` (:45345) lands clean. No census arm
  counts `w25ez`/`w25ecz` -- the leg never greps them. The
  sysv/splice non-disclosure class does NOT apply here.
- `w25ef`/`w25ec`/`w25ez` ARE unused elsewhere as counted
  mark prefixes (repo-wide grep on the committed sources
  and the leg's census arms) -- unlike the w25iz case
  charged in rev-w25-splice F-4, this claim is TRUE.
- Carrier `.cmd.txt` `timestamp_start == timestamp_end` --
  sibling norm; the runner writes both fields at wrap-up.
  Waived.
- Negative space clean: zero `w25ef <stage> fail` /
  `w25ec` fail marks, zero vec=0xd records, all 90
  `vec=0xe` needle hits are host-side w4-exception/
  w10-inject/w15-excd/w16-del/w17-demote/w17-tail-dup
  bookkeeping records (vec=0xec substring noise included),
  zero panic/Oops/BUG, teardown is the last line :114701.
- Loader band literal `4039 -> 4040` is the sanctioned
  stage_span re-aim class; the comment chain honestly
  records lane-measure 134/151 held-flat superseded by
  union 135/152 (both verbatim). Re-measured live: exact.
- TRACK-U row's "8 tests" == the pin's eight `#[test]`s;
  the row's quoted marks are verbatim. The row's
  "all-zero fields" phrase is charged under F-2.
- Foreign feeds disclosed (F-W25FP-REV-3 precedent
  honored): `w24 m fed gen=0 @exits=1` :9518, `w25fp fed
  gen=0 @exits=18160` :107396; the persona's /dev/ttyS0
  contact is open + TCGETS/TCSETS ioctls only, never a
  read -- inertness verified at source level.
- Persona determinism is stronger than the splice class:
  init AND cpio both reproduce byte-identical
  (`8ab0fe56..` / `7f58e679..`, re-verified this lane); no
  s_hash_seed surface exists (no mke2fs/disk.img).
- gcc persona build emits exactly two -Wunused-function
  warnings, both from the byte-identical shared
  `w25-proc-uart.h` (`w25_execve` :191, `w25_dup2` :162) --
  pre-existing class, not this lane's. (-fsyntax-only would
  emit zero; the warning needs codegen -- the real -Os
  build was run.)
- The four real fail marks exist in the persona (efd :225,
  sem :353, tfd :463, frk :398+:450 -- five emit sites for
  four distinct mark texts), unused in this carrier.
- Recorded line counts (init.c 623, uart.h 132) match the
  committed files exactly -- the rev-w25-splice F-3 drift
  class does not apply.

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_eventfd.rs`
carries the green re-derivation pins plus three `defect_*`
pins asserting the FIXED states above (expected-red until
a corr lane):

- `defect_n_w25efd_rev1_abort_still_counts_stage` (F-1)
- `defect_n_w25efd_rev2_sibling_censuses_not_all_zero` (F-2)
- `defect_n_w25efd_rev3_one_interval_unverified` (F-3)

## Residuals

- All green pins re-derived on this tree; all defect pins
  assert a FIXED state and are expected-red at tip.
- The paired base/head r01a-host suites and the expected-
  red diff are recorded verbatim in
  `kernel/logs/solo-integration/rev-w25-eventfd.cmd.txt`
  and `kernel/logs/rev-w25-eventfd/suite-failed-diff.txt`.
- Repo-wide CI is systemically red (billing block); the
  local gates (paired suites, `tools/check-abi-freeze.sh`,
  `rustfmt`, `cargo build -p vmm_smoke --target
  x86_64-unknown-none --release --features
  w22-virtio-console`, gcc persona rebuild + cpio repack)
  are the verification record.

## Corrective addendum (corr-w25-eventfd)

All three findings are addressed on `corr/w25-eventfd`
(branched off the `wave1/integration` tip `df79c9ef7` --
this review's own merge). Finding text above is
unchanged; the rows name where each correction landed.
Every fix is claim-text on the lane doc
`docs/tracku/W25_EVENTFD.md`, the impl sidecar
`kernel/logs/solo-integration/w25-eventfd.cmd.txt`, or
the `| w25-eventfd |` TRACK-U impl row -- zero code
bytes in the lane delta, so no corrective carrier re-run
is owed and the committed carrier stays the runtime
evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25EFD-REV-1 | CLOSED | The lane doc's census claim is re-scoped to the fail-mark level: a `<stage> fail` line is excluded from its stage's count, and the paragraph now discloses that the efd/sem/tfd stage marks emit unconditionally BEFORE their own success checks -- on an abort path the wire carries both the stage mark and the fail line and the stage still counts; `frk` alone emits only on success. The persona code is unchanged. Re-derived in `corr_rev1_fail_line_scope_disclosed`. |
| F-W25EFD-REV-2 | CLOSED | The impl sidecar and the `| w25-eventfd |` TRACK-U impl row now scope the sibling-census shape claim to the genuinely zero-fielded sets (the unstarted lanes' lines plus the fifo-shape `w25fp done:` :114688 and w25lk/w25in/w25ss/w25mq/w25sp) and name the live siblings' nonzero counts verbatim (fileio-shape `w25fp` `stq=250` :114681, `w25fm` `stq=54` :114682, `w25rtc` `drd=30` :114676, `w25mf` U64_MAX sentinels :114680, `w18` `samples=1` :114695, `w23` `ipi=28` :114658, `w19sb` `exits=19478` :114672, `w21` `efer_ok=2` :114673). Re-derived in `corr_rev2_sibling_census_scoped`. |
| F-W25EFD-REV-3 | CLOSED | The `one` leg's spent-spec record is re-scoped to the asserted field: the impl sidecar and the lane doc now say `timerfd_gettime` reports the spent spec's `it_value` all-zero, disclosing that the preset-dirtied `it_interval` half is a silent-pass guard `one_ok` does not re-check. Re-derived in `corr_rev3_interval_scoped_to_it_value`. |

Defect pins: `defect_n_w25efd_rev1_abort_still_counts_stage`,
`defect_n_w25efd_rev2_sibling_censuses_not_all_zero`, and
`defect_n_w25efd_rev3_one_interval_unverified` assert the
corrected states; all three flip green on this branch
with zero edits to this file's findings and zero edits
to `kernel/tests/r01a-host/src/r_rev_w25_eventfd.rs`.
