# W16-PF-DELIVERY -- controlled recoverable page fault in guest userspace, delivered end to end

Status: **DONE** on `feat/w16-pf-delivery` (base
`origin/wave1/integration` @`e010e66e5`). The full chain runs on the
committed canonical carrier log
`kernel/logs/w16-pf-delivery/carrier-release.host-smp1-m768.log`
(37,745 lines, sha256
`b985ebbbb68e15fa0f790d8b5f4d697dff5e3b8db785a8961a7c0b6c175d3158`):

`VM-exit #PF -> our inject door -> guest IDT #PF entry with correct
CR2 + error code -> guest resolves and CONTINUES` -- in ring 3, on a
probe binary that announces each VA before touching it, so the log
pairs every announce with the exit whose qualification equals it.
No `w4 exception vector=0x8` (#DF) and no triple fault anywhere in
the run.

## 1. What the lane had to deliver

The w15 exception-delivery chain parked at the first user fault:
the leg reflected the #PF but the guest escalated -- no TSS/IST
stacking, CR2 delivery, or error-code pairing was verified, and a
halted `sti;hlt` site swallowed wake injects. The brief: deliver a
controlled recoverable #PF in guest userspace end to end, and if
the fault escalates to #DF/#TF, root-cause the escalation
mechanically and close the real gap.

## 2. What landed (four mechanical gaps closed)

1. **CR2 shadow** -- CR2 has no VMCS field; the register is
   host-owned for the whole exit->entry span and the leg's own
   fault surface clobbered it. `VcpuObject.reported_pf_qual`
   (`kernel/src/vm.rs`) stashes the exit qualification at decode;
   the vmxrun entry arm restores it with `vmx::write_cr2` inside
   the `without_interrupts` window on both the vmlaunch and
   vmresume paths (`kernel/src/arch/x86_64/vmxrun.rs`).
2. **SDM error-code rule** -- vectors {8,10,11,12,13,14,17,21}
   must arrive with intr-info bit11 set or VM-entry fails
   `vm_instruction_error=0x7` (seen verbatim on early runs as
   `ii=0x8000030e ec=0x0`). The code was being lost twice: the
   tail queue carried bare vectors (an interleaved non-Exception
   exit clears `reported_exception`), and the staged head never
   captured the code. `staged_inject_tail` is now
   `heapless::Vec<(u8, Option<u32>), 4>` and the new
   `staged_inject_code: Option<u32>` pins the head's code at
   commit inside `inject_interrupt_vcpu` (both doors). The
   consume path merges `reported_exception` match-then-take with
   the head's captured code.
3. **Exception ordering** -- real hardware takes a queued
   exception ahead of an armed async event regardless of commit
   order. The consume path promotes a tail exception (`<32`) in
   front of an armed ext-int head, demoting the ext-int back onto
   the tail.
4. **Halt swallow** -- an ext-int injected at a halted `sti;hlt`
   site died in the block-by-STI shadow (GUEST_INTERRUPTIBILITY
   0x4824 bit0 persists in the halted VMCS; the event never
   reaches the IDT). GUEST_ACTIVITY_STATE 0x4826 reads ACTIVE
   after a HLT exit, so the gate keys on the new
   `last_exit_hlt` latch instead and clears intst bits 0..3
   before arming. A *running* guest with a blocking shadow
   re-queues the event to the tail (bounded `w16 def` census);
   exceptions and NMIs skip the gate entirely.

Also: `w16 del vec=.. ty=.. rip=..` delivery census (bounded 64)
names each event the entry actually writes, so a dropped or
deferred inject shows in the record instead of being inferred.
An `entry-fail` image dump prints the full VMCS control/guest
block on non-zero entry status.

## 3. The probe

`tools/linux-guest/src/pf-probe.c` -- static binary, staged by
`post-build.sh` into `usr/bin/pf-probe`. It announces every step
on COM1 via `ioperm(0x3f8,8,1)` + `outb` (the carrier UART model
drains the same line the earlycon uses; guest console plumbing
proved unreliable for userspace TX), with /dev/kmsg, /dev/console
and /dev/ttyS0 fallbacks. Sequence: mmap 4 fresh anonymous pages,
announce `touch va=`, write fault (err bit1 set), announce
`read va=`, read fault (bit1 clear), announce `touch2 va=`, write
fault again, print `continued`. The overlay init runs it only when
the cmdline carries `pfprobe` (the lane cmdline does);
`rootfs-overlay/init` also mknods console/ttyS0/kmsg fallbacks.

## 4. Canonical evidence (verbatim)

```text
[vmm_smoke] w15 userspace: rip=0x40216f @exit=3908
[guest] ?vveridian-ldd guest: w16 pfprobe begin
[guest] veridian-ldd guest: w16 pfprobe touch va=0x7f1b2b30a000
[HYP] VM-exit reason=0x0 qual=0x7f1b2b30a000 rip=0x401086 -> stop
[guest] veridian-ldd guest: w16 pfprobe touched wr
[guest] veridian-ldd guest: w16 pfprobe read va=0x7f1b2b30b000
[HYP] VM-exit reason=0x0 qual=0x7f1b2b30b000 rip=0x4010a9 -> stop
[guest] veridian-ldd guest: w16 pfprobe touch2 va=0x7f1b2b30c000
[HYP] VM-exit reason=0x0 qual=0x7f1b2b30c000 rip=0x4010c4 -> stop
[guest] veridian-ldd guest: w16 pfprobe touched wr2
[guest] veridian-ldd guest: w16 pfprobe continued
[vmm_smoke] w4 run done: exits=4921 guest_bytes=1625 unsupported_msrs=0
[vmm_smoke] w15 done: halt_entries=256 wake_deliveries=0 resumed_exits=255 park_polls=2048
[vmm_smoke] w15 done: kernel_hi=1 user_exits=958 init_exits=958 first_rip=0x40216f @exit=3908 last_rip=0x479363 exc_lines=16
[vmm_smoke] w16 done: pf_exits=232
```

The same log's bounded reflect-chain census (`w16 del` bound 64,
`w16 pfd`/`w16 inj` bound 48) carries the head of the delivery
ledger -- `w16 pfd rip=0x40216f ... cpl=3 err=0x14`, `w16 inj
v=0xe`, `w16 del vec=0xe ty=3` -- but those bounds exhaust before
the probe window: the last `w16 del` prints at :29531 and the
last `w16 pfd`/`w16 inj` at :32731, while the ring-3 probes open
at :34697. The probe faults therefore leave no census prints of
their own; each ring-3 delivery is proven by the announce ->
`reason=0x0` exit whose `qual` equals the announced VA ->
progress-print receipt (the faulting store/load retired inside
the guest -- a receipt no failed or wrong-vector delivery could
produce), not by a printed census line.

