# W25-RSEQ -- first rseq(2) restartable-sequences
# registration door end-to-end in the guest: the NULL-area
# len-32 probe (0 on this kernel -- NULL registers INERTLY,
# the signature kernel-version divergence vs the
# 6.8.0-1061-aws host's -EFAULT), the len/flags gates
# (-EINVAL), the sig-as-stored-cookie semantics (a WRONG
# sig registers fine; the unregister door demands the
# STORED cookie, not the ABI constant), the kernel's
# field writeback (cpu_id_start/cpu_id/node_id/mm_cid read
# back against getcpu), the already-registered refusals
# (-EBUSY same-ptr / -EINVAL different-ptr), the
# unregister contract (-EPERM on a wrong cookie, the
# cpu_id reset to RSEQ_CPU_ID_UNINITIALIZED), the
# re-register cycle, the fork-inherit semantics (rseq_fork
# copies the registration on a plain fork; the child holds
# its own state on its COW page), the flexible-len door
# (len 64 registers -- len!=32 is legal when aligned and
# >= offsetof(end)=28), the teardown, and the rq/crq/ch
# call ledger

This lane lands the first **rseq(2) surface as the
measured object** in the guest: rseq (syscall nr 334)
was never called anywhere in the corpus -- grep-verified
across tools/, vmm_smoke/, kernel/tests/, docs/tracku/;
the only `*RSEQ*` hits anywhere were the membarrier lane's
`*_RSEQ` command names (the membarrier door's RSEQ command
shares nothing of the rseq(2) ABI but the name -- the
w25-membarrier lane measured membarrier's rseq COMMAND,
this lane measures rseq itself). The whole contract sat
unmeasured: the registration/unregistration state machine,
the sig cookie semantics, the kernel's cpu_id writeback,
and the fork-inherit semantics.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-rseq-uart.h` door header
(rseq 334, getcpu 309; RSEQ_FLAG_UNREGISTER; the
0x53053053 signature cookie; EPERM 1 / EINVAL 22 /
EFAULT 14 / EBUSY 16; the aligned(32) `struct w25rq_rseq`
mirror of the uapi 6.5+ layout with a static
sizeof==32 assert; the four-arg `w25rq_rseq` door; the
signed i64 printer) layered over `w25-pt-uart.h` -- the
fork-inherit stage needs a real child, and the pt layer
carries the proven pipe/fork/wait4 machinery (a plain
fork, not CLONE_VM -- rseq_fork copies the registration
on the plain fork; CLONE_VM would NULL it instead).
Every verdict was host-probed on 6.8.0-1061-aws under
`sudo unshare --fork --pid --mount-proc` BEFORE the guest
run (kernel/logs/w25-rseq/host-probe.log) with a -nostdlib
probe -- load-bearing, not stylistic: a libc-linked probe
inherits glibc's own startup rseq registration and every
register-path door answers off the already-registered
branch instead. The dispatch was re-verified against
kernel/rseq.c on both sides of the staging pair (the
upstream v6.6 and v6.8 files are byte-identical).

One measured kernel-version divergence the first carrier
run surfaced and the addendum in host-probe.log records:

- **NULL registers inertly on 6.6.14, -EFAULT on the
  6.8-aws host.** The upstream register path is an
  align-gate then `access_ok(rseq, rseq_len)` -- a
  RANGE-only check that NULL+32 clears -- then it stores
  `current->rseq=NULL` and defers the cpu field writeback
  to `rseq_set_notify_resume`. On the 6.6.14 guest the
  NULL area registers: the deferred writeback faults
  into `force_sigsegv`, which the pid-1 init swallows,
  and `current->rseq` staying NULL leaves the chain
  indistinguishable from never-registered (rc=0, inert).
  The 6.8.0-1061-aws Ubuntu tree faults the area
  synchronously at syscall time -- an unmapped-ALIGNED
  area probes -14 there too -- so NULL never reaches the
  store. The guest mark `nul rc=0` asserts the
  measured-object truth; both verdicts are on the record.

Two real-kernel-vs-docs corrections the host probe + the
guest wire both confirm:

- **sig is a stored cookie, never compared to
  0x53053053 at register.** `rseq(&area, 32, 0,
  0xdeadbeef)` returns 0 -- the register path stores the
  sig verbatim. The ABI constant binds only as the
  default unregister cookie: the unregister door demands
  the STORED sig (`-EPERM` on a mismatch, proven by the
  bsg/ubd pair -- register wrong-cookie, unregister
  under that same wrong-cookie -> 0).
- **The len door is flexible, not 32-only.** len 16 dies
  -EINVAL under ORIG_RSEQ_SIZE; len 64 REGISTERS --
  len!=32 is legal when 32-aligned and >=
  offsetof(end)=28 (the child measures it, reg64=0).
  The unregister door demands len == the STORED len.

The lane proves the whole contract honestly:

- **The identity probe.** `ini` records pid=1 ppid=0 (the
  persona IS /init).
- **The NULL door.** `nul` rc=0 -- the inert NULL
  registration described above (guest truth; the host
  probes -14).
- **The len/flags gates.** `lnl` -EINVAL (len 16 <
  ORIG_RSEQ_SIZE 32, refused before alignment is read);
  `flf` -EINVAL (a non-unregister flag bit falls to
  `unlikely(flags)`).
- **Unregister-before-register.** `unb` -EINVAL -- the
  unregister branch checks `current->rseq != rseq ||
  !current->rseq`, and NULL is still NULL.
- **The cookie pair.** `bsg` rc=0 (register under
  0xdeadbeef -- sig never validated); `ubd` rc=0 +
  rst=-1 (unregister under the stored cookie; rst= reads
  the kernel's cpu_id reset to
  RSEQ_CPU_ID_UNINITIALIZED on the persona's own page).
- **Register + field writeback.** `reg` rc=0 after a
  0xdeadbeef sentinel pre-write makes the kernel's
  writeback observable, not leftover zeros; `cpu`
  st=0 cp=0 nid=0 cid=0 gc=0 -- cpu_id_start/cpu_id
  were overwritten by the kernel's notify-resume
  writeback and equal getcpu()'s cpu on the 1-vCPU
  guest.
- **The already-registered refusals.** `dbs` -EBUSY
  (same ptr + same len + same sig); `dbd` -EINVAL (a
  different ptr mismatches `current->rseq` before the
  sig check even runs).
- **The unregister contract.** `usg` -EPERM (wrong sig
  -- the errno the rseq(2) man page documents verbatim
  for unregister sig mismatch); `unr` rc=0 +
  rst=-1 (the four-field reset); `uag` -EINVAL (cleared);
  `rrg` rc=0 + cp=0 (clean re-register, live writeback
  again).
- **The fork-inherit stage.** `frk`: plain fork ->
  child inherits the registration (rseq_fork copies
  ptr/len/sig; the child's cpu_id byte reads the
  kernel-written 0, inh=0), the child unregisters its
  own state (un=0), the child re-registers with len 64
  (g64=0 -- the flexible-len door), and the parent's
  post-join same-ptr re-register answers -EBUSY (pk=-16
  -- the child's unregister never touched the parent's
  state). Single-COM1-writer discipline: the child
  writes only its three longs to a pipe and
  sys_exit()s; the parent mints the one mark.
- **The teardown + ledger.** `cls` rc=0 (the final
  unregister). `cnt` rq=15 crq=2 ch=1 -- the parent's
  15 rseq calls, the child's 2, one child created.
  `all` re-derives every stage flag.

The carrier's `w25rq done:` census counts the nineteen
stage markers plus the cnt mark's three ledger fields --
all stage fields 1 on the wire, ledger verbatim:

    [guest] veridian-ldd guest: w25rq ini pid=1 ppid=0 ok=1
    [guest] veridian-ldd guest: w25rq nul rc=0 ok=1
    [guest] veridian-ldd guest: w25rq lnl rc=-22 ok=1
    [guest] veridian-ldd guest: w25rq flf rc=-22 ok=1
    [guest] veridian-ldd guest: w25rq unb rc=-22 ok=1
    [guest] veridian-ldd guest: w25rq bsg rc=0 ok=1
    [guest] veridian-ldd guest: w25rq ubd rc=0 rst=-1 ok=1
    [guest] veridian-ldd guest: w25rq reg rc=0 ok=1
    [guest] veridian-ldd guest: w25rq cpu st=0 cp=0 nid=0 cid=0 gc=0 ok=1
    [guest] veridian-ldd guest: w25rq dbs rc=-16 ok=1
    [guest] veridian-ldd guest: w25rq dbd rc=-22 ok=1
    [guest] veridian-ldd guest: w25rq usg rc=-1 ok=1
    [guest] veridian-ldd guest: w25rq unr rc=0 rst=-1 ok=1
    [guest] veridian-ldd guest: w25rq uag rc=-22 ok=1
    [guest] veridian-ldd guest: w25rq rrg rc=0 cp=0 ok=1
    [guest] veridian-ldd guest: w25rq frk inh=0 un=0 g64=0 pk=-16 ok=1
    [guest] veridian-ldd guest: w25rq cls rc=0 ok=1
    [guest] veridian-ldd guest: w25rq cnt rq=15 crq=2 ch=1 ok=1
    [guest] veridian-ldd guest: w25rq all ini=1 nul=1 lnl=1 flf=1 unb=1 bsg=1
            ubd=1 reg=1 cpu=1 dbs=1 dbd=1 usg=1 unr=1 uag=1 rrg=1 frk=1
            cls=1 ok=1
    [vmm_smoke] w25rq done: ini=1 nul=1 lnl=1 flf=1 unb=1 bsg=1 ubd=1
            reg=1 cpu=1 dbs=1 dbd=1 usg=1 unr=1 uag=1 rrg=1 frk=1 cls=1
            cnt=1 all=1 rq=15 crq=2 ch=1
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

The carrier ran UNPATCHED on the lane-base tip
(c04064bb5 carries the irq-kick-wedge fix -- the wedge
that starved earlier lanes' guests before /init is gone):
no local vm.rs workaround was needed or allowed, and the
log above is the honest tip run.

Evidence: `kernel/logs/w25-rseq/` -- the carrier log
(sha256 07a8fece312af8d3d345b87023d80a0a19af310ea1a4850fdd1aac61a236d4fb
per the runner's cmd.txt), the host-probe verdicts with
the guest-vs-host divergence addendum, the paired-suite
logs and head-only classification. Sidecar:
`kernel/logs/solo-integration/w25-rseq.cmd.txt`.
