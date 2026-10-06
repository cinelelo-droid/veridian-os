# REVIEW w25-scm-rights (hostile review lane)

Scope: the merged `w25-scm-rights` chain (the first dedicated
SCM_RIGHTS fd-passing e2e leg: socketpair(AF_UNIX, SOCK_DGRAM),
sendmsg/recvmsg ancillary cmessages -- multi-fd cmsg, send-side
multi-cmsg coalescing, MSG_CMSG_CLOEXEC, the level-gate silent
drop, MSG_CTRUNC, unknown-type -EINVAL; census `w25sr`). Merge
point: `d4acb3a8b` on `wave1/integration` (parents `b0484eaf2`
integration / `b1873c44d` fused lane tip; lane branched off
`8b6624299`, impl tip `60c4f71fa`, fuse merge `08a5804c6`).
Review tree: `d4acb3a8b` itself. Review-only: no `vmm_smoke`,
`kernel/src`, `init/src`, `tools`, or impl-pin edits were made
by this lane.

VERDICT: **REVISE -- 0C/0M/0m/3nn**

Three nits, all record-honesty defects in the sidecar: a stale
init-ELF sha that does not match the packed artifact, a
fabricated `cl=40` read-out on the coalescing mark, and an
"every counter 0" foreign-census sweep falsified by the
device-ambient `w25rtc` counters. Every load-bearing claim
re-derived clean: merge identity + exact 13-file scope, all
nineteen sidecar needle offsets byte-exact, every mark field
decode verbatim, emit-after-check line by line, the census
machinery (20 decls / 17 arms x2 sites / dec_field x3 / done
print order), the persona door ledger (7 sendmsg / 6 recvmsg /
2 fcntl / 1 socketpair), the pack script mode + byte-exact
cpio reproduction, the stage_span armed cell + both clause
measures re-derived by independent rebuild, and the
host-kernel coalescing probe reproduced on this box.

## Verified (re-derived, not trusted)

