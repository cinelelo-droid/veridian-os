# W25-AIO -- first libaio-era Linux AIO door end-to-end in
# the guest: io_setup ctx lifecycle (multi-context, nr_edges
# refusals, destroy idempotence taxonomy), the io_submit
# door (PREAD/PWRITE/PREADV/PWRITEV/FSYNC/FDSYNC/POLL
# batch submission, over-capacity submits that return
# partial counts, nr<=0 and bad-opcode refusals at the
# SUBMIT door), io_getevents reaping (timeout arms,
# min>nr/-1 bounds), io_cancel (pending-POLL -EINPROGRESS,
# completed -EINVAL, never-submitted -EINVAL, NULL iocb
# -EFAULT), the unmapped-pointer -EFAULT lattice, the
# cross-process ctx isolation (a forked child's every AIO
# door on the parent ctx -> -EINVAL), bad-fd and readonly
# refusals at the SUBMIT door, the teardown, and the
# su/ds/sb/cn/ge call ledger

This lane lands the first **libaio-era Linux AIO surface
as the measured object** in the guest: io_setup (206),
io_destroy (207), io_getevents (208), io_submit (209),
io_cancel (210) were never called anywhere in the corpus
-- grep-verified zero hits in tools/linux-guest/src,
vmm_smoke/src, kernel/tests/r01a-host/src, docs/tracku/
outside this lane's new files. This classic AIO door set
is DISJOINT from the already-measured io_uring family
(w25-io-uring measured the mmap'd SQ/CQ ring door, nrs
425/426/427/429/332): libaio-AIO is a different object
model (an opaque aio_context_t plus copy-from-user
struct iocb lists and a bounded completion ring), a
different submission grammar (array of iocb POINTERS,
not ring slots), and a different completion model
(io_getevents reaps io_event records; no shared ring
pages in userspace at all).

Nr-table correction, honestly recorded: the dispatch
sketch listed io_submit 208 / io_cancel 209 /
io_getevents 210; the real kernel table on
6.8.0-1061-aws (and every x86_64 kernel since the door
set landed) is io_getevents=208 io_submit=209
io_cancel=210 -- strace decode of a nr-208 probe call
reads back `io_getevents(...)`, not io_submit. Probe
wins over sketch: the lane's door header carries the
kernel-table numbers and every guest mark matches the
real table's verdicts. (Second contract correction,
also probe-verified: io_setup's *ctxp must be 0 on
entry -- a nonzero placeholder returns -EINVAL, and
refused setups leave the caller's ctxp at 0.)

The persona is the w25-family shape: one static
`-nostdlib` binary packed as a standalone initramfs
(no busybox; the cpio also bakes the `/aoprobe` data
file dir + the `/aow` scratch dir the write-side iocbs
land on), the whole-line COM1 emits built by the shared
`w25-proc-uart.h` helpers plus this lane's
`w25-aio-uart.h` door header (the five AIO nrs plus
pread64 nr 17 and kill nr 62 the stages also use; the
errno magnitudes; the packed `struct w25ao_iocb` (64B:
data@0, key@8, rw_flags@12, lio_opcode@16,
reqprio@18, fildes@20, buf@24, nbytes@32, offset@40,
reserved2@48, flags@56, resfd@60) and `struct
w25ao_io_event` (32B: data@0, obj@8, res@16, res2@24)
matching <linux/aio_abi.h> byte-for-byte; the IOCB_CMD
opcode constants PREAD 0 / PWRITE 1 / FSYNC 2 /
FDSYNC 3 / POLL 5 / NOOP 6 / PREADV 7 / PWRITEV 8; the
POLLIN/POLLRDNORM mask bits; per-door wrappers on the
correct w25_sc arities). Raw syscalls, hand-built
packed structs -- no libaio, exactly as dispatched.
Every verdict was host-probed on 6.8.0-1061-aws under
`sudo -n` BEFORE the guest run
(kernel/logs/w25-aio/host-probe.log records the strace
of all five doors with decoded names plus the persona's
verbatim mark wire on the host).

The lane proves the whole contract honestly:

