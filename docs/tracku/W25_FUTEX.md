# W25-FUTEX -- first futex(2) wait/wake path end-to-end in
# the guest: a parked FUTEX_WAIT resumed by the waker's
# bump + FUTEX_WAKE (the kernel's own waiter count on the
# wire), the FUTEX_*_PRIVATE pair end to end, the kernel's
# CLONE_CHILD_CLEARTID clear+wake join, and the
# -EAGAIN / -ETIMEDOUT / empty-queue-wake solo doors

This lane lands the first **futex(2) surface as the measured
object** in the guest: futex traffic previously appeared in
the tree only as persona-internal machinery (w25-pthread's
mutex/join waits, w25-process-lifecycle's gates); the
wait/wake rendezvous itself, the wait-before-wake /
wrong-expected refusal taxonomy, the timeout door, and the
_PRIVATE key-space pair were never measured.

The persona is the w25-family shape: one static `-nostdlib`
binary packed as a standalone initramfs (no busybox), the
whole-line COM1 emits built by the shared `w25-proc-uart.h`
helpers plus this lane's `w25-futex-uart.h` door header,
which layers `w25-pt-uart.h`'s clone/futex doors (futex 202
/ clone 56 / gettid 186, the FUTEX_WAIT 0 / FUTEX_WAKE 1 /
FUTEX_PRIVATE 0x80 op words, the CLONE_VM 0x100 /
CLONE_FS 0x200 / CLONE_FILES 0x400 / CLONE_SIGHAND 0x800 /
CLONE_SYSVSEM 0x40000 / CLONE_THREAD 0x10000 /
CLONE_PARENT_SETTID 0x100000 / CLONE_CHILD_CLEARTID 0x200000
flag words) and adds clock_gettime 228 / CLOCK_MONOTONIC 1 /
EAGAIN 11 / ETIMEDOUT 110 -- every verdict host-probed on
6.8.0-1061-aws under sudo unshare BEFORE the guest run
(parent `futex(cond, WAIT)` parked unfinished, child bump +
`FUTEX_WAKE` returning 1, join `futex(ctid, WAIT)` resumed
0 by the child's `exit(0)` clear+wake, private pair parked +
woken 1).

The lane proves the whole contract honestly:

- **The solo doors first.** `ini` records pid=1 ppid=0 (the
  persona IS /init). `ega` arms a FUTEX_WAIT on the scratch
  word with the WRONG expected value -> `-EAGAIN` verbatim
  (rc=-11) -- the value mismatch refusal. `ewk` wakes an
  empty queue -> rc 0 (the kernel's own waiter count: zero
  parked). `tmo` arms a bounded FUTEX_WAIT with a 50ms
  CLOCK_MONOTONIC timeout -> `-ETIMEDOUT` verbatim (rc=-110,
  elapsed ms recorded).
- **The waker thread.** `map` allocates the child's 64 KiB
  stack (anonymous private mmap); `crt` runs clone(2) with
  CLONE_VM|FS|FILES|SIGHAND|SYSVSEM|THREAD|PARENT_SETTID|
  CHILD_CLEARTID -- the thread shares the address space, the
  kernel stores its tid at `ptid`, and will clear+wake
  `ctid` at exit. The clone dispatch pad is `noinline` so
  the child lands on a real frame on its fresh stack; the
  parent CAS-publishes ctid so the waker never touches a
  stale join word.
- **The shared rendezvous (`wak`).** The child parks on an
  arm word (FUTEX_WAIT), the parent publishes the arm and
  wakes it, and only then does the child bump `cond_a` and
  issue `FUTEX_WAKE(1)` -- while a 100 ms wake-tail
  (nanosleep) guarantees the parent is parked inside its own
  wait loop. The parent's FUTEX_WAIT(cond_a, expected 0)
  resumes, observes the bump (val=1), and the child's wake
  rc is recorded verbatim: `wkr=1` is the kernel's own
  count of parked woken waiters -- the wake hit exactly the
  one parked waiter (waits=1 woke=1).
- **The PRIVATE pair (`prv`).** Same rendezvous on a second
  arm/cond pair, both doors carrying FUTEX_PRIVATE --
  FUTEX_WAIT_PRIVATE on the waits, FUTEX_WAKE_PRIVATE on the
  child's wake -- the process-private key space end to end
  (pw=1 on the ledger).
