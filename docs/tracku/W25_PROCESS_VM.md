# W25-PROCESS-VM -- first cross-process-memory
# (process_vm_readv/process_vm_writev) end-to-end in the guest

This lane lands the first **cross-process memory** path in the
guest: `process_vm_readv` + `process_vm_writev` exercised
natively by the guest kernel for its own caller. The guest
already has the process-lifecycle surface -- fork, pipes,
wait4 proven by w25-process-lifecycle and w25-ptrace -- but
no `process_vm_*` mark existed anywhere in the tree: the
kernel's remote-iovec copy path was unexercised until this
persona.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-process-vm-uart.h` door header
(syscall 310/311, the `struct w25pv_iovec` shape, the six-arg
`w25pv_sc6` door riding r10/r8/r9, the ESRCH/EFAULT/EINVAL
constants).

The single-writer rule binds the whole choreography: the
child never touches COM1. It fills a 64-byte pattern buffer,
publishes `{buf_addr, scratch_addr, word0}` -- 24 bytes --
down the ctl pipe, and parks on a blocking read of the
go pipe. Everything the parent measures on the child's
address space is aimed at child-reported addresses: the
remote iov bases are cross-verified, never fabricated (the
parent even recomputes the pattern's little-endian word0 and
refuses the stage if the child's published value differs).

The lane proves the whole contract honestly:

- `process_vm_readv(child, local_iov, 1, remote_iov->{buf,64},
  1, 0)` returns rc 64 and every byte matches the child's
  pattern -- `mm=0`, with the read-back word0 printed on the
  wire (`v=0x...`) so the observed bytes are the evidence,
  not an assertion.
- `process_vm_writev(child, local payload, 1, remote
  iovec->{scratch,64}, 1, 0)` returns rc 64. The go byte then
  releases the child, which re-reads its OWN scratch and
  posts the 64 observed bytes down the pipe -- the parent's
  `obs` verdict is the byte-exact compare against the payload
  it wrote: the write is child-confirmed, not
  parent-assumed.
- Honest bounds: a remote base below the child's lowest map
  earns `-EFAULT` verbatim; a 1 MiB ask from the child's
  buffer base earns whatever the kernel honestly answers --
  a partial rc or an error, never the full ask; a fresh
  readv on the reaped pid earns `-ESRCH` verbatim.
- `wait4` reaps the child with exit status 6 (`st=0x600`)
  and the `cnt` ledger reports the bytes the counted
  full-copy legs moved across the remote-iovec boundary --
  only the red leg's read and the wrt leg's write feed it:
  rd=64, wr=64 (the ovz leg's 3,616 partial bytes stay
  deliberately uncounted).

Every counted mark emits AFTER its own rc check carrying the
rc verbatim -- `w25pv <stage> ... ok=<0|1>` with a trailing
space, census arms in `vmm_smoke/src/linux_leg.rs` scanning
the stage needles at both the THR-line site and the
tail-flush mirror. The `[vmm_smoke] w25pv done:` census line
counts all eleven stage marks plus the `rd`/`wr` byte
ledgers parsed from the persona's own `cnt` mark.

Wire order is the causal proof:

    ini < frk < red < wrt < efa < ovz < obs < xit < esr < cnt < all

`ini` = persona identity (pid 1); `frk` = fork + the child's
pipe report; `red`/`wrt` = the remote read + write;
`efa`/`ovz`/`esr` = the honest bounds; `obs` = the
child-observed write; `xit` = the reap; `cnt` = the byte
ledger; `all` = the aggregate.

The run's verbatim tail (carrier log):

    [guest] veridian-ldd guest: w25pv all ini=1 frk=1 red=1 wrt=1 efa=1 ovz=1 obs=1 xit=1 esr=1 cnt=1 ok=1
    [vmm_smoke] w25pv done: ini=1 frk=1 red=1 wrt=1 efa=1 ovz=1 obs=1 xit=1 esr=1 cnt=1 all=1 rd=64 wr=64

Evidence: `kernel/logs/w25-process-vm/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-process-vm.cmd.txt`, host
pins `kernel/tests/r01a-host/src/r_w25_process_vm.rs`.
