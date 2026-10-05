# REVIEW w25-timerfd (hostile review lane)

Scope: the merged `w25-timerfd` chain (userland lane 46 -- timerfd_create +
timerfd_settime + timerfd_gettime syscall extraction with a poll/sleep timer
cadence end-to-end, census `w25tf`). Merge point: `e641cfbad` on
`wave1/integration`; review tree: `b8d9b4c17` (tip at review time, the
w25-pidfd union + integrator heal on top). Review-only: no `vmm_smoke`,
`kernel/src`, `init/src`, or pack-script edits were made by this lane.

VERDICT: **REVISE -- 0c/0M/1m/2n**

One minor finding (the lane's pack script is committed non-executable, so the
recorded carrier-build invocation cannot be replayed verbatim) and two nits.
Every load-bearing claim otherwise re-derived clean: census arms are armed to
production UART-line paths only, emit-after-check holds line by line, every
number in the ledger row appears verbatim in the recorded carrier log, the
disclosed w25fn `}`-drop repair is real and intact on tip, and the lane's own
sha256 evidence chain (persona binary + initramfs cpio) reproduces
byte-identically from committed source.

## Verified (re-derived, not trusted)

1. **Census counters, decls, arms.** `vmm_smoke/src/linux_leg.rs`:
   `let mut w25tf_{ini,tcr,one,per,gtm,abs,dis,inv,all} = 0u64;` at
   :13159-13167. Nine `if uart.line(n).contains("w25tf <stage> ") { += 1 }`
   arms in the completed-line scan at :17114-17142 and a byte-identical mirror
   on the pending partial line in the tail-flush at :22232-22263. Both sites
   sit on the real uart line path (site 1 scans completed lines, site 2 scans
   the single pending line under `uart.pending() > 0`); the two sets are
   disjoint by construction (a line is either completed or pending), so no
   double-count exists. The `tcr` arm carries the `&& !contains("tcr fail")`
   exclusion at both sites (:17117-17118, :22239-22241) -- the abort mark
   `w25tf tcr fail` never counts, matching the pin's windowed check and the
   recorded zero.
2. **Emit-after-check, line by line** (persona
   `tools/linux-guest/src/w25-timerfd-init.c`): `init` announces after
   `hush()` under the uncounted `w25tz` prefix; `tcr` aborts to
   `w25_mark("...w25tf tcr fail\n")` + `park()` on `tfd < 0` so the counted
   `w25tf tcr fd=... rc=1` line can only emit post-check (`rc=1` is a verdict
   literal, not a leaked rc); `one` = 50ms one-shot, poll(5000)/read/drain,
   counted line carries `ev/n/exp/dr/ok` only after all four checks; `per` =
   10/20ms periodic + 50ms sleep + disarm + drain with `exp >= 2` bound;
   `gtm` = gettime issued as the adjacent syscall to the 60s arm (no emit
   between); `abs` = TFD_TIMER_ABSTIME at now-1s + bounded poll(5000); `dis`
   = 60s arm, `it_value = 0` disarm, `-EAGAIN` read, silent poll(150); `inv`
   = settime on a `/dev/null` fd + timerfd_create(clockid 999), both `-EINVAL`;
   `all` aggregates the six `ok=` fields. No counted mark can fire before its
   own rc check; no mark is unreachable by construction.
3. **Syscall numbers** (`tools/linux-guest/src/w25-timerfd-uart.h`):
   `W25_SYS_timerfd_create 283`, `W25_SYS_timerfd_settime 286`,
   `W25_SYS_timerfd_gettime 287`, `W25_SYS_poll 7`, `W25_SYS_clock_gettime
   228` -- all correct against x86_64 uapi; `TFD_NONBLOCK 0x800`,
   `TFD_CLOEXEC 0x80000`, `TFD_TIMER_ABSTIME 1`, `EAGAIN 11`, `EINVAL 22`,
   8-byte `pollfd`, `itimerspec` layout -- verified.
