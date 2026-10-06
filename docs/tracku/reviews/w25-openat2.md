# REVIEW -- w25-openat2 (rev-w25-openat2)

Hostile independent review of the merged `feat/w25-openat2` lane:
merge `e0c18f769` ("Merge feat/w25-openat2 into wave1/integration"),
parents `3c05ad877` (the w25-landlock merge) and `02d2c7b54` (the lane
tip; lane branched off `origin/wave1/integration` `691901722`).
Reviewed tree: `review/w25-openat2` cut at the merged tip. Every claim
below was re-derived from committed bytes and the carrier log -- none of
the lane's recorded numbers were trusted.

**VERDICT: REVISE -- 1C/0M/0m/0nn.**

## Re-derived TRUE (the lane's own claims all hold)

- **Carrier identity + clean run.** `kernel/logs/w25-openat2/
  carrier-release.host-smp1-m768.log` is 89,281 lines, sha256
  `add35d28adbfe480b1e9af99b9d94c4923b6a77fb925c2a1a94d5edc843f7b09`
  (byte-identical to TRACK-U + `.cmd.txt` `iter1_log_sha256`), tail
  `:89281` = `[vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT`,
  `iter1_terminal_marker=observed`, `marker_misses=0`,
  `exit_status=0`, `timeout_s=3600`. Zero real panic/BUG/Oops lines
  (the three `grep -c "panic|BUG|Oops"` hits are "[TIMER DEBUG]"
  substring false-positives).
- **Census marks verbatim at recorded offsets, wire order intact:**
  `w25o2 ini pid=1 ppid=0` :32954 -> `set mk=0 f1=3 w1=2 f2=3 w2=1
  l1=0 l2=0 ok=1` :34496 -> `oa2 rc=3 ok=1` :35378 -> `bas fd=3 n=2
  m=1 ok=1` :36435 -> `nsl rc=-40 ok=1` :37361 -> `xdv rc=-18 r0=4
  ok=1` :38397 -> `irt jfd=4 fd=5 n=1 b=00000049 r0=-2 ok=1` :39873 ->
  `nml rc=-40 r0=4 ok=1` :40909 -> `inv r1=-22 r2=-7 ok=1` :41966 ->
  `all set=1 oa2=1 bas=1 nsl=1 xdv=1 irt=1 nml=1 inv=1 ok=1` :43795 ->
  census `w25o2 done: ini=1 set=1 oa2=1 bas=1 nsl=1 xdv=1 irt=1
  nml=1 inv=1 bnd=0 all=1` :89273. Every stage mark is a singleton;
  zero `w25o2 fail` marks exist to alias (and the emitters put
  `fail` BEFORE the stage tag so `w25o2 fail set` can never match
  the `w25o2 set ` trailing-space needle). The uncounted `w25oz`
  hush marks (:30319, :31235, :32006) precede `ini` -- the persona
  muted printk + echoed off before the first counted mark.
- **openat2 semantics vs x86_64 uapi.** `w25-openat2-uart.h` carries
  `W25_SYS_openat2 437` (= `__NR_openat2` x86_64), `mkdir 83`,
  `symlink 88`, all six RESOLVE bits (NO_XDEV 0x01, NO_MAGICLINKS
  0x02, NO_SYMLINKS 0x04, BENEATH 0x08, IN_ROOT 0x10, CACHED 0x20 --
  mask 0x3f, so the invalid-bit probe 0x40 is exactly one bit past
  the mask), errno table EPERM 1 / ENOENT 2 / E2BIG 7 / EXDEV 18 /
  EINVAL 22 / ENOSYS 38 / ELOOP 40, and `struct w25_open_how {
  flags, mode, resolve }` = 24 bytes. Every recorded verdict is the
  kernel's real answer: NO_SYMLINKS on the two-link chain -> -ELOOP
  (-40); NO_XDEV on /dev/null across the rootfs->devtmpfs boundary ->
  -EXDEV (-18) while resolve=0 mints fd 4; IN_ROOT on the /jail
  dirfd clamps "../../inner.txt" at the root -> fd 5, n=1,
  `b=00000049` (the "I" byte) while the resolve=0 contrast escapes
  for real and reads /inner.txt -> -ENOENT (-2); NO_MAGICLINKS on
  /proc/self/fd/3 -> -ELOOP (-40) while resolve=0 re-opens the same
  fd; resolve=0x40 -> -EINVAL (-22); usize-40 open_how with a dirty
  0xa5 tail -> -E2BIG (-7).
- **Fixtures real.** `w25-openat2-init.c` builds them all and `set`
  carries the rcs: mkdir /jail (mk=0), /o2real.txt O_WRONLY|O_CREAT|
  O_TRUNC write "O2" (f1=3 w1=2), /jail/inner.txt write "I" (f2=3
  w2=1), /o2l1->/o2real.txt and /o2l2->/o2l1 symlinks (l1=0 l2=0).
  Each probe's target string is in the persona source
  ("/o2l2", "/dev/null", "/jail", "../../inner.txt",
  "/proc/self/fd/").
