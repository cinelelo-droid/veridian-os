# W16-NOHZ-BROADCAST -- the committed wake that died in VM-entry: interrupt-window exiting for the blocked guest

Lane: `feat/w16-nohz-broadcast` off `origin/wave1/integration`.
Evidence: the pre-fix bound tail preserved verbatim at
`kernel/logs/w16-nohz-broadcast/carrier-bound-quiet-halt.log`
(182,432 lines, sha256-paired cmd.txt) and the post-fix canonical
`kernel/logs/w16-nohz-broadcast/carrier-release.host-smp1-m768.log`.

## The named frontier

The w15-halt-wake lane gave the parked vCPU an in-model park loop:
per-poll service quantum (pit2/lapic tick, pit/rtc/hpet advance,
UART wire, virtio drains), a peek->commit->take wake pick through
the same `vm_inject_interrupt` door, and an honest bound --
`w15 park bound: 2048 polls without a deliverable vector if=`.

The w15-net-bind tip then showed the real defect one layer down.
The guest is parked in `pv_native_safe_halt` mid-initcall
(post-`Serial: 8250`, ~20K PIO exits in, `w15 done: kernel_hi=1
user_exits=0`), a timer vector DOES come due, the commit lands --
and the injection dies at VM-entry, verbatim:

```text
[vmm_smoke] w9 halt: rip=0xffffffff822b56cf rsp=0xffffffff82c03e80 rflags=0x206 if=1
[vmm_smoke] w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0
[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
[HYP] VM-entry vmresume phys=0x2c38000
[HYP] VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff822b56cf -> stop
[HYP] entry-fail image: efer=0xd01 entry=0x13fb intst=0x1 act=0x0 dbgctl=0x0 ...
[vmm_smoke] w4 exit 15 p0=0x80000021
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff822b56ce -> stop
[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
[vmm_smoke] w4 run done: exits=34060 guest_bytes=16259 unsupported_msrs=0
[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049
```

The nohz/broadcast wait class is visible in the armed state:
`lvtt=0x400ec` is the LAPIC timer in TSC-deadline mode
(bits[18:17]=0b10, vector 0xec, counts at zero), and the vector
that came due first is the ioapic-redirected PIT IRQ0 -- `vec=0x20
src=4` (`src=4` is `ioapic.peek_pending()` /
`ioapic.assert_line(2)` in the park pick order nmi=1 due=2 ipi=3
ioapic=4 pic=5 pit2=6). The parked guest halted IF=1 exactly
because it is waiting on that tick broadcast; the broadcast fired
and the delivery is what failed.

## Cause-class decomposition

**The mechanism, verbatim.** `pv_native_safe_halt` disassembles
(vmlinux `target/linux-guest/.../linux-7.1.13/vmlinux`):
`0xffffffff822b56cd: sti` / `0xffffffff822b56ce: hlt` /
`0xffffffff822b56cf: jmp __x86_return_thunk`. `sti` sets
interruptibility `blocked-by-STI` (VMCS 0x4824 bit 0) until the
*next instruction retires* -- under `sti; hlt` that shadow covers
the whole halt. The committed `vm_inject_interrupt` staged the
vector; `vmxrun::vcpu_run` `take()`d it into VM-entry interrupt-
info (`ty=0` external for vec>=32), and VM-entry refused: the
guest non-register-state checks at SDM Vol.3C 26.3.1.5 reject a
vectoring event while interruptibility blocks it (26.6.1 defines
the field's semantics). `reason=0x80000021` (VM-entry
failure, nested guest-state check), the image verbatim:
`intst=0x1`.

**The consume-at-take drop.** `vcpu_run`'s
`(*vcpu).staged_inject.take()` consumed the staged vector *before*
entry -- so the refused inject was not retried, it was lost. The
leg's commit already debited the source (`ioapic.take_pending()`)
behind the `is_ok()` arm -- the source believes it delivered.
Every subsequent wake attempt repeats the same lose-lose; the
park bound at 2048 polls is the honest name for it.

