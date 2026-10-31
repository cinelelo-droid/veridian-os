# W16-NOHZ-BROADCAST -- the deferred staged inject: interrupt-window exiting closes the `sti; hlt` eat-a-wake bound

Status: **BOUND-ENDED** on `feat/w16-nohz-broadcast` (base
`origin/wave1/integration` @`f252f4e15`). The guest parked in
`pv_native_safe_halt` mid-initcall (post-`Serial: 8250`, ~20K PIO
exits in): a timer vector came due, the wake committed through
`vm_inject_interrupt`, and VM-entry refused the vectoring event --
`reason=0x80000021`, `intst=0x1` (blocked-by-STI) -- while the
`take()` had already consumed it. Root-caused and closed at the
mechanism: `vcpu_run` now pre-checks deliverability per the SDM
26.3.1.5 guest non-register-state checks (the interruptibility-state
field's semantics live at 26.6.1),
keeps an undeliverable inject staged, and arms CPU_BASED bit 2
(interrupt-window exiting) so the vCPU exits at its first
interruptible boundary and the next entry carries the vector
through the same single inject path.

## 1. The defect, verbatim

The pre-fix bound tail is preserved at
`kernel/logs/w16-nohz-broadcast/carrier-bound-quiet-halt.log`
(182,432 lines, sha256-paired `carrier-bound-quiet-halt.cmd.txt`):

```text
[vmm_smoke] w9 halt: rip=0xffffffff822b56cf rsp=0xffffffff82c03e80 rflags=0x206 if=1
[vmm_smoke] w10 lapic lvtt=0x400ec svr=0x1ff tmict=0 tmcct=0 pending=0
[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
[HYP] VM-exit reason=0x80000021 qual=0x0 rip=0xffffffff822b56cf -> stop
[HYP] entry-fail image: efer=0xd01 entry=0x13fb intst=0x1 act=0x0 ...
[vmm_smoke] w4 exit 15 p0=0x80000021
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff822b56ce -> stop
[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
[vmm_smoke] w4 run done: exits=34060 guest_bytes=16259 unsupported_msrs=0
[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049
```

`pv_native_safe_halt` disassembly (built vmlinux
`target/linux-guest/buildroot-2026.08/output/build/linux-7.1.13/vmlinux`):

```text
0xffffffff822b56cd:  sti
0xffffffff822b56ce:  hlt
0xffffffff822b56cf:  jmp __x86_return_thunk
```

## 2. Root cause (named from the log + SDM, not the brief's guesses)

- `sti` sets interruptibility `blocked-by-STI` (VMCS
  `GUEST_INTERRUPTIBILITY` 0x4824 bit 0) until the next
  instruction retires -- under `sti; hlt` the shadow covers the
  whole halt. `hlt` exits (reason 0xc), the leg's park loop polls,
  the timer model fires (`vec=0x20 src=4` -- the ioapic-
  redirected PIT IRQ0; `src=4` = `ioapic.peek_pending()` /
  `assert_line(2)` in the pick order), the commit lands.
- `vcpu_run`'s `staged_inject.take()` consumed the vector and
  wrote `VM_ENTRY_INTR_INFO` (`ty=0` external). VM-entry rejects a
  vectoring event while the guest-state interruptibility check
  blocks it -- the rejection is the non-register-state check at
  SDM Vol.3C 26.3.1.5 (26.6.1 defines the field):
  `reason=0x80000021`, image
  `intst=0x1`. The refused vector was already consumed -- lost,
  not retried. Re-entry `hlt` exits again; every later attempt
  loses the same way; the park bound is the honest name.
- The nohz/broadcast class is verbatim in the armed state:
  `lvtt=0x400ec` = LAPIC timer in TSC-deadline mode
  (bits[18:17]=0b10, vec 0xec, counts zeroed). The bound was
  never "no source exists" -- the timer fired and delivery died.
- Rejected alternatives: leg-side retry (the leg has no guest-
  side window; the commit is right by the door's contract), NMI
  carrier (NMI handler runs IF=0, cannot bridge the ext-int;
  `swallow_nmi` dedup would silence real NMIs), a new inject ABI
  door (none exists; [DECISAO]-grade).

## 3. The fix (kernel-internally, same inject path, zero ABI surface)

`kernel/src/arch/x86_64/vmx.rs`:

- `CPU_BASED_INTERRUPT_WINDOW_EXITING = 1 << 2` (CPU_BASED bit 2,
  SDM 24.6.2).
- `VmxCapabilities.int_window` read off the proc-based allowed-1
  mask in `init_bsp_probe` -- the bit is writable only where the
  processor says so.

`kernel/src/arch/x86_64/vmxrun.rs` (`vcpu_run`'s inject block):

- Reads `VMCS_GUEST_INTERRUPTIBILITY` (0x4824) and checks
  deliverability by entry type before writing `VM_ENTRY_INTR_INFO`:
  interruptibility[2:0] must be clear for every event;
  `blocked-by-NMI` (bit 3) must be clear for NMI; `RFLAGS.IF` set
  for external interrupts.
- An undeliverable inject is re-latched (`staged_inject` +
  `reported_exception` restored), no entry event written, and --
  when `caps.int_window` -- CPU_BASED bit 2 is armed for this
  entry (the `VMCS_CTRL_CPU_BASED` field `0x4002` is rewritten
  per-run by `configure_vmcs_execution_controls`, so the arm is
  per-entry). The vCPU exits at its first interruptible boundary
  (the shadow's `jmp __x86_return_thunk` retiring); the next
  entry carries the vector through the same inject path.
- A platform folding the window bit off keeps the deferred
  latch -- the vector waits at the next deliverable exit rather
  than dying in the entry-fail image.
- Bounded marker `[HYP] w16 inject defer vec=.. window=..`
  (first 8 via `W16_DEFER_SEEN`).

`vmm_smoke/src/linux_leg.rs` (test-domain only, zero kernel/src
semantics): the reason-7 window exit surfaces via
`VmExit::Unknown` as `p0=0x7`; counted like any real exit (the
shadowed `hlt` exited unretired -- that is why bit 0 survived into
the `intst=0x1` entry-fail -- and the boundary instruction the
window exit reports at has not executed; the block cleared on the
intervening `jmp`'s retirement) in
`w16_window_exits`;
`[vmm_smoke] w16 irq-window exit @exits=` bounded at 16 lines
via `w16_window_log`; `w16 done: window_exits=` census tail
after the w15 init-runs line.

## 4. Census + evidence

- `w16 done: window_exits=` -- the `w16_window_exits` counter,
  reason-7 exits observed.
- `w16 irq-window exit @exits=` -- bounded verbatim (16).
- `[HYP] w16 inject defer vec=.. window=..` -- bounded verbatim (8).
- Canonical log `kernel/logs/w16-nohz-broadcast/
  carrier-release.host-smp1-m768.log` (182,432 lines, sha256
  `9cb716e9bd6667a34386dbcd06b6589fdee2c5092cb27c4bcfe717f0e341ccd7`,
  paired cmd.txt). Verbatim post-fix tail:

```text
[vmm_smoke] w15 wake vec=0x20 src=4 entry=1 polls=1
[HYP] VM-exit reason=0x7 qual=0x0 rip=0xffffffff822b7249 -> stop
[vmm_smoke] w16 irq-window exit @exits=34057
[vmm_smoke] w4 exit 15 p0=0x7
[HYP] VM-exit reason=0x30 qual=0x182 rip=0xffffffff812d885b -> stop
[HYP] VM-exit reason=0x30 qual=0x182 rip=0xffffffff812d885e -> stop
[HYP] VM-exit reason=0x30 qual=0x181 rip=0xffffffff812d888d -> stop
[HYP] VM-exit reason=0xc qual=0x0 rip=0xffffffff822b56ce -> stop
[vmm_smoke] w15 park bound: 2048 polls without a deliverable vector if=1
[vmm_smoke] w4 run done: exits=34061 guest_bytes=16259 unsupported_msrs=0
[vmm_smoke] w15 done: halt_entries=2 wake_deliveries=1 resumed_exits=1 park_polls=2049
[vmm_smoke] w16 done: window_exits=2
```

The mechanism landed end-to-end: the wake committed, the entry
deferred it under `blocked-by-STI`, the window exit retired the
`jmp __x86_return_thunk` boundary (rip moved past the halt site to
`0xffffffff822b7249`), the next entry carried vec 0x20, and the
guest ran handler text (three EPT first-touch exits at
`0xffffffff812d885b..88d` -- the interrupt service actually
executed) before re-halting at the same `pv_native_safe_halt`.
Earlier in the run the vec=0x40 probe defers rode the same path
(`w16 inject defer` x8, window exit `@exits=12951`).

The park bound re-trips under a renamed cause -- producer
absence, not delivery: the 5th TSCD handler armed no next
deadline (`w10 lapic lvtt=0x400ec ... pending=0`, the nohz
stop-tick on an external-event wait), and every leg-side
periodic producer is guest-disarmed (`pit2 ch0_armed=0`,
`hpet_fired=0`, `rtc_fires=0`, `ioapic_delivered=1` drains the
stale latch). The LAPIC tick path itself is proven end-to-end:
five `w8 msr w0x6e0=` deadline arms each paired with a
`w10 inject vec=0xec ok=1` delivery through the serviced-exit
chain. The next named bound is the tick-supply /
tick-broadcast-source class this lane's brief already called
out -- the parked vCPU needs a producer (an armed deadline, a
broadcast device, or a device IRQ) that neither guest program
nor platform now supplies; decoding the exact wait site and its
producer is the successor lane. This is the honest parked
bound: the delivery defect is closed, the supply bound stands
by name.

## 5. What this does NOT change

- Zero `shared/` bytes and zero ABI doors -- the deferred inject
  re-uses the existing `staged_inject` latch and the existing
  0x4016 write; `check-abi-freeze.sh` stays PASS.
- The w15 park shape is untouched: peek->commit->take order, the
  pick chain, the park-service quantum, the bound.
- The flap guard (`p0=0x80000021` uncounted) stays -- real
  entry-fails still print and skip, now unreachable on the
  interruptibility class.
- The reason-7 exit adds no leg-side decode: `VmExit::Unknown`
  already carries `raw: 7`; `exit_advances_rip` correctly does
  not list it.

## 6. Expected-red flips (classified, not chased)

- `r41_1::interrupt_window_is_svm_shaped` --
  `!vmx.contains("INTERRUPT_WINDOW")` is now false by design
  (frozen review pin, integrator-owned).
- `recount:kernel_loc` census literals drift by the kernel-side
  additions (+~90 lines across vmx.rs/vmxrun.rs).
- `assert_eq!(users, N)` census sites unchanged -- the recount
  predicate only counts pin files carrying
  `current_value`/`expected_count`/`expected_str_len`/
  `SUCCESSORS_SIZES`; this lane's pin file has none (stays 109).

## 7. Pins

`kernel/tests/r01a-host/src/r_w16_nohz_broadcast.rs` -- the bound
verbatim, the defer+arm mechanism anchors, the census lines, the
log evidence, the parked-bounds honesty, bookkeeping.