4. **Evidence chain reproduces byte-identically.** Rebuilt the persona from
   committed source with the pack script's gcc flags: init binary sha256
   `ce560a6f9f27bc136269312b86547d424b65d1b8f271fe8b4bd932336fa0d1d5` --
   identical to the sidecar's recorded value. Running the pack script (via
   `bash`, see F-1) produced initramfs cpio sha256
   `3759d835a74b478e31b0fa4f85d00afed76d6e6653348fde1ad9e987b767c040` --
   identical to the sidecar's recorded value. The recorded carrier log
   `kernel/logs/w25-timerfd/carrier-release.host-smp1-m768.log` is 105,662
   lines, sha256 `9415abb4...4a5de2`, matching the sidecar and ledger.
5. **Host-kernel strace of the built persona** re-derived every syscall's
   args and rcs without a KVM run: `timerfd_create(CLOCK_MONOTONIC,
   TFD_NONBLOCK|TFD_CLOEXEC) -> 3`; 50ms one-shot -> POLLIN at expiry, read
   exp=1, drained read -EAGAIN; 10/20ms periodic -> coalesced read exp=3
   (host-side sleep; guest recorded exp=6, `>= 2` bound honest); gettime on
   the armed 60s timer returned remaining 59.999935s (guest recorded
   59.999998s); ABSTIME arm at now-1s rc=0 then POLLIN + exp=1 on next tick;
   it_value=0 disarm -> read -EAGAIN + bounded poll silent; settime on
   /dev/null fd and timerfd_create(999) both -EINVAL. The `w25tf`/`w25tz`
   mark emission itself is ioperm-gated (guest-only) and was not re-executed
   on the host -- see REVIEW-BOUNDED.
6. **Ledger row** `TRACK-U-NATIVE-USERLAND.md` `| w25-timerfd |`: every cited
   line number and value verified verbatim against the recorded log --
   garbled hush disclosures at :43188 (`w25tcz prhintk-omute`, pre-mute byte
   loss, uncounted) and :44360 (`w25tz echo-off rc=0`, `v -> 1` garble),
   mounts :45349, stage marks :46792/:47953/:49829/:51673/:53637/:55589/
   :57325/:58790/:61045, census `[vmm_smoke] w25tf done: ini=1 tcr=1 one=1
   per=1 gtm=1 abs=1 dis=1 inv=1 all=1` at :105655, exit at :105662, zero
   `w25tf tcr fail`, zero panic/BUG/Oops/vec=0xd, timeout_s=3600, marker
   misses 0, exit_status 0. Wire order init < tcr < one < per < gtm < abs <
   dis < inv < all < census confirmed in the log.
7. **Prefix collision check.** The garble fragments (`w25tcz`, `w25tz`) and
   the census print's own `w25tf done:` tail cannot match any
   `w25tf <stage> ` needle (no stage named `done`; `w25tcz`/`w25tz` are not
   `w25tf `). No stolen attribution: nothing else in the tree emits `w25tf`
   marks, and the census arms live on the VMM's uart receive path, not on
   print literals.
8. **w25fn `}`-drop disclosure verified and repaired.** At `d55eb9a6b` the
   union result dropped 12 of 13 own-indent arm-closing `}`s at the
   completed-line site and 12 of 13 at the tail-flush site (the last arm's
   closer is shared with the enclosing block -- the "EVERY" wording in
   `cmd.txt:168` is loose, see N-1); the nested residue made every deeper
   w25fn arm unreachable (semantic break, not just brace loss). On tip,
   both sites carry all 13 arms `if { ... }`-closed, byte-identical to the
   fanotify lane head `cb811a180`. The merge's own clause at
   `init/src/loader.rs:2804` records the drop + verbatim repair
   ("a resolve-side repair the union owes, disclosed not authored").
