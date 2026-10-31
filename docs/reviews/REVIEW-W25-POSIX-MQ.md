# REVIEW: w25-posix-mq (hostile independent review)

Lane reviewed: `feat/w25-posix-mq`, merged onto
`wave1/integration` at merge `1c243ad57` (parents
`5f806601d` / `ac9f74145`; the lane tip is 2 commits on the
recorded merge-base `2b1cbd538`). This review lane cut from
`origin/wave1/integration` tip `1c243ad57` -- the posix-mq
merge itself -- so every anchor below is verified against
the tree a PR merges into today.

Carrier:
`kernel/logs/w25-posix-mq/carrier-release.host-smp1-m768.log`
(sha256
`359e9880790b70c0f1144c971e9cfbd3861d125919979c5969f9a6c56e4474d4`,
109,488 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/solo-integration/w25-posix-mq.cmd.txt`.

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the twelve `w25mq` wire marks plus
the `all` aggregate was re-extracted at its own line number
and traced to its emitter literal in the committed
`w25-mq-init.c`. The persona's syscall numbers (mq_open/
mq_unlink/mq_timedsend/mq_timedreceive/mq_notify/
mq_getsetattr = 240/241/242/243/244/245, clock_gettime 228,
rt_sigaction 13, rt_sigreturn 15) and the `w25_mq_attr`
8-long / `w25_sigevent` 64-byte mirrors were re-checked
against the x86_64 syscall table and the kernel's own
mqueue sigevent offsets rather than trusted. The
emit-then-check ordering of the only abort-capable stage
(`opn`) was read line by line, not inferred from the census
arms. The twelve census arms were audited at both uart scan
sites with the `opn fail` exclusion. The persona was rebuilt
byte-for-byte from the committed sources and matched the
sidecar's recorded artifact hashes (init
`0b0071cf4fcb61f441a592da576ce3c5abb8124c5123e7923e4ba3eee822910c`,
initramfs
`d78469df8e34e05696a0d7676340e7779dfb42fc7f6ef158c35d8306f1a14f6d`).
The gcc -Os -Wall -Wextra compile was re-run and matched the
recorded warning class exactly. `cargo check --tests` was
re-run to validate the sidecar's PASS record. The merge
window `1c243ad57^1..1c243ad57` was enumerated file-by-file
for production bytes, and every heal-touched pin file was
audited line by line for drift introduced inside this
window. The carrier was negative-scanned for fail marks,
vec=0xd/0xe records, and panic/oops/BUG substrings.

## Verdict: REVISE -- 0 critical / 0 major / 2 minor / 5 notes

The substantive claim is TRUE and pinned: the first POSIX
message-queue end-to-end ran inside the real buildroot
guest -- `mq_open("w25mq", O_RDWR|O_CREAT|O_EXCL|O_NONBLOCK,
{maxmsg=4,msgsize=64})` minting the queue as mqd1=3 with a
second non-create `mq_open` binding mqd2=4 as the blocking
description, `mq_getsetattr` reading back fl=2048/mx=4/
ms=64/cur=0, the empty-receive -EAGAIN, three sends at
prios 5/30/0 then the fill to 4/4 and the full-queue
-EAGAIN, the drain reading PRIORITY order 30,7,5,0, the
one-shot `mq_notify` (SIGEV_SIGNAL/SIGUSR1/SA_SIGINFO,
si_code SI_MESGQ=-3) firing once, staying consumed, and
re-arming once (f1/f2/f3 = 1/1/2), the blocking
mq_timedreceive returning -ETIMEDOUT after a measured
~399ms window, fork() with the pre-fork message received on
the child's inherited mqd1 and the "K7"@9 reply sent on
inherited mqd2 (reaped exit 7), and mq_unlink retiring the
name under live descriptors (-ENOENT on re-open). The
census machinery honestly recounts all twelve raw marks at
both uart scan sites. Two mechanism-level defects (one in
the lane's emit ordering, one in the merge's own heal) and
five record imprecisions are filed as `defect_*` pins
asserting the FIXED state (expected-red until a corr lane).

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All thirteen persona marks re-extracted from the committed
carrier, each exactly once, each at its own line, in wire
order; the three uncounted hush marks ride the same wire
ahead of the chain:

```
:43187  [guest] ?veridian-ldd guest:e w25qcz prhintk-omute  rc=1w
        (hush mark, uncounted, garbled -- see F-4)
:44359  [guest] ver1idian-ldd guest: w25qz echo-off rc=0
:45348  [guest] veridian-ldd guest: w25qz mounts=0
:46628  w25mq init pid=1 ppid=0
:48049  w25mq opn a=3 b=4 mx=4 ms=64
:49915  w25mq att rc=0 fl=2048 mx=4 ms=64 cur=0 ok=1
:51151  w25mq ega rc=-11 ok=1
:52594  w25mq snd r0=0 r1=0 r2=0 ok=1
:53940  w25mq ful s4=0 s5=-11 ok=1
:55577  w25mq rcv p0=30 p1=7 p2=5 p3=0 ok=1
:57530  w25mq nfy rc=0 sg=10 cd=-3 f1=1 f2=1 f3=2 ok=1
:59105  w25mq tmo rc=-110 ms=399 ok=1
:60843  w25mq inh frk=46 xst=7 rp=9 cp=K7 ok=1
:62145  w25mq unl u=0 nx=-2 ok=1
:64890  w25mq all opn=1 att=1 ega=1 snd=1 ful=1 rcv=1 nfy=1
        tmo=1 inh=1 unl=1 ok=1
:109480 [vmm_smoke] w25mq done: ini=1 opn=1 att=1 ega=1
        snd=1 ful=1 rcv=1 nfy=1 tmo=1 inh=1 unl=1 all=1
:109488 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
        (last line of the 109,488-line carrier)
```

Every mark greps back to its literal emitter in
`w25-mq-init.c` (init :216, opn :238-243, att :254-267,
ega :272, snd :284, ful :299, rcv :322, nfy :374-390,
tmo :404-410, inh :444-454, unl :460-466, all :475-497). No mark is a constructed host
string. The census print rides strictly after the `w25in
done` block in both source (:20810 < :20888) and carrier
(:109479 < :109480).

### Claim 2: the mq chain is a real syscall path, not stubs

- `w25-mq-uart.h` binds `W25_SYS_mq_open 240`,
  `W25_SYS_mq_unlink 241`, `W25_SYS_mq_timedsend 242`,
  `W25_SYS_mq_timedreceive 243`, `W25_SYS_mq_notify 244`,
  `W25_SYS_mq_getsetattr 245`, `W25_SYS_clock_gettime 228`,
  `W25_SYS_rt_sigaction 13`, `W25_SYS_rt_sigreturn 15` --
  the exact x86_64 syscall table entries (verified against
  the table, not trusted). Constants `O_CREAT 00000100` /
  `O_EXCL 00000200`, errno `EAGAIN 11` / `ENOENT 2` /
  `ETIMEDOUT 110`, `CLOCK_REALTIME 0` / `CLOCK_MONOTONIC 1`,
  `SIGEV_SIGNAL 0` / `SIGUSR1 10` / `SI_MESGQ (-3)` /
  `SA_SIGINFO 0x00000004` / `SA_RESTORER 0x04000000` all
  match the linux uapi.
- `struct w25_mq_attr` is the kernel's 8-long mq_attr
  (flags/maxmsg/msgsize/curmsgs/reserved[4]); `struct
  w25_sigevent` is the 64-byte window read at the kernel's
  own 32-byte offsets (sival@0, signo@8, notify@12, _tid@16)
  -- the persona's `sival 0x5157` lands exactly where
  kernel sigev copies it.
- The semantics cannot be stubbed: `fl=2048` is the
  kernel's per-description O_NONBLOCK read back, not a call
  literal; `cd=-3` is SI_MESGQ minted by the kernel's
  mq_notify delivery, not userspace; `f2=1` proves the
  registration was consumed; `ms=399` is a measured
  CLOCK_MONOTONIC window against a CLOCK_REALTIME deadline;
  `xst=7` is the reaped wait4 status decode; `nx=-2` is the
  kernel's -ENOENT after the name retired. A stub door
  cannot mint any of these.
- Name form verified hostile: the queue key is the bare
  `w25mq` string. init.c's header documents why (the
  kernel's lookup_noperm_common returns -EACCES for any '/'
  name) and the lane's first-run record is `/w25mq` ->
  `opn a=-13`. The TRACK-U impl row nevertheless records
  "mints `/w25mq`" -- F-3.

### Claim 3: the census recounts evidence; a suppressed leg cannot pass -- with one falsified honesty claim

The leg's twelve counters (`w25mq_{ini,opn,att,ega,snd,ful,
rcv,nfy,tmo,inh,unl,all}` decl'd at :12307-12318) ride both
uart scan sites (the THR-line arm :15336-15373 and the
tail-flush mirror :19526-19563) and print once at :20888 in
the recorded field order. Carrier census :109480 reports all
twelve = 1 -- matching exactly one mark each. The `opn`
arm's `!contains("opn fail")` exclusion exists adjacent to
the `w25mq opn ` needle at both sites. `w25mq`/`w25qz`
collide with no other census stem.

But the emit ordering is dishonest in the same shape as
F-W25SS-REV-1: the counted `w25mq opn a=` mark emits at
init.c :238-243 -- BEFORE `if (!ok_opn)` at :244 emits
`w25mq opn fail` + park. On an aborted open the wire
carries both lines and the census counts opn=1 anyway. The
doc's "`opn` is the only abort-capable stage and carries
the `opn fail` exclusion so an abort mark can never count
as its stage" is true only of the fail line; the stage mark
counts on abort. The lane's own first-run anecdote
(`/w25mq` -> `opn a=-13`) is precisely a counted abort
mark. -- F-1.

### Claim 4: merge scope -- zero production bytes, heal edits enumerated

`git diff --name-only 1c243ad57^1 1c243ad57` returns exactly
27 files: the 13 declared lane surfaces (`.gitignore`,
TRACK-U, `docs/tracku/W25_POSIX_MQ.md`, `init/src/loader.rs`
band literal, the impl sidecar + carrier pair, `lib.rs`,
`r_w25_posix_mq.rs`, the pack script, `w25-mq-init.c` /
`w25-mq-uart.h`, `vmm_smoke/src/linux_leg.rs`) plus 14 pin
files touched by the integrator's stage_span heal
(`r_audit_merge32`, `r_corr_w25_fd_notify`,
`r_corr_w25_fifo_pipe`, `r_rev_w25_epoll`,
`r_rev_w25_fd_notify`, `r_rev_w25_fifo_pipe`,
`r_rev_w25_sysv_shm`, `r_w25_epoll`, `r_w25_fcntl_lock`,
`r_w25_fd_notify`, `r_w25_fifo_pipe`, `r_w25_inotify`,
`r_w25_pthread`, `r_w25_sysv_shm`). Zero kernel/src/shared/
libveridian bytes.

Reading the heal bytes line by line, not just the file list,
surfaces two in-window defects:

- `r_audit_merge32.rs::defect_m_am32_1_loader_marker_orphan`
  now asserts `loader.matches("limit: 4038").count() == 1`
  AND `!loader.contains("limit: 4038")` -- unsatisfiable by
  construction. The stale-side needle was authored `4035 ->
  4037` at the sysv-shm merge (bee942bca) -- already equal
  to the then-live literal -- and this merge's heal re-aimed
  it `4037 -> 4038`, again to live. Per the pin's own comment
  chain ("stale-side needle advances to the last merged
  literal") the correct value at this cut is 4037; the lane
  side (ac9f74145) carried the correct stale shape
  `!contains("limit: 4035")`. The discharged pin is now red
  forever, for a reason unrelated to the class it pins. -- F-2.
- The same mechanical demand bump wrote inconsistent union
  records: `r_rev_w25_sysv_shm.rs` :32 now reads "union
  `limit: 4037`, demand 150, band 3888..4037" (the 4037
  union was demand 149) and `r_audit_merge32.rs` :651
  records the w25-inotify union as "demand 150 = 131 PT_LOAD
  106+14+11" (131 PT_LOAD + 16 stack + DDENV is demand 148;
  the wave1 side already carried a drifted 149). Both lines
  authored at this merge. -- F-7.

### Claim 5: the persona reproduces byte-identically

`tools/linux-guest/pack-w25-mq-initramfs.sh` re-run on this
tree produces `target/w25-mq-initramfs/init` sha256
`0b0071cf4fcb61f441a592da576ce3c5abb8124c5123e7923e4ba3eee822910c`
and initramfs cpio sha256
`d78469df8e34e05696a0d7676340e7779dfb42fc7f6ef158c35d8306f1a14f6d`
-- both byte-identical to the sidecar's recorded values.
The persona is the real `-static -nostdlib -Os` gcc build
packed by the committed newc writer.

### Claim 6: the stage_span re-aim is honest

`init/src/loader.rs` :2804 holds `limit: 4038` with the full
provenance chain on the comment line: the lane's own
measure recorded verbatim ("Re-aim (w25-posix-mq union):
... 132 PT_LOAD pages (107+14+11) ... demand 149, band
3888..4037 ... lane measure recorded verbatim against its
own tip") followed by the integrator's union re-measure
("Re-aim (integrator, w25-posix-mq union): ... 133 PT_LOAD
pages (108+14+11) ... demand 150, band 3888..4038"). Both
records present, neither rewritten -- the sanctioned
supersession shape. The lib.rs loader census cell held
`5_260` with the lane's recount folded into the comment.

### Claim 7: sidecar / doc / TRACK-U records

- Sidecar invocation == the carrier's own `.cmd.txt`
  (`iter1_log_sha256=359e9880..`, `terminal_marker=observed`,
  `marker_misses=0`, `exit_status=0`); every cited carrier
  line number re-verified verbatim.
- The gcc gate record re-run: `gcc -static -nostdlib
  -ffreestanding -fno-stack-protector -fno-pie -no-pie -Os
  -Wall -Wextra` on `w25-mq-init.c` emits exactly the six
  `w25-proc-uart.h` `-Wunused-function` warnings (the shared
  door's pre-existing unused-helper set) and zero lane-local
  warnings -- matching the record. `cargo check --tests`
  PASS re-run clean (886 pre-existing warnings, zero new).
- Sidecar attributions: the hush mark's garble is attributed
  to interleave "before printk-mute landed" -- inverted: the
  mark itself carries `rc=1` (the mute write succeeded) and
  the garble persists into the NEXT mark (`ver1idian-ldd`
  at :44359). Post-mute host-side print interleave. Same
  class as F-W25SS-REV-3. -- F-4.
- init.c comments claim mq_getsetattr "reports the creation
  shape on both (descriptions)" with "flags differ by
  description" -- the code calls it on mqd1 only; mqd2's
  blocking shape is never read back. -- F-5.
- The `w25mq nfy rc=` field prints `n0`, the rt_sigaction
  return; the mq_notify rc lands in `r` (checked in the arm
  guard, never printed). A failed mq_notify would print
  `rc=0`. -- F-6.
- TRACK-U row verbatim quotes re-derived (`ega rc=-11`,
  `tmo rc=-110`, `cp=K7`, the census line) -- except the
  minted name (F-3 above).
- FOREIGN STAGED FEEDS disclosure verified verbatim: `w24 m
  fed gen=0 @exits=1` :9508, `w25fp fed gen=0 @exits=18165`
  :107407, `w25fp done ... stq=250` :109470, `w25fm done ...
  stq=14` :109471. The persona opens /dev/ttyS0 only for
  the ECHO-off ioctl and never reads the console -- the
  staged bytes sat unread to teardown.

### Claim 8: negative space

Zero `w25mq * fail` marks anywhere in the carrier; zero
`vec=0xd`; every `vec=0xe` hit is either before the
persona's init mark (:46628) or an `[HYP] w17` host
bookkeeping line (:59120/:59124); zero panic / Oops /
`BUG:` substrings (the three `BUG` substring hits are all
`[TIMER DEBUG]` lines at :207/:209/:211, as the sidecar
records). Teardown is the last line.

## Defect ledger (expected-red pins)

| # | sev | pin | surface | fix |
|---|-----|-----|---------|-----|
| F-W25MQ-REV-1 | m | `defect_m_w25mq_rev1_abort_counts_stage` | init.c + doc | counted emit behind the abort check, or claim re-scoped |
| F-W25MQ-REV-2 | m | `defect_m_w25mq_rev2_am32_stale_needle_is_live` | r_audit_merge32.rs (merge heal) | stale-side needle -> 4037, the last-merged literal |
| F-W25MQ-REV-3 | n | `defect_n_w25mq_rev3_tracku_minted_name` | TRACK-U :1247 | `w25mq` bare key, not `/w25mq` |
| F-W25MQ-REV-4 | n | `defect_n_w25mq_rev4_mute_mark_attribution` | impl sidecar :17-19 | post-mute interleave attribution |
| F-W25MQ-REV-5 | n | `defect_n_w25mq_rev5_getattr_both_claim` | init.c :11-14/:249 | scope to mqd1 or read mqd2 |
| F-W25MQ-REV-6 | n | `defect_n_w25mq_rev6_nfy_rc_mislabel` | init.c :374-375 | rc= reports the mq_notify return |
| F-W25MQ-REV-7 | n | `defect_n_w25mq_rev7_heal_comment_arithmetic` | r_rev_w25_sysv_shm.rs :32 + r_audit_merge32.rs :651 | historical-union comments stop tracking live demand |

Waived: the doc/TRACK-U citations of the lane's own
superseded stage_span measure (149/4037) -- the sanctioned
"lane measure recorded verbatim" class; the hardcoded
`mx=4 ms=64` literal in the `opn` mark (call arguments, the
read-back lives in `att`); the merged-source `w25ss` block
between `w25in` and `w25mq` (the carrier predates the
sysv-shm merge on the lane tree -- "strictly after" holds
in both orders).

Review surfaces: this file, the pin file
`kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs` (16 green
re-derivations + 7 defect pins = 23 tests), evidence
`kernel/logs/rev-w25-posix-mq/`, sidecar
`kernel/logs/solo-integration/rev-w25-posix-mq.cmd.txt`,
TRACK-U `| w25-posix-mq-rev |` END row, lib.rs x3 admits,
`.gitignore` +2 negations -- ZERO impl-pin/doc edits, ZERO
production bytes.

## Corrective addendum (corr-w25-posix-mq)

All seven findings are addressed on `corr/w25-posix-mq`
(branched off the `wave1/integration` tip `0d37c687a` --
this review's own merge). Finding text above is unchanged;
the rows name where each correction landed. The delta is
record-domain plus one review-named persona surface
(`tools/linux-guest/src/w25-mq-init.c`, the fix column's
surface for F-5 and F-6) -- zero
kernel/src/shared/init/libveridian/vmm_smoke bytes. The
`nfy rc=` emit now reports the mq_notify return, so a
rebuilt persona sha diverges from the frozen carrier's
recorded pair -- disclosed; the committed carrier stays
the runtime evidence of the run that happened and each
fix's obligation is re-derived host-side by
`kernel/tests/r01a-host/src/r_corr_w25_posix_mq.rs`.

| id | status | closure |
| --- | --- | --- |
| F-W25MQ-REV-1 | CLOSED | The lane doc's census claim in `docs/tracku/W25_POSIX_MQ.md` is re-scoped to the fail-mark level -- `opn` is the only abort-capable stage and carries the `opn fail` exclusion, so a `w25mq opn fail` line is excluded from its stage's count -- and now discloses the emit order: the `opn` stage emit rides the wire before its own success check, so on an aborted open the wire would carry both the stage mark and the fail line, and the exclusion binds the fail line itself, not the stage mark. The persona code is unchanged (the alternative emit-on-success fix was not taken -- record-domain leg). Re-derived in `corr_rev1_claim_scoped_to_fail_marks`. |
| F-W25MQ-REV-2 | CLOSED | `r_audit_merge32.rs::defect_m_am32_1_loader_marker_orphan`'s stale-side needle now names the literal the w25-splice union superseded -- `!loader.contains("limit: 4038")` with the re-aim chain comment recording the provenance -- so the pin is satisfiable again and goes green (live census `matches("limit: 4039")` == 1; no `limit: 4038` row survives). The frozen rev defect pin's own re-anchors ride the superseded-literal class (frozen at the 4038-shape of the review cut; it stays red on any honest fix, classified not chased). The semantic obligation re-derives live in `corr_rev2_stale_needle_not_live`: the live limit is extracted off the `base: 3888` stage_span and the stale-side needle is proven not to name it. |
| F-W25MQ-REV-3 | CLOSED | The `| w25-posix-mq |` impl row in `TRACK-U-NATIVE-USERLAND.md` now records `mints `w25mq`` -- the bare key the code opens ('/' names are the -EACCES abort the lane's own first-run record shows). The rev row's finding quote stays verbatim. Re-derived in `corr_rev3_tracku_row_names_bare_key`. |
| F-W25MQ-REV-4 | CLOSED | The impl sidecar's hush-mark annotation in `kernel/logs/solo-integration/w25-posix-mq.cmd.txt` now attributes the garble to post-mute host-side print interleave -- the mark's own `rc=1` says the mute write landed and the same shred class persists into the :44359 mark -- distinguishing it from the sibling lanes' early-wire pre-mute loss. Re-derived in `corr_rev4_attribution_post_mute`. |
| F-W25MQ-REV-5 | CLOSED | `tools/linux-guest/src/w25-mq-init.c`'s header and `att` stage comments now scope the mq_getsetattr claim to the mqd1 read-back (curmsgs empty, maxmsg/msgsize verbatim, O_NONBLOCK among the per-description flags) and disclose that mqd2's blocking shape is never queried. The single call site on mqd1 is unchanged. Re-derived in `corr_rev5_getattr_scoped_to_mqd1`. |
| F-W25MQ-REV-6 | CLOSED | The `w25mq nfy rc=` emit in `tools/linux-guest/src/w25-mq-init.c` now prints `r` -- the mq_notify return (the emit follows the second `w25_mq_notify` call). `n0` stays captured for the arm guard and `ok_nfy`; the sigaction rc is no longer mislabeled as the notify rc. Re-derived in `corr_rev6_nfy_rc_reports_notify`; persona re-compile re-verified in `kernel/logs/corr-w25-posix-mq/gcc-persona.log`. |
| F-W25MQ-REV-7 | CLOSED | Both heal-site records now pair honest arithmetic: `r_rev_w25_sysv_shm.rs` reads `union `limit: 4037`, demand 149` (the sysv-shm union: 132 PT_LOAD + 16 stack + DDENV -- matching the loader chain's own `demand 149, band 3888..4037` provenance) and `r_audit_merge32.rs` reads `demand 148 = 131 PT_LOAD` (131 + 16 + 1). Re-derived in `corr_rev7_heal_comments_pair_honestly`. |

Defect pins: `defect_m_w25mq_rev1_abort_counts_stage`,
`defect_m_w25mq_rev2_am32_stale_needle_is_live`,
`defect_n_w25mq_rev3_tracku_minted_name`,
`defect_n_w25mq_rev4_mute_mark_attribution`,
`defect_n_w25mq_rev5_getattr_both_claim`,
`defect_n_w25mq_rev6_nfy_rc_mislabel`, and
`defect_n_w25mq_rev7_heal_comment_arithmetic` assert the
corrected states; six flip green on this branch (the
defects they name are cured -- F-2's semantic obligation
is additionally re-derived live in `corr_rev2_*` while
its frozen pin rides the superseded-literal class,
red-by-construction on any post-4039 tree) with zero
edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_posix_mq.rs`.
