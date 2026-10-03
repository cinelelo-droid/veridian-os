# W19-RESET-STACK-UNDERRUN -- lane doc

Branch `feat/w19-reset-stack-underrun` off
`origin/wave1/integration`; PR base `wave1/integration`, title
`w19-reset-stack-underrun: xN`.

## Mission (work order)

On the canonical carrier run (SysRq-C panic -> triple -> reset
door fires -> SYS_VM_RESET commit), the commit rebuild path
underruns thread-7's stack -- the run surfaces it after
`v=0xe -> triple` -> `w17r reset commit n=1 gen=1`. Root-cause
the underrun precisely (which thread, which frame chain, how
deep, sizing vs recursion) and fix at the correct level.
Evidence: the underrun gone in a committed carrier log + the
reset commit reaching the next named bound (the second boot's
own progress is the w19-second-boot lane's deliverable; this
lane's milestone is the underrun closed + the commit completing
cleanly).

## Root cause (the three axes decomposed)

1. **Thread 7 is the vmm_smoke domain's bound thread**, same as
   the w14 tail -- `[loader] Spawning driver domain
   'vmm_smoke.elf'` -> `[SCHED] Created managed user thread
   "tcb-child" idx=7` (the carrier's own `alive tid=9` print is
   the userspace tid, not the kernel TCB index). The fault frame
   is ring-3 (CS=0x23) in the VMM's own address space -- not the
   guest, not a kernel worker.

2. **The #PF is a stack underrun.** err=0x6 decodes
   user|write|!present; cr2 0x7ffffffe7bf0 and rsp
   0x7ffffffe7bf8 are both below the 8-page domain-stack floor
   0x7ffffffe8000 (32 KiB ending at 0x7fffffff0000), and
   rsp - cr2 = 8 -- the write is a `call`'s own return-address
   push landing on the unmapped page below the stack.

3. **The park is designed semantics, not the defect.**
   `handle_user_fault` routes the ring-3 vector; with no per-TCB
   `fault_handler`, `park_faulted` prints `[USERFAULT]` and
   blocks the thread Faulted (F-ARCH-1-4). The fix removes the
   fault, it does not touch the park.

## The frame chain (fault-time symbolization)

Disassembling the built vmm_smoke.elf at rip 0x4017a6 lands on
`call zeropage::build` inside the commit's `authored_fill`
closure (`runs2_0`), called from `linux_leg::run`'s consumer
loop at the SYS_VM_RESET commit arm:

```text
_start            (entry stub, near-zero frame)
  -> run          frame 0x7B18 = 31,600 B -- loop-live state:
                  GpaMap (~2 KiB), Lapic regs (~1 KiB), Uart
                  (512 B), the device models + census arrays
                  held across the consumer loop
    -> authored_fill (the `runs2_0` closure)  sub $0x738 = 1,848 B
      -> zeropage::build                      shallow (~24 B)
```

Measured live depth at the fault: STACK_TOP - rsp =
0x7fffffff0000 - 0x7ffffffe7bf8 = 0x8408 = 33,800 B vs the
32,768 B provision -- an 1,032 B deficit at `zeropage::build`,
and the deepest sibling arm of the same closure
(`acpi::emit_all`, ~700 B callee frame vs ~24 B) would have
needed ~0.7 KiB more had it run first. Worst-chain peak
~34.6 KiB against the 32 KiB provision.

**Sizing, not recursion.** Every byte of `run`'s frame is
legitimately live loop state (the device models the rebuild
arms reset, the census arrays, the pending door latches); the
closure's own frame is its authored-slot buffers. No recursion
exists on the chain and no pathological walk exists below it --
the reset commit simply needs more than 32 KiB on this stack.
Restructuring `run` to shave the frame is a refactor with zero
defect to show for it; the correct fix level is sizing, the w14
lane's own precedent (4 -> 8 pages on the same arm for the same
class of bound).

## Fix at the cause

`init/src/loader.rs` only -- test-domain provisioning, zero
`kernel/src`/`shared`/`vmm_smoke` bytes:

- `domain_stack_pages(spec)`: `vmm_smoke.elf` arm 8 -> 16
  pages (64 KiB) -- bounds the measured ~34.6 KiB worst-chain
  peak with ~46% headroom (the w14 doubling precedent). Every
  other driver domain keeps `DOMAIN_STACK_PAGES` (4).
- `stage_span` for the vmm spec re-aimed `3888..3990` ->
  `3888..3998` (demand 102 -> 110 = 93 PT_LOAD + 16 stack +
  DDENV), inside the 4096 fence, with the
  `Re-aim (w19-reset-stack-underrun)` comment.
- The helper stays wired into both the stage-demand preflight
  and the staging loop, so the declared span always equals the
  provision.

Rejected alternatives: restructuring `run`'s consumer-loop
frame (a refactor with no defect to close; the depth is
legitimately needed); registering a `fault_handler` for
thread 7 (hides the fault -- directly forbidden by the w14
precedent); a global `DOMAIN_STACK_PAGES` bump (over-provisions
every domain).

## Evidence

Canonical fresh log:
`kernel/logs/w19-reset-stack-underrun/carrier-release.host-smp1-m768.log`
(same recipe as the corr lane:
`tools/run-w3-linux-guest-r2.sh --linux-guest-carrier --cpu host
--smp 1 --memory 768 --release`).

Base reproduction (this session, unmodified base): identical
fault -- `cr2=0x00007ffffffe7bf0 rip=0x00000000004017a6
rsp=0x00007ffffffe7bf8 err=0x6` -> `[USERFAULT] ... parking
thread 7` -- byte-identical to the committed corr carrier tail,
confirming the defect is pre-existing and integrator-owned, not
a product of this lane.

NEW TAIL -- the commit completes: `w17r reset commit n=1`
lands, `w17r re-authored: flat-32 entry` prints (the rebuild
finishes all five authored slots + the entry re-author), and
zero `[USERFAULT]`/`parking thread` lines appear anywhere in
the run. The reset commit reaches its next named bound -- the
second boot's own doors -- which is where this lane stops and
the w19-second-boot lane's deliverable begins.

## Bookkeeping

- Census pins:
  `kernel/tests/r01a-host/src/r_w19_reset_stack_underrun.rs`
  (7 tests: prior-tail verbatim + underrun arithmetic, the
  commit-rebuild chain, fix wiring, stage_span 3998 demand,
  new-tail completion, docs, bookkeeping).
- TRACK-U END row `| w19-reset-stack-underrun |`.
- lib.rs x3 admits (sorted MODS + sorted ROWS + END decl with
  the lane comment block).
- `.gitignore` `!kernel/logs/w19-reset-stack-underrun/**/*.log`.
- Sidecar
  `kernel/logs/solo-integration/w19-reset-stack-underrun.cmd.txt`.
- Carrier log committed under
  `kernel/logs/w19-reset-stack-underrun/`.
- Expected-red (integrator-owned, classified in the sidecar):
  loader/stage-span literal pins that named the 8-page arm,
  `init/src/loader.rs` LoC recounts, head-relative self-purity
  recounts.