9. **Pin module state on tip** (`kernel/tests/r01a-host/src/r_w25_timerfd.rs`,
   run via the built test binary with `R01A_HOST_REPO_ROOT` on this branch):
   7/8 green. `stage_span_reaimed` red on the `limit: 4052` needle --
   `init/src/loader.rs:2804` now reads `limit: 4059` after the integrator's
   w25-timerfd+w25-pidfd union re-measure (`154 PT_LOAD pages (122+21+11) =
   demand 171, band 3888..4059`, clause chain records both the lane's 164/
   4052 measure and the union's 171/4059 re-derivation verbatim). Sanctioned
   superseded-armed-literal expected-red, integrator-owned, same class the
   lane itself disclosed for `limit: 4051` -- not a defect.
10. **lib.rs wiring** (`kernel/tests/r01a-host/src/lib.rs`): `"r_w25_timerfd"`
    in MODS at :12451 (sorted after `r_w25_tcp_listen`), `"| w25-timerfd |"`
    in ROWS at :13490 (sorted after `| w25-tcp-listen-rev |`), END decl block
    at :24797-24807 carrying the lane comment and `/* Re-aim (w25-timerfd):
    this lane's END decl */` -- all three admits present and ordered.
11. **Union compile-clean on tip**: `cargo build -p vmm_smoke --target
    x86_64-unknown-none --release --features w22-virtio-console` with the
    runner's exact RUSTFLAGS succeeded on this branch (684,280-byte ELF) --
    the merged leg, w25fn repair and all, builds under the recorded carrier
    flags.
12. **Paired-suite arithmetic** in the sidecar's SECOND PASS: base
    `d55eb9a6b` 10,891 tests / 809 failures; head 10,926 / 843; +36 head-only
    failures enumerated in `comm-head-only.txt`, 2 healed in
    `comm-healed.txt` -- verified against the carried list files.
13. **Scope claim**: the lane diff touches only `.gitignore`,
    `TRACK-U-NATIVE-USERLAND.md`, `docs/`, `init/src/loader.rs` (the re-aim
    clause comment + limit literal), `kernel/logs/`, `kernel/tests/`,
    `tools/linux-guest/`, `vmm_smoke/` -- zero `kernel/src`/`shared/`/
    `libveridian` bytes, as the ledger asserts.

## Findings

- **F-W25TF-REV-1 (minor)** -- `tools/linux-guest/pack-w25-timerfd-initramfs.sh`
  is committed mode `100644`; every other `pack-w25-*-initramfs.sh` in
  `tools/linux-guest/` is `100755` (the only sibling exception is
  `pack-ext-smp-concurrency-initramfs.sh`, another lane's file, same defect
  class). The sidecar's recorded carrier invocation
  (`kernel/logs/solo-integration/w25-timerfd.cmd.txt:123-124`) invokes the
  script by path -- `tools/linux-guest/pack-w25-timerfd-initramfs.sh
  target/linux-guest/initramfs.cpio` -- which fails on the committed tree
  with `Permission denied` (reproduced on this branch). The evidence itself
  is unaffected: running `bash tools/linux-guest/pack-w25-timerfd-initramfs.sh`
  reproduces both recorded sha256s byte-identically. Impact is confined to
  verbatim replay of the recorded invocation; the fix is `chmod 755`, not
  this lane's to make.

## Nits (n, informational)

- **N-1** -- `cmd.txt:168-170` says the union "dropped EVERY w25fn
  arm-closing `}` at BOTH census sites -- twelve unclosed `if` arms".
  Measured: each site has 13 arms; 12 own-indent `}`s were dropped per site,
  the last arm's closer being shared with the enclosing block's `}`.
  "Twelve unclosed `if` arms" is exact per site; "EVERY" is loose for the
  thirteenth arm. Substance fully verified -- repair intact on tip.
- **N-2** -- `r_w25_timerfd.rs:352` asserts the gettime remaining-seconds
  field `rem_s >= 0 && rem_s <= 59` while its own panic text and the
  mechanism's contract are `(0, 60]`. A valid run could theoretically print
  `s=60` if the guest clock had not ticked between arm and gettime; the
  bound is over-tight by construction but vacuous against the committed log
  (`s=59 ns=999998535`). Recorded for the corrective ledger, not blocking.

## REVIEW-BOUNDED (runtime-dependent claims)

`/dev/kvm` exists on this VM, but the carrier payload
(`target/linux-guest/bzImage`, linux 7.1.13 via buildroot-2026.08) is not
present; a from-scratch buildroot kernel build was started on this branch
and was still in flight at write-up. The claims below are verified
structurally (source + recorded log + host-kernel strace of the syscall
chain) but not re-executed under KVM by this lane:

- the persona's COM1 mark emission under real KVM (ioperm + outb path);
- the guest-clock `~6000x` racing claim embedded in the `gtm`/`per`
  field values (host strace independently reproduced the mechanism:
  adjacent-syscall gettime, coalesced expirations);
- the recorded log's own provenance (line count and sha256 verified; the
  file is the lane's artifact, not regenerated here).

If the in-flight build completes before this PR lands, the carrier re-run
result will be appended below this line; otherwise these stand marked
REVIEW-BOUNDED per the lane contract.

## Disposition

REVISE on F-1 alone: a one-bit chmod closes the only defect; N-1/N-2 are
wording/bound polish that fit the same corrective commit. No census
fabrication, no dropped arms remaining, no stolen attribution, no
claim-vs-code mismatch on evidence values, no unsatisfiable pins beyond the
one sanctioned supersession. The merge is trustworthy for load-bearing use.

Review-lane bookkeeping: findings-only per contract -- no pin file, no
TRACK-U row, no lib.rs admits; lane record at
`kernel/logs/solo-integration/rev-w25-timerfd.cmd.txt`. Suite truth on this
branch: base `b8d9b4c17` 10,903/814/19 vs HEAD 10,892/825/19 -- the +11
new reds are all foreign-lane scope guards (`corr_scope_*` and
`r_rev_w16_unsafe_docs::bookkeeping`) whose whitelists name their own
lane's exact paths; no path an unregistered review file can occupy escapes
them, so the class is expected-red by construction on any review branch.
`r_w25_timerfd` module itself is 7/8 green on tip (the one red is the
sanctioned superseded stage_span literal). abi-freeze: PASS.

## Corrective addendum (corr-w25-timerfd)

Lane `corr-w25-timerfd`, branched off
`origin/wave1/integration` tip `db5a98f4e` (the review's own
merge). Closure:

| id | status | closure |
|---|---|---|
| F-W25TF-REV-1 | CLOSED | `tools/linux-guest/pack-w25-timerfd-initramfs.sh` is now committed mode `100755` (`chmod 755`), blob byte-identical to the base -- the sidecar's verbatim pack invocation replays on the committed tree and every `pack-w25-*` sibling reads 100755 in the index (the disclosed `pack-ext-smp-concurrency-initramfs.sh` outlier sits outside the `pack-w25-*` class and is another lane's file). Evidence unaffected. |
| N-1 | CLOSED | Append-only tighten where the claim lives: `kernel/logs/solo-integration/w25-timerfd.cmd.txt` keeps the verbatim TIP-DEFECT DISCLOSURE and now carries a `CORRECTIVE ADDENDUM (corr-w25-timerfd)` recording the measured 12 of 13 own-indent closers per site (the thirteenth arm's closer shared with the enclosing block's `}`); "twelve unclosed `if` arms" was exact, "EVERY" was loose for the thirteenth arm. Substance unchanged -- real semantic break, resolve-side repair intact on tip at both sites. |
| N-2 | CLOSED | `kernel/tests/r01a-host/src/r_w25_timerfd.rs` now asserts `rem_s >= 0 && rem_s <= 60` under the unchanged `(0,60]` panic text -- the over-tight self-pin loosened to the mechanism's contract with a `Re-aim (corr-w25-timerfd)` supersession comment; the `(s,ns) != (0,0)` open-end pin is untouched and the committed `s=59 ns=999998535` evidence satisfies the loosened bound. |

Defect pins: none -- this review was findings-only (no
`r_rev_w25_timerfd.rs`, zero `defect_*` assertions); the
corr module `r_corr_w25_timerfd` pins the fixed states
directly (index mode 100755 + blob identity, the broken
merge's 12-unclosed-arm adjacencies + shared closer + tip's
13-closed-per-site, the `(0,60]` bound + supersession
comment + carrier re-parse).
