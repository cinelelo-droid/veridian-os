# REVIEW: w25-sysv-shm (hostile independent review)

Lane reviewed: `feat/w25-sysv-shm`, merged onto
`wave1/integration` at merge `bee942bca` (parents
`2b1cbd538` / `3791bfdb9`; the lane tip is 2 commits on the
recorded merge-base). This review lane cut from
`origin/wave1/integration` tip `bee942bca` -- the sysv-shm
merge itself -- so every anchor below is verified against
the tree a PR merges into today.

Carrier:
`kernel/logs/w25-sysv-shm/carrier-release.host-smp1-m768.log`
(sha256
`6db25f7e8e255280a493ee191a340722ec51d7eb478c43636a3ab7b68aef6245`,
112,390 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/solo-integration/w25-sysv-shm.cmd.txt`.

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the seventeen `w25ss`/`w25sc` wire
marks was re-extracted at its own line number and traced to
its emitter literal in the committed `w25-sysvshm-init.c`.
The persona's syscall numbers (shmget/shmat/shmctl/shmdt =
29/30/31/67) and the `w25_shmid_ds` 112-byte mirror were
re-checked against the x86_64 syscall table and the kernel
uapi `shmid64_ds` layout rather than trusted. The
emit-then-check ordering of every abort-capable stage was
read line by line, not inferred from the census arms. The
seventeen census arms were audited at both uart scan sites
with their `<stage> fail` exclusions. The persona was
rebuilt byte-for-byte from the committed sources and
matched the sidecar's recorded artifact hashes (init
`17e6cb068ec74da5a18ad016c618c165750576f7a49c2994f230e847ea541445`,
initramfs
`0528db156b1c22e174bc62d29559cb633a411706458aa45d198f39c61ee2ba07`).
The go/ack serialization was re-proven at code level AND
against the wire order. The gcc gate claim was re-run both
ways (`-fsyntax-only` and a real `-Os` build). The merge
window `bee942bca^1..bee942bca` was enumerated file-by-file
for production bytes. The carrier was negative-scanned for
fail marks, vec=0xd/0xe records, and panic/oops/BUG
substrings.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 5 notes

The substantive claim is TRUE and pinned: the first SysV
shared-memory IPC end-to-end ran inside the real buildroot
guest -- `shmget(IPC_PRIVATE,4096,IPC_CREAT|0600)` minting
id=0, the parent `shmat` at `0x7fb5c87a1000` writing a
64-byte pattern, `fork()` inheriting the attach, the child's
own `shmat` of the SAME segment at a distinct VA
`0x7fb5c87a0000`, byte-exact verify in both directions
(`chk eq=1` child-side, `b2a eq=1` parent-side), `IPC_STAT`
reading `shm_nattch` 3 -> 1 -> 0 across the attach/drop
windows, `shmdt`+`exit(7)` teardown reaped `st=00000700`,
`IPC_RMID`, and the post-removal `IPC_STAT` returning
`-EINVAL` verbatim (rc=-22). The census machinery honestly
recounts all seventeen raw marks at both uart scan sites.
One emit-ordering defect that falsifies an honesty claim
and five record imprecisions are filed as `defect_*` pins
asserting the FIXED state (expected-red until a corr lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All seventeen persona marks re-extracted from the committed
carrier, each exactly once, each at its own line, in wire
order:

```
:46620  w25ss init pid=1 ppid=0
:47639  w25ss get id=0
:49213  w25ss at va=00007fb5c87a1000 rc=1
:50561  w25ss frk rc=46 child=46
:52163  w25sc cat va=00007fb5c87a0000 rc=1
:53182  w25sc chk eq=1
:54149  w25sc wr rc=1
:55883  w25ss nt3 rc=0 nat=3 sz=4096 cp=1 ok=1
:56872  w25ss b2a eq=1
:57892  w25sc cdt rc=0
:59432  w25ss rp rc=46 st=00000700 xst=7
:60615  w25ss nt1 nat=1 ok=1
:61612  w25ss dt rc=0
:62796  w25ss nt0 nat=0 ok=1
:63763  w25ss rm rc=0
:64999  w25ss rmv rc=-22 ok=1
:67787  w25ss all get=1 at=1 frk=1 nt3=1 b2a=1 rp=1 nt1=1
        dt=1 nt0=1 rm=1 rmv=1 ok=1
:112383 [vmm_smoke] w25ss done: ini=1 get=1 at=1 frk=1
        nt3=1 b2a=1 rp=1 nt1=1 dt=1 nt0=1 rm=1 rmv=1 all=1
        cat=1 chk=1 wr=1 cdt=1
:112390 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
        (last line of the 112,390-line carrier)
```

Every mark greps back to its literal emitter in
`w25-sysvshm-init.c` (init :229-233, get :238-240, at
:255-259, frk :278-282, cat :187-190, chk :191-193, wr
:196-198, cdt :208-210, and the parent's nt3/b2a/rp/nt1/
dt/nt0/rm/rmv/all emits in `w25_main`). No mark is a
constructed host string. The `at`/`cat` pair proves the
distinct-VA claim byte-exact: parent `0x7fb5c87a1000`,
child `0x7fb5c87a0000` -- one page apart, same shmid 0.

### Claim 2: the shm chain is a real syscall path, not stubs

- `w25-sysvshm-uart.h` binds `W25_SYS_shmget 29`,
  `W25_SYS_shmat 30`, `W25_SYS_shmctl 31`, `W25_SYS_shmdt
  67` -- the exact x86_64 syscall table entries (verified
  against the table, not trusted). IPC constants
  `IPC_PRIVATE 0` / `IPC_CREAT 00001000` / `IPC_RMID 0` /
  `IPC_SET 1` / `IPC_STAT 2`, errno `EINVAL 22` /
  `ENOSYS 38` all match the linux uapi.
- `struct w25_shmid_ds` mirrors the kernel's 112-byte
  `shmid64_ds` layout exactly: `shm_perm` (48 bytes) then
  `shm_segsz` at +48, `shm_atime`/`shm_dtime`/`shm_ctime`
  at +56/+64/+72, `shm_cpid`/`shm_lpid` i32s at +80/+84,
  `shm_nattch` u64 at +88. The persona's IPC_STAT reads
  land on the kernel's real struct offsets -- `nat=3`,
  `sz=4096`, `cp=1` decode from in-kernel accounting, not
  from a persona-side cache.
- The semantics cannot be stubbed: `nattch` transitions
  3 -> 1 -> 0 are guest-kernel attach bookkeeping across
  fork-inherit + own-shmat + shmdt + exit-drop; `chk
  eq=1`/`b2a eq=1` are byte-exact payload reads through
  two distinct VAs of one segment; `rmv rc=-22` is the
  kernel's -EINVAL on a removed shmid. A stub door cannot
  mint any of these.

### Claim 3: the census recounts evidence; a suppressed leg cannot pass -- with one falsified honesty claim

The leg's seventeen counters (`w25ss_ini`/`_get`/`_at`/
`_frk`/`_nt3`/`_b2a`/`_rp`/`_nt1`/`_dt`/`_nt0`/`_rm`/
`_rmv`/`_all` + `w25sc_cat`/`_chk`/`_wr`/`_cdt`) ride both
uart scan sites (the THR-line arm :15249-15318 and the
tail-flush mirror :19410-19470) and print once at :20755
in the recorded wire field order. Carrier census :112383
reports all seventeen = 1 -- matching exactly one mark
each. The `rm ` needle's trailing space cannot match
`rmv `; the `done` print is host-side, not a uart line,
so it cannot self-count.

The census ARM exclusion shape is real and correct: the
five abort-capable stages carry `!contains("<stage>
fail")` on both arms -- a `get fail` line can never
count as a get. But the exclusion guards the WRONG line
for `get` and `at`: the persona emits the counted stage
mark unconditionally BEFORE the abort check (`w25ss get
id=` at :238-240 precedes `if (!get_ok)` at :241; `w25ss
at va=` at :255-259 precedes `if (!at_ok)` at :260), so
on the advertised ENOSYS bound the wire would carry
`w25ss get id=-38` + `w25ss get fail rc=-38` and the
census would still count get=1. `frk` and `cat` are
honest (fail-mark-only emit inside the failure branch).
The doc's census paragraph asserts "an aborted leg can
never count as its stage" -- falsified for get/at.
Filed as F-W25SS-REV-1.

### Claim 4: the persona reproduces byte-for-byte

`pack-w25-sysvshm-initramfs.sh` (gcc `-static -nostdlib
-ffreestanding -fno-stack-protector -fno-pie -no-pie -Os
-Wall -Wextra` + a hand-rolled python newc/070701 cpio
writer; the only archiver contact is a `cpio -it`
listing) rebuilt from committed source produces a
byte-identical init (sha256 `17e6cb068ec74da5...`) and
initramfs (sha256 `0528db156b1c22e1...`) matching the
sidecar's recorded hashes. The persona is reproducible
end to end.

### Claim 5: zero production bytes in the merge

`git diff bee942bca^1..bee942bca` enumerates exactly the
sanctioned lane surfaces: `tools/linux-guest/src/
w25-sysvshm-init.c` + `w25-sysvshm-uart.h` (new persona),
`tools/linux-guest/pack-w25-sysvshm-initramfs.sh` (new
packer), `vmm_smoke/src/linux_leg.rs` (17 counters, two
scan arms, one print -- declared test domain),
`kernel/tests/r01a-host/src/r_w25_sysv_shm.rs` + lib.rs
admits (MODS sorted, ROWS sorted, END decl), doc +
TRACK-U row + sidecar + carrier log + `.gitignore`
negations. The only init/ change is the stage_span band
literal `limit: 4036 -> 4037` with the honest provenance
comment chain (lane measure 4035 superseded by the union
measure at merge). Zero kernel/src bytes; zero production
bytes outside the declared band literal.

### Claim 6: the FEATURED stage_span demand re-derives

`init/src/loader.rs` :2804 carries `limit: 4037` with the
full re-aim comment chain: the union ELF measure recorded
verbatim (132 PT_LOAD pages = 107+14+11, demand 149, live
band 3888..4037) plus the lane's own superseded measure
(130 pages = 105+14+11, demand 147, band 3888..4035).
The comment chain names its own supersession. Honest.

### Claim 7: census totals vs TRACK-U row

TRACK-U :1243's `| w25-sysv-shm |` row quotes the wire
marks verbatim (`nat=3`, `eq=1`, `st=00000700`, `rc=-22`,
the census line) and its "8 tests" matches the impl pin's
eight `#[test]`s. The row's enumerate-the-counters claim
("init/get/at/frk/cat exclude `<stage> fail`") matches the
arm code. Holds.

### Claim 8: sidecar invocation + record consistency

`kernel/logs/solo-integration/w25-sysv-shm.cmd.txt`:
RUNNER `tools/run-w3-linux-guest-r2.sh`, BASE
`f0fadda6c` (the corr-w25-epoll merge, the lane's
recorded merge-base), VERDICT FIXED, the mark list at
the carrier's own line numbers, the stage-by-stage
field semantics, the gate records, the artifact hashes
(verified at claim 4), and the SECOND PASS paired record
(head 10081p/808f vs base 10111p/770f, 38 newly-red
classified). The hush-mark parenthetical on :44351 and
the gcc gate's warning attribution are imprecise --
F-W25SS-REV-3 / F-W25SS-REV-4.

## Findings

### F-W25SS-REV-1 (m) -- `get`/`at` stage marks emit before the abort check; an aborted leg DOES count

The doc claims the census's fail-mark exclusions mean
"an aborted leg can never count as its stage" (lane doc
:80-82; the same honest-bound story is told at the impl
pin's module doc for `get fail`). The census arms do
exclude `<stage> fail` lines on both scan sites -- but
for `get` and `at` the persona emits the counted stage
mark unconditionally BEFORE the success check:

```
w25_ln_str(&ln, "veridian-ldd guest: w25ss get id=");
ss_ln_long(&ln, shmid);
w25_ln_flush(&ln);              /* <- counted mark, unconditional */
if (!get_ok) {
    w25_ln_str(&ln, "veridian-ldd guest: w25ss get fail rc=");
    ...
    park();
}
```

(and identically `w25ss at va=0000000000000000 rc=-38`
before `w25ss at fail`). On the advertised ENOSYS bound
the wire would carry BOTH lines and the census would
still report get=1/at=1 -- the abort counts. `frk` and
`cat` emit fail-mark-only inside the failure branch and
are honest; the asymmetry makes the doc claim falsified
exactly on the two stages the honest-bound story names.
FIXED: emit the `get`/`at` stage marks only on success
(the frk/cat shape), or re-scope the doc claim to the
fail-mark level (the pthread-lane phrasing: a `<stage>
fail` line can never count as its stage).
Pin: `defect_m_w25ss_rev1_abort_counts_stage`.

### F-W25SS-REV-2 (n) -- the doc's chain enumeration is wrong twice

Lane doc :36-38: "The seventeen-mark chain -- the sixteen
census-armed stages plus the uncounted `init`/`all`
bookends". Both halves are wrong: `init`/`all` ARE
census-armed (`w25ss_ini`/`w25ss_all` counters exist and
the done print carries `ini=`/`all=` fields), and the
enumeration arithmetic is 16+2=18, not the 17 marks the
chain lists. The doc's own census paragraph then reports
"all seventeen counters" -- the prose contradicts itself.
FIXED: name the seventeen armed marks (the doc's own
done-print field list already enumerates them).
Pin: `defect_n_w25ss_rev2_bookends_are_armed`.

### F-W25SS-REV-3 (n) -- the sidecar's byte-loss attribution is chronologically inverted

Sidecar :17-20 annotates `:44351 [guest] ver1idian-ldd
guest: w25hz echo-off rc=0` as "the leading byte was
eaten by interleave before printk-mute landed". The
carrier shows printk-mute landing BEFORE the loss: its
own garbled mark is at :43179 (`w25hcz prhintk-omute
rc=1w` -- rc=1, one byte written, mute succeeded),
~1172 lines before :44351. The echo-off shred is
post-mute host-side print interleave, a different class
from the sibling lanes' early-wire (pre-mute) loss the
sidecar names. FIXED: correct the attribution to the
post-mute host-side class (or drop the causal claim).
Pin: `defect_n_w25ss_rev3_echo_off_loss_attribution`.

### F-W25SS-REV-4 (n) -- the gcc gate record binds warnings to the wrong command

Sidecar gates: "gcc ... `-fsyntax-only` ... clean -- zero
errors on the touched .c (only the pre-existing
unused-helper warnings the byte-identical shared header
emits for every persona)". A verbatim re-run of the
recorded `-fsyntax-only` invocation emits ZERO warnings.
The three `w25-proc-uart.h` `-Wunused-function` warnings
(w25_nanosleep, w25_execve, w25_dup2) belong to the pack
script's real `-Os -c` compile -- `-fsyntax-only` never
emits them. Recurrence of the F-W25EP-REV-5 class.
FIXED: bind the warnings to the compile that emits them.
Pin: `defect_n_w25ss_rev4_fsyntax_warnings_misbound`.

### F-W25SS-REV-5 (n) -- the `all` bullet's "the byte compares" overstates the aggregate

Doc :73-75 describes `all` as "every field derives from a
recorded stage event (syscall rcs, the IPC_STAT reads,
the byte compares, the reap status)". Only the parent's
`b2a` compare is aggregated -- the child's `chk` byte
compare feeds no `all` field, and the persona's own
enumerate-the-fields line carries no chk/eq. A failed
`chk` (`eq=0`) would still print `all ... ok=1`: the
aggregate covers parent-side verdicts only. The mark
list itself is honest (chk is on the wire verbatim);
the plural prose overstates what `ok=` aggregates.
FIXED: scope the claim to the parent's compare (or feed
the child's verdict back through the ack so it can be
aggregated).
Pin: `defect_n_w25ss_rev5_all_aggregate_drops_chk`.

### F-W25SS-REV-6 (n) -- the doc's verbatim evidence block repairs a mangled byte

The doc's "verbatim carrier record" block quotes
`[guest] veridian-ldd guest: w25hz echo-off rc=0`; the
carrier at :44351 carries `ver1idian-ldd` (leading byte
shredded -- the sidecar alone carries the verbatim line).
Every sibling lane's verbatim doc quotes were byte-checked
and hold; this one does not. FIXED: quote the carrier
bytes verbatim (or annotate the normalization).
Pin: `defect_n_w25ss_rev6_echo_off_quote_normalized`.

## Checked and waived

- Census ARM-level `!contains("<stage> fail")` exclusions
  are present and correct on all five abort-capable
  stages at both scan sites -- the defect is the persona
  emit order on get/at, filed as F-1 (not the arm shape).
- `w25ss rm ` (trailing space) cannot match `w25ss rmv `;
  `w25ss dt ` cannot match `w25sc cdt` (different
  prefix); the `w25ss done` print is host-side and cannot
  self-count a needle.
- The child's `w25sc cat fail` is fail-mark-only (honest
  emit), unlike the parent's get/at -- verified line-by-
  line at :178-190.
- Hush marks (printk-mute/echo-off/mounts) carry no
  census arms by design; `ver1idian`'s byte loss at
  :44351 is host-side print noise on an uncounted mark --
  the same waived class as rev-w25-signal-delivery's
  :44350. The sidecar's causal attribution of it is the
  chargeable part (F-3); the doc's normalized quote is
  charged separately (F-6).
- Carrier `.cmd.txt` `timestamp_start == timestamp_end` --
  sibling norm (w25-inotify, w25-fcntl-lock identical);
  the runner writes both fields at wrap-up. Waived.
- Negative space clean: zero `<stage> fail` marks, zero
  vec=0xd records, 91 vec=0xe records all at :50579 or
  earlier (the w17 demote/dup boot-window class, none
  during the nattch window), zero panic/oops/BUG, teardown
  is the last line.
- go/ack serialization proven twice: at code level (the
  parent emits nothing between `write(go)` and the
  blocking `read(ack)`, so the child writes alone; phase
  2 mirrors it) and at wire level (parent marks and child
  marks never interleave in the carrier). The nattch=3
  window is provably live -- the child is parked attached
  on go#2 when the parent samples IPC_STAT.
- `nt1` reads nat=1 AFTER `rp` reaps the child (:59432 <
  :60615) -- the exit dropped the inherited attach; the
  order on the wire is the causal proof, consistent with
  guest-kernel exit_shm semantics.
- Loader band literal `4036 -> 4037` is the sanctioned
  stage_span re-aim class; the comment chain honestly
  records lane-measure 4035 superseded by union 4037.
- TRACK-U row's "8 tests" == the pin's eight `#[test]`s;
  the row's quoted marks are verbatim.
- The doc's Gates section names "stage_span to limit
  4035" -- that IS the lane's own recorded measure at its
  own tip (the union supersession is recorded in the
  loader comment); the lane's stage_span pin was re-aimed
  by the integrator to the live 4037 literal and reads
  green at the merge tip. Waived as honestly recorded.
- Doc evidence block starts at `echo-off`; the garbled
  printk-mute mark (:43179) is absent from every quote
  but present verbatim in the carrier -- disclosed by the
  sidecar's hush-mark annotation, not concealed.
- Persona's `/init` is pid 1 ppid 0 (real init, not a
  busybox shell); `cp=1` binds shm_cpid to the creator.
