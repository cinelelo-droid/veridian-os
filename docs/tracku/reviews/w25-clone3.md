# REVIEW w25-clone3 (hostile review lane)

Scope: the merged `w25-clone3` chain (userland lane 48 -- clone3 nr 435
struct-clone-args ABI end-to-end in the guest: bare clone3 + wait4 reap,
CLONE_PIDFD at-clone mint with live-vs-zombie poll contrast, set_tid
pinned-tid triple-proof, CLONE_VFORK suspension, four verbatim -EINVAL
refusal doors, census `w25cl`). Merge point: `eb505a995` on
`wave1/integration`; review tree: `ca48c1a31` (tip at review time, the
integrator's stage_span heal on top). Review-only: zero `vmm_smoke`,
`kernel/src`, `init/src`, or `tools/` bytes authored by this lane.

VERDICT: **PASS -- 0C/0M/0m/0n**

Every load-bearing claim re-derived clean. The one red pin on tip is the
sanctioned frozen-literal supersession class (the armed stage_span band
moved under the integrator's heal -- the pin did its job). The dispatch's
own quoted ABI values were wrong (see EVIDENCE item 8); the lane's code
carries the correct uapi values throughout.

## Verified (re-derived, not trusted)

1. **Census counters decl'd + armed to production UART paths only.**
   `vmm_smoke/src/linux_leg.rs`: thirteen `let mut w25cl_<stage> = 0u64;`
   decls at :13206-13218, immediately after the w25pf_all block; the
   counting arms at :17230-17266 (THR-fed completed-line scan) and
   :22391-22428 (tail-flush `uart.pending()` mirror). Every needle is a
   `contains("w25cl <stage> ")` check WITH the trailing space -- the
   structural-abort token `w25cl fail <stage>` carries the literal "fail"
   before the stage tag, so it can never alias a counted needle
   (`w25cl fail pip` does not contain `w25cl pip `). The two sites are
   disjoint by construction (a byte is either inside a completed line or
   in the pending tail), so no double-count exists. The `w25cl done:`
   print sits at :24496-24521 strictly after the w25pf done block, and
   reports the counters themselves -- never print literals.
2. **Emit-after-check, line by line** (persona
   `tools/linux-guest/src/w25-clone3-init.c`): `ini` emits only behind
   `rc == 1 && getppid() == 0`; `cl3` behind `kid > 0`; `xit` behind
   wait4 rc == kid with `(st & 0x7f) == 0 && ((st >> 8) & 0xff) == 42`;
   `pid` behind `kid2 > 0 && pf_slot >= 0` on the CLONE_PIDFD mint;
   `pl0` behind `p0 == 0 && revents == 0` on the provably-alive
   (pipe-go-gated) child; `go` behind `g == 1` (structural abort prints
   `w25cl fail go` and parks instead of emitting a counted mark);
   `pl1` behind a bounded `tr < 200` poll retry landing `POLLIN` while
   the child is still a zombie (pre-reap exit observation on the
   clone-minted fd -- the real CLONE_PIDFD semantic); `xi2` behind
   wait4 rc == kid2 and xst == 43; `tid` behind the four-way proof
   `kid3 == req && ptid == req && cpid == req && w3 == req`
   (req = 4242; cpid is the child's own getpid() written through a pipe
   by the child itself -- a self-report, not a parent-side inference);
   `vfk` behind `kid4 > 0 && w4 == kid4 && xst == 44`; `ref` behind
   `r1..r4 == -EINVAL` verbatim; `all` is the conjunction of the eleven
   recorded `ok_*` flags. No counted mark can emit before its own
   check; refusal doors child-guard with `w25_exit(0x66)` on the
   PIDFD|THREAD door (a hypothetical success there would share the VM --
   plain exit, not exit_group -- the distinction is deliberate and
   correct) and `w25_exit_group(0x66)` on the others; the ENOSYS/EPERM
   bound (`bound_and_park`, `w25cl bnd` mark) exists at every clone3
   call site and never fired (log `bnd=0`).
3. **Syscall numbers + clone_args ABI vs x86_64 uapi** (door
   `tools/linux-guest/src/w25-clone3-uart.h`): `W25_SYS_clone3 435`,
   `W25_SYS_wait4 61`, `W25_SYS_poll 7`, `W25_SYS_getpid 39`,
   `W25_SYS_exit 60`, `W25_SYS_mount 165`, plus the shared-door
   read 0/write 1/open 2/ioctl 16/pipe 22/exit_group 231 -- all correct.
   `struct w25_clone_args` is the real 11-field 88-byte uapi layout in
   order (flags, pidfd, child_tid, parent_tid, exit_signal, stack,
   stack_size, tls, set_tid, set_tid_size, cgroup). Flag values
   `CLONE_PIDFD 0x00001000`, `CLONE_VFORK 0x00004000`,
   `CLONE_THREAD 0x00010000`, `CLONE_PARENT_SETTID 0x00100000`,
   `SIGCHLD 17`, `EINVAL 22` all verified; `CLONE_ARGS_SIZE_VER0 = 64`
   and `MAX_PID_NS_LEVEL = 32` bounds are the kernel's real check
   constants. Naked `_start` sets call-site parity by hand
   (`andq $-16, %rsp`) before calling `w25_main` -- correct for the
   entry-parity convention.
4. **Every ledger-row number verbatim in the committed log.**
   `kernel/logs/w25-clone3/carrier-release.host-smp1-m768.log`
   (110,312 lines; sha256
   `81bda06d449e4a1a9403ce02fe325e0599a20ca1791a00a7b9991572a6568488`
   matches the TRACK-U row and the auto-emitted `cmd.txt`'s
   `iter1_log_sha256` verbatim; `iter1_terminal_marker=observed`,
   `marker_misses=0`, `exit_status=0`): `ini pid=1 ppid=0` :46771,
   `cl3 kid=46` :48006, `xit st=00002a00 xst=42` :49784,
   `pid kid=47 fd=5` :51168, `pl0 rc=0 ev=0` :52470, `go rc=1` :53609,
   `pl1 rc=1 ev=1 tr=1` :55052, `xi2 st=00002b00 xst=43` :56830,
   `tid rc=4242 ptid=4242 cpid=4242 w=4242 xst=0` :59066,
   `vfk kid=48 w=48 st=00002c00 xst=44` :60978,
   `ref r1..r4=-22` :62801, `all` every field `=1` :65686,
   census `w25cl done: ini=1 cl3=1 xit=1 pid=1 pl0=1 go=1 pl1=1 xi2=1
   tid=1 vfk=1 ref=1 bnd=0 all=1` :110304, teardown :110312. Zero
   `w25cl fail`/`w25cl bnd` marks, zero panic/BUG/Oops. Guest kernel
   `Linux version 7.1.13` buildroot-2026.08 confirmed at :12423;
   carrier record shows host `6.8.0-1061-aws`, nested-VMX-KVM-Intel,
   smp 1, 768 MiB, timeout 3600 -- verbatim with the sidecar.
5. **Union diff is chronological-append clean.** The lane merge
   `eb505a995` window is 114,106 insertions / 1 deletion across 15
   files; in `vmm_smoke/src/linux_leg.rs` the diff is 100% additive
   (148 `+`, 0 `-`): the w25cl decls, THR arms, tail-mirror arms, and
   done print all append strictly after their w25pf counterparts -- no
   w25fn/w25tf/w25pf block disturbed, no arm closer dropped (the
   d55eb9a6b class checked at both sites). `.gitignore` +4 negations,
   TRACK-U +1 row at END, `lib.rs` +22 with the sorted MODS insert
   (after r_w25_chroot_pivot, before r_w25_dns_resolve), the sorted
   ROWS insert (after corr-w25-chroot-pivot, before w25-dns-resolve),
   and the `pub mod r_w25_clone3;` END decl as the file's last line --
   all purely additive.
6. **stage_span reproduces bit-exactly.** Rebuilt the FEATURED union
   ELF on this tree with the verbatim runner RUSTFLAGS
   (`-Tagent.ld --entry=_start -z max-page-size=4096
   relocation-model=static code-model=small --static
   --no-dynamic-linker`, `cargo build -p vmm_smoke --target
   x86_64-unknown-none --release --features w22-virtio-console`):
   `sha256 = d296544daea88132dd747dcd053af5876f8d6a4870ffd9d96245da3b874ea94d`
   -- **byte-identical to the lane clause's recorded lane-tip ELF
   sha256**. `readelf -lW` on that ELF: LOAD filesz 0x07b000 -> 123p,
   0x00e5a0 -> 15p, 0x00a9c8 -> 11p = **149 PT_LOAD pages
   (123+15+11)**, +16 stack + DDENV = **demand 166**, band end
   3888+166 = **4054**. The lane's measure reproduces exactly and the
   integrator's re-aim 4053 -> 4054 at `ca48c1a31` is the correct
   value. The lane's recorded `3888..4059 HELD` rode the armed band
   that was itself over-provisioned (inherited from the timerfd+pidfd
   union's vaddr-span measure, healed 4053 by the rev-pidfd F-M-1
   clause): the lane's statement "the recorded band still contains the
   real demand" is literally true (4054 < 4059, never under -- no
   denial class), the lane disclosed the middle-LOAD 21 -> 15
   discrepancy inside its own clause, and the superseding arm landed
   integrator-side per convention. Provenance chain at
   `init/src/loader.rs:2804` carries both clauses verbatim.
7. **Evidence chain reproduces byte-identically.** Rebuilt the persona
   with the pack script's flags (`-static -nostdlib -ffreestanding
   -fno-stack-protector -fno-pie -no-pie -Os -Wall -Wextra`): init
   binary 10,824 bytes, sha256
   `35aa2190583c49e134994ffc061482f06d3a96635d5ec57eca75da770ad449c2` --
   identical to the sidecar's recorded value. The only `-Wextra` noise
   is the shared door headers' pre-existing unused-helper set, exactly
   as disclosed. Pack script committed mode `100755`, newc cpio packer.
8. **Refusal doors verified on the live host kernel.** This box runs
   `6.8.0-1061-aws` -- the exact host kernel the carrier `cmd.txt`
   records. A direct clone3 probe reproduces the recorded verdicts:
   `CLONE_PIDFD|CLONE_THREAD` -> errno 22 (EINVAL); `size=8` -> EINVAL;
   `set_tid_size=33` -> EINVAL; `stack` set with `stack_size=0` ->
   EINVAL. And the sidecar's dev-time disclosure checks out in the
   most adversarial way: `CLONE_PIDFD|CLONE_PARENT_SETTID` genuinely
   minted a legal child (rc>0, a real fd in *pidfd, a real tid in
   *parent_tid) -- the door is legal on real kernels, so the lane's
   re-aim to the guaranteed-illegal `PIDFD|THREAD` pair and its
   child-guard design are both verified necessary and verified
   correct, not assumed. `set_tid` on this host returns EPERM for a
   container-scoped uid (CAP_CHECKPOINT_RESTORE outside the guest's
   init caps) -- consistent with the bound arm's design; the guest-side
   4242x4 result is what's committed in the log.
9. **Pins.** `kernel/tests/r01a-host/src/r_w25_clone3.rs` (9 tests)
   run paired from /tmp with the suite's stack env: **8 pass / 1
   fail** at `ca48c1a31`. The red is `stage_span_reaimed` asserting
   `limit: 4059` -- expected-red (see below). All other pins
   (machinery needles, init wiring, carrier-log proof with field-exact
   needles, census honesty singleton counts, docs, sidecar,
   bookkeeping, scope-zero-frozen-bytes) hold on the merged tip.
10. **Bookkeeping admits + gates.** TRACK-U row `| w25-clone3 |`
    carries only numbers verbatim in the log or reconstructable from
    source. `bash tools/check-abi-freeze.sh` at tip: PASS (bound proof
    @ 3553a7e24ba7, amendment-backed drift 8 rows / 1 marker,
    provenance walk empty, frozen surface identical) -- real exit 0 on
    this branch. Gate diff `gate/{base,head}.failed.txt` (818 -> 851):
    comm -13 yields exactly the 33 names the sidecar classifies
    verbatim (committed-delta scope/record pins, n-AM24-5 class,
    expected-red on the next lane's arrival); comm -23 yields 0
    healed. Pack-mode, persona build, ABI, and ASCII gates all
    reproduce on this tree.

## Adversarial pass (a)-(f)

- **(a) Census fabrications: none.** Every `w25cl_*` counter sits
  behind a real needle check on wire-executed uart data; the persona
  emits each mark only after its own rc check; singleton raw counts
  per stage match the census fields; `bnd` counts the honest-bound
  mark and reads 0 (the bound never fired). No print-literal counting
  anywhere.
- **(b) Dropped arms/closers: none.** Lane diff is 100% additive in
  linux_leg.rs; sibling census blocks (w25fn/w25tf/w25pf) are
  byte-identical before and after; union is chronological-append
  ordered.
- **(c) Stolen attribution: none.** The w25pf census in the committed
  log reports its own 16 fields at 0 (its persona is not in this
  image); `w25cl` marks keep their own prefix; the `w25qz` hush marks
  are the pidfd persona's own uncounted channel as disclosed (6 hits
  each in both personas' sources); the pidfd-poll contrast rides the
  clone3-minted fd (a different mint path than w25-pidfd's
  pidfd_open), and the ledger row credits the sibling
  ("identical descriptor semantics to w25-pidfd's pidfd_open mint").
- **(d) Claim-vs-code mismatch: none found.** The triple-proof set_tid
  claim verifies with all four reads = 4242 at :59066 (clone3 rc,
  *parent_tid writeback, the child's self-reported getpid via pipe,
  wait4 reaped pid) plus xst=0. The four refusal doors all read -22
  verbatim at :62801 and were independently reproduced as EINVAL on
  the live kernel (item 8). The sidecar's PIDFD|PARENT_SETTID
  legality disclosure is verified true on kernel 6.8.
- **(e) Unsatisfiable pins: none beyond the sanctioned supersession.**
  8/9 green; the one red is the frozen-literal class (below).
- **(f) stage_span honesty: verified, with the supersession
  documented.** Lane measured 149 pages/demand 166 correctly (item 6
  reproduces both the numbers and the recorded ELF sha256
  byte-identically); its "4059 HELD" documented the armed band that
  was already known over-provisioned (and disclosed as such in the
  same clause's parenthetical); the integrator's heal to 4054 is the
  convention-correct value, reproduces on this box, and supersedes
  per the F-M-1 correction chain.

## EXPECTED-RED (disclosed, not findings)

`r_w25_clone3::tests::stage_span_reaimed` is red at `ca48c1a31`:
`loader limit 4059 missing (the armed band moved)`. The pin asserts
the lane-tip armed literal `limit: 4059`; the integrator's
convention-heal superseded it to `4054` in the same merge. Frozen
literal vs moved arm -- the sanctioned class (the pin even carries
the "armed band moved" failure text by design). Verified the pin's
other two assertions still hold on tip (`Re-aim (w25-clone3, FEATURED
re-measure)` clause present, `149 PT_LOAD pages (123+15+11)` present
and true). Also in the same class: the 33 committed-delta scope pins
newly red on this lane's arrival (classified verbatim in the
sidecar), and -- on this review branch itself -- the same foreign-lane
scope-guard attrition class as on every review lane.

Gates this review ran at tip: `cargo test --lib r_w25_clone3` 8/9;
`bash tools/check-abi-freeze.sh` PASS; `cargo build -p vmm_smoke
--target x86_64-unknown-none --release --features w22-virtio-console`
PASS (the measured ELF); persona gcc rebuild byte-identical.

## REVIEW-BOUNDED (runtime-dependent claims)

`/dev/kvm` and qemu-system-x86_64 exist on this VM, but the carrier
payload `target/linux-guest/bzImage` (linux 7.1.13 via
buildroot-2026.08) is not present; the from-scratch buildroot build
was started on this branch and was still in flight at write-up. The
claims below are verified structurally (source + recorded log +
live host-kernel syscall probes + byte-identical evidence
reproduction) but not re-executed under KVM by this lane:

- the persona's COM1 mark emission under the real KVM carrier;
- the guest-clock racing claim behind the `pl0`/`pl1` field values
  (the pipe-go gate makes the mechanism race-free by construction;
  the recorded `tr=1` retry count is consistent);
- the recorded log's own provenance (line count + sha256 verified;
  the file is the lane's artifact, not regenerated here).

If the in-flight buildroot completes before this PR lands, the
carrier re-run result will be appended below this line; otherwise
these stand marked REVIEW-BOUNDED per the lane contract.

## Disposition

PASS. No census fabrication, no dropped arms, no stolen attribution,
no claim-vs-code mismatch on evidence values, no unsatisfiable pins
beyond the sanctioned supersession, and the stage_span chain now
verifies end-to-end (lane measure correct and byte-reproducible;
inherited armed number disclosed as stale in-clause; integrator heal
correct). The dispatch's own ABI errata (CLONE_PARENT_SETTID quoted
as 0x80, CLONE_SET_TID quoted as 0x20 -- real uapi is 0x00100000 and
set_tid is field-driven with no flag bit) land on the dispatch side,
not on the lane: the lane's header carries the correct values.

Review-lane bookkeeping: findings-only per contract -- no pin file,
no TRACK-U row, no lib.rs admits; lane record at
`kernel/logs/solo-integration/rev-w25-clone3.cmd.txt`.
`r_w25_clone3` is 8/9 green on tip with the one sanctioned red.
abi-freeze: PASS.