- **Honest bound.** `w25o2 bnd ` never appears; census `bnd=0`; no
  mark carries -ENOSYS (-38) or -EPERM (-1).
- **Census machinery intact on the merged tip.** Eleven
  `let mut w25o2_* = 0u64;` decls, eleven `+= 1` arms at BOTH the
  THR-line site and the tail-flush mirror, every needle
  trailing-space, the `w25o2 done:` print carries all eleven labels
  plus the closing newline and sits strictly after `w25pf done:`.
- **Persona byte-reproduction.** `pack-w25-openat2-initramfs.sh`
  rebuilt this session: init sha256 `294593ae...73f4` and cpio
  sha256 `2dbd9aec...460e`, both byte-exact vs the sidecar.
- **Merge scope.** `git diff --name-only e0c18f769^1..e0c18f769`
  touches only records, pins, docs, `.gitignore`, TRACK-U, lib.rs,
  the loader.rs provenance line, and `vmm_smoke/src/linux_leg.rs`
  census arms -- zero kernel/src/shared/libveridian/pm bytes, init
  touched only at loader.rs.

## Findings

### F-W25O2-REV-1 (C, integrator-owned): stage_span band under-covers the merged-union ELF demand -- staging denial at tip

The armed band `base: 3888, limit: 4054` gives 166 slots. This review
rebuilt the merged tip's FEATURED union ELF (`agent.ld`-linked,
`--features w22-virtio-console`, the recorded recipe) and measured the
real union demand:

- merged tip `e0c18f769`: **150 PT_LOAD pages (124+15+11) + 16 stack +
  DDENV = demand 167** -- `3888 + 167 = 4055 > 4054`. The loader's own
  preflight (`init/src/loader.rs` :4074-4083) then prints
  `[loader] staging demand 167 exceeds declared span 3888..4054;
  denied` and returns false -- vmm_smoke never spawns, the carrier can
  never launch on this tree.
- lane tip `02d2c7b54`: rebuilds to sha256
  `88ec1300aef936f661259dabd25ea1d6ababd1c2b50fe4633d4431cded231c12`
  **byte-exact**, 149 PT_LOAD (123+15+11) = demand 166 -- the lane's
  recorded measure is honest for its own tree, and its appended prov
  clause ("Re-aim (w25-openat2, FEATURED re-measure)...") sits after
  the landlock clause verbatim, exactly as claimed.
- landlock merge tip `3c05ad877` (merge P1): rebuilds to 149 PT_LOAD
  (123+15+11) = demand 166 -- consistent with the armed 4054.

The openat2 census arms unioned on top of the landlock union grew the
union ELF's first LOAD one more page (123 -> 124); the union's demand
167 was never re-measured at merge and the band was left at the lane's
own-tip 4054. Same class as F-W25SD-REV-1 / F-W25V6-REV-1 /
F-W25FN-REV-2: union supersession at the merge window, not
lane-authored error.

FIXED state: `limit: >= 4055` (3888..4055 = 167 slots, still inside
the fence headroom ..4096) and a prov-chain entry recording the real
union numbers (150 PT_LOAD = 124+15+11, demand 167). Pin:
`r_rev_w25_openat2::tests::defect_C_w25o2_rev1_stage_span_band`
(expected-red asserting the fixed state).

## Verdict

REVISE -- 1C/0M/0m/0nn. The mechanism evidence is complete and true:
every census mark, every errno, every fixture, the bound, the persona
reproduction, and the prov-chain order all re-derive verbatim. The one
defect is the integrator-window stage_span supersession -- as committed,
the merged tree cannot stage its own carrier.

## Own-lane record

- Pins: `kernel/tests/r01a-host/src/r_rev_w25_openat2.rs` -- 15 tests
  (14 green re-derivations + rev bookkeeping + 1 expected-red defect).
- TRACK-U `| w25-openat2-rev |` END row; lib.rs x3 (sorted MODS
  insert, pair-adjacent ROWS insert after `| w25-openat2 |`, END decl
  append); `.gitignore` +2 `!kernel/logs/rev-w25-openat2/**/*.{log,txt}`.
- Sidecar `kernel/logs/solo-integration/rev-w25-openat2.cmd.txt`;
  evidence `kernel/logs/rev-w25-openat2/{evidence-slices.log,
  source-audit.log,suite-comm.txt,suite-base.log,suite-head.log,
  base-failed.txt,head-failed.txt}`.
- Paired suite: base = detached `e0c18f769`, head = this lane's tip;
  head-only reds = the defect pin only; zero base-only.
- Zero kernel/src/shared/libveridian/vmm_smoke/init/tools bytes
  authored by this review. US-ASCII throughout.