- `-ENOSYS` honest bound: the `get fail rc=-38` path is
  real code (verified in source), unused in this carrier.

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs`
carries the green re-derivation pins plus six `defect_*`
pins asserting the FIXED states above (expected-red until
a corr lane):

- `defect_m_w25ss_rev1_abort_counts_stage` (F-1)
- `defect_n_w25ss_rev2_bookends_are_armed` (F-2)
- `defect_n_w25ss_rev3_echo_off_loss_attribution` (F-3)
- `defect_n_w25ss_rev4_fsyntax_warnings_misbound` (F-4)
- `defect_n_w25ss_rev5_all_aggregate_drops_chk` (F-5)
- `defect_n_w25ss_rev6_echo_off_quote_normalized` (F-6)

## Residuals

- All green pins re-derived on this tree; all defect pins
  assert a FIXED state and are expected-red at tip.
- The paired base/head r01a-host suites and the expected-
  red diff are recorded verbatim in
  `kernel/logs/solo-integration/rev-w25-sysv-shm.cmd.txt`
  and `kernel/logs/rev-w25-sysv-shm/suite-failed-diff.txt`.
- Repo-wide CI is systemically red (billing block); the
  local gates (paired suites, `tools/check-abi-freeze.sh`,
  `rustfmt`, `cargo check -p vmm_smoke --target
  x86_64-unknown-none`) are the verification record.

## Corrective addendum (corr-w25-sysv-shm)

All six findings are addressed on `corr/w25-sysv-shm`
(branched off the `wave1/integration` tip `5f806601d` -- this
review's own merge). Finding text above is unchanged; the
rows name where each correction landed. Every fix is
claim-text on the lane doc `docs/tracku/W25_SYSV_SHM.md` or
the impl sidecar `kernel/logs/solo-integration/
w25-sysv-shm.cmd.txt` -- zero code bytes in the lane delta,
so no corrective carrier re-run is owed and the committed
carrier stays the runtime evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25SS-REV-1 | CLOSED | The doc's never-counts claim is re-scoped to the fail-mark level: the census paragraph now reads that a `<stage> fail` line is excluded from its stage's count, and discloses that the get/at stage emits ride the wire before their own success checks (an abort path would carry both lines; the exclusion binds the fail line itself, not the stage mark). The frk/cat fail-mark-only emit shape is named as the honest contrast. The persona code is unchanged. Re-derived in `corr_rev1_claim_scoped_to_fail_marks`. |
| F-W25SS-REV-2 | CLOSED | The chain head in `docs/tracku/W25_SYSV_SHM.md` now names all seventeen census-armed marks -- the parent's ini/get/at/frk/nt3/b2a/rp/nt1/dt/nt0/rm/rmv/all plus the child's cat/chk/wr/cdt -- and states that ini and all are armed counters riding `w25ss_ini`/`w25ss_all` with `ini=`/`all=` fields in the done print. The "sixteen census-armed + uncounted bookends" enumeration and its 16+2=18 arithmetic are gone. Re-derived in `corr_rev2_seventeen_armed_marks_named`. |
| F-W25SS-REV-3 | CLOSED | The impl sidecar's :44351 annotation now attributes the eaten leading byte to post-mute host-side print interleave, citing the carrier's own garbled mute mark at :43179 (`w25hcz prhintk-omute rc=1w`, rc=1 = the mute succeeded, ~1172 lines earlier) and distinguishing it from the sibling lanes' early-wire pre-mute loss class. Re-derived in `corr_rev3_attribution_post_mute`. |
| F-W25SS-REV-4 | CLOSED | The sidecar's gcc gate record now reads zero errors AND zero warnings for the `-fsyntax-only` invocation (no codegen, so no `-Wunused-function` diagnostics) and binds the three named helper warnings (`w25_nanosleep`, `w25_execve`, `w25_dup2` -- all in the byte-identical shared `w25-proc-uart.h`) to the pack script's real `-Os` build, where they print for every persona. Re-verified live on this tree: `-fsyntax-only` emits nothing; the `-Os` build emits exactly those three. Re-derived in `corr_rev4_gate_record_binds_warnings`; verbatim gate output in `kernel/logs/corr-w25-sysv-shm/gcc-persona.log`. |
| F-W25SS-REV-5 | CLOSED | The doc's `all` bullet now scopes the compare claim to the parent's `b2a` byte compare and states the child's `chk` eq mark rides the wire verbatim but feeds no `all` field -- the plural "byte compares" overstatement is gone. Re-derived in `corr_rev5_all_scoped_to_parent_compare`. |
| F-W25SS-REV-6 | CLOSED | The doc's verbatim evidence block now quotes the carrier's own bytes for the :44351 line (`[guest] ver1idian-ldd guest: w25hz echo-off rc=0` -- leading byte shredded on the wire) instead of silently repairing it to `veridian-ldd`. Re-derived in `corr_rev6_quote_is_carrier_verbatim`. |

Defect pins: `defect_m_w25ss_rev1_abort_counts_stage`,
`defect_n_w25ss_rev2_bookends_are_armed`,
`defect_n_w25ss_rev3_echo_off_loss_attribution`,
`defect_n_w25ss_rev4_fsyntax_warnings_misbound`,
`defect_n_w25ss_rev5_all_aggregate_drops_chk`, and
`defect_n_w25ss_rev6_echo_off_quote_normalized` assert the
corrected states; all six flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_sysv_shm.rs`.
