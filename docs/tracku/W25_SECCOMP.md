# w25-seccomp -- first seccomp-BPF path e2e in the guest

Successor lane dispatched on `feat/w25-seccomp` off
`wave1/integration`. Goal: exercise the guest kernel's
seccomp-BPF door end to end for the first time -- signals
(w25-signal-delivery, w25-sigprocmask), process wiring
(w25-fork-exec, w25-process-lifecycle, w25-pthread) and
resource bounds (w25-rlimit-rusage) already proved their
surfaces, but the `prctl(PR_SET_SECCOMP)` / `seccomp()`
window (x86_64 nr 157 / 317, verified present in the
committed bzImage's decompressed vmlinux kallsyms:
__x64_sys_prctl, __x64_sys_seccomp, __x64_sys_getpid,
__x64_sys_rt_sigaction) had never been exercised: a real
filter ENFORCEMENT verdict (SCMP_ACT_ERRNO refusing a
filtered syscall, not a simulated check), a KILL verdict
reaped through wait4 as SIGSYS, and the TRAP path with
si_syscall/si_arch decoded out of a real SIGSYS frame. All
work is tools + vmm_smoke-side (the leg is declared test
domain); zero kernel/src + shared + libveridian bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone
initramfs (`pack-w25-seccomp-initramfs.sh`; the stock
payload's busybox /init is replaced -- the committed
`kernel/payloads/linux` pair untouched). Sources:
`src/w25-seccomp-init.c` + the lane-local door
`src/w25-seccomp-uart.h` (prctl nr 157 + seccomp nr 317 +
rt_sigaction nr 13, the cBPF insns {LD nr; JEQ jt=1 jf=0;
RET ALLOW; RET <verdict>}, the kernel sigaction layout
{handler, flags, restorer, mask} -- NOT glibc's mask-first
order -- and the siginfo field offsets si_code@8,
si_call_addr@16, si_syscall@24, si_arch@28 over a 32-byte
SYS_SECCOMP frame) over the shared `src/w25-proc-uart.h`
raw-syscall door.

Prefix disclosure (the F-W25SP-REV-4 (n)-class precedent):
the `w25sc` mark tag is shared with the w25-sysv-shm child
persona (its stages are cat/chk/wr/cdt); the stage tokens
are disjoint, so neither lane's census needles can alias
the other's marks.

Stage legs, in wire order (each emits its counted mark only
after its rc check passed; an abort emits
`w25sc fail <stage>` -- the `fail` token between prefix
and stage name makes needle aliasing structurally
impossible, zero fail-exclusion guards):

- `ini` -- /init banner (pid=1 ppid=0).
- `nnp` -- prctl(PR_SET_NO_NEW_PRIVS, 1): arms the
  privilege fence that lets an unprivileged task install
  seccomp filters.
- `flt` -- seccomp(SECCOMP_SET_MODE_FILTER, 0, &progA):
  installs cBPF program A {LD seccomp_data.nr; JEQ 110
  jt=1; RET ALLOW; RET ERRNO|EPERM} -- getppid is
  denied, everything else allowed.
- `epm` -- getppid() under filter A: THE enforcement
  verdict. The kernel's ERRNO action answers -EPERM
  verbatim (rc=-1 on the raw door).
- `alw` -- getpid() matches no JEQ -> SECCOMP_RET_ALLOW
  -> returns pid 1 verbatim: the filter leaves the rest
  of the surface alone.
- `kil` -- SECCOMP_RET_KILL_PROCESS/SIGSYS: a silent child
  inherits NNP + filter A through fork, installs program K
  {geteuid -> KILL_PROCESS} via the prctl door
  (NNP rides fork, so the install is legal), calls
  geteuid and is killed; the parent wait4 reaps
  st=0x001f (WIFSIGNALED, fatal sig=31).
- `sig` -- rt_sigaction(31, SA_SIGINFO|SA_RESTORER):
  arms the trap handler with the KERNEL-layout sigaction
  {handler, flags, restorer, mask} and a naked restorer
  (rt_sigreturn); sigsetsize=8. With glibc's layout or
  flags=0 the trap would kill -- the layout detail is
  the mechanism.
- `fl2` -- prctl(PR_SET_SECCOMP, MODE_FILTER, &progB):
  the parent stacks program B {getuid ->
  SECCOMP_RET_TRAP} on top of A via the legacy prctl
  door (both doors proven).
- `trp` -- getuid() TRAPs: the kernel rolls rax back to
  the nr (the observed rc prints verbatim, 102) and
  force-delivers SIGSYS; the handler's siginfo decode
  reads si_code=1 (SYS_SECCOMP), si_syscall=102,
  si_arch=0xc000003e (AUDIT_ARCH_X86_64), si_call_addr
  = the trapping rip; rt_sigreturn resumes.
- `ivm` -- seccomp(255, 0, NULL): op 255 names no real
  operation -> -EINVAL (-22) verbatim.
- `bad` -- a cBPF program whose JA jumps past its own
  end -> -EINVAL (-22): the kernel's validator refuses
  the program honestly.
