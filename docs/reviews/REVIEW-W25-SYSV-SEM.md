# REVIEW: w25-sysv-sem (hostile independent review)

Lane reviewed: `feat/w25-sysv-sem`, merged onto
`wave1/integration` at merge `44f642181` (parents
`7ea45303e` / `973c16a05`; the lane tip is one commit on the
recorded merge-base `a46d8c513` -- the w25-signalfd merge).
This review lane cut from `origin/wave1/integration` tip
`44f642181` -- the sysv-sem merge itself -- so every anchor
below is verified against the tree a PR merges into today.

Carrier:
`kernel/logs/w25-sysv-sem/carrier-release.host-smp1-m768.log`
(sha256
`6b324d4609276ab3f765dfaf8667cdec13f2371ffbc8db45b461bf937daba74b`,
122,617 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/solo-integration/w25-sysv-sem.cmd.txt`.

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the twenty-four `w25se`/`w25sx`
wire marks was re-extracted at its own line number and
traced to its emitter literal in the committed
`w25-sysvsem-init.c`. The persona's syscall numbers
(semget/semop/semctl = 64/65/66) and every IPC constant
were re-checked against the x86_64 uapi table; the
`w25_semid_ds` mirror was re-derived field-by-field against
the real 104-byte `semid64_ds` layout rather than trusted.
The emit-then-check ordering of every abort-capable stage
was read line by line, not inferred from the census arms.
The twenty-four census arms were audited at both uart scan
sites with their `<stage> fail` exclusions. The go/ack
serialization was re-proven at code level AND against the
wire order. The gcc gate claim was re-run as a real `-Os
-Wall -Wextra` compile. The merge window
`44f642181^1..44f642181` was enumerated file-by-file for
production bytes, and every one of the twenty-two healed
sibling pin files' diffs was read line by line (three real
heal defects found -- F-4, F-8). The FEATURED union ELF
was rebuilt with the release rustflags and its PT_LOAD
page-spans re-measured (136 = 111+14+11, demand 153). The
carrier was negative-scanned for fail marks, vec=0xd/0xe
records, and panic/oops/BUG substrings.

## Verdict: REVISE -- 0 critical / 0 major / 4 minor / 4 notes

The substantive claim is TRUE and pinned: the first SysV
semaphore IPC end-to-end ran inside the real buildroot
guest -- `semget(IPC_PRIVATE,4,IPC_CREAT|0600)` minting
id=0, `SETALL` {2,1,1,0} -> `GETALL` verbatim read-back,
`IPC_STAT` decoding `sem_nsems=4` + nonzero `sem_ctime` at
the REAL offsets (+80/+64 of the 104-byte record), a
single-op `{s3 -1|IPC_NOWAIT}` answering -EAGAIN, a
three-op batch rolling back atomically (GETALL still
{2,1,1,0}), a two-op batch landing atomically ({1,3,1,0}),
then two forked children serialized over one go/ack pipe
pair: child A arming into wait-for-zero (GETZCNT=1
in-kernel proof) woken by the parent's `semop {s1 -3}`,
riding SEM_UNDO out (GETVAL reads 1 after the exit(9)
reap), child B arming into the blocked decrement
(GETNCNT=1) torn out by `IPC_RMID` with verbatim -EIDRM
(rc=-43), and the post-removal `IPC_STAT` returning
-EINVAL (rc=-22). The census machinery honestly recounts
all twenty-four raw marks at both uart scan sites. None of
the eight findings touches the evidence's truth; they are
doc/sidecar prose defects, two persona emit-ordering
defects, and three merge-heal defects on sibling pins.

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All twenty-four marks re-extracted at their own line
numbers and confirmed verbatim against the emitter
literals in `w25-sysvsem-init.c`:

```
:46630 w25se init pid=1 ppid=0
:47649 w25se get id=0
:48669 w25se sal rc=0
:50394 w25se ga0 rc=0 v0=2 v1=1 v2=1 v3=0 ok=1
:51859 w25se stat rc=0 ns=4 ct=1 ok=1
:52954 w25se ega rc=-11
:54724 w25se mno rc=-11 v0=2 v1=1 v2=1 v3=0 ok=1
:56480 w25se mop rc=0 v0=1 v1=3 v2=1 v3=0 ok=1
:57828 w25se frk rc=46 child=46
:58827 w25sx zrm rc=1
:59977 w25se zcn n=1 ok=1
:60997 w25sx zw0 rc=0
:62017 w25sx udo rc=0
:63038 w25se zwk rc=0
:64547 w25se rp rc=46 st=00000900 xst=9
:65685 w25se und v=1 ok=1
:67031 w25se fr2 rc=47 child=47
:68060 w25sx brm rc=1
:69210 w25se ncn n=1 ok=1
:70274 w25sx drm rc=-43
:71293 w25se rm2 rc=0
:72856 w25se rp2 rc=47 st=00000800 xst=8
:74060 w25se rmv rc=-22 ok=1
:78008 w25se all get=1 sal=1 ga0=1 stat=1 ega=1 mno=1 mop=1
       frk=1 zcn=1 zwk=1 rp=1 und=1 fr2=1 ncn=1 rm2=1 rp2=1
       rmv=1 ok=1
:122610 [vmm_smoke] w25se done: ini=1 get=1 ... all=1
        zrm=1 zw0=1 udo=1 brm=1 drm=1 (24 fields, all 1)
:122617 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
```

Wire order strictly ascending =
init<get<sal<ga0<stat<ega<mno<mop<frk<zrm<zcn<zw0<udo<zwk
<rp<und<fr2<brm<ncn<drm<rm2<rp2<rmv<all<census -- the
claimed causal chain. Every counted stage needle occurs
exactly once in the carrier. SOUND.

### Claim 2: the semaphore chain is a real syscall path, not stubs

The committed persona is a `-nostdlib` static `/init` over
raw syscalls (`w25_sc3`/`w25_sc4` wrappers): syscall
numbers re-checked against the x86_64 table (semget=64,
semop=65, semctl=66 -- correct); IPC constants re-checked
against uapi (IPC_PRIVATE=0, IPC_CREAT=01000,
IPC_NOWAIT=04000, SEM_UNDO=010000, IPC_RMID=0, IPC_STAT=2,
GETVAL=12, GETALL=13, GETNCNT=14, GETZCNT=15, SETVAL=16,
SETALL=17 -- all correct, including the non-obvious
GETNCNT=14/GETZCNT=15 order). The `w25_semid_ds` mirror in
`w25-sysvsem-uart.h` is the real 104-byte `semid64_ds`
layout (ipc64_perm@0..47, sem_otime@48, __unused1@56,
sem_ctime@64, __unused2@72, sem_nsems@80, pads@88/@96) --
the code is CORRECT here; only the doc's description of it
is wrong (F-3). SOUND.

### Claim 3: the choreography marks decode the real semantics

- `ga0` = SETALL {2,1,1,0} read back verbatim -- all four
  fields match.
- `stat` = IPC_STAT decoded sem_nsems==4 and sem_ctime!=0
  (the SETALL stamped it).
- `ega` = `{s3 -1|IPC_NOWAIT}` on s3==0 -> -EAGAIN (-11).
- `mno` = the three-op batch `{s0 -1, s1 +2, s2 0|NOWAIT}`
  -- s2's wait-for-zero while s2==1 refuses -EAGAIN and the
  whole batch rolls back (GETALL still {2,1,1,0}). The
  MECHANISM is real; the doc/sidecar describe the wrong
  batch (F-1).
- `mop` = `{s0 -1, s1 +2}` applied atomically -> {1,3,1,0}.
- `zcn` = parent's GETZCNT(s1) saw 1 -- the in-kernel
  proof child A was blocked in wait-for-zero.
- `zwk` = the parent's `semop {s1 -3}` returned 0 after
  arming the wake.
- `zw0` = the child's wait-for-zero returned 0 the instant
  s1 reached 0.
- `rp` = wait4 reaped pid 46 (== frk's child=46) with
  st=00000900 -> WIFEXITED code 9.
- `und` = GETVAL(s2) reads 1 after the exit -- the -1
  SEM_UNDO op was replayed (1->0->1).
- `ncn` = GETNCNT(s3) saw 1 -- child B blocked in the
  decrement.
- `drm` = the blocked decrement torn out by IPC_RMID with
  verbatim -EIDRM (-43).
- `rp2` = wait4 reaped pid 47, st=00000800 -> code 8.
- `rmv` = post-removal IPC_STAT verbatim -EINVAL (-22).

SOUND -- every semantic claim verified against the marks.

### Claim 4: the census recounts evidence

The 24 counters (`w25se_*` + `w25sx_*`) are armed at BOTH
uart scan sites (THR-line arm ~:15632-15709 and tail-flush
mirror ~:20059-20136, identical needles). The four counted
abort-capable stages exclude their `get fail`/`sal fail`/
`frk fail`/`fr2 fail` lines via explicit `!contains`
guards at both sites. `w25se done:` prints all 24 fields
after the `all` mark and every field equals its raw mark
count (all 1). The doc's attribution of the exclusion to
"the trailing space" is wrong (F-5), and the `pipe fail`
mark exists but rides an uncounted stem. SOUND on
mechanics; the prose misattributes the mechanism.

### Claim 5: the emit-then-check ordering

`w25se get id=` (:250) emits BEFORE `if (!get_ok)` (:253)
and `w25se sal rc=` (:271) emits BEFORE `if (!sal_ok)`
(:274) -- on the advertised ENOSYS bound the wire would
carry both the success mark and the fail mark, and the
census would still count get=1/sal=1. `frk`/`fr2` are
honest (fail-mark inside `if (c < 0)` before the success
emit); `pipe` emits fail-mark only (no counted stage
emit). This is the F-W25SS-REV-1 class, re-found
independently (F-2).

### Claim 6: the go/ack serialization

`w25_pipe(go)`/`w25_pipe(ack)` at :363; child A reads the
go pipe (:168) before its first emit (zrm); the parent's
GETZCNT poll (`++tries > 400`, 5ms nanosleep) runs while
the child is blocked; on the wire the parent's zcn/zwk
marks flank the child's zrm..udo block with no parent
interleave inside it; child B's brm lands before the
parent's ncn (the parent polls GETNCNT between brm and
drm). SOUND at code AND wire level.

### Claim 7: zero production bytes in the merge

`44f642181^1..44f642181` touches 35 files: the 13
sanctioned lane surfaces (doc, carrier log + cmd, sidecar,
pin file, lib.rs, TRACK-U, .gitignore, loader.rs
band-literal, vmm_smoke census, persona .c/.h, pack.sh)
plus 22 sibling pin-file re-aims (the integrator's
stage_span heal class). Zero kernel/src, shared/, or
non-sanctioned init/tools/vmm_smoke bytes. SOUND on scope
-- but the heal authored three real defects into the
sibling surfaces (F-4, F-8).

### Claim 8: the FEATURED stage_span demand re-derives

FEATURED union ELF rebuilt on this tree with the release
rustflags: PT_LOAD page-spans 0x6f000->111 + 0xd698->14 +
0xa958->11 = 136 pages; demand = 136 + 16 stack + 1 DDENV
= 153; limit = 3888+153 = 4041 (the merge's `4039 -> 4041`
claim is honest: base a46d8c513 carried 4039). The loader's
arm cell `5_260` matches `wc -l init/src/loader.rs` on this
tree. SOUND.

### Claim 9: sidecar invocation + record consistency

The sidecar records runner `tools/run-w3-linux-guest-r2.sh`,
iter1_terminal_marker=observed, marker_misses=0,
exit_status=0, the carrier sha256, and the carrier's own
line cites (46630/54724/78008/122610 all verified). The
w24/w25fp foreign-feed cites (:9516 `w24 m fed gen=0
@exits=1`, :107496 `w25fp fed gen=0 @exits=18173`, :122596
stq=250, :122597 stq=114) verified verbatim. SOUND, except
the warnings count (F-7).

### Claim 10: hush marks + negative space

`w25ez echo-off rc=0` at :44361 carries the `ver1idian`
byte-mangle (honestly quoted in the doc's own evidence
block at :157); `w25ez mounts=0` at :45350 proves both
mounts succeeded. The `w25ez printk-mute` mark is ABSENT
from the carrier entirely (F-6). Zero persona fail marks,
zero vec=0xd, no panic/Oops/BUG:, teardown last. SOUND
except the mute claim.

## Findings

### F-W25SE-REV-1 (m) -- the doc + sidecar describe an mno batch that cannot refuse

`docs/tracku/W25_SYSV_SEM.md` :68-70 and the sidecar :75-77
describe the mno batch as `{s0 -1, s3 0\|NOWAIT, s1 -1}`
"whose middle op refuses". The committed persona
(init.c :322-331) runs `{s0 -1, s1 +2, s2 0|NOWAIT}`: the
refusal is the LAST op, s2's wait-for-zero while s2==1.
Worse, the described batch could not refuse at all: s3==0
makes a zero-wait on it succeed instantly, so the documented
choreography cannot produce the -EAGAIN the carrier shows
(:54724 `mno rc=-11`). The evidence is real; the description
is self-inconsistent. FIXED state pinned: both surfaces
name the real batch and the last-op refusal.

Pin: `defect_m_w25se_rev1_mno_batch_misdescribed`.

### F-W25SE-REV-2 (m) -- `get`/`sal` stage marks emit before the abort check; an aborted leg still counts

`w25se get id=` (init.c :250-252) emits unconditionally
before `if (!get_ok)` (:253); `w25se sal rc=` (:271-273)
before `if (!sal_ok)` (:274). On the advertised ENOSYS
bound the wire carries BOTH `w25se get id=-38` AND
`w25se get fail rc=-38` -- the census excludes the fail
line but still counts the premature success mark. The
doc's "one mark per stage, abort marks `<stage> fail`"
model (:45-50) is falsified for get/sal. Same class as
F-W25SS-REV-1 on the sysv-shm lane. frk/fr2/pipe are
honest. FIXED state pinned.

Pin: `defect_m_w25se_rev2_get_sal_emit_before_check`.

### F-W25SE-REV-3 (m) -- the doc's semid64_ds layout is wrong twice and self-contradictory

The doc (:41-43) claims the `w25_semid_ds` mirror is "the
kernel's 88-byte semid64_ds layout (48-byte ipc64_perm,
otime at +48, ctime at +56, nsems u64 at +64)". The real
x86_64 record is 104 bytes: sem_otime at +48, pad at +56,
sem_ctime at +64, pad at +72, sem_nsems at +80. The lane's
own `w25-sysvsem-uart.h` gets it right (the field decls
carry @48/@64/@80 comments) and the doc's OWN census
paragraph (:141) says nsems is "decoded at +80" --
contradicting its own +64 claim three paragraphs later.
TRACK-U repeats "the 88-byte-wide `semid64_ds` buffer
carries nsems at +80" (size wrong, offset right). A reader
coding the described layout decodes ctime where the pad
sits and nsems where ctime sits. FIXED state pinned.

Pin: `defect_m_w25se_rev3_semid_ds_layout`.

### F-W25SE-REV-4 (m) -- the stage_span heal wrote live-literal substitutions onto three stale-side surfaces

The merge's mechanical re-aim (4039->4041, 151->153,
3888..4039->3888..4041) was applied indiscriminately:

- `r_w25_eventfd.rs::stage_span_reaimed` :558 -- the
  lane-verbatim needle `"134 PT_LOAD 109+14+11 demand
  151"` became `"134 PT_LOAD 109+14+11 demand 153"`, a
  pairing that exists nowhere (134 PT_LOAD pairs demand
  151; demand 153 pairs 136 PT_LOAD). The pin is
  unsatisfiable at tip -- a NEW red authored by this
  merge (it was green at 44f642181^1). Its /// comments
  (:39-41, :545-546) pair demand 153 with band
  3888..4040/limit 4039->4040 -- impossible.
- `r_corr_w25_posix_mq.rs::corr_rev2_stale_needle_not_live`
  :263-266 -- the tail assert `loader.matches("limit:
  4041").count() == 0` ("a stale 4038 limit row survives")
  now counts the LIVE literal -- unsatisfiable by
  construction. (Already live-red at 4039 pre-merge; this
  heal re-committed it at 4041.)
- `r_audit_merge32.rs::defect_m_am32_1` :660-668 --
  `matches("limit: 4041") == 1` AND `!contains("limit:
  4041")` -- the F-W25MQ-REV-2 contradiction re-authored
  at the new live literal. The corr pin written to catch
  exactly this class (`corr_rev2`'s "stale-side needle
  names the live literal" assert) now trips on it again.

FIXED state pinned: each needle names its superseded
literal again (the eventfd 151 measure; the stale-side
4039).

Pin: `defect_m_w25se_rev4_heal_stale_side_live`.

### F-W25SE-REV-5 (n) -- the census mechanism is misattributed and self-contradictory

Doc :139-141 claims "every `contains` needle carries a
trailing space so `<stage> fail` abort lines can never
inflate the count". Mechanically false: `w25se get fail`
CONTAINS `w25se get ` verbatim (the space is inside the
fail line too). The actual exclusion is the
`!contains("<stage> fail")` arm guards -- which the very
next clause names. The paragraph then says "the four
abort-capable stages ... matching the four real fail marks
that ride those stage prefixes" against the doc's own
:49-50 enumeration "the five abort-capable stages
(get/sal/pipe/frk/fr2)". Five real fail marks exist; `w25se
pipe fail` simply rides an uncounted stem (no `w25se pipe `
needle exists in the leg). FIXED state pinned.

Pin: `defect_n_w25se_rev5_census_mechanism`.

### F-W25SE-REV-6 (n) -- "printk is muted" is asserted but unevidenced

Doc :117 asserts "printk is muted and ttyS0 echo switched
off" as fact. The `w25ez printk-mute rc=` mark is emitted
only inside `if (fd >= 0)` on /proc/sys/kernel/printk
(init.c :90-96) and NEVER appears in the carrier -- while
`w25ez mounts=0` (:45350) proves /proc mounted and
`w25ez echo-off` (:44361) landed after the mute mark's
expected position. Either the open failed (printk was NOT
muted) or the emit was dropped (unproven). The doc's own
evidence block quotes the echo-off + mounts marks while
the mute claim sits unevidenced between them. FIXED state
pinned: the claim is qualified to what the wire shows.

Pin: `defect_n_w25se_rev6_printk_mute_unproven`.

### F-W25SE-REV-7 (n) -- the sidecar's warning set names a helper this persona uses

Sidecar :151-153 records "three -Wunused-function warnings
(w25_nanosleep, w25_execve, w25_dup2 -- all in the
byte-identical shared w25-proc-uart.h) ... print for every
persona". This persona calls `w25_nanosleep` twice in its
400x5ms GETZCNT polls, so the real `-Os -Wall -Wextra`
compile emits exactly TWO warnings (w25_execve :191,
w25_dup2 :162 -- re-run this lane). The claim carried a
sibling lane's warning set verbatim. FIXED state pinned.

Pin: `defect_n_w25se_rev7_warnings_count`.

### F-W25SE-REV-8 (n) -- the same heal drifted defect-detection needles and comments

- `r_corr_w25_posix_mq.rs::corr_rev7_heal_comments_pair_
  honestly` :417-419 -- the guards against the F-W25MQ-REV-7
  defect pairings were re-aimed to `demand 153` pairings
  (`` `limit: 4037`, demand 153`` and `demand 153 = 131
  PT_LOAD`) -- pairings that never were the defect (the
  true ones were 151). The guards are now vacuous. The
  file's own /// comment (:61-63) re-quotes the defect as
  "demand 153 = 131 PT_LOAD", falsifying the verbatim
  record of what was wrong.
- `r_rev_w25_splice.rs` /// :39-40 + :645-646,
  `r_rev_w25_signalfd.rs` /// :524-525, `r_w25_eventfd.rs`
  /// :39-41 + :545-546 -- comments pair demand 153 with
  bands 3888..4039 / 3888..4040 -- impossible pairings
  (153 pairs band 3888..4041).

FIXED state pinned: the needles test the 151 pairings and
the comments pair honest arithmetic.

Pin: `defect_n_w25se_rev8_heal_guard_comment_drift`.

## Checked and waived

- "sampled before the child woke" (GETZCNT poll) -- UP
  guest; the child cannot run before the parent blocks on
  the ack read. The zcn n=1 mark proves the poll saw the
  armed waiter. Waived.
- Census "in mark order" -- the done line prints parent
  marks in wire order then child marks in theirs; the
  grouping is the established census-print shape. Waived.
- "`w25se done` prints all twenty-four fields" -- counts
  24 `=` separators, all == 1, matching the raw marks.
  Verified SOUND (the persona's own `all` mark carries 17
  fields + ok, a different aggregate -- both correct).
- `frk_ok`/`fr2_ok` hardcoded 1 on the success path --
  `c < 0` parks before it; honest given the park.
- The `stat` mark's ct=1 is a flag (`sem_ctime != 0`), not
  the timestamp -- the doc says "nonzero" correctly.
- The `ver1idian` mangle at :44361 is quoted verbatim in
  the doc's evidence block -- honest.
- TRACK-U's "a three-op batch whose zero-wait op rides
  IPC_NOWAIT fails -EAGAIN and rolls the WHOLE batch back"
  -- mechanism correct (does not enumerate ops).
- `w25sx` child marks before `zcn`/`ncn` parent polls --
  the go/ack ordering is proven at code and wire level.
- The loader arm cell 5_260 == live `wc -l` at tip; the
  "+0 lines" fold-in claim verified (provenance chain
  extended inside the same line).

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs` carries
eight defect pins asserting the FIXED states, expected-red
until a corr lane heals:

- `defect_m_w25se_rev1_mno_batch_misdescribed` (F-1)
- `defect_m_w25se_rev2_get_sal_emit_before_check` (F-2)
- `defect_m_w25se_rev3_semid_ds_layout` (F-3)
- `defect_m_w25se_rev4_heal_stale_side_live` (F-4)
- `defect_n_w25se_rev5_census_mechanism` (F-5)
- `defect_n_w25se_rev6_printk_mute_unproven` (F-6)
- `defect_n_w25se_rev7_warnings_count` (F-7)
- `defect_n_w25se_rev8_heal_guard_comment_drift` (F-8)

## Residuals

- Carried-red pins unchanged by this review:
  `r_rev_w25_posix_mq::defect_m_w25mq_rev2`'s audit re-anchor
  (asserts `matches("limit: 4038")` presence -- absent since
  the splice heal) and `corr_rev2`'s semantic assert both
  were already red before this merge; the merge re-authored
  rather than created them (counted in F-4 as re-committed).
- The `w25sx`/`w25se` split is honest: five child marks
  ride the `w25sx` stem, mirroring the w25sc/w25ss
  convention.
- No carrier re-run was needed: the committed carrier is
  byte-identical to the sidecar's recorded sha256.

## Corrective addendum (corr-w25-sysv-sem)

All eight findings are addressed on `corr/w25-sysv-sem`
(branched off the `wave1/integration` tip fused to the
rev-w25-sysv-sem head `62a270504` -- this review's own
merge). Finding text above is unchanged; the rows name
where each correction landed. Seven are claim-text
corrections on the lane doc `docs/tracku/W25_SYSV_SEM.md`,
the impl sidecar
`kernel/logs/solo-integration/w25-sysv-sem.cmd.txt`, the
`| w25-sysv-sem |` TRACK-U impl row, and the four
F-4/F-8 stale-side sibling surfaces
(`r_w25_eventfd.rs`, `r_corr_w25_posix_mq.rs`,
`r_audit_merge32.rs`, `r_rev_w25_splice.rs`,
`r_rev_w25_signalfd.rs`); F-2 carries the lane's only code
bytes (the emit reorder in
`tools/linux-guest/src/w25-sysvsem-init.c` -- happy-path
wire marks byte-identical, so no corrective carrier re-run
is owed and the committed carrier stays the runtime
evidence under the frozen pins).

| id | status | closure |
| --- | --- | --- |
| F-W25SE-REV-1 | CLOSED | The lane doc and impl sidecar now describe the real mno batch `{s0 -1, s1 +2, s2 0\|NOWAIT}` -- the s2 zero-op riding IPC_NOWAIT is the LAST op and is the refusal the whole batch rolls back on (the described `{s0 -1, s3 0\|NOWAIT, s1 -1}` batch cannot refuse at all: s3==0 makes its zero-wait succeed). Re-derived in `corr_rev1_mno_batch_recorded`. |
| F-W25SE-REV-2 | CLOSED | Real fix: `w25se get id=` and `w25se sal rc=` now emit AFTER their abort branches in `w25-sysvsem-init.c` -- the frk/fr2 shape (fail mark inside the failure branch, counted stage mark after it), so an ENOSYS abort carries only `<stage> fail` and no longer posts census=1. The census arms and their four fail-line exclusions are unchanged. The green pin `stage_emit_ordering_rederived` (which pins the defect's ordering itself as a re-anchor) goes honestly red -- discharged by the real fix, classified in the corr doc + sidecar, never edited. Re-derived in `corr_rev2_emits_behind_abort_checks`. |
| F-W25SE-REV-3 | CLOSED | The lane doc names the real 104-byte `semid64_ds` layout (48-byte ipc64_perm, otime +48, ctime +64, nsems u64 +80) and the `| w25-sysv-sem |` TRACK-U row says 104-byte-wide; the 88-byte/+56/+64 literals are gone from all three surfaces. Re-derived in `corr_rev3_semid_ds_recorded_104`. |
| F-W25SE-REV-4 | CLOSED | The stale-side surfaces name superseded literals again: `r_w25_eventfd`'s needle is restored to the verbatim lane-tip measure "134 PT_LOAD 109+14+11 demand 151" (the impossible 153 needle stays quoted in a `Re-aim (corr-w25-sysv-sem)` label); `corr_rev2`'s tail counts the superseded literal 4039 with the live-literal census shape quoted in the label; `r_audit_merge32`'s stale-side names the superseded literal 4039 with the integrator's own 4042 heal folded into the comment chain. The contradictory shape `!contains(<live>)` is deliberately NOT re-authored anywhere -- the live-literal negation is the unsatisfiable-pairing class the lane's own guards forbid. The am32-side step was already re-aimed by the integrator's post-review heal -- the healed-by-integrator class. Re-derived in `corr_rev4_stale_sides_name_superseded`. |
| F-W25SE-REV-5 | CLOSED | The doc's census paragraph attributes the fail-line exclusion to the real mechanism (the `!contains("<stage> fail")` guards -- `w25se get fail` contains `w25se get `, so the trailing space alone cannot exclude it) and reconciles the count: five real fail marks exist across the abort-capable stages (get/sal/pipe/frk/fr2), of which `w25se pipe fail` rides the uncounted `w25se pipe ` stem, so the four counted-stage guards cover exactly the four counted stages. Re-derived in `corr_rev5_mechanism_attributed`. |
| F-W25SE-REV-6 | CLOSED | The lane doc re-scopes the printk-mute claim to what the wire shows: the mute is attempted (the emit sits inside `if (fd >= 0)` on /proc/sys/kernel/printk) but unevidenced -- `w25ez mounts=0` and `w25ez echo-off` landed while `w25ez printk-mute` never appears in the carrier. Re-derived in `corr_rev6_mute_scoped_unevidenced`. |
| F-W25SE-REV-7 | CLOSED | The impl sidecar's gcc gate record names this build's real warning set: exactly two -Wunused-function warnings (w25_execve + w25_dup2, both in the byte-identical shared w25-proc-uart.h) on the pack script's real -Os compile -- w25_nanosleep is exempt on this persona because init.c calls it twice; the warning set was re-verified on a live -Os build. Re-derived in `corr_rev7_warning_set_recorded`. |
| F-W25SE-REV-8 | CLOSED | The defect-detection guards test the true pairings again: `corr_rev7`'s negations name the real F-W25MQ-REV-7 literals (`limit: 4037`, demand 151 / demand 151 = 131 PT_LOAD) with the drifted 153 pairings quoted verbatim in a `Re-aim (corr-w25-sysv-sem)` label, and the /// comments in `r_rev_w25_splice` (union measure demand 151, band 3888..4039, with the later sysv-sem union's live pairing demand 153, band 3888..4041 named), `r_rev_w25_signalfd` (151@4039 HELD), and `r_w25_eventfd` (152@4040) pair honest arithmetic. Re-derived in `corr_rev8_pairings_honest`. |

Defect pins: `defect_m_w25se_rev1_mno_batch_misdescribed`,
`defect_m_w25se_rev2_get_sal_emit_before_check`,
`defect_m_w25se_rev3_semid_ds_layout`,
`defect_m_w25se_rev4_heal_stale_side_live`,
`defect_n_w25se_rev5_census_mechanism`,
`defect_n_w25se_rev6_printk_mute_unproven`,
`defect_n_w25se_rev7_warnings_count`, and
`defect_n_w25se_rev8_heal_guard_comment_drift` assert the
corrected states. On this branch every finding's FIXED
condition holds; two pins
(`defect_m_w25se_rev2_get_sal_emit_before_check`,
`defect_n_w25se_rev5_census_mechanism`) flip green by real
fix. The remaining six carry re-anchor asserts that name
the buggy literals' presence (F-1/F-3/F-6/F-7) or, on
F-4/F-8, a comment pairing the heal already rewrote --
unsatisfiable-by-construction against their own FIXED
asserts, so they land red on the re-anchor ("defect
literal drifted" / "healed before corr"), the closure
signature, with F-4's am32 sub-part additionally
healed-by-integrator before this lane branched. All
closures land with zero edits to this file's findings and
zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_sysv_sem.rs`.