## 5. Escalation frontier -- named, not hidden

- Zero `w4 exception vector=0x8` (#DF) and zero triple faults.
- Four `reason=0x80000021` invalid-guest-state entry bounces are
  observed (one early at `rip=0x1000`, three retries at
  `rip=0xffffffff81976cb6` mid-run); the entry-fail image dump
  captured each and the retry path recovered -- the run continued
  to the probe and past it. Parked verbatim, not chased: they are
  a VM-entry-fail class (recoverable), not a guest-visible fault
  escalation.
- Userspace tty-path writes (sh prompt, `/dev/console` echoes)
  never reached the leg's UART; the probe sidesteps via ioperm.
  Kernel printk reaches COM1 fine (`[guest]` lines flow). Named
  bound: the 8250 driver's guest-side TX path vs the model's
  LSR/THRE handling -- guests' kernel console works, userspace
  console writes don't. Orthogonal to fault delivery; recorded
  for the console lane.
- Evidence scope, recorded not hidden: the queue-side gaps --
  (2) the error-code tail and (3) exception-ahead-of-async
  ordering -- are code-closed but unexercised in the canonical
  run (`w16 def`=0, `[HYP] w16 inject defer`=0, `irq-window
  exit`=0: the tail never held an element, the promotion never
  ran, the running-blocked defer never fired); the run
  demonstrates gaps (1) and (4). The deferred-tail machinery
  itself -- its exercise, the tail-full drop on `let _ =`, the
  door's tail-blind occupancy, and the armed-event re-latch on
  an entry bounce (one armed ext-int was consumed and lost to a
  `reason=0x80000021` bounce at :12160-:12162; a VM-entry-fail
  class, not a guest fault) -- is assigned to the
  w17-inject-starvation lane which rewrites that machinery.

## 6. Gates (verbatim tails in the sidecar)

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo> cargo test --manifest-path <repo>/kernel/tests/r01a-host/Cargo.toml --lib`
- `bash tools/check-abi-freeze.sh`
- `cargo check -p vmm_smoke --target x86_64-unknown-none`
- rustfmt on own files only; US-ASCII authored lines; pre-existing
  drift listed, not fixed.
