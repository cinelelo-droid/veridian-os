# REVIEW: w25-signalfd (hostile independent review)

Lane reviewed: `feat/w25-signalfd`, merged onto
`wave1/integration` at merge `a46d8c513` (parents
`fa257d87e` / `f0ed77a5c`; PR #448). This review lane cut
from `origin/wave1/integration` tip `a46d8c513` -- the
signalfd merge itself -- so every anchor below is verified
against the tree a PR merges into today.

Carrier:
`kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.log`
(sha256
`7905ff064ccdb925b88910880f1c1a66ba1e77caae84c2d238646c1a28145177`,
109,337 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/w25-signalfd/carrier-release.host-smp1-m768.cmd.txt`
(iter1_terminal_marker=observed, marker_misses=0,
exit_status=0).

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the thirteen `w25sf` wire marks was
re-extracted at its own line number and traced to its
emitter literal in the committed `w25-sigfd-init.c`. The
persona's syscall numbers (poll/rt_sigaction/
rt_sigprocmask/kill/signalfd4 = 7/13/14/62/289), the
signalfd4 argument order (fd, mask, sizemask, flags --
sizemask BEFORE flags per SYSCALL_DEFINE4), the sigsetsize
8 trailing arg on both rt_sig* calls, the pollfd 8-byte
layout, POLLIN=0x0001, SFD_NONBLOCK=0x800 /
SFD_CLOEXEC=0x80000, EAGAIN=11, SIG_BLOCK=0 /
SIG_UNBLOCK=1, SIGUSR1=10 / SIGUSR2=12, SA_SIGINFO=0x4 /
SA_RESTORER=0x04000000 were all re-checked against the
x86_64 syscall table and the kernel's own ABI rather than
trusted. The emit-then-check ordering of every
abort-capable stage was read line by line, not inferred
from the census arms. The thirteen census arms were
audited at both uart scan sites with their `<stage> fail`
exclusions and dead-guard absence. The persona was rebuilt
byte-for-byte from the committed sources (gcc -static
-nostdlib -ffreestanding -fno-stack-protector -fno-pie
-no-pie -Os -Wall -Wextra) and matched the sidecar's
recorded init sha256
`f528a262157f0e7c70aba1ad10c11b704e48dd370e5577d73bc0c63a629e75ff`
(10,920 bytes); the pack script's cpio repack reproduced
the recorded image sha
`d63607783d0924c7cd19bd8e7adb6b4222d12cc3300d432011ffd1c8f212b544`
byte-identical. The merge window `a46d8c513^1..a46d8c513`
was enumerated file-by-file for production bytes. The
carrier was negative-scanned for fail marks, vec=0xd
records, and panic/oops/BUG-report lines; the hush marks'
wire bytes were compared against their emit literals; the
sibling censuses served by this carrier were read field by
field against the row's "all-zero" parenthetical. The
`unb d1=1` dequeue proof was steelmanned both ways: in a
peek world BOTH fd-read records (USR1 + USR2) would stay
pending and the unblock would print d1=2 -- the
experiment genuinely isolates read-consumes.

## Verdict: REVISE -- 0 critical / 0 major / 0 minor / 5 notes

The substantive claim is TRUE and pinned: the first
dedicated signalfd end-to-end ran inside the real
buildroot guest -- `rt_sigprocmask(SIG_BLOCK,
{USR1|USR2})`, the never-run SA_SIGINFO|SA_RESTORER
handler installs (pid 1 SIGNAL_UNKILLABLE keeps the
raises queueable), `signalfd4(-1, {USR1},
SFD_NONBLOCK|SFD_CLOEXEC)` minting fd=3, the empty-queue
`-EAGAIN` read + poll 0/0, `kill(USR1)` -> poll
`1|POLLIN` -> the 128-byte signalfd_siginfo deep-decoded
(ssi_signo 10, ssi_errno 0, ssi_code SI_USER=0, ssi_pid 1,
ssi_uid 0, bytes 20..127 zeroed), the live mask
replacement `signalfd4(sfd, {USR2}, 0)` returning the same
fd and rendering a re-raised USR1 fd-invisible (read
`-EAGAIN`, poll 0) while staying pending, `kill(USR2)`
polling + reading its own record, and `SIG_UNBLOCK`
delivering exactly one pending signal (`unb d1=1`) --
proving read-consumes: a peek world prints d1=2. The
census machinery honestly recounts all thirteen raw marks
at both uart scan sites. Five record/bookkeeping findings
are filed as `defect_*` pins asserting the FIXED state
(expected-red until a corr lane). None touches the
mechanism's truth.

## Claim-by-claim re-derivation

### Claim 1: the wire marks are verbatim and emitter-consistent

All thirteen persona marks re-extracted from the committed
carrier, each exactly once, each at its own line, in wire
order:

```
:46615  w25sf init pid=1 ppid=0
:47634  w25sf sbk rc=0
:48817  w25sf ins rc=0 rc2=0
:49978  w25sf sfd fd=3 rc=1
:51183  w25sf ega rc=-11 ok=1
:52485  w25sf pl0 rc=0 ev=0 ok=1
:53505  w25sf kil rc=0
:54807  w25sf pl1 rc=1 ev=1 ok=1
:57008  w25sf srd n=128 sig=10 cd=0 pid=1 uid=0 err=0 zt=1 ok=1
:58495  w25sf msk rc=3 r1=-11 p1=0 ok=1
:60176  w25sf ms2 p2=1 sig=12 cd=0 pid=1 ok=1
:61825  w25sf unb d0=0 d1=1 sg=10 cd=0 ok=1
:64733  w25sf all sbk=1 ins=1 sfd=1 ega=1 pl0=1 kil=1 pl1=1
        srd=1 msk=1 ms2=1 unb=1 ok=1
:109330 [vmm_smoke] w25sf done: ini=1 sbk=1 ins=1 sfd=1
        ega=1 pl0=1 kil=1 pl1=1 srd=1 msk=1 ms2=1 unb=1 all=1
:109337 [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT
        (last line of the 109,337-line carrier)
```

Every mark greps back to its literal emitter in
`w25-sigfd-init.c` (init/sbk/ins/sfd/ega/pl0/kil/pl1/srd/
msk/ms2/unb/all emits at :173/:184/:207/:222/:235/:247/
:258/:272/:301/:334/:361/:386/:405). No mark is a
constructed host string. `init pid=1 ppid=0` is a real
pid-1 persona (not a busybox shell).

### Claim 2: the signalfd path is a real syscall path, not stubs

- `w25-sigfd-uart.h` binds `W25_SYS_poll 7`,
  `W25_SYS_rt_sigaction 13`, `W25_SYS_rt_sigprocmask 14`,
  `W25_SYS_kill 62`, `W25_SYS_signalfd4 289` -- the exact
  x86_64 syscall table entries (verified against the
  table, not trusted). The door's `w25_signalfd4` emits
  `w25_sc4(W25_SYS_signalfd4, fd, mask, 8, flags)` --
  sizemask BEFORE flags, matching SYSCALL_DEFINE4
  (signalfd4, ufd, user_mask, sizemask, flags); both
  rt_sig* doors pass sigsetsize 8. `SFD_NONBLOCK 0x800` /
  `SFD_CLOEXEC 0x80000` are the anon-inode O_ constants;
  `POLLIN 0x0001`, `EAGAIN 11`, `SIG_BLOCK 0`,
  `SIG_UNBLOCK 1`, `SIGUSR1 10`, `SIGUSR2 12`,
  `SA_SIGINFO 0x00000004`, `SA_RESTORER 0x04000000`,
  `SIGBIT(n) = 1ul << (n-1)` all correct.
- The 8-byte `w25_pollfd` ({int fd; short events; short
  revents}) matches the kernel ABI; the sigaction act[4]
  layout (handler @0, flags @8, restorer @16, mask @24)
  matches the kernel's 32-byte kernel_sigaction read.
- The SA_RESTORER trampoline is the persona's own naked
  rt_sigreturn stub (the w25-signal-delivery precedent);
  SIG_UNBLOCK=1 feeds `w25_rt_sigprocmask(W25_SIG_UNBLOCK,
  &both)` at the close.
- The semantics cannot be stubbed: `msk rc=3` is the live
  fd's own number returned by the re-mask call;
  `msk r1=-11` + `p1=0` is the out-of-mask invisibility;
  `unb d1=1` is the dequeue-vs-peek falsification (a peek
  world leaves the USR1 and USR2 records pending and
  prints d1=2). No host-side construction can mint these
  without the kernel actually delivering the semantics.

### Claim 3: the census recounts evidence -- with the same honesty caveat on the abort path

The leg's thirteen counters (`w25sf_ini`/`_sbk`/`_ins`/
`_sfd`/`_ega`/`_pl0`/`_kil`/`_pl1`/`_srd`/`_msk`/`_ms2`/
`_unb`/`_all`) ride both uart scan sites (the THR-line arm
:15461-15511 and the tail-flush mirror :19752-19797 of
`vmm_smoke/src/linux_leg.rs`) and print once at :21187 in
the recorded wire field order, strictly after the `w25mq
done:` block. Carrier census :109330 reports all thirteen
= 1 -- matching exactly one mark each. The `done` print is
host-side, not a uart line, so it cannot self-count.

The census ARM exclusion shape is real: exactly the four
abort-capable stages (sbk/ins/sfd/kil -- matching the four
real fail marks in the persona) carry
`!contains("<stage> fail")` on both arms, and the nine
non-abort stages are unguarded at both sites (no dead
guards). BUT the exclusion guards only the fail LINE:
every guarded stage emits its counted mark unconditionally
BEFORE the fail check (`w25sf sbk rc=` :184 precedes the
`sbk fail` branch :190; `ins rc=` :207 < `ins fail` :213;
`sfd fd=` :222 < `sfd fail` :228; `kil rc=` :258 <
`kil fail` :262). On a procmask/sigaction/signalfd4/kill
failure the wire would carry BOTH `w25sf <stage> rc=...`
AND `w25sf <stage> fail` and the census would still report
`<stage>=1` -- the abort counts. The doc's census
paragraph claims "an abort mark can never count as its
stage" -- literally true only for the fail line; a failed
stage's stage mark still counts. Filed as F-W25SF-REV-1
(n; identical shape + identical wording to w25-splice's
F-2, same severity for the same reason -- the wording is
accurate at the mark level but reads as the stage-level
claim).

### Claim 4: the persona rebuilds byte-identical; the image records match

`pack-w25-sigfd-initramfs.sh` (gcc `-static -nostdlib
-ffreestanding -fno-stack-protector -fno-pie -no-pie -Os
-Wall -Wextra` + a hand-rolled python newc/070701 cpio
writer; /init + dev/console + dev/null + dev/ttyS0, no
disk.img member -- a signalfd is a pure IPC anon inode)
rebuilt from committed source produces a byte-identical
init (sha256
`f528a262157f0e7c70aba1ad10c11b704e48dd370e5577d73bc0c63a629e75ff`,
10,920 bytes, six -Wunused-function warnings all from the
shared w25-proc-uart.h -- the pre-existing class) AND a
byte-identical cpio image (sha256
`d63607783d0924c7cd19bd8e7adb6b4222d12cc3300d432011ffd1c8f212b544`),
both matching the sidecar's recorded shas. Honest.

### Claim 5: zero production bytes in the merge

`git diff a46d8c513^1..a46d8c513` enumerates exactly the
sanctioned lane surfaces: `tools/linux-guest/src/
w25-sigfd-init.c` + `w25-sigfd-uart.h` (new persona),
`tools/linux-guest/pack-w25-sigfd-initramfs.sh` (new
packer), `vmm_smoke/src/linux_leg.rs` (13 counters, two
scan arms, one print -- declared test domain),
`kernel/tests/r01a-host/src/r_w25_signalfd.rs` + lib.rs
admits, doc + TRACK-U row + sidecar + carrier log +
`.gitignore` negations. The only init/ change is inside the
loader band comment: the signalfd union provenance append --
the lane's own measure (133 PT_LOAD = 108+14+11, demand 150,
band 3888..4038 HELD) recorded verbatim and the integrator's
union measure (134 PT_LOAD = 109+14+11, demand 151, band
3888..4039 HELD) appended; the `limit: 4039` literal itself
was already raised by the splice integrator, so this merge's
loader diff is comment-only. The four union-arriving pin files
(`r_audit_merge32`, `r_corr_w25_posix_mq`,
`r_rev_w25_posix_mq`, `r_rev_w25_splice`) are the
union-fold class, all pin-domain. Zero
kernel/src/shared/libveridian bytes; zero production
bytes outside the declared band comment.

### Claim 6: the FEATURED stage_span demand re-derives

`init/src/loader.rs` carries `limit: 4039` with the full
re-aim comment chain: the integrator's union measure (134
PT_LOAD pages = 109+14+11, demand 151, band 3888..4039 HELD
-- the signalfd census arms unioned on top of splice fit
inside the first LOAD's existing 109th page) plus the lane's
own recorded-verbatim block (133 pages = 108+14+11, demand
150, band 3888..4038 HELD). The literal was already 4039
from the splice integrator's block; the comment chain names
its own supersession. Honest.

### Claim 7: census totals vs TRACK-U row

The impl row `| w25-signalfd |` quotes the verbatim marks
(all thirteen at their own line numbers), the carrier sha,
the `w25sf done:` census line, and claims 8 tests;
`r_w25_signalfd.rs` carries exactly eight `#[test]`s.
Match. The row's "sibling censuses byte-identical in
shape (all-zero fields)" parenthetical is falsified by
this carrier (F-W25SF-REV-3).

### Claim 8: sidecar invocation + record consistency

The sidecar records the runner (`run-w3-linux-guest-r2.sh
--linux-guest-carrier`), the base `4a61d37da` (merge tip
at lane time), verdict FIXED, the carrier sha, and the
carrier's own line cites (:46615-:64733 verbatim plus the
hush-mark lines :44346/:45335). The hush-mark damage is
disclosed verbatim with the real wire bytes (the lost
printk-mute, the `ver1idian` mangle) -- the splice F-6
charge applied correctly. One recorded gate count does
not reproduce (F-W25SF-REV-4) and one prefix claim is
falsified by the tree (F-W25SF-REV-2).

## Findings

### F-W25SF-REV-1 (n) -- guarded stages emit the counted mark before the fail check

All four abort-capable stages emit their census-armed
stage mark unconditionally BEFORE the fail branch:
`w25sf sbk rc=` (:184) precedes `if (rc != 0)` -> `sbk
fail` (:190); `ins rc=` (:207) precedes `ins fail`
(:213); `sfd fd=` (:222) precedes `sfd fail` (:228);
`kil rc=` (:258) precedes `kil fail` (:262). The census
arm's `!contains("<stage> fail")` excludes the fail LINE
only, so an aborted stage still posts `=1` in the census.
The doc's claim is the weaker "an abort mark can never
count as its stage" (doc :108-109) -- literally true (the
fail mark never counts) but it reads as the stage-level
claim; charged at (n) for the emit-before-check shape,
identical class + severity to w25-splice's F-2. FIXED:
emit the stage marks only on success (an abort path
carries only the fail mark) or re-scope the doc to say
explicitly that a failed stage's stage mark still counts.
Pin: `defect_n_w25sf_rev1_abort_still_counts_stage`.

### F-W25SF-REV-2 (n) -- the `w25qz` prefix is NOT lane-unique

Sidecar :163-165 claims "this lane's `w25sf`/`w25qz`
prefixes are unused elsewhere (collision-checked at
authoring)". `w25qz` is the w25-posix-mq persona's own
hush prefix -- verbatim-identical emit sites in
`w25-mq-init.c` (printk-mute, echo-off, mounts=). Only
`w25sf` is lane-unique; the "collision-checked"
parenthetical is falsified by the tree itself. Same class
as w25-splice's F-4. FIXED: scope the claim to `w25sf`
(or drop the w25qz half).
Pin: `defect_n_w25sf_rev2_w25qz_shared_prefix`.

### F-W25SF-REV-3 (n) -- the sibling censuses are NOT all zero-fielded

The TRACK-U impl row's "sibling censuses byte-identical
in shape (all-zero fields)" parenthetical is falsified by
this carrier's own census block: `w25fp done:` at :109318
reports `stq=250` (the fileio census shape the row's own
staged-feeds clause cites via :107316) and `w25fm done:`
at :109319 reports `stq=14` -- both nonzero. (The
all-zero `w25fp done:` at :109325 is the fifo census, a
different field set under the same prefix -- the same
dual-shape complication splice's F-5 named.) The
sidecar's looser "byte-identical in shape" phrasing rides
the same class. FIXED: name which censuses the claim
means (exclude the staged-feed consumer shapes), or drop
the all-zero parenthetical.
Pin: `defect_n_w25sf_rev3_sibling_census_not_all_zero`.

### F-W25SF-REV-4 (n) -- the sidecar's BUG grep records a count that does not reproduce

Sidecar :41-43 records "grep -ci \"BUG\" over the whole
log: 0 hits". The committed carrier yields 3 hits: the
`[TIMER DEBUG] cpu=0 tick=1/2/3` lines at :208/:210/:212
contain "BUG" as a substring of DEBUG. The recorded gate
count does not reproduce; the safety conclusion (zero
kernel panic/BUG/Oops reports, zero vec=0xd) still stands
-- the hits are substring noise, not bug reports. Same
recorded-drift class as splice's F-3. FIXED: record the
real count with its attribution (3, all `[TIMER DEBUG]`
substring noise) or re-scope the needle to one that
counts bug reports.
Pin: `defect_n_w25sf_rev4_bug_grep_zero_hits_drift`.

### F-W25SF-REV-5 (n) -- the lib.rs MODS/ROWS admits are unsorted at the merge tip

At the merge tip, `r_w25_signalfd` sits AFTER
`r_w25_splice` in MODS (lib.rs :12390 vs :12389) and
`| w25-signalfd |` sits after the `| w25-splice |` /
`| w25-splice-rev |` pair in ROWS (:13370) -- signalfd
sorts before splice lexically. The lane's own tree had
both admits in sorted position; the union fold
concatenated both sides' inserts at the same anchor in
parent order (splice's entries landed first). Every
admit's own comment claims "admitted sorted" -- false at
tip. Same class as F-W11VB-REV-4 / F-W15ED-REV-6
(integrator-fold attribution; the lane did not write the
unsorted bytes). FIXED: reseat the signalfd MODS admit
between `r_w25_signal_delivery` and `r_w25_splice`, and
the ROWS admit between `| w25-signal-delivery-rev |` and
`| w25-splice |` (pair-adjacent rev row rides with it).
Pin: `defect_n_w25sf_rev5_mods_rows_unsorted`.

## Checked and waived

- Census ARM-level `!contains("<stage> fail")` exclusions
  are present and correct on exactly the four real fail
  marks at both scan sites -- the defect is the persona
  emit order (F-1), not the arm shape. Nine unguarded
  stages verified unguarded at both sites (no dead
  guards).
- The dequeue-vs-peek isolation was steelmanned both
  ways: in a peek world the fd-read USR1 record AND the
  fd-read USR2 record both stay pending (the out-of-mask
  USR1 re-raise pends either way) -- `unb` would print
  d1=2. The observed d1=1 falsifies peek. The experiment
  genuinely isolates read-consumes. Not a finding.
- `w25sf init ` is pid-1-single; the persona never forks,
  never rendezvous-pipes, parks on `w25_pause` -- the
  wire order IS the causal order.
- The `sfd rc=1` field is honestly labeled -- it is the
  `sfd >= 0 ? 1 : 0` boolean, not a syscall return; the
  marks and the doc agree.
- The msk stage's `rc=3` is the SAME fd returned by the
  live re-mask -- `msk rc=3` vs `sfd fd=3` verified equal
  on the carrier.
- Carrier `.cmd.txt` `timestamp_start == timestamp_end`
  -- sibling norm; the runner writes both fields at
  wrap-up. Waived.
- The carrier `.cmd.txt` `features=` line is the
  runner-fixed record identical across sibling lanes.
  Waived.
- Negative space clean: zero `w25sf <stage> fail` marks,
  zero vec=0xd records, zero panic/Oops/"BUG:" lines;
  every `BUG` substring hit is a `[TIMER DEBUG]` line
  (the recorded-count drift is F-4); teardown is the
  last line.
- The hush marks carry no census arms by design; `w25qz`
  is genuinely uncounted (zero census counters consume
  the prefix in the leg) -- the sharing defect (F-2) is
  a record-side falsification only, zero census impact
  (`w25qz` emit text is verbatim-identical to
  w25-posix-mq's hush block but no census reads it).
- Hush-mark wire damage is disclosed verbatim in the
  sidecar (the lost `printk-mute`, the `ver1idian`
  byte-mangle at :44346, the clean `mounts=0` :45335) --
  the splice F-6 charge was applied correctly; waived.
- Loader `limit: 4039` held through this merge -- the
  splice integrator had already raised it; the signalfd
  union's arms fit inside the first LOAD's existing 109th
  page. The diff is comment-only provenance (lane-measure
  133/150 HELD verbatim + union 134/151 HELD appended).
- TRACK-U impl row's "8 tests" == the pin's eight
  `#[test]`s; the row's quoted marks are verbatim at
  their own line numbers.
- Foreign feeds disclosed (F-W25FP-REV-3 precedent
  honored): `w24 m fed` :9509, `w25fp fed` :107316; the
  persona's /dev/ttyS0 contact is open + TCGETS/TCSETS
  ioctls only, never a read -- inertness verified at
  source level.
- The merge message's "healed diff3 base-fold" resolved
  clean: zero conflict markers landed in TRACK-U / lib.rs
  / loader.rs / .gitignore / linux_leg.rs on either
  parent or the tip (marker counts re-grepped on all
  three trees); the fold artifact is the unsorted admits
  charged as F-5.
- TRACK-U rows are END-appended, not sorted -- the impl
  row landing as the file's last row is the convention,
  not part of F-5 (which binds lib.rs MODS/ROWS only).
- gcc persona build emits exactly six -Wunused-function
  warnings, all from the byte-identical shared
  `w25-proc-uart.h` -- pre-existing class, not this
  lane's.
- `-ENOSYS`-class honest bounds: the `sbk/ins/sfd/kil
  fail` emit paths are real code (verified in source),
  unused in this carrier.
- The census print's "strictly after the w25mq block"
  claim holds at tip (:109330 > :109329 in the carrier;
  the leg's sf print follows the mq print).

## Defect pins

`kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs`
carries the green re-derivation pins plus five `defect_*`
pins asserting the FIXED states above (expected-red until
a corr lane):

- `defect_n_w25sf_rev1_abort_still_counts_stage` (F-1)
- `defect_n_w25sf_rev2_w25qz_shared_prefix` (F-2)
- `defect_n_w25sf_rev3_sibling_census_not_all_zero` (F-3)
- `defect_n_w25sf_rev4_bug_grep_zero_hits_drift` (F-4)
- `defect_n_w25sf_rev5_mods_rows_unsorted` (F-5)

## Residuals

- All green pins re-derived on this tree; all defect pins
  assert a FIXED state and are expected-red at tip.
- The paired base/head r01a-host suites and the expected-
  red diff are recorded verbatim in
  `kernel/logs/solo-integration/rev-w25-signalfd.cmd.txt`
  and `kernel/logs/rev-w25-signalfd/suite-failed-diff.txt`.
- Repo-wide CI is systemically red (billing block); the
  local gates (paired suites, `tools/check-abi-freeze.sh`,
  `rustfmt`, `cargo build -p vmm_smoke --target
  x86_64-unknown-none`) are the verification record.

## Corrective addendum (corr-w25-signalfd)

All five findings are addressed on `corr/w25-signalfd`
(branched off the `wave1/integration` tip `7ea45303e` --
this review's own merge plus the integrator's heal).
Finding text above is unchanged; the rows name where each
correction landed. Every fix is claim-text on the lane doc
`docs/tracku/W25_SIGNALFD.md`, the impl sidecar
`kernel/logs/solo-integration/w25-signalfd.cmd.txt`, the
`| w25-signalfd |` TRACK-U impl row, or the lib.rs admit
order -- zero code bytes in the lane delta, so no
corrective carrier re-run is owed and the committed
carrier stays the runtime evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25SF-REV-1 | CLOSED | The lane doc's census claim is re-scoped to the fail-mark level: a `<stage> fail` line is excluded from its stage's count, and the paragraph now discloses that the four guarded stage marks (`sbk`/`ins`/`sfd`/`kil`) emit unconditionally BEFORE their own success checks -- on an abort path the wire carries both the stage mark and the fail line and the stage still counts; the exclusion dedups the fail line only. The persona code is unchanged. Re-derived in `corr_rev1_fail_line_scope_disclosed`. |
| F-W25SF-REV-2 | CLOSED | The impl sidecar's prefix claim is scoped to `w25sf` alone (lane-unique, collision-checked at authoring, repo-wide grep) and now names `w25qz` as shared with the w25-posix-mq persona's own hush marks (emit sites in `w25-mq-init.c` -- the uncounted garble-tolerant hush channel both lanes ride). Re-derived in `corr_rev2_w25sf_unique_w25qz_shared`. |
| F-W25SF-REV-3 | CLOSED | The `| w25-signalfd |` TRACK-U impl row now names which censuses the byte-identical-shape claim means: the zero-fielded sets (the fifo-shape `w25fp done:` at :109325 plus w25lk/w25in/w25ss/w25mq) are distinguished from the staged-feed consumers reporting nonzero `stq` -- the fileio-shape `w25fp done:` at :109318 (`stq=250`) and `w25fm done:` at :109319 (`stq=14`). Re-derived in `corr_rev3_sibling_census_named_by_shape`. |
| F-W25SF-REV-4 | CLOSED | The impl sidecar's BUG gate record now names the real count: `grep -ci "BUG"` over the whole log yields 3 hits, all `[TIMER DEBUG] cpu=0 tick=` substring noise at :208/:210/:212 -- zero real BUG reports, so the safety conclusion stands. Re-derived in `corr_rev4_bug_grep_count_real`. |
| F-W25SF-REV-5 | CLOSED | Integrator-owned union-fold class, healed-by-integrator: the integrator's heal `7ea45303e` already resorted the sibling `r_corr_w25_fileio_persist`/`r_corr_w25_fifo_pipe` MODS pair flagged under this finding's class, and the named signalfd admits are now reseated to sorted position -- `r_w25_signalfd` in MODS between `r_w25_signal_delivery` and `r_w25_splice`, the `| w25-signalfd |` + `| w25-signalfd-rev |` ROWS pair between `| w25-signal-delivery-rev |` and `| w25-splice |`. Re-derived in `corr_rev5_admits_reseated_sorted`. |

Defect pins: `defect_n_w25sf_rev1_abort_still_counts_stage`,
`defect_n_w25sf_rev2_w25qz_shared_prefix`,
`defect_n_w25sf_rev3_sibling_census_not_all_zero`,
`defect_n_w25sf_rev4_bug_grep_zero_hits_drift`, and
`defect_n_w25sf_rev5_mods_rows_unsorted` assert the
corrected states; all five flip green on this branch with
zero edits to this file's findings and zero edits to
`kernel/tests/r01a-host/src/r_rev_w25_signalfd.rs`.