**Why the leg alone cannot fix it.** The leg has no guest-side
window to wait on: the vCPU exits only on HLT (the shadow's own
exit), and the wake commit is correct by the door's contract --
the hypervisor's staged-inject path is where the retry has to
live. An NMI carrier was rejected: the guest's NMI path runs
IF=0 and cannot bridge an ext-int, and `swallow_nmi` dedup would
silence the wake for later real NMIs. A new inject ABI door was
rejected: none exists, and one is [DECISAO]-grade by the lane
rules.

**The fix -- the canonical VMX mechanism.** CPU_BASED execution
control bit 2, *interrupt-window exiting* (SDM Vol.3C 24.6.2):
while the bit is set the processor exits at the first guest
instruction boundary where event injection is not blocked. The
staged vector is then injected on the *next* entry through the
same single inject path -- no second door, no leg surgery, no
ABI surface. The `sti; hlt` shadow clears at the boundary after
`hlt` exits... the guest's `jmp __x86_return_thunk` retires, the
window opens, the deferred vector lands.

## Decision

`kernel/src/arch/x86_64/vmx.rs` + `kernel/src/arch/x86_64/vmxrun.rs`:

1. `CPU_BASED_INTERRUPT_WINDOW_EXITING = 1 << 2`; `VmxCapabilities`
   gains `int_window` read off the proc-based allowed-1 mask in
   `init_bsp_probe` (a platform folding the bit off keeps the
   staged latch -- the vector then waits at the next deliverable
   exit instead of dying in the entry-fail image).
2. `vcpu_run`'s inject block now pre-checks deliverability before
   writing `VM_ENTRY_INTR_INFO` (0x4016): interruptibility[2:0]
   clear for every type (an intentional superset of the 26.3.1.5
   table -- a defer only delays, never loses), `blocked-by-NMI`
   (bit 3) clear for NMI,
   `RFLAGS.IF` set for external interrupts. An undeliverable
   inject is re-latched on `staged_inject` (and `reported_exception`
   restored), no entry event is written, and CPU_BASED bit 2 is
   armed only while a deferred EXTERNAL interrupt waits (the exit
   certifies exactly ext-int readiness -- corr-w16-nohz-broadcast
   F-W16NB-REV-2); a deliverable entry clears the bit. The arm is
   per-entry because `configure_vmcs_execution_controls` rewrites
   the field every run. Bounded marker `[HYP] w16 inject defer
   vec=.. window=..` (first 8, `W16_DEFER_SEEN` counter).
3. Leg census only (vmm_smoke is test-domain, zero `kernel/src`
   semantics there): the reason-7 window exit surfaces through
   the existing `VmExit::Unknown` map as `p0=0x7` and is counted
   like any real exit. The two instructions are distinct: the
   shadowed `hlt` exited UNRETIRED -- that non-retirement is why
   bit 0 survived into the `intst=0x1` entry-fail -- and the
   boundary instruction the window exit reports at has not
   executed (the exit is taken at the boundary); the block cleared
   on the intervening `jmp __x86_return_thunk`'s retirement.
   `[vmm_smoke] w16 irq-window exit @exits=`
   bounded at 16 verbatim lines, `w16 done: window_exits=` tail.

## Consequences

- The deferred inject survives the entry-fail class entirely:
  interruptibility-blocked entries no longer consume vectors.
- r41_1's frozen `interrupt_window_is_svm_shaped` pin
  (`!vmx.contains("INTERRUPT_WINDOW")`) flips red by design --
  the bit is no longer SVM-shaped; integrator-owned expected-red,
  classified in the sidecar.
- `w16 irq-window exit` lines give the lane verbatim evidence of
  the mechanism firing; the deliverable-boundary claim lives in
  the serial tail (boot progress past `Serial: 8250` onward),
  not in this document.
- Parked bounds stay named, never hidden: a platform without the
  window bit keeps `w15 park bound:` verbatim.

## Parked items (named, honest)

- Nested-VMX-KVM specifics: this run is `nested-VMX-KVM-Intel`;
  the window bit is folded off where the processor disallows it
  and the deferred latch still wins over consume-at-take.
- The nohz broadcast *sources* (LAPTT TSCD due, hpet legacy
  replacement) are unchanged -- the bound was never that no
  source existed; the timer fired (`w15 wake vec=0x20 src=4`)
  and the delivery died.
- Sibling lanes' bounds (post-userspace #DF park, blk/net device
  walks) are unaffected.