- `all` -- the aggregate: every field derived from the
  recorded stage verdicts, never a literal.

## Census

The leg counts the 12 stage marks with per-stage counters
(`w25sc_ini` .. `w25sc_all`) armed in the THR-line scan AND
the tail-flush mirror of `vmm_smoke/src/linux_leg.rs`; the
`w25sc done:` line prints all 12 tallies. The needles are
`w25sc <stage> ` literals -- `w25sc fail <stage>` lines can
never alias them, so no exclusion clause exists anywhere.

## Evidence

Carrier:
`kernel/logs/w25-seccomp/carrier-release.host-smp1-m768.log`
(`--cpu host --smp 1 --memory 768 --release`, the w22
virtio-console feature set, on `target/linux-guest/`
carrying the committed `kernel/payloads/linux/bzImage` +
this lane's packed initramfs). The verbatim `w25sc` wire
marks + the host census line sit in the GOAL EVIDENCE block
of `kernel/logs/solo-integration/w25-seccomp.cmd.txt`.
The aggregate and census lines, verbatim:

```text
[guest] veridian-ldd guest: w25sc all nnp=1 flt=1 epm=1 alw=1 kil=1 sig=1 fl2=1 trp=1 ivm=1 bad=1 ok=1
[vmm_smoke] w25sc done: ini=1 nnp=1 flt=1 epm=1 alw=1 kil=1 sig=1 fl2=1 trp=1 ivm=1 bad=1 all=1
```

Stage facts the wire carried: NNP armed rc=0, filter A
installed rc=0 through the seccomp() door, getppid refused
-EPERM verbatim, getpid untouched (pid 1), the KILL child
reaped st=0x001f with WIFSIGNALED + sig=31 (SIGSYS), the
SA_SIGINFO|SA_RESTORER handler installed rc=0 (the kernel
sigaction layout, not glibc's), filter B stacked rc=0
through the prctl door, the TRAP leg reporting the
rolled-back rc=102 verbatim with hit=1 cd=1 nr=102
ar=c000003e and si_call_addr=0x401770, seccomp(255)
refused -EINVAL, the out-of-range JA refused -EINVAL.
Zero `w25sc fail` marks in the log.

## stage_span

The 12 `w25sc` census arms + the `w25sc done` print fit
inside the FEATURED union ELF's existing first-LOAD 117th
page: re-measured on the built ELF (readelf per-segment
page span + 16 stack + DDENV, feature w22-virtio-console
on), demand is 159 = 142 PT_LOAD pages (117+14+11) + 16 +
1, and the band `limit: 4047` HOLDS inside the fence
headroom 4047..4096 -- a provenance entry is appended to
the limit mega-line's comment chain (+0 lines).

## Not exercised (the seccomp surface's negative space)

The proof covers one ERRNO|EPERM filter through the
seccomp() door, one KILL_PROCESS filter and one TRAP
filter through the prctl door, one siginfo decode, and the
two -EINVAL bounds. The rest of the door's surface is
unexercised and enumerated here:

- `SECCOMP_RET_LOG`, `SECCOMP_RET_TRACE`,
  `SECCOMP_RET_ERRNO` with errno != EPERM,
  `SECCOMP_RET_USER_NOTIF` (the user-notification fd) --
  only ERRNO/TRAP/KILL_PROCESS/ALLOW verdicts are driven.
- `SECCOMP_FILTER_FLAG_TSYNC`,
  `SECCOMP_FILTER_FLAG_NEW_LISTENER`,
  `SECCOMP_FILTER_FLAG_LOG`,
  `SECCOMP_FILTER_FLAG_SPEC_ALLOW` and friends -- both
  installs pass flags=0.
- Multi-instruction cBPF logic: AND chains, JGT/JGE/JSET
  compares, arch-pinning (si_arch check inside the filter),
  the `seccomp_data.instruction_pointer`/`args[]` operand
  loads -- the programs are single-JEQ linear.
- Second-filter precedence/ordering semantics beyond
  stacking: filter B is stacked on A and observed to
  coexist, but the most-specific-verdict combination rules
  across N stacked filters are unprobed.
- `seccomp(SECCOMP_GET_ACTION_AVAIL)` /
  `SECCOMP_GET_NOTIF_SIZES` -- only SET_MODE_FILTER is
  called.
- `prctl(PR_GET_SECCOMP)` read-back and
  `prctl(PR_SECCOMP_GET_KILL_AVAIL)` -- no leg reads the
  installed mode.
- Kill-scope semantics: KILL_PROCESS is observed on the
  (single-threaded) child only; whether it tears down a
  multithreaded parent is unprobed.
- The `si_syscall`/`si_arch` fields on a TRAP delivered to
  a process without SA_RESTORER, and SYS_SECCOMP frames
  on non-x86_64 audit arches -- only the 0xc000003e frame
  is decoded.
- errno > 0x0fff truncation in the ERRNO verdict -- the
  filter returns EPERM (1) only.
