# w25-process-madvise -- first process_madvise(2) surface (nr 440)

Lane: `feat/w25-process-madvise`, branched off
`origin/wave1/integration` tip `e9059b8fe`. Wire tag `w25mv`
(verified free: zero hits in `vmm_smoke/src`, all guest
inits, and every census arm prefix). Guest kernel: Alpine
`6.6.14-0-virt #1` (committed `kernel/payloads/linux/bzImage`
-- `__x64_sys_process_madvise` + `__x64_sys_pidfd_open`
present in kallsyms, verified zlib-decompressed).

## The door

`process_madvise(pidfd, vec, vlen, advice, flags)` --
x86_64 nr 440, live since Linux 5.10 -- drives madvise(2)
advice classes on ANOTHER task's address space. The pidfd
names the target task; the iovec scatter list names ranges
in the TARGET's mm (not the caller's). Disjoint from the
madvise(2) in-mm door (which never takes a pidfd) and from
process_mrelease(2) (which takes a pidfd but no iovec and
no advice class).

v6.8 gate order (upstream `mm/madvise.c
SYSCALL_DEFINE5(process_madvise)`, every verdict
host-probed on 6.8.0-1061-aws):

1. `flags != 0` -> `-EINVAL` (FIRST -- beats even a bogus fd)
2. `import_iovec(ITER_DEST, vec, vlen, UIO_FASTIOV)` ->
   `-EFAULT` bad vec base, `-EINVAL` vlen > UIO_MAXIOV
   (vlen=0 legal)
3. `pidfd_get_task(pidfd)` -> `-EBADF` bogus/closed fd,
   `-EBADF` live non-pidfd fd (`pidfd_pid`'s f_op check),
   `-ESRCH` dead/reaped pid
4. `process_madvise_behavior_valid` -> `-EINVAL` unless
   advice is one of {MADV_COLD 20, MADV_PAGEOUT 21,
   MADV_WILLNEED 3, MADV_COLLAPSE 25}
5. `mm_access(task, PTRACE_MODE_READ_FSCREDS)` -> `-ESRCH`
   NULL mm, **`-EACCES`** ptrace deny (mm/fork.c translates
   `!ptrace_may_access` to `ERR_PTR(-EACCES)`)
6. `capable(CAP_SYS_NICE)` -> **`-EPERM`** -- the check names
   the INIT user namespace, so a userns-root caller in
   `-Urn` has every capability in its own ns and STILL fails
7. do_madvise walk over the iovec ranges; success returns
   BYTES ADVISED (`total_len - iov_iter_count(&iter)`), not
   0. Unmapped target range -> `-ENOMEM` (no partial byte
   count leaks); VM_LOCKED vma + COLD/PAGEOUT -> `-EINVAL`;
   misaligned iov_base -> `-EINVAL`; COLLAPSE on ineligible
   anon -> `-EINVAL`.

## The honest taxonomy (all host-measured)

fam1 (real-uid0, init-userns caps): every valid leg returns
bytes advised (4096/8192/16384), zero-window legs return 0,
grammar legs keep their refusal verdicts, the priv-drop
child on the parent's pidfd answers **-EACCES** (the
ptrace-access wall), the priv-drop child on its own pidfd
answers **-EPERM** (the self-mm short-circuit skips the
access gate; only the cap wall remains).

fam2 (`-Urn`: userns-root, no init-ns caps): EVERY valid leg
answers `-EPERM` -- self, child, zombie, vlen=0,
iov_len=0, all of it. The cap wall sits late enough that
the flags/vec/behavior/EBADF/ESRCH grammar still wins for
the legs that never reach it.

fam3 (doorless): `-ENOSYS` everywhere; the persona's `gpd`
stage detects the family before any advice leg and every
later verdict forks on it.

## Sketch corrections the probe forced

1. "EPERM dominant" conflates two walls: the ptrace-access
   denial is `-EACCES` (`mm_access` -> `ERR_PTR(-EACCES)`);
   `-EPERM` is the `CAP_SYS_NICE` wall only. Both were
   measured: `ept` -13 fam1 / -1 fam2, `sdr` -1 both.
2. Self-pidfd does NOT trip the ptrace gate: `mm_access`
   short-circuits when `mm == current->mm`, so a self leg
   sees only the cap wall.
3. Success is BYTES ADVISED, not 0 -- and a partially-valid
   window is `-ENOMEM`, not a partial byte count.

## The persona

`tools/linux-guest/src/w25-process-madvise-init.c`:
single-process `-nostdlib` static /init over the lane-local
`w25-process-madvise-uart.h` door (on `w25-pt-uart.h` over
frozen `w25-proc-uart.h`); counted `w25mv <stage>` marks
emit ONLY after each rc check; `w25mv fail <s>` is
alias-impossible (`fail ` sits between prefix and stage);
`w25xz` hush marks are uncounted; COM1 is single-writer
(the three forked children report over pipes). Pack:
`tools/linux-guest/pack-w25-process-madvise-initramfs.sh`
(100755), deterministic newc cpio.

