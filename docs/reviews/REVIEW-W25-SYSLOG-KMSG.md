# REVIEW: w25-syslog-kmsg (hostile independent review)

Lane reviewed: `feat/w25-syslog-kmsg`, merged onto
`wave1/integration` at merge `5ec3f3167` (parents
`62a270504` / `d6c72117b`; the lane tip is one impl commit
`d6c72117b` on the recorded merge-base `62a270504` -- the
w25-sysv-sem merge). This review lane cut from the merge tip
itself, so every anchor below is verified against the tree a
PR merges into today.

Carrier:
`kernel/logs/w25-syslog-kmsg/carrier-release.host-smp1-m768.log`
(sha256
`344f251c267439c172dad456c630d7f00cd240130e90a0ff7ccfc6954210cb2a`,
114,040 lines -- recomputed on this tree, byte-identical to
the sidecar's recorded claim), invocation
`kernel/logs/solo-integration/w25-syslog-kmsg.cmd.txt`.

Method: every claim re-derived from the committed carrier
bytes and the merged source, never from the lane's own
report or pins. Each of the twelve `w25km` wire marks was
re-extracted at its own line number and traced to its
emitter literal in the committed `w25-kmsg-init.c`. The
persona's syscall number (syslog = 103) and every action
constant (READ 2 / READ_ALL 3 / SIZE_UNREAD 9 /
SIZE_BUFFER 10) were re-checked against the x86_64 uapi
surface; the record-decode helpers (`km_parse_rec`,
`km_is_token_text`, `km_is_token_rec`, `km_find_token`) were
read line by line rather than trusted. The emit-then-check
ordering of every abort-capable stage was read line by
line, not inferred from the census arms. The twelve census
arms were audited at both uart scan sites with their
`<stage> fail` exclusions. The su2 byte-delta arithmetic
was re-derived as cross-mark algebra (a-b == red n). The
persona was rebuilt with the recorded gcc flags and
re-packed (init sha256
`ffb02217964f45c22b4a5f001ea6133032e38c46ca52d5592e4a7f3e29f5667d`,
10904 bytes; initramfs sha256
`8f32fa97f882ee2033fa1d72d72fdf1757dd4f8c8967c9096858292ccf8ad023`
-- both byte-identical to the sidecar's record). The merge
window `62a270504..5ec3f3167` was enumerated file-by-file
for production bytes. The FEATURED union ELF was rebuilt
with the agent.ld rustflags and its PT_LOAD page-spans
re-measured (137 = 112+14+11, demand 154). The carrier was
negative-scanned for panic/BUG:/Oops/vec=0xd substrings,
fail marks, and stray `w25kz`/`w25km` lines. The doc's
"first" claim was audited against every prior leg's
committed carrier and persona source.

## Verdict: REVISE -- 0 critical / 0 major / 1 minor / 2 notes

The substantive claim is TRUE and pinned: the first
guest-side exercise of the kernel printk ring's write +
type-2-read + byte-accounting boundary ran end to end inside
the real buildroot guest -- `/dev/kmsg` O_WRONLY inject of
one 27-byte `<5>w25km-ring-token-7f3d2a\n` record, the
`SIZE_BUFFER`/`SIZE_UNREAD` size ops (262144 power-of-two
arena, 25366 unread bytes), a `READ`+`SIZE_UNREAD` triple
whose byte delta equals the dequeued record's own n=512,
the type-2 drain finding the token at rdc=53 byte-verified
(`<13>[   66.978127] w25km-ring-token-7f3d2a`), `READ_ALL`
dumping 25366 bytes with exactly one parsing token record
(pri=13 = LOG_USER+5), and the honest errno doors
(`syslog(99)`/`syslog(READ_ALL,-1)` -EINVAL; open of the
absent node -ENOENT). The census machinery honestly
recounts all twelve raw marks at both uart scan sites and
prints strictly after the w25sf block. None of the three
findings touches the evidence's truth: one falsified
novelty claim on the ledger surfaces, one dead-compare
diagnostic, one emit-ordering note.

## Claim-by-claim re-derivation

- Carrier identity: sha256 + 114,040 lines recomputed
  byte-identical; `iter1_terminal_marker=observed`,
  `marker_misses=0` in the committed `.cmd.txt`; kernel
  banner `Linux version 7.1.13`; teardown
  `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is
  the last line (:114040).
- Mark chain verbatim at carrier line numbers: `w25kz
  echo-off rc=0` :44341 (carrying the disclosed
  `ver1idian-ldd` byte-mangle), `w25kz mounts=0` :45330,
  `w25km init pid=1 ppid=0 mnt=0` :46773, `opn fd=3 ok=1`
  :47934, `wrt n=27 ok=1` :49094, `szb n=262144 ok=1`
  :50374, `szu n=25366 ok=1` :51632, `red n=512 pri=5 ok=1`
  :52978, `su2 a=25366 b=24854 t=1 ok=1` :54562, `d2q
  rdc=53 hit=1 rec=<13>[   66.978127] w25km-ring-token-
  7f3d2a ok=1` :57306, `w25kz dbg pos=25343 ctx=...` :60719,
  `ral n=25366 hit=1 cnt=1 pri=13 rec=<13>[   66.978127]
  w25km-ring-token-7f3d2a ok=1` :63865, `inv rc=-22 rc2=-22
  ok=1` :65308, `enf rc=-2 ok=1` :66522, `all ...=1 ok=1`
  :69429, census `w25km done: ini=1 opn=1 wrt=1 szb=1 szu=1
  red=1 su2=1 d2q=1 ral=1 inv=1 enf=1 all=1` :114032.
  Each counted stage needle lands exactly once on the wire.
- Decode arithmetic: su2 25366-24854 = 512 == the `red`
  record's own n (cross-mark consistent); the written
  record is the one 27-byte write (`<5>` + 23-char token +
  `\n`); `rec=` rides the record's bytes verbatim in both
  d2q and ral, the printk `[secs.usec]` timestamp stored
  inside the record text; pri=13 = 8 (LOG_USER) + 5 --
  the userspace-boundary stamp a kernel-origin record
  (pri <= 7) cannot carry.
- Census machinery: 12 `w25km_*` counters decl'd after the
  w25sf block (linux_leg.rs :12401-12412), armed in BOTH
  the THR-line scan (:15732-15769) and the tail-flush
  mirror (:20199+), the `opn`/`wrt` `<stage> fail`
  exclusions present on both sites, and the census print
  (:21698) strictly after the w25sf print (:21626).
- Merge scope: `git diff --name-only 62a270504..5ec3f3167`
  = exactly the 13 sanctioned files (persona .c/.h, pack
  script, pin file, lib.rs, doc, sidecar, carrier pair,
  TRACK-U, .gitignore, linux_leg.rs, loader.rs). ZERO
  kernel/src/shared/libveridian/payload bytes. loader.rs is
  the sanctioned +1/-1 band literal.
- stage_span: FEATURED union ELF rebuilt with the agent.ld
  rustflags (`--features w22-virtio-console`) on this tree:
  readelf page-spans [112,14,11] = 137 PT_LOAD + 16 stack +
  DDENV = demand 154; band 3888..4042 inside headroom
  4042..4096; `init/src/loader.rs` `limit: 4042` verified;
  lib.rs loader arm `5_260` == live `wc -l` recount.
- Persona rebuild: gcc `-static -nostdlib -ffreestanding
  -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra`
  clean on the touched .c (only the shared door's
  pre-existing unused-helper -Wextra noise, as the sidecar
  records); init sha256 + initramfs newc repack sha256 both
  byte-identical to the recorded values.
- Foreign staged feeds (F-W25FP-REV-3 precedent): `w24 m
  fed gen=0 @exits=1` :9511, `w25fp fed gen=0 @exits=18162`
  :107395, fileio `stq=250` inside `w25fp done` :114018,
  file-mmap `stq=49` inside `w25fm done` :114019 -- inert
  for this lane (the persona opens /dev/ttyS0 only for the
  ECHO-off ioctl and never reads the console).
- Post-checks: `w25sig done` all-six-fields-0 :114015,
  `w25sf done` :114031 immediately before the w25km census.

## Findings

### F-W25KM-REV-1 (m) -- "no prior leg touched the printk ring at all" is falsified

The doc (:38-42) and the TRACK-U row claim "no prior leg
touched the printk ring at all -- the kernel log boundary
(userspace record inject via `/dev/kmsg`, type-1 vs type-2
read cursors, unread-byte vs arena-byte size ops, the
`<pri>[ts] text` syslog record format) was never exercised".

w19-rng-bind's `rng-probe` ran inside the guest with the
`rngprobe` cmdline gate armed (its own committed carrier
`kernel/logs/w19-rng-bind/carrier-release.host-smp1-m768.log`
:16820 shows `rngprobe` on the command line), called
`SYSLOG_ACTION_SIZE_BUFFER` + `SYSLOG_ACTION_READ_ALL`
(`tools/linux-guest/src/rng-probe.c` :226-229), walked the
dumped `<pri>...` record lines and printed the ring's
contents verbatim as `[rngprobe] dmesg:` (carrier :59350+).
`con-probe` opens `/dev/kmsg` (:241). The blanket "at all"
is false, and two of the four enumerated specifics were
exercised before (the arena-byte size op via SIZE_BUFFER;
the record line shape via the dump walk). The genuinely-new
boundary -- `/dev/kmsg` WRITE record inject, the type-2
destructive READ cursor + `SIZE_UNREAD` byte accounting,
byte-exact record verification, the errno doors -- is real
and fully evidenced. Same defect class as F-W24VR-REV-2
(first-claim falsified by the lane's own predecessor
carrier). FIXED state pinned.

Pin: `defect_m_w25km_rev1_first_kmsg_claim_falsified`.

### F-W25KM-REV-2 (n) -- `w25kz dbg pos=` reports the scan-end sentinel

The uncounted diagnostic scans `ti` over `rbuf` comparing 24
bytes (`for (k = 0; k < 24; k++)`, init.c :482-486) against
`W25KM_TOKEN` -- a 23-char string whose array slot 23 is the
NUL terminator. The dump buffer is NUL-free devkmsg text, so
`k == 24` can never hold; the loop always exhausts at `ti =
n - 23` and `pos=` prints the exhaustion bound, not a found
index. On the recorded wire it is accidentally correct:
25366 - 23 = 25343 IS the token's true offset, but only
because the token's record happens to close the buffer; a
single trailing byte would print a wrong pos and a ctx
window that may not even show the token. Uncounted
diagnostic channel (correctly outside the census needles),
so (n). FIXED state pinned.

Pin: `defect_n_w25km_rev2_dbg_pos_scan_sentinel`.

### F-W25KM-REV-3 (n) -- `opn`/`wrt` stage marks emit before the abort check

`w25km opn fd=` (init.c :323-327) emits unconditionally
before `if (fd < 0)` (:328) emits `w25km opn fail` + park;
`w25km wrt n=` (:336-341) emits before `if (!ok_wrt)` (:342)
emits `w25km wrt fail` + park. Same mechanism family as
F-W25SE-REV-2 (m): on an aborted leg the census still counts
the stage (the arm excludes only the separate `<stage>
fail` line). Two mitigations keep this at (n) rather than
the sibling's (m): the counted marks self-describe their
verdict (`ok=0` rides the premature mark -- the sibling's
`w25se get id=-38` carried a bare errno-looking value), and
the doc's claim is verbatim-true as written (it promises
only that "an abort mark can never count as its stage" --
true; the counted mark is the premature stage mark, which
carries its own verdict). An aborted leg remains diagnosable
(census shows ini=1 opn=1 wrt=0..., the fail mark, and ok=0
on the wire). FIXED state pinned for mechanism parity:
emits behind the checks OR the doc discloses the
emit-before-check counting.

Pin: `defect_n_w25km_rev3_opn_wrt_emit_before_check`.

## Checked and waived

- The `w25kz printk-mute` mark never reached the wire
  (count 0): the sidecar discloses it verbatim as the
  expected early-wire class and the `w25kz` prefix exists
  uncounted for exactly this; `w25kz echo-off` landed with
  the `ver1idian` byte-mangle :44341 (disclosed), `w25kz
  mounts=0` :45330 intact. The counted `w25km` marks all
  landed byte-clean.
- The census block in the carrier lacks `w25se done:` /
  `w25ec` prints: the carrier ran on the pre-rebase build
  (the sidecar discloses the mid-lane rebase onto
  `2bc961864` carrying the eventfd-corr + sysv-sem merges);
  the lane's own marks and census are unaffected, and the
  census-machinery presence is a source pin, not a carrier
  claim.
- `su2 t=` counts bounded retry ATTEMPTS (t=1 = first pass
  converged); the doc's "bounded quiet-window retries" is
  loose wording but not falsified.
- `red n=512` equals the `one` buffer's size -- verified a
  real record-length match via the su2 cross-mark delta
  (a-b == 512 == n), not a truncation artifact (a truncated
  read would leave unread > 0 and retry until t=16).
- The `w18` census's `nr=103 seen=1 done=0` / `live nr=103
  ... ax=...ffda` belongs to the syscall-tap leg's own
  sampling (-ENOSYS is the pre-return register stamp), not
  this lane's claim.
- `w18 nr=103` = SYSLOG and the persona's READ_ALL appears
  in the live sample (di=3, si=rbuf, dx=1MiB) -- consistent,
  not a finding.
- The `w25kz dbg` ctx window still surfaces the token on
  this wire despite the dead scan (covered by F-2's (n)).
- `enf` uses `O_RDWR` on the absent node while the doc says
  only "open missing node -ENOENT" -- no flag claim made.

## Defect pins (expected-red until a corr lane)

- `defect_m_w25km_rev1_first_kmsg_claim_falsified`
- `defect_n_w25km_rev2_dbg_pos_scan_sentinel`
- `defect_n_w25km_rev3_opn_wrt_emit_before_check`

Pin file: `kernel/tests/r01a-host/src/r_rev_w25_syslog_kmsg.rs`
(13 green re-derivation pins + review bookkeeping + 3 defect
pins). Evidence slices + source audit + paired suite diff
under `kernel/logs/rev-w25-syslog-kmsg/`; invocation sidecar
`kernel/logs/solo-integration/rev-w25-syslog-kmsg.cmd.txt`.

## Corrective addendum (corr-w25-syslog-kmsg)

Lane `corr-w25-syslog-kmsg` (branch `corr/w25-syslog-kmsg`
off `wave1/integration` @`2125d81f6` -- the tip carrying this
review's own merge) closes all three findings. One fix is
record-domain; two are code fixes inside the vmm_smoke
census-machinery scope (the persona driver
`tools/linux-guest/src/w25-kmsg-init.c` the census counts).
Success-path emitted wire bytes are byte-identical, so no
corrective carrier re-run is owed and the committed carrier
stays the runtime evidence under the frozen pins.

| id | status | closure |
| --- | --- | --- |
| F-W25KM-REV-1 | CLOSED | `docs/tracku/W25_SYSLOG_KMSG.md` and the `| w25-syslog-kmsg |` TRACK-U impl row now name the true first-set: the ring's read side was exercised before (w19-rng-bind's `rng-probe` ran `SYSLOG_ACTION_SIZE_BUFFER` + `SYSLOG_ACTION_READ_ALL` in-guest and streamed the dumped ring lines as `[rngprobe] dmesg:`; `con-probe` opens `/dev/kmsg`), while this lane remains the first guest-side WRITE/consume boundary -- `/dev/kmsg` `O_WRONLY` record inject, the type-2 destructive READ cursor paired with `SIZE_UNREAD` unread-byte accounting, byte-exact record verification, the errno doors. The invariant claims are untouched. |
| F-W25KM-REV-2 | CLOSED | The `w25kz dbg` scan now compares the token's real 23-char length (`tlen` derived by scanning `W25KM_TOKEN`, inner bound `k < tlen`, outer bound `ti + tlen <= n`), so `pos=` derives as the first byte offset where the token actually matches -- 25343 on the committed wire, honestly the token's own offset inside its closing record, no longer the `n - 23` exhaustion sentinel. Emitted line bytes unchanged. |
| F-W25KM-REV-3 | CLOSED | `w25km opn fd=` and `w25km wrt n=` now emit strictly after their abort checks (`fd < 0` / `!ok_wrt` park on the `<stage> fail` mark alone), so an aborted leg posts census=0 on the stage. The arm exclusions stay as guards, no longer load-bearing; the `ok=` self-describing verdicts are unchanged. Success-path emitted bytes unchanged. |

Defect pins:
`defect_m_w25km_rev1_first_kmsg_claim_falsified`,
`defect_n_w25km_rev2_dbg_pos_scan_sentinel`,
`defect_n_w25km_rev3_opn_wrt_emit_before_check` -- all three
flip green on this tree by the real fixes, not by assertion
edits. Zero `kernel/src`/`shared`/`init`/`libveridian`/
`vmm_smoke` bytes in the lane delta; the tools delta is
exactly the w25-kmsg persona (census-machinery scope).
Corr doc `docs/tracku/CORR_W25_SYSLOG_KMSG.md`; sidecar
`kernel/logs/solo-integration/corr-w25-syslog-kmsg.cmd.txt`;
gate logs `kernel/logs/corr-w25-syslog-kmsg/`.