- **The join (`ext`).** The parent publishes `join_in`, the
  child wakes on it, exits after a 200 ms tail -- and the
  kernel's own clear_child_tid path writes 0 to `ctid` and
  wakes the mm-shared-keyed futex queue: the parent's parked
  `futex(ctid, WAIT)` resumes, ctid reads 0, and the
  recorded child tid equals the clone return. (The key
  discipline matters: a _PRIVATE wait there would sleep
  through the kernel's shared-keyed wake forever.)
- **Drained wake + teardown.** `zro` wakes the now-empty
  cond_a queue -> rc 0 again (the second empty-wake door);
  `unm` unmaps the child stack -> rc 0; `cnt` carries the
  per-call ledger `w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1` (5
  wait calls: ega+tmo+one-per-rendezvous; 1 EAGAIN; 1
  ETIMEDOUT; 2 zero-waiter wakes; 5 wake calls incl. the arm
  and join publishes; 2 child-recorded waiter-hits; 1
  private wait; 1 waker thread); `all` re-prints every
  per-stage verdict.

Marks ride the whole-line COM1 ledger: `w25fu <stage>
<fields> ok=N`, emitted AFTER each stage's own rc check --
on failure the counted mark still emits carrying ok=0
FIRST, and only then does the `w25fu <stage> fail` abort
line flush and park the persona (mark-then-fail order).
Fail + park exist only at the map/crt/unm stages -- the
other ten stages carry no abort site at all, so a failed
check there emits its ok=0 mark and the persona continues
(the `all` aggregate carries the 0). Every counted mark is
a singleton on this green wire; under the deliberate
`contains("w25fu <stage> ")` census alias an aborted stage
would count TWICE (the ok=0 mark plus the fail line), so
the each-stage-once rationale holds only on the green
wire. The `w25fw` hush preamble
(printk-mute / echo-off / mounts / dbg) is a separate
prefix, uncounted. The persona never forks (pid 1, single
COM1 writer); the waker is a clone()ed thread on the same
mm.

The carrier's `w25fu done:` census counts the thirteen stage
markers plus the cnt mark's eight ledger fields -- all stage
fields 1 on the wire, ledger verbatim:

    [guest] w25fu ini pid=1 ppid=0 ok=1
    [guest] w25fu ega rc=-11 ok=1
    [guest] w25fu ewk rc=0 ok=1
    [guest] w25fu tmo rc=-110 ms=50 ok=1
    [guest] w25fu map stk=00007f383f85d000 ok=1
    [guest] w25fu crt tid=375 ptid=375 ok=1
    [guest] w25fu wak waits=1 woke=1 val=1 wkr=1 ok=1
    [guest] w25fu prv waits=1 woke=1 val=1 wkr=1 ok=1
    [guest] w25fu ext waits=1 woke=1 ctid=0 kid=375 ok=1
    [guest] w25fu zro rc=0 ok=1
    [guest] w25fu unm rc=0 ok=1
    [guest] w25fu cnt w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1 ok=1
    [guest] w25fu all ini=1 ega=1 ewk=1 tmo=1 map=1 crt=1
           wak=1 prv=1 ext=1 zro=1 unm=1 cnt=1 ok=1
    [vmm_smoke] w25fu done: ini=1 ega=1 ewk=1 tmo=1 map=1
            crt=1 wak=1 prv=1 ext=1 zro=1 unm=1 cnt=1
            all=1 w=5 e=1 t=1 z=2 k=5 n=2 pw=1 thr=1
    [vmm_smoke] exiting; teardown via SYS_PROCESS_EXIT

Evidence: `kernel/logs/w25-futex/carrier-release.
host-smp1-m768.log` (+ `.cmd.txt`), sidecar
`kernel/logs/solo-integration/w25-futex.cmd.txt`, host pins
`kernel/tests/r01a-host/src/r_w25_futex.rs`.
stage_span: `init/src/loader.rs` mega-line
`/* Re-aim (w25-futex union, FEATURED re-measure) */` -- the
twenty-one w25fu census arms + the w/e/t/z/k/n/pw/thr ledger
parses + `w25fu done` print unioned on top of the
corr-w25-fadvise tip grew the FEATURED union ELF one page
(first LOAD 142 -> 143; agent.ld-linked, readelf per-segment
ceil(filesz/4096) + 16 stack + DDENV): 170 PT_LOAD pages
(143+16+11) = demand 187, band 3888..4075, `limit: 4074 ->
4075`, merged-tip ELF sha256
dc2b866164cee7f2b649fe0f36a2492f3b18e9d706a3e15fcaaf0fa6822a1b5d.