- **The identity probe.** `ini` records pid=1 ppid=0
  (the persona IS /init; on the host sanity run the
  same line reads ok=0 under a nonzero pid -- expected,
  the persona only parks as init).
- **The ctx lifecycle.** `stp` proves two live
  DISTINCT nonzero contexts coexist (io_setup 8 then
  io_setup 4, both rc=0, ctx values unequal) -- the
  door is not a singleton.
- **The edge doors.** `edg`: nr_events=0 -> -EINVAL,
  NULL ctxp -> -EFAULT, nr_events=1<<30 -> -EINVAL,
  and a refused setup leaves *ctxp==0 (both after the
  0-ask and the 1<<30-ask); io_destroy(0xDEADBEEF) ->
  -EINVAL for a ctx that was never created.
- **The single submit.** `sub`: one PREAD iocb on the
  26-byte baked data file submits rc=1, reaps rc=1,
  event res=26, and the persona's own pread64 readback
  equals the event's count; the event's data==our udata
  sentinel and obj==our iocb pointer (the kernel echoes
  both fields verbatim); the delivered bytes are
  byte-exact vs the file contents.
- **The batch.** `bat`: four iocbs in one submit
  (PREAD@6, PREADV@0 into an iovec, PWRITEV@0, PWRITE@8
  into /aow) all complete res=8; a pread64 of the
  written range reads wpay+wpay back (the two write
  iocbs landed at offsets 0 and 8). Then a 12-iocb
  submit on the 8-slot context returns rc=12 -- an
  over-capacity ask on the FIRST submit (not the
  buffered-queue cap; the cap binds total in-flight,
  not per-call) still submits all twelve and reaps
  twelve events.