32 counted stages: `ini` `mmp` `pfo` `gpd`(fam detector)
`slf` `pgt` `wnr` (advice legs) `clp` `lck` `mis`
`fl1` `fl2` `fbf` (flags grammar) `vl0` `zln` (zero-window)
`vbf` `vbd` `vpn` (iovec EFAULT grammar) `vln` `vv2`
`bh0` `bh4` `bhb` (behavior grammar) `nmm` `prt` (ENOMEM)
`efd` (EBADF x3) `esr` (ESRCH x2) `ept` `sdr` (priv-drop)
`cht` (remote live child) `cnt` `all` (+`all+`).

Ledger on `cnt`: `mv=<nr-440 calls> pf=<pidfd_open calls>
ch=<child reports> mt=<hush mounts>` -- measured
`mv=29 pf=5 ch=4 mt=3`, door-for-door verified against the
strace ledger (`dry-run.strace`: 31 nr-440 calls = 29
parent + 2 children; 7 pidfd_open = 5 parent + 2
children).

## Census

Compact shape grafted at the END of the census region
(after w25sb's block, chronological order): fn-scoped
`static W25MV_CTRS: [AtomicU16; 36]` (32 stages +
mv/pf/ch/mt ledger) + `#[unsafe(link_section=".data")]
static W25MV_STAGES: [u8; 127]` packed blob + ONE shared
`w25mv_arm` prefix-scan helper bare-called at both uart
sites + `w25qc_dec_field` reuse + loop-driven `w25mv done`
print with pooled literals.

## Fence

Armed `stage_span {base: 3840, limit: 4096}` =
256 declared slots, integrator-frozen. FEATURED re-measure
(recipe `kernel/logs/rev-w25-pkeys/elf-remeasure.txt`,
`--features w22-virtio-console`, per-segment
ceil((vaddr%4096+filesz)/4096) page-span + 18 stack +
1 DDENV):

- BASELINE (pre-graft, `e9059b8fe`): 192 PT_LOAD
  (162+18+12) -> demand 211 -> 3840+211 = 4051 <= 4096.
- GRAFTED (this lane): 193 PT_LOAD (163+18+12) -> demand
  212 -> 3840+212 = 4052 <= 4096, 44 slots headroom.
- PT_LOAD delta +1 page (.text); blob+counters ride .data.

## Evidence

- `kernel/logs/w25-process-madvise/host-probe.log` -- the
  full probe taxonomy (three envelopes) + kallsyms check +
  dry-run convention + fence ledger.
- `kernel/logs/w25-process-madvise/dry-run.out` -- 33/33
  counted marks ok=1 under `-Urn` (fam2 wire).
- `kernel/logs/w25-process-madvise/dry-run.strace` -- the
  door ledger, door-for-door vs cnt.
- `kernel/logs/w25-process-madvise/carrier-release.*.log`
  + `.cmd.txt` -- the fam1 carrier wire, landed after the
  fix/w25-boot-deposit heal (relocatable deposit; this
  lane rebased onto tip `0739b3ed7` and re-ran the
  FEATURED build end to end): 114,700 lines sha256
  `0aa15d00a635db1172250365ed67a640f2c0412d83cf121773fa52a8d12246bd`,
  terminal_marker observed, marker_misses=0, exit_status=0.
  All 32 counted marks singleton ok=1; `gpd rc=4096 fam=1`
  (bytes advised under the capable envelope), `ept rc=-13`
  (-EACCES ptrace-access wall), `sdr rc=-1` (-EPERM
  CAP_SYS_NICE wall), `cht r1=4096 r2=4096 r3=-22`,
  `cnt mv=29 pf=5 ch=4 mt=3` door-for-door vs strace;
  `w25mv done:` strictly after `w25sb done:`/`w25ft done:` --
  the done line carries 32 stage counters =1 plus the four
  ledger cells mv=29 pf=5 ch=4 mt=3 (counted sums, not
  marks). The pre-heal F-BOOT-1 panic
  (775/2325 deposit pages pre-owned on this box's OVMF)
  is narrated in host-probe.log's tail; the fam2 dry-run
  (33/33 marks ok=1 under `-Urn`) remains the standing
  EPERM-envelope proof.
- `kernel/logs/solo-integration/w25-process-madvise.cmd.txt`
  -- invocations + verbatim tails + paired-suite comm +
  the carrier-proof record.

## Pins

`kernel/tests/r01a-host/src/r_w25_process_madvise.rs` --
8 tests: machinery-intact, guest-init-wired,
host-probe-verdicts, carrier-log proof, census-honest,
stage-span-held, bookkeeping, ASCII/admit.
