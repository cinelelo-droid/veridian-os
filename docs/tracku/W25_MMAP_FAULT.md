# w25-mmap-fault -- first real page-fault e2e in the guest

Successor lane dispatched on `feat/w25-mmap-fault` off
`wave1/integration` (tip `493ad8ef1`). Goal: exercise the
guest's own fault path directly for the first time --
`mmap(NULL, len, PROT_READ|PROT_WRITE, MAP_PRIVATE|
MAP_ANONYMOUS)`, the demand fault materializing fresh anonymous
pages, `mprotect(PROT_NONE)` denying every access class on the
still-mapped VMA, the resulting SIGSEGV delivering to a real
SA_SIGINFO handler with the right `si_addr`, `mprotect` back
RW, `munmap` rc. The signal path was proven
(w25-signal-delivery: handler + sigreturn + fatal SIGSEGV) and
the CoW machinery exists (the w25fx `cow` field); the guest's
fault path itself was never exercised. All work is tools +
vmm_smoke-side (the leg is declared test domain); zero
kernel/src bytes.

## The persona (tools/linux-guest)

One `-nostdlib` static binary packed as a standalone initramfs
(`pack-w25-mmap-initramfs.sh`; the stock payload's /init is a
busybox shell and cannot be this lane's driver). The radix-12
payload window rules glibc statics out (the w25-proc
payload-budget ruling), so every call is a direct x86_64
syscall through the shared `src/w25-proc-uart.h` door plus the
lane-local `src/w25-mmap-uart.h` memory/signal layer:
mmap/mprotect/munmap (nr 9/10/11 -- mmap rides the six-arg
door, fd on r8, off on r9), rt_sigaction/rt_sigprocmask/
rt_sigreturn (13/14/15), the 32-byte kernel sigaction ABI
layout (handler/flags/restorer/mask), SA_SIGINFO|SA_RESTORER,
the siginfo_t fault fields (si_signo @0, si_code @8, si_addr
@16 = raw CR2), and the register setjmp/longjmp pair the
probes ride (file-scope asm `w25_mm_setjmp`/`w25_mm_longjmp`
plus `w25_sigsetjmp`/`w25_siglongjmp` wrappers that snapshot
and restore the signal mask through rt_sigprocmask).

`/init` (`src/w25-mmap-init.c`) runs the chain:

- `rt_sigaction(SIGSEGV, {handler, SA_SIGINFO|SA_RESTORER,
  restorer, mask={}})` FIRST -- every later stage's fault must
  deliver into it (`w25mm ins rc=`).
- `mmap(NULL, 4096, PROT_READ|PROT_WRITE, MAP_PRIVATE|
  MAP_ANONYMOUS)` -- a fresh anonymous private mapping whose
  pages do not exist yet (`w25mm map ptr=<hex16> len=4096
  ok=`).
- Demand fault: write 0x5a at offset 0 and 0xa5 at offset 4095,
  read both back -- the first touch faults the fresh anonymous
  page in (`w25mm dmd w0= r0= w1= r1= ok=`).
- `mprotect(map, 4096, PROT_NONE)` -- the VMA stays mapped but
  every access class is denied (`w25mm ptn rc=`).
- Probe 0, sigsetjmp'd: a byte LOAD at `map+0x101`. A real #PF
  on a PROT_NONE page delivers SIGSEGV; the handler decodes the
  siginfo payload in-context (sig, si_signo, si_code =
  SEGV_ACCERR for a protection fault, si_addr = the byte-exact
  faulting address -- raw CR2, not page-granular), emits
  `w25mm dlv`, records si_addr in `got[0]`, then
  `w25_siglongjmp`s back over the faulting instruction. The
  parent compares the handler-recorded address to the probed
  pointer verbatim (`w25mm adr n=0 exp= got= ok=`). If the
  access had NOT faulted, `esc0` would latch and the verdict
  would read 0 -- a suppressed fault changes a field.
- Probe 1: a byte STORE of 0xa5 at `map+0x234`, same shape
  (`w25mm adr n=1 ...`) -- the second delivery proves the mask
  restore inside siglongjmp kept SIGSEGV deliverable.
- `mprotect` back to PROT_READ|PROT_WRITE: a new store 0x3c at
  0x234 writes and reads back, and the demand-phase byte at
  offset 0 still reads 0x5a -- the same faulted page, never
  remapped (`w25mm rw2 rc= wr= rd= pv= ok=`).
- `munmap(map, 4096)` rc (`w25mm unm rc=`).
- `w25mm all` aggregate -- every stage field derived from a
  recorded event: `ins`/`ptn`/`unm` the syscall rcs, `map` the
  returned pointer, `dmd` the read-back verdict, `seg` the
  handler's own delivery count, `adr` the verified si_addr
  verdicts, `rw2` the re-arm + persistence verdict. Then
  `park()`.

The handler never returns through rt_sigreturn -- it abandons
the frame via siglongjmp, which is POSIX-legal; the restorer
trampoline is still linked for ABI parity (SA_RESTORER requires
the field, the kernel never uses it when the frame is
abandoned). Emit discipline is the w25 family discipline:
COM1-raw only, whole-line emits, printk muted + tty echo off
before the first counted marker, hush marks under the
uncounted `w25mz` prefix.

## The leg census (vmm_smoke/src/linux_leg.rs, test domain)

Eight `w25mm_*` counters declared beside `w25fx_cow`, counted
in the THR-fed uart line arm AND the tail-flush mirror
(`uart.line(uart.pending())`). Each rc-carrying stage
(ins/map/ptn/rw2/unm) excludes its `<stage> fail` abort mark
in both counting sites, so a `<stage> fail` mark can never
count as its stage -- the exclusion dedups the fail mark
while the aborted stage's own `rc`/`ptr` emit still counts
its emit; `dmd`/`dlv`/`adr` count their marks outright
(dlv/adr count both probes). Teardown prints
`w25mm done: ins= map= dmd= ptn= dlv= adr= rw2= unm=` after
the `w25fx done` block.

## Evidence (verbatim, committed carrier log)

`kernel/logs/w25-mmap-fault/carrier-release.host-smp1-m768.log`
(93,443 lines, sha256
724d561edbafd914578406399186a13821def7f01157d7c09ed23d714d08fa3c,
zero kernel faults / unhandled faults / panics / BUG lines;
the runner record reads terminal-marker misses=0):

    w25mm init pid=1 ppid=0
    w25mm ins rc=0
    w25mm map ptr=00007fb0c733c000 len=4096 ok=1
    w25mm dmd w0=90 r0=90 w1=165 r1=165 ok=1
    w25mm ptn rc=0
    w25mm dlv sig=11 sno=11 code=2 addr=00007fb0c733c101
    w25mm adr n=0 exp=00007fb0c733c101 got=00007fb0c733c101 ok=1
    w25mm dlv sig=11 sno=11 code=2 addr=00007fb0c733c234
    w25mm adr n=1 exp=00007fb0c733c234 got=00007fb0c733c234 ok=1
    w25mm rw2 rc=0 wr=60 rd=60 pv=90 ok=1
    w25mm unm rc=0
    w25mm all ins=1 map=1 dmd=1 ptn=1 seg=2 adr=2 rw2=1 unm=1 ok=1
    [vmm_smoke] w25mm done: ins=1 map=1 dmd=1 ptn=1 dlv=2 adr=2 rw2=1 unm=1
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

What each field proves:

- `map ptr=00007fb0c733c000` -- the guest kernel's real mmap
  pick: a page-aligned 47-bit user address, not a canned value.
- `dmd w0=90 r0=90 w1=165 r1=165` -- 0x5a and 0xa5 written to
  the page's two edges and read back byte-exact: the demand
  fault materialized the anonymous page and it holds data.
- `dlv ... code=2` -- SEGV_ACCERR: the probed addresses are
  INSIDE the VMA; the access class was denied. This is the
  protection-fault class, not a mapping hole (MAPERR=1).
- `exp`/`got`/`addr` all read `...c101` then `...c234` -- the
  handler's decoded si_addr (raw CR2) is byte-exact equal to
  the probed pointer, twice (load + store classes).
- `rw2 pv=90` -- the demand-phase byte survived both fault
  probes and the PROT_NONE window: same page throughout.
- `seg=2` in the `all` line is the handler's OWN delivery
  count read post-longjmp -- guest state, not leg-side
  inference.

Wire order on the single COM1 wire IS the causal proof:
ins < map < dmd < ptn < dlv0 < adr0 < dlv1 < adr1 < rw2 <
unm < all < census. A suppressed fault shrinks `dlv`/`adr`; a
skipped probe prints `adr ok=0`; an aborted stage emits a
`fail` mark the census excludes. The census cannot pass with
any leg stubbed.

## Boundaries named honestly

- The carrier is the stock Alpine 6.6.14-0-virt kernel/payloads
  linux bzImage overlaid with the persona cpio (the w25-fork-
  exec payload ruling); MAP_ANONYMOUS, mprotect and SIGSEGV
  delivery all bound inside the real guest kernel -- no stub
  was needed anywhere.
- `si_code` proves ACCERR (protection), and `si_addr` proves
  byte-exactness; MAPERR (an unmapped probe address) is a
  different fault class and is not claimed by this lane.
- The handler abandons its frame (siglongjmp, never
  rt_sigreturn) -- rt_sigreturn resume was already proven by
  w25-signal-delivery and is intentionally not re-exercised
  here.

## Bookkeeping

Doc this file; sidecar
`kernel/logs/solo-integration/w25-mmap-fault.cmd.txt`; pins
`kernel/tests/r01a-host/src/r_w25_mmap_fault.rs` (8 tests:
machinery_intact_at_tip, guest_init_wired,
carrier_log_mmap_fault_proof, census_honest,
stage_span_reaimed, docs_hold_mechanism,
sidecar_holds_invocation, lane_bookkeeping); lib.rs x3 admits;
TRACK-U +1 END row; .gitignore +2 negations; loader.rs
stage_span re-aim `limit: 4025 -> 4027` (merged tip drifted to
demand 138; this lane's census arms add one PT_LOAD page ->
demand 139, band 3888..4027 inside the same fence headroom).

Verdict: FIXED.