1. **Merge identity + scope.** `git rev-list --parents` on
   `d4acb3a8b` gives parents `b0484eaf2` + `b1873c44d`; subject
   `Merge pull request #555 from cinelelo-droid/feat/w25-scm-rights`.
   The lane-authored window `8b6624299..60c4f71fa` (pre-fuse
   base -> impl tip) touches zero kernel/src/shared/libveridian
   bytes; the merge-side window `b0484eaf2..d4acb3a8b` adds
   exactly the thirteen sanctioned files (.gitignore, TRACK-U,
   lane doc, loader.rs armed-cell clause, sidecar, carrier
   .log+.cmd.txt, lib.rs, impl pins, pack script, persona .c,
   door .h, linux_leg.rs). The lane's only init/src edit is the
   armed-cell mega-clause (comment text + the `limit:` literal).
   The fused tip legitimately carries foreign kernel/src bytes
   (w25-ept-fixes' vmx.rs/vm.rs) -- the lane-authored window is
   the honest scope measure.
2. **Carrier identity.** `carrier-release.host-smp1-m768.log`:
   97,383 lines, sha256
   `5ef70d3360cdce7261e31a98eaf28c3dda1967c85d9da8d95267430a8fefc967`
   == the `.cmd.txt`'s `iter1_log_sha256`; terminal marker
   `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT` is the
   last line (:97383); `iter1_terminal_marker=observed`,
   `marker_misses=0`, `exit_status=0`.
3. **All nineteen sidecar needle offsets byte-exact.** The
   `w25rz` hush preamble (:30318 printk-mute rc=1, :31234
   echo-off n/a, :32005 mounts=0) then the sixteen counted
   `w25sr` marks in wire order: ini :33063 -> sp :34099 ->
   fdp :35267 -> snd :36236 -> rcv :37492 -> off :38704 ->
   clf :39696 -> tfd :41018 -> nxh :42670 -> cex :43882 ->
   drp :45160 -> trn :46151 -> bad :47077 -> cls :48069 ->
   cnt :49170 -> all :51901 -> census `w25sr done:` :97375.
   Every mark is a singleton; zero `w25sr bnd ` occurrences
   (the refusal door never fired).
4. **Field decodes.** ini pid=1 ppid=0; sp a=3 b=4 rc=0;
   fdp fd=5 rc=3 dat=Lin (offset parked at 3); snd rc=1 f=5;
   rcv rc=1 g=6 cl=24 cmsg=1 (fresh fd, CMSG_SPACE(4)=24);
   off pre=Lin dat=ux rc=2 (shared-offset continuation);
   clf cl=0 rc=1 (the description outlives the sender's fd);
   tfd rc=1 g2=8 g3=9 nv=1 eq=1 (one cmsg, two fds, distinct
   descriptions); nxh snt=2 rc=1 ncm=1 g4=12 g5=13 rd=Li nv=1
   (two 1-fd cmsgs coalesce into ONE); cex rc=1 g=15 fl=1 nl=0
   (per-receive FD_CLOEXEC, plain install clean); drp snt=1
   rc=1 cl=0 cmsg=0 (IPPROTO_TCP level gate, silent drop);
   trn rc=1 fl=8 (MSG_CTRUNC verbatim); bad rc=-22 (unknown
   type -EINVAL verbatim); cls n=16 cl=0 (sixteen owned fds);
   cnt sm=7 rm=6 rf=6; all-ones aggregate.
5. **Emit-after-check, line by line.** Every `w25sr <stage>`
   emit block is preceded by its `ok_*` verdict computation;
   every failure path parks through `bound_and_park` (the only
   `w25sr bnd st=` producer). The persona counts its own doors
   verbatim: `sm == 7 && rm == 6 && rf == 6` at init.c:668;
   cls_set names exactly the 16 owned fds (f closed earlier at
   the clf door); hush's printk/ttyS0 fds close inside hush()
   and are not counted.
6. **Census machinery** (`vmm_smoke/src/linux_leg.rs`): the
   `w25sr_dec_field` helper :11095; 20 counter decls
   :13744-13766 (17 stage + sm/rm/rf ledgers); 17 unguarded
   `contains("w25sr <stage> ")` arms at the THR-line drain
   :18521-18573 AND a byte-identical set in the tail-flush
   pending-line mirror :24407-24460; sm/rm/rf dec_field parses
   at both sites; `w25sr done:` print :27116 after w25it
   (:27043) and w25uf (:26994) in source order. No `fail`
   guard anywhere (marks emit post-check, so none is needed).
7. **Persona door inventory.** 7 `w25_sendmsg(a` sites (snd
   :266, tfd :364, nxh :438, cex :501, drp :548, trn :585, bad
   :619); 6 `w25_recvmsg(b` sites (rcv :290, tfd :370, nxh
   :444, cex :506 with MSG_CMSG_CLOEXEC, drp :554, trn :595);
   2 `w25_fcntl` checks (:517 g6 F_GETFD, :518 g F_GETFD
   contrast); 1 socketpair (:223). The uart.h ABI binds the
   real x86_64 constants (sendmsg=46, recvmsg=47,
   socketpair=53, fcntl=72; SOL_SOCKET=1, SCM_RIGHTS=1,
   IPPROTO_TCP=6, MSG_CMSG_CLOEXEC=0x40000000, MSG_CTRUNC=0x8;
   CMSG_HDR=16, LEN4=20, LEN8=24, SPACE4=24, SPACE8=24, X2=48).
8. **stage_span chain.** Armed cell `base: 3888, limit: 4067`
   on the mega-clause :2804. Lane clause verbatim: 160 PT_LOAD
   (134+15+11) = demand 177, band 3888..4065, limit 4064->4065,
   sha ad5e3a2aa7f1...; integrator supersession clause: 162
   PT_LOAD (135+16+11) = demand 179, band 3888..4067, limit
   4066->4067, sha 4a9e7c6a8a32... Independent rebuilds this
   session reproduce all three shas byte-exact: lane base
   `57ea3bd01396` (133+15+11=159), lane tip `ad5e3a2aa7f1`
   (134+15+11=160), merged tip `4a9e7c6a8a32` (135+16+11=162).
   Band capacity 179 = demand 179, fence headroom 4067..4096
   untouched. The aborted-first-pass record is honest: the
   armed cell denied staging demand 177 vs band ..4064 and the
   lane re-aimed before relaunching (the guard doing its job).
9. **Pack + persona.** `pack-w25-scm-rights-initramfs.sh` git
   mode 100755; verbatim re-run on this tree emits cpio sha256
   `1c300c3e...` BYTE-EXACT vs the recorded value -- the
   persona + toolchain + packer are provably the lane's own.
   The cpio embeds init sha256 `40d98707...` (see F-1).
10. **Host-kernel probe.** On this box (Linux 6.8.0-1061-aws):
    one sendmsg carrying TWO consecutive 1-fd SCM_RIGHTS cmsgs
    arrives as ONE cmsg -- ncmsgs=1, controllen=24,
    cmsg_len=24 (CMSG_LEN(8)). The coalescing verdict is
    real-kernel-true. Evidence:
    `kernel/logs/rev-w25-scm-rights/host-probe.txt`.
11. **Foreign census state.** 61 `w25*` done lines; `w25it
    done:` absent (lane-tip binary predates its arms --
    disclosed); `w25mf` prints its -1 never-staged sentinels
    verbatim (disclosed); `w25ux`/`w25xa`/`w25uf` all-zero
    (honest); `w25rtc` carries nonzero device-ambient counters
    (idx=32 drd=30 dwr=2 uip=6) -- see F-3.
12. **Bookkeeping.** TRACK-U row `| w25-scm-rights |` present
    with the accurate door inventory; lib.rs MODS/ROWS sorted
    admits + END decl; .gitignore +2 negations; all authored
    files ASCII-clean; `successor_admits` holds for both the
    decl and the ledger row.

## Findings

- **F-W25SR-REV-1 (nn)** -- the sidecar's `init ELF sha256
  d2cded30...` is a stale needle. Re-running the verbatim pack
  invocation on this tree emits init sha256
  `40d9870703b81b58bdd4680fdb3e4cd6cda07f7fca914ccb03bd78d8c32275c0`
  and reproduces the recorded cpio sha `1c300c3e...`
  byte-exact -- the cpio embeds the 40d98707 init, so the
  recorded `d2cded30` belongs to a pre-final persona build,
  never the packed artifact. (Record-honesty nit; the byte-exact
  cpio makes it provable.) Expected-red pin:
  `defect_1_w25sr_rev1_sidecar_init_sha_stale`.
- **F-W25SR-REV-2 (nn)** -- the sidecar's nxh read-out
  parenthetical `cl=40 = CMSG_SPACE(8)` is fabricated: the
  `w25sr nxh` mark carries no `cl` field at all; the persona's
  own ABI declares `W25_CMSG_SPACE8 = 24`; and the host-kernel
  probe measures the received `msg_controllen` at 24 (one
  coalesced cmsg, cmsg_len=24). Even the claim's own terms are
  wrong twice -- there is no 40-byte control receipt and
  SPACE(8) is 24, not 40. Expected-red pin:
  `defect_2_w25sr_rev1_nxh_cl40_fabricated`.
- **F-W25SR-REV-3 (nn)** -- the sidecar's foreign-census sweep
  claims every `w25**` census counter is 0 (with `w25mf`'s -1
  sentinels disclosed). `w25rtc` is undisclosed-nonzero:
  `idx=32 drd=30 dwr=2 uip=6` -- the RTC census counts
  device-ambient boot accesses, not persona marks, so "the wire
  never saw their marks" does not cover it. Expected-red pin:
  `defect_3_w25sr_rev1_rtc_ambient_undisclosed`.

## Gates

- `vmm_smoke` check: the pin file + lib admits compile inside
  the r01a-host suite (head leg below).
- Paired r01a-host suite (cd /tmp, RUST_MIN_STACK=16777216,
  R01A_HOST_REPO_ROOT=<wt>, per-leg CARGO_TARGET_DIR):
  base (detached d4acb3a8b~1-side worktree) 11341 passed /
  871 failed / 19 ignored; head (this lane's tip) -- see
  suite-comm.txt / suite-failed-diff.txt for the verbatim
  head-only red set (expected: the three defect_* pins + own
  bootstrap reds healed on the second pass + ambient
  committed-delta reds).
- `bash tools/check-abi-freeze.sh`: verbatim tail below /
  abi-freeze.txt.
- `rustfmt --edition 2021` on r_rev_w25_scm_rights.rs: clean.
- US-ASCII scan on all authored files: clean.

## Evidence

`kernel/logs/rev-w25-scm-rights/`: evidence-slices.log
(verbatim mark slices + census + foreign state), source-audit.log
(persona door sites + census machinery line numbers + stage_span
clause text), pack-rerun.txt (verbatim pack output + measured
shas), host-probe.txt (the real-kernel coalescing probe),
stage-span-measure.txt (the three rebuilds), base-failed.txt /
base-suite.log / head-failed.txt / head-suite.log /
suite-comm.txt / suite-failed-diff.txt (the paired suite legs),
abi-freeze.txt (the freeze tail).

## Corrective addendum (corr-w25-scm-rights)

Closed lane-side by `corr/w25-scm-rights` (PR
`corr-w25-scm-rights: x3` base `wave1/integration`); every
fix lands on the impl sidecar
`kernel/logs/solo-integration/w25-scm-rights.cmd.txt` at
exactly the flagged sites -- the defect pins assert the
FIXED states verbatim and flip green on that branch.
Zero kernel/src, shared, libveridian, vmm_smoke, init, pm,
or tools bytes were touched; this review doc's findings
stand verbatim (this section is append-only). The lane's
own re-derivations reproduce the review's measurements:
the pack re-run on the corr tree emits init sha256
`40d9870703b81b58bdd4680fdb3e4cd6cda07f7fca914ccb03bd78d8c32275c0`
and the recorded cpio sha `1c300c3e..` byte-exact, and the
host-kernel 2-cmsg coalescing probe re-compiled and re-run
on the corr box again measures msg_controllen 24 with one
cmsg of cmsg_len 24.

| id | status | closure |
|----|--------|---------|
| F-W25SR-REV-1 | CLOSED | the sidecar now records the verbatim pack-emitted init sha256 `40d98707..` and keeps the stale `d2cded30..` only inside an explicit correction note |
| F-W25SR-REV-2 | CLOSED | the nxh read-out records ncm=1 with no cl field and the received msg_controllen 24 = CMSG_LEN(8) (one coalesced 2-fd cmsg, host-probe verbatim); the fabricated control-length claim is gone |
| F-W25SR-REV-3 | CLOSED | the foreign-census sweep now scopes the zero-claim to mark-driven counters and names w25rtc's device-ambient counters (`idx=32 drd=30 dwr=2 uip=6` verbatim) next to the disclosed w25mf -1 sentinels |

Defect pins: `defect_1_w25sr_rev1_sidecar_init_sha_stale`,
`defect_2_w25sr_rev1_nxh_cl40_fabricated`,
`defect_3_w25sr_rev1_rtc_ambient_undisclosed` in
`kernel/tests/r01a-host/src/r_rev_w25_scm_rights.rs` -- all
three green on the corr branch (paired base-vs-head suite
comm, verbatim under `kernel/logs/corr-w25-scm-rights/`).