- **The cancel door.** `cnc`: a pending POLL iocb on
  an unwritten pipe's read end cancels -> -EINPROGRESS
  (the kernel can't retract a poll wait), and the
  event then lands honestly (res=0, udata ours). A
  completed iocb cancels -> -EINVAL; a never-submitted
  one -> -EINVAL; NULL iocb pointer -> -EFAULT; NULL
  result pointer -> -EINVAL (the result write fault is
  not reached -- the EINVAL fires first); a garbage ctx
  -> -EINVAL.
- **The EINVAL lattice.** `ein`: io_submit nr=-1 ->
  -EINVAL; nr=0 with NULL iocbpp -> rc 0 (submits
  nothing, honest success); opcode 0xff -> -EINVAL;
  the reserved IOCB_CMD_NOOP opcode -> -EINVAL (the
  enum names it but the submit path refuses it);
  io_getevents min>nr -> -EINVAL, min=-1 -> -EINVAL,
  nr=-1 -> -EINVAL.
- **The EFAULT lattice.** `efd`: io_setup with an
  unmapped ctxp -> -EFAULT; io_submit with an unmapped
  iocb pointer inside the array -> -EFAULT; NULL iocbpp
  with nr=1 -> -EFAULT; io_getevents with an unmapped
  event pointer (with a pending event staged so the
  kernel actually writes through it) -> -EFAULT, then
  the same event drains honestly on a mapped pointer;
  unmapped timespec pointer -> -EFAULT. (Mechanics
  note, probe-verified: an empty completion ring
  returns 0 WITHOUT touching the event pointer -- the
  EFAULT only lands when there's an event to write.)
- **Cross-process isolation.** `ect`: every door on a
  garbage ctx -> -EINVAL; then a forked CHILD's
  io_getevents/io_submit/io_cancel/io_destroy on the
  parent's ctx ALL return -EINVAL (the ctx is bound to
  the owning mm; the child exits 0x40+4=68 with its
  four refusals tallied) and the parent ctx survives
  (a subsequent reap returns rc>=0).
- **The timeout door.** `etm`: io_getevents(0,0,ts0)
  -> 0, (0,1,ts50ms) -> 0 (elapses), (1,1,ts0) -> 0
  (min unmet, zero wait); then a POLL submit on a pipe
  the 200ms-sleeping child is about to write: the
  zero-time reap returns 0, the post-write reap
  returns 1 with res=POLLIN|POLLRDNORM=65 and udata
  ours -- the poll event model end-to-end.
- **The per-iocb error surface.** `efa`: PREAD on a
  bad fd refuses AT THE SUBMIT DOOR with rc -EBADF
  (no event is produced -- the getevents that follows
  returns 0); PREAD with an unmapped buf lands an
  EVENT whose res is -EFAULT (the I/O fault surfaces
  in the completion, not the submit); PREAD past EOF
  lands an event res=0 (a short read is success, not
  an error); PWRITE on an O_RDONLY fd refuses at the
  submit door -EBADF; FSYNC and FDSYNC ops land clean
  events res=0.
- **The destroy taxonomy.** `dst`: io_destroy on a
  live ctx -> 0, the double destroy -> -EINVAL, and
  afterwards submit/getevents/cancel on the dead ctx
  ALL -> -EINVAL; a final io_destroy of the first ctx
  -> 0. No ctx leak, no use-after-free semantics --
  the door is value-checked not handle-aliased.
- **The call ledger.** `cnt`: the persona's own
  counted door calls print su=6 ds=5 sb=20 cn=8 ge=23
  (io_setup x6, io_destroy x5, io_submit x20,
  io_cancel x8, io_getevents x23 -- the forked
  children's probe calls are deliberately uncounted:
  the ledger is the parent's own door traffic).
- **The aggregate.** `w25ao all`: the thirteen stage
  flags print and ok=1 only if every stage held.

Emit discipline, verbatim as dispatched: `w25ao
<stage>` marks emit ONLY after the stage's own rc
checks pass; `w25ao fail <stage>` aborts the persona
(the fail token precedes the stage tag so a THR-line
matcher can't alias it); `w25ao bnd rc=<neg>` is the
honest -ENOSYS/-EOPNOTSUPP bound path (never taken on
this kernel); `w25xz` hush marks are uncounted; the
persona is the single COM1 writer (forked children
never emit); each line fits inside the 240-byte THR
window so no needle straddles a chunk boundary.

The carrier run is UNPATCHED tip (the irq-kick-wedge
fix landed in tip already). The canonical featured
invocation (VMM_SMOKE_FEATURES=w22-virtio-console)
wedged on this box the same way w25-bpf recorded --
vmm_smoke's ring-3 vcpu thread faulted on its stack
guard page inside virtio::queue::SplitQueue::pop_avail
(#PF-EMERG cr2==rsp :28944 of the frozen r1 log) then
the watchdog printed `w25 stall exits=4713`; the
wedge is payload-independent (bpf exonerated its
persona the same way; the crash site is the
virtio-console device model, not the census arms --
which are only reachable on completed uart lines, and
no w25ao line ever emitted in that run). The
featureless carrier run (no w22-virtio-console
device, no queue churn) completed the identical wire
end-to-end and is the committed evidence
(kernel/logs/w25-aio/carrier-release.host-smp1-m768.log);
the frozen featured r1 artifacts sit beside it as the
verbatim wedge signature.

The census machinery in vmm_smoke/src/linux_leg.rs is
pure addition in chronological-END position: the
w25ao_dec_field helper after w25bp's, the 19 counter
decls after the w25bp decl block, the fourteen THR-line
arms after the w25bp arms in both the live-line and
tail-flush sites, and the `w25ao done:` print block
after `w25bp done:` -- the counters and arms are
feature-independent (they parse uart lines only).

Pins (kernel/tests/r01a-host/src/r_w25_aio.rs, 8
tests): machinery_intact_at_tip (the decls, needles,
double arms, print order, ledger counters),
guest_init_wired (persona shape + door table + the
n_sb++ == 20 / n_cn++ == 8 / n_ge++ == 23 / n_su++ ==
6 / n_ds++ == 5 call-site ledgers),
carrier_log_aio_proof (the fifteen mark needles with
per-field verdicts + the wire-order chain),
census_honest (14 stage counts == 1 + the ledger +
mark counts), stage_span_reaimed (the armed
limit: 4091 / base: 3888 / this lane's grafted clause
with the union ELF numbers), docs_hold_mechanism,
sidecar_holds_invocation, lane_bookkeeping (TRACK-U
row + .gitignore + doc + sidecar + evidence dir).
