# AUDIT-REPORT-ARCH-1 — the twelfth external adversarial audit cycle

**Lane:** `audit/arch-1` (audit-arch-1). Audited tree `1acbc157` on
`hoplite/parion-f1e092d0`. Read-only on `kernel/src`, `user/`, `init/`
— this lane adds this report, the host pins
`kernel/tests/r01a-host/src/r_arch_audit1.rs`, the README tally row,
the `| audit-arch-1 |` U-ledger row, and the lane sidecar. Conventions
replicated verbatim from the 39.2/ASSIST/INIT/SHELL/VFS/D3/CAP/LLM/
SCHED/MEM/VIRT cycles.

**Verdict:** `findings-filed` — **1c/4M/2m/2n** — F-ARCH-1-1..9 plus
notes A-ARCH-1-1..5. Host suite gate
`cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path kernel/tests/r01a-host/Cargo.toml`;
`tools/check-abi-freeze.sh`. TCG-only evidence, never hardware.

## A. Surfaces table

| surface | files | verdict |
|---|---|---|
| syscall entry/exit fastpath — register save/restore, user-RSP switch, swapgs/GS, rcx/r11 semantics, arg validation, IF state, kernel-stack bounds | `kernel/src/arch/x86_64/syscall.rs` (`syscall_entry`, `try_fastpath_lookup`, `set_kernel_stack`, `CpuLocal`), `kernel/src/syscall/abi.rs` (`SyscallFrame`), `kernel/src/arch/x86_64/context.rs` (`fastpath_resume_trampoline`, `user_mode_trampoline`) | `conformant` — A-ARCH-1-5 |
| interrupt/APIC core — IDT, vector allocation, spurious, EOI ordering, LAPIC timer calibration, IOAPIC MSI-X vs INTx | `kernel/src/arch/x86_64/{idt,interrupts,ioapic,pic,timer}.rs`, `smp.rs` (`calibrate_lapic_timer`, `setup_local_timer`, `lapic_set_oneshot`) | `findings-filed` — F-ARCH-1-5, F-ARCH-1-7; A-ARCH-1-3, A-ARCH-1-4 |
| context switch / TCB register frame — save/restore coverage, FPU/SSE, GS/FS base | `kernel/src/arch/x86_64/context.rs`, `kernel/src/arch/x86_64/tss.rs`, `kernel/src/sched/scheduler.rs` (`ensure_fpu_saved{,_in_queue}` + migration callers), `interrupts.rs` (`device_not_available_handler`) | `findings-filed` — F-ARCH-1-2, F-ARCH-1-3; A-ARCH-1-2 |
| SMP / per-CPU bring-up — AP startup, per-CPU stack/GDT/TSS, `current_cpu` resolution, global mutable state holds | `kernel/src/arch/x86_64/{smp,smp_bootstrap_model,bootstrap_slot,bootstrap_deadline,gdt,percpu-visible fields}.rs`, `mm/tlb.rs` (`current_cpu_index`, `register_online_cpu`) | `findings-filed` — F-ARCH-1-1 (the cycle's critical), F-ARCH-1-6 |
| hypervisor glue — SVM intercepts, VMRUN entry contract, `#VMEXIT` decode vs the Phase-41 model | `kernel/src/arch/x86_64/{svm,vmx}.rs`, `x86_64/hypervisor/{mod,backend,cpu}.rs`, `kernel/src/vm.rs` (`svm_vcpu_run`, exit-code translation) | `findings-filed` — F-ARCH-1-9 |
| usercopy recovery window — protected-RIP range, bounds, fault-table entries, copies crossing outside | `kernel/src/mm/usercopy.rs`, `kernel/src/mm/user_range.rs`, `interrupts.rs` (`usercopy_redirect_target`), `mm/vmm.rs` (`translate`) | `findings-filed` — F-ARCH-1-6, F-ARCH-1-8 |

## B. Surface dispositions

- **Syscall entry/exit fastpath** — the entry stub is disciplined:
  `cld` precedes `swapgs`, user RSP parks in `gs:[0]` and the kernel
  RSP loads from `gs:[8]`; all sixteen user GPRs land in the pushed
  `SyscallFrame` whose `repr(C)` layout matches the push order
  field-for-field (`abi.rs`); `IA32_FMASK = 0x47700` masks
  IF/TF/DF/IOPL/NT/AC and the `F-22-11`/`F-22-12` exit-window
  invariant (IF=0 swapgs→sysretq) is honored by staged rcx/r11 —
  both restored only from the entry-pushed frame. Both fastpath arms
  (`SYS_CALL`=33, `SYS_REPLY_RECV`=34) gate correctly: CNode root,
  endpoint WRITE cap, receiver `BlockedOnReceive` on the same cpu,
  `rx_frame.rax == 34`, `rx_frame.r14 == 0`, the `CORE_QUEUES`
  `try_lock`, PI donation, and the out-ptr convention (`tx_frame.rax
  != 33 && tx_frame.rsi != 0` mirrors the slowpath reply contract in
  `syscall/mod.rs`) all verified. `publish_pending_vspace` covers the
  fastpath `mov cr3` so the TLB-shootdown set never goes stale across
  the asm switch. The only residue is A-ARCH-1-5 (128 KiB
  guard-less BSS stacks).
- **Interrupt/APIC core** — the IDT programs vectors 0–47, the MSI
  band 152–167, and the IPI cluster 250–254 with IST only on
  NMI/#DF/#MC; `isr_common_stub` swapgs' on `cs&3` correctly and the
  EOI ordering inside `interrupt_dispatch` is vector-appropriate
  (INTx: mask→signal→EOI; IPIs: EOI then work; parked-IRTE 253 and
  kick 254 are EOI-only). Spurious needs no IDT entry (never
  delivered). Filed: the IOREGSEL/IOWIN two-step is unsynchronized
  (F-ARCH-1-5) and the timer tick injects a phantom IRQ1 every ~500
  ms (F-ARCH-1-7). LAPIC calibration is bounded by hardware contract
  but its PIT spin has no timeout (A-ARCH-1-3); the exception
  handlers' diagnostic stack dump dereferences unchecked
  higher-half addresses in the dying path (A-ARCH-1-4).
- **Context switch / TCB register frame** — `switch_to` saves all six
  callee-saved GPRs and `new_user_thread`/`fastpath_resume` build
  correct frame shapes; GS/FS bases are MSR-managed and never
  context-switched per-thread by design (documented). Filed: the
  lazy-FPU migration helper executes `xsave64` under the held
  `CORE_QUEUES` lock while `CR0.TS` is the post-switch norm, so the
  save itself traps into a `#NM` handler that re-locks the same queue
  — self-deadlock (F-ARCH-1-2); and the same helper runs the save on
  the *caller's* CPU for a thread whose live FPU state sits on the
  *source* CPU — a wrong-CPU snapshot plus an owner-clear that then
  loses the real state (F-ARCH-1-3).
- **SMP / per-CPU bring-up** — the R2 bootstrap state machine,
  epoch-gated payload validation, bounded deadlines, and per-CPU
  GDT/TSS/IDT/LAPIC sequencing are deeply engineered. Filed as the
  cycle's critical: both AP Rust-entry paths program the
  `IA32_GS_BASE`/`IA32_KERNEL_GS_BASE` MSRs *before*
  `gdt::init_core`, whose `mov gs` reload zeroes the active GS base —
  every gs-relative access in `syscall_entry` then hits linear
  address 0 on cpu1–3 (F-ARCH-1-1). Also filed: the per-CPU usercopy
  window does not migrate with a preempted thread (F-ARCH-1-6).
- **Hypervisor glue** — `svm_vmrun_stub` is a single shared VMRUN
  entry with a correct push/rebase discipline, VMSAVE-host → VMLOAD-
  guest → VMRUN → VMSAVE-guest → VMLOAD-host ordering, and the
  `SYS_VCPU_RUN` arm runs it under `without_interrupts` with the
  INTR/NMI intercepts armed so a host tick exits as
  `ExternalInterrupt`; the exit-code translation is a closed map onto
  `VmExit`. One contract gap: no `CLGI` before the VMSAVE→VMRUN
  sequence — the transition is not GIF-atomic against NMI/#MC
  (F-ARCH-1-9).
- **Usercopy recovery window** — the arm/check/disarm protocol is
  correct on the executing CPU: `recover`/`start`/`end` fields bound
  the `rep movsb` block and only kernel `cs&3==0` faults inside the
  window redirect. Filed: the window lives in per-CPU `CPU_LOCAL`
  slots and never travels with a preempted+migrated thread
  (F-ARCH-1-6), and `validate_user_window`'s `translate` consult
  checks PRESENT only — the U/S bit is never verified at leaf or
  intermediate level (F-ARCH-1-8).

## Findings

#### F-ARCH-1-1 (c) — AP bring-up programs GS_BASE before `gdt::init_core`, whose `mov gs` reload zeroes it — every `gs:[N]` in `syscall_entry` on cpu1–3 hits linear address 0

**surface:** `kernel/src/arch/x86_64/smp.rs` (AP Rust entry, both the
legacy path and the R2 path), `gdt.rs` (`init_core`), `syscall.rs`
(`init_core`)

**stream:** SMP / per-CPU bring-up

**reach:** any thread scheduled on an application processor — reached
through supported syscalls (`SYS_SET_AFFINITY`, `SYS_TCB_MIGRATE`,
work-steal pulls); no privilege escalation needed beyond owning a
thread.

**bound analysis:** `syscall::init_core(cpu_id)` writes
`IA32_GS_BASE` and `IA32_KERNEL_GS_BASE` to `&CPU_LOCAL[cpu]`
(`kernel/src/arch/x86_64/syscall.rs:58-61`). On both AP entry paths
the call order is syscall→tss→gdt
(`kernel/src/arch/x86_64/smp.rs:1908-1914` and
`:2134-2136`), and `gdt::init_core` emits `mov gs, KERNEL_DS`
(`kernel/src/arch/x86_64/gdt.rs:267`). In 64-bit mode a segment load
writes the descriptor's 32-bit base (here 0) into the active GS.base
without touching `IA32_KERNEL_GS_BASE` — the kernel's own Linux
documentation names this exact hazard ("it corrupts the active
kernel per-CPU pointer"). The AP therefore finishes bring-up with
GS.base=0, KGS.base=`CPU_LOCAL`. The first kernel→user `swapgs`
flips the pair (user GS=`CPU_LOCAL`, KGS=0), and every later
user→kernel `swapgs` leaves GS.base=0 *in kernel context* —
`syscall_entry`'s `mov gs:[0], rsp` / `mov rsp, gs:[8]`
(`syscall.rs:84-85`) then write/read linear VA 0/8 under the caller's
user CR3 → unmapped → kernel #PF → `halt_loop`; or, if VA 0 is
mapped, silent corruption of the process's own low page followed by a
garbage kernel RSP. The usercopy arm/disarm stores
(`mov gs:[16/96/104]`) suffer the same redirect into user VA space.
BSP is unaffected purely by ordering luck: `gdt::init` runs in
`arch::x86_64::init` long before `syscall::init` writes the MSRs.

**severity + trigger sketch:** **critical.** The ordering makes every
`syscall` issued on cpu1–3 fault the kernel; with a mapped VA 0 the
fault becomes user-memory corruption plus a kernel-stack-pointer
disclosure into ring-3 GS. On TCG the mechanism is identical
(segment-load hidden-base update is architecturally implemented).
Trigger: place any runnable thread on cpu≠0 and let it syscall once.

**owner suggestion:** run `gdt::init_core` BEFORE
`syscall::init_core` on both AP paths (mirroring the BSP's
gdt-then-syscall order in `arch::x86_64::init` → `syscall::init`), or
re-write `IA32_GS_BASE` after `ltr`/segment reload; alternatively
drop the `mov gs` on the x86-64 reload path entirely — GS addressing
is MSR-driven in long mode. Audit lane does not fix.

#### F-ARCH-1-2 (M) — `ensure_fpu_saved_in_queue` executes `fpu_save` (xsave64) under the held `CORE_QUEUES[cpu]` lock while CR0.TS is 1 — the save traps to #NM and deadlocks on the same queue

**surface:** `kernel/src/sched/scheduler.rs`
(`ensure_fpu_saved_in_queue`, `ensure_fpu_saved`, the migration
callers), `kernel/src/arch/x86_64/context.rs` (`switch_to`,
`fpu_save`), `kernel/src/arch/x86_64/interrupts.rs`
(`device_not_available_handler`)

**stream:** context switch / TCB register frame (lazy-FPU protocol)

**reach:** any CPU running a migration path for a thread that was the
last FPU owner on the target core — user-reachable via
`SYS_SET_AFFINITY`/`SYS_TCB_MIGRATE` combined with prior FPU use and
an intervening switch.

**bound analysis:** `switch_to` sets CR0.TS on every context switch
(`context.rs:313-317`; `new_user_thread_trampoline` does the same at
`:173`), and only `device_not_available_handler`'s `clear_ts`
(`interrupts.rs:139`) ever clears it — so any thread that has been
switched in and has not touched the FPU since runs its kernel path
with TS=1. `ensure_fpu_saved_in_queue` runs `fpu_save` → `xsave64`
(`scheduler.rs:3902`) while the caller holds `CORE_QUEUES[cpu]` —
either directly (`ensure_fpu_saved` at `:3913-3917`) or via the
already-held `q` in the running-migration arm (`:1915`). Executing an
FPU-class instruction with TS=1 raises #NM, whose handler does
`CORE_QUEUES[cpu_id].lock()` (`interrupts.rs:159`) — the same queue
the trapped path holds — a same-CPU self-deadlock; the CPU spins
forever with the queue lock and the interrupted scheduler state held.

**severity + trigger sketch:** **major.** Thread T traps once on
cpu0 (`fpu_owner[0]=T`), gets switched out and back in (TS=1), then
an affinity/migration hits the running-migration arm — or a same-CPU
`migrate_thread_core` on a Ready FPU owner — → xsave → #NM →
`CORE_QUEUES` re-lock → the core wedges permanently. If the held
queue is the CPU running the whole machine's BSP side, the machine
dies.

**owner suggestion:** execute the save with TS provably clear —
`clts`/`clear_ts` scoped around `fpu_save` (paired with a restore so
lazy semantics survive), or route the save through the owning CPU's
normal #NM path instead of performing it inline; at minimum, never
run an FPU-class instruction while holding `CORE_QUEUES`.
Audit lane does not fix.

#### F-ARCH-1-3 (M) — remote-CPU `ensure_fpu_saved` snapshots the CALLING CPU's live FPU registers into the migrated TCB, then clears the source queue's owner — the real state is never saved

**surface:** `kernel/src/sched/scheduler.rs` (`ensure_fpu_saved` at
`:3913-3917`, callers at `:3119` affinity and `:3235`
`migrate_thread_core`)

**stream:** context switch / TCB register frame (lazy-FPU protocol)

**reach:** any `SYS_TCB_MIGRATE`/`SYS_SET_AFFINITY` issued on cpu A
against a thread whose `fpu_owner` record lives on cpu B.

**bound analysis:** `ensure_fpu_saved(thread_idx, source_cpu)` locks
`CORE_QUEUES[source_cpu]` and calls `ensure_fpu_saved_in_queue`,
which — seeing `q.fpu_owner == Some(thread_idx)` — runs
`fpu_save(&mut entry.tcb.fpu_state)` (`scheduler.rs:3902`) *on the
caller's CPU*. xsave snapshots live registers, and live registers are
CPU-local hardware: on cpu A the instruction saves cpu A's current
FPU state (the caller's, or fninit'd), not thread_idx's state on cpu
B. The helper then sets `q.fpu_owner = None`, discarding the record
that cpu B's hardware still holds the real state — the next FPU trap
on B sees `last_owner == None`/different and never saves it. Net
effect: the migrated thread's TCB carries *another* CPU's live FPU
data (a cross-domain XMM/YMM disclosure when A's current thread used
FPU), and its own state is silently dropped.

**severity + trigger sketch:** **major** — cross-thread FPU-state
corruption plus an FPU-register info leak into the migrated thread,
reachable through documented migration syscalls. (On TCG the FPU is
emulated faithfully; the wrong-CPU read is the defect, not
timing-dependent.)

**owner suggestion:** the save must execute on the CPU that owns the
live registers — IPI the source CPU to flush (mirroring the
shootdown shape), or leave `fpu_owner` set and let the owner's next
#NM do the save (deferring migration bookkeeping), or store the FPU
state in the TCB eagerly at every switch-out rather than lazily.
Audit lane does not fix.

#### F-ARCH-1-4 (M) — a synchronous user fault on a thread with no `fault_handler` halts the CPU (`halt_loop`), and every spawned driver domain runs handlerless

**surface:** `kernel/src/arch/x86_64/interrupts.rs`
(`handle_user_fault` + the #DE/#GP/#PF callers),
`kernel/src/sched/tcb.rs` (`fault_handler` default),
`init/src/loader.rs` (`spawn_driver_domain` — never sets one)

**stream:** interrupt/APIC core (exception → user-fault routing)

**reach:** every spawned driver domain — `loader.rs` issues no
`SYS_TCB_SET_FAULT_HANDLER` for spawned threads, and the TCB default
is `fault_handler: None` (`tcb.rs:493`).

**bound analysis:** `handle_user_fault` returns false when the TCB
carries no handler (`interrupts.rs:539-544`), with the comment
"Process will be halted by default handler" — but the callers halt
the *CPU*: the #PF arm runs `halt_loop()` at `interrupts.rs:470`, #GP
and #DE do the same (`:61`, `:133` shape). `cli;hlt` parks the core
forever — on BSP the whole machine dies; on an AP the core bricks
with whatever locks it held never released. The intended semantic is
process teardown; the implemented one is a CPU kill.

**severity + trigger sketch:** **major.** A single divide-by-zero,
bad-pointer #PF, or UD2 in any spawned domain (all run handlerless)
takes down the executing CPU — a trivially reachable machine-wide DoS
from ordinary ring-3 code.

**owner suggestion:** give the no-handler path the semantics the
comment promises — park/kill the faulting thread (mark `Faulted`,
reap or escalate to a supervisor endpoint) and keep the CPU
scheduler running; reserve `halt_loop` for faults in kernel context.
Audit lane does not fix.

#### F-ARCH-1-5 (M) — the IO-APIC IOREGSEL/IOWIN two-step is unsynchronized; concurrent `mask`/`unmask`/`configure_irq*` tear the register-select and land writes on the wrong RTE

**surface:** `kernel/src/arch/x86_64/ioapic.rs` (`write_register`,
`read_register`, `configure_irq_shaped`, `mask`, `unmask`) and its
callers (`idt.rs:183` ISR-side `mask`, `syscall/mod.rs` bind/unmask
and eviction paths, `arch/x86_64/mod.rs` boot routes)

**stream:** interrupt/APIC core (IOAPIC routing)

**reach:** every hardware IRQ — the INTx ISR calls `ioapic::mask` on
each delivery, and `SYS_INTERRUPT_BIND`/`unmask` plus
dead-notification eviction run on syscall paths with IF=1.

**bound analysis:** each access is two MMIO transactions —
`write IOREGSEL` then `write IOWIN` (`ioapic.rs:38-49`), and
`mask`/`unmask` do a read-modify-write (`:159-162`, `:174-178`). No
lock, no IRQ-save: the comment only asks that "only one CPU should
program the I/O APIC at a time" — which nothing enforces. Two CPUs
in the INTx band, or one CPU's ISR `mask` landing inside another
CPU's (or the same CPU's preempted) `configure_irq_shaped`/`unmask`
sequence, interleave the selects — an IOWIN write lands on whatever
register the interleaver left selected: a different line's RTE, or
IOAPICID/ARB. Result is a silently corrupted redirection table:
wrong vector, wrong destination APIC, or a masked/unmasked line that
was never asked for — device wedge or interrupt storm with no error
path.

**severity + trigger sketch:** **major.** Two INTx devices raising on
different CPUs (or IRQ1/IRQ4 traffic on cpu0 during a concurrent
`SYS_INTERRUPT_BIND`) tear a select pair mid-flight on real SMP; the
failure mode is silent wrong-line programming.

**owner suggestion:** wrap each IOREGSEL+IOWIN pair in a critical
section that is correct for both contexts — IRQ-save
(`without_interrupts`) around the pair is sufficient since the ISR
already runs with IF=0 and the syscall side is the preemptible
context; a global spinlock is an alternative but must also be
acquired by the ISR path. Audit lane does not fix.

#### F-ARCH-1-6 (m) — the usercopy recovery window is stored per-CPU but the copy is per-thread: a preempted-and-migrated `rep movsb` resumes on a CPU with an unarmed window, and its next fault is a kernel #PF → `halt_loop`

**surface:** `kernel/src/mm/usercopy.rs` (`copy_from_user`,
`copy_to_user`), `kernel/src/arch/x86_64/syscall.rs` (`CpuLocal`
fields `usercopy_{recover,start,end}_rip`),
`kernel/src/arch/x86_64/interrupts.rs` (`usercopy_redirect_target`)

**stream:** usercopy recovery window

**reach:** a thread preempted mid-copy (timer tick during a large
`rep movsb`) and then migrated to another CPU before resumption —
reachable via ordinary scheduling + `SYS_SET_AFFINITY`/steal.

**bound analysis:** the arm writes `recover`/`start`/`end` into
`CPU_LOCAL[cpu]` slots `gs:[16]/[96]/[104]` (`usercopy.rs:66-74`).
They live on the CPU, not the thread: a thread switched out inside
`rep movsb` and resumed on a different CPU finds that CPU's slots
zero — `usercopy_redirect_target` returns `None` and the fault falls
through to `handle_user_fault`, which (kernel cs) refuses →
`halt_loop`. The armed residue on the source CPU is harmless
(the bounded window only names the movsb block), but the resumed
copy on the destination CPU runs completely unprotected: a
concurrent same-vspace unmap turns a should-be-`Unmapped` errno into
a core halt.

**severity + trigger sketch:** **minor→moderate.** Requires the
preempt-mid-copy → migrate → resume → concurrent-unmap interleaving;
but the defect class is real and the recovery window's whole purpose
is exactly this fault, so the hole defeats the mechanism precisely
where it exists.

**owner suggestion:** make the recovery binding thread-carried (save
the window fields into the TCB/StackContext at switch-out and
re-apply on resume — or disarm on switch-out and re-derive at
switch-in from the saved RIP), or replace the per-CPU window with an
extable-style static exception table keyed on the movsb block's
global code range. Audit lane does not fix.

#### F-ARCH-1-7 (m) — the timer tick injects a phantom `trigger_hardware_interrupt(1)` every 50 ticks (~500 ms) — a test hook in the shipped PIT path delivers fake IRQ1s to the bound endpoint

**surface:** `kernel/src/arch/x86_64/timer.rs` (`timer_tick`)

**stream:** interrupt/APIC core (timer)

**reach:** the process holding the IRQ1 binding (the input driver) —
woken every ~500 ms for an interrupt that never happened.

**bound analysis:** `timer.rs:90-93` is annotated
"Programmatically trigger IRQ 1 for testing purposes on CPU 0" —
`trigger_hardware_interrupt(1)` runs the full delivery path: walks
`BOUND_INTERRUPTS`, `signal_and_consume`s the bound notification, and
`unblock_thread`s its waiter. When IRQ1 is bound, the driver wakes on
a phantom event every 50 ticks and will service a controller that
has nothing — on a real keyboard path that means spurious reads of
port 0x60 with whatever byte happens to be in the buffer. When
unbound it is a no-op. Either way it is a debug remnant executing in
the production tick path forever.

**severity + trigger sketch:** **minor.** Phantom half-second wakeups
to the input driver on every boot; no lock or corruption arm, just a
test hook that never got removed.

**owner suggestion:** delete the `tick % 50` block; if an IRQ
injection path is still wanted for bring-up tests, gate it behind a
test-only cfg flag. Audit lane does not fix.

#### F-ARCH-1-8 (n) — `validate_user_window`'s `translate` consult checks PRESENT only — a supervisor (U/S=0) leaf in the lower half would pass usercopy validation

**surface:** `kernel/src/mm/usercopy.rs` (`validate_user_window`),
`kernel/src/mm/vmm.rs` (`PageTableManager::translate`)

**stream:** usercopy recovery window (bounds/validation)

**reach:** latent — every current map path force-sets
`PageFlags::USER` (`helpers.rs:115`, `syscall/mod.rs:1912`, `:2704`,
`:4596`, `:5841`), so no supervisor leaf in the lower half exists
today; the gap binds only if a future kernel-mapped shared page or a
map-path bug plants one.

**bound analysis:** `validate_user_window` loops `vmm.translate(page)`
per page (`usercopy.rs:251-269`); `translate` (`vmm.rs:792-835`)
checks `pte_present` at each level and never reads the U/S bit —
x86 requires U/S=1 on *every* level for user access, and the ring-0
`rep movsb` ignores U/S entirely. A supervisor leaf under the user
bound would therefore pass validation and be read/written by the
copy — a confused-deputy primitive: `copy_to_user` writes into a
supervisor page, `copy_from_user` leaks one. `copy_to_user_in_vspace`
already checks `WRITABLE|USER` on the leaf under the edit lock
(F-MEM-1-2 shape); the VA-window twin never got the flag consult.

**severity + trigger sketch:** **nit/hardening.** No live reach today
(all leaves carry USER), so file as the latent defense gap it is —
the check belongs here because the window exists to contain the copy.

**owner suggestion:** mirror `copy_to_user_in_vspace`'s leaf-flag
consult — require USER (and WRITABLE for `copy_to_user`) at the leaf
and propagate the level-wise U/S check, or use `inspect_page` and
verify `leaf & USER`. Audit lane does not fix.

#### F-ARCH-1-9 (n) — `svm_vmrun_stub` executes VMSAVE/VMLOAD/VMRUN without CLGI — the host↔guest transition is not GIF-atomic against NMI/#MC

**surface:** `kernel/src/arch/x86_64/svm.rs` (`svm_vmrun_stub` asm
block at `:1368-1421`), `kernel/src/vm.rs` (`svm_vcpu_run`)

**stream:** hypervisor glue (SVM host-side entry contract)

**reach:** requires SVM enabled (`hypervisor-svm`) and a spawned
domain with VCPU authority running `SYS_VCPU_RUN`; the window is the
~30 instructions of the stub's entry and exit sequences.

**bound analysis:** the stub emits `VMSAVE host → VMLOAD guest →
VMRUN` (`0xdb/0xda/0xd8` at `:1380-1398`) and `VMSAVE guest → VMLOAD
host → STGI` (`0xdb/0xda/0xdc` at `:1418-1421`) — but no `CLGI`
(`0x0f 0x01 0xdd`) ever runs. The AMD contract pairs CLGI before the
host VMSAVE with STGI after the host VMLOAD so the entire transition
is atomic against *all* interrupts, including NMI; the caller's
`without_interrupts` covers IF-maskable sources only. An NMI or #MC
landing between the entry VMSAVE and VMRUN (or between #VMEXIT and
the exit VMLOAD) runs the host NMI handler against a torn
host/guest descriptor state. The asymmetric STGI at exit (setting
GIF that was never cleared) is the tell.

**severity + trigger sketch:** **nit** — narrow non-maskable
interrupt window on a BSP-only feature path; no user timing control
over NMIs, and TCG does not generate them — filed as the
contract-gap it is.

**owner suggestion:** emit `clgi` as the stub's first instruction and
keep the existing `stgi` after the host VMLOAD — the documented pair.
Audit lane does not fix.

## Notes

#### A-ARCH-1-1 (note) — user-mode GS.base on an AP transiently names `CPU_LOCAL` (kernel pointer leak to ring-3)

**note:** A corollary of F-ARCH-1-1 worth separating from the crash:
on the flipped alternation, a thread running in user mode on an AP
has GS.base=`&CPU_LOCAL[cpu]` — `mov rax, gs:[8]` in ring-3 reads the
kernel stack pointer (and `gs:[16]` the armed recover RIP). The
kernel stack VAs are static (`KERNEL_STACKS` BSS, no ASLR), so this
leaks nothing a fixed map doesn't already give away — recorded for
completeness; the fix is the same one-line reorder.

#### A-ARCH-1-2 (note) — the `#NM` handler takes `CORE_QUEUES` then `THREADS` in interrupt context — a CQ→T order that ABBA-hangs any path holding a TCB lock while wanting the queue

**note:** `device_not_available_handler` locks
`CORE_QUEUES[cpu_id]` (`interrupts.rs:159`) and then
`with_tcb_mut` (THREADS) inside it. `ensure_fpu_saved_in_queue`
takes CQ→T too, so the current tree is consistent — but the handler
runs in interrupt context, so any future T→CQ hold becomes a
cross-CPU ABBA against it. Filed as a protocol-hardening note;
F-ARCH-1-2 is the live version of the hazard.

#### A-ARCH-1-3 (note) — `calibrate_lapic_timer` polls PIT channel-2 OUT forever — a dead PIT wedges boot with no diagnostic

**note:** `smp.rs:730` `while (inb(0x61) & 0x20) == 0 { spin_loop }`
has no bounded deadline — the only unbounded spin in the calibration
path; a missing/stuck PIT (embedded or fused-off) hangs the BSP in
bring-up with no log. Bound it like the bootstrap deadlines do.

#### A-ARCH-1-4 (note) — the exception "stack dump" loops dereference any higher-half address in `frame.rsp ± window` — a stray read can re-fault inside the dying path

**note:** `interrupts.rs:457-468` (and the #GP twin at `:355-366`)
reads `*(addr as *const u64)` for every aligned slot within
`rsp-64..rsp+192` whenever `addr >= 0xffff_8000_0000_0000` — an
unmapped higher-half address in that range re-faults inside the #PF
handler (→ #DF → triple fault). The path is already terminal, so
severity is informational — but the diagnostic can destroy the very
state it is dumping.

#### A-ARCH-1-5 (note) — `KERNEL_STACKS` are 128 KiB BSS arrays with no guard pages and no canary — a deep call chain overflows silently into the adjacent thread's stack

**note:** `scheduler.rs`'s `KERNEL_STACKS[StackPage; 256]` (~33 MiB
of contiguous BSS, `STACK_SIZE = 128 KiB`) has no guard page or
overflow probe; an overrun writes into the neighboring thread's
kernel stack. `syscall_entry`'s `mov rsp, gs:[8]` trusts the
provisioned top blindly. This is the documented shape of the current
design — recorded as the standing exposure it is, not re-filed as a
finding.

## C. Coverage matrix

| commissioned area | probed? | outcome |
|---|---|---|
| syscall entry/exit fastpath — register save/restore completeness, user-RSP switch, swapgs/GS handling, rcx/r11 semantics, arg validation of the raw frame, IF state on entry/exit, kernel-stack bounds on deep call chains | `syscall.rs` (entry stub, fastpath lookup both arms, `CpuLocal`, `set_kernel_stack`), `abi.rs` `SyscallFrame` layout vs push order, `context.rs` trampolines, FMASK/`cld` | `conformant` — frame layout byte-verified, F-22-11/12 invariants hold, fastpath gates and reply conventions verified; A-ARCH-1-5 stack-depth exposure; F-ARCH-1-1 (AP GS) filed under SMP |
| interrupt/APIC core — IDT, vector allocation, spurious path, EOI ordering, LAPIC timer calibration, IOAPIC MSI-X vs INTx | `idt.rs` full (entry table, IST wiring, isr stubs), `interrupts.rs` full (dispatch match, EOI order, redirect, `handle_user_fault`), `ioapic.rs`/`pic.rs` full, `timer.rs` + `smp.rs` calibration/timer fns | `findings-filed` — F-ARCH-1-5 (torn IOREGSEL protocol), F-ARCH-1-7 (phantom IRQ1), F-ARCH-1-4 (user-fault→halt_loop); A-ARCH-1-3/4 |
| context switch / TCB register frame — save/restore coverage, FPU/SSE, GS/FS base | `context.rs` full (`switch_to`, `new_user_thread`, trampolines, `init_fpu`/`fpu_save`/`fpu_restore`, `clear_ts`), `tss.rs` full (per-core TSS + IST), `scheduler.rs` lazy-FPU machinery + migrate callers | `findings-filed` — F-ARCH-1-2 (#NM-under-CQ deadlock), F-ARCH-1-3 (wrong-CPU snapshot); A-ARCH-1-2 |
| SMP / per-CPU bring-up — AP startup sequencing, per-CPU stack/GDT/TSS, `current_cpu` resolution, global mutable state holds | `smp.rs` trampoline asm + payload + both Rust entries, `smp_bootstrap_model.rs`, `bootstrap_slot.rs`, `bootstrap_deadline.rs`, `gdt.rs`/`tss.rs` per-core init, `mm/tlb.rs` `current_cpu_index`/`register_online_cpu` | `findings-filed` — F-ARCH-1-1 (the cycle's critical: AP `mov gs` clobbers GS_BASE post-MSR-init) |
| hypervisor glue — SVM intercepts, VMRUN entry contract, `#VMEXIT` decode vs Phase-41 model | `svm.rs` (VMCB fields, intercepts, `svm_vmrun_stub`, `ensure_bsp_host_svm`), `vm.rs` (`svm_vcpu_run`, `SvmExitRecord`→`VmExit` closed map), `vmx.rs` entry shape + `hypervisor/{mod,backend,cpu}.rs` | `findings-filed` — F-ARCH-1-9 (missing CLGI); decode table closed and consistent with the pinned model |
| usercopy recovery window — protected-RIP range, bounds, fault-table entries, copies crossing outside | `usercopy.rs` full (all four copy fns + `validate_user_window`), `interrupts.rs` `usercopy_redirect_target`, `vmm.rs` `translate`/`inspect_page` | `findings-filed` — F-ARCH-1-6 (per-CPU window vs per-thread copy), F-ARCH-1-8 (PRESENT-only validation) |

## E. Findings summary

| id | severity | one-line |
|---|---|---|
| F-ARCH-1-1 | c | AP bring-up: `gdt::init_core`'s `mov gs` runs after `syscall::init_core` — zeroes GS_BASE on cpu1-3 → `syscall_entry` `gs:[0]/[8]` hits linear 0 → AP #PF/halt (or VA-0 corruption + kernel-GS leak) |
| F-ARCH-1-2 | M | `fpu_save` (xsave64) executes under held `CORE_QUEUES` while TS=1 (post-switch norm) → #NM → handler locks the same queue → self-deadlock |
| F-ARCH-1-3 | M | remote `ensure_fpu_saved` xsave's the CALLING cpu's live FPU regs into the migrated TCB + clears the source's owner → real state lost, cross-thread FPU disclosure |
| F-ARCH-1-4 | M | user fault w/o `fault_handler` → `halt_loop` (CPU, not process); every spawned domain runs handlerless → any synchronous fault bricks the core |
| F-ARCH-1-5 | M | IO-APIC IOREGSEL/IOWIN two-step unsynchronized — cross-CPU/syscall-vs-ISR tearing lands writes on wrong RTEs |
| F-ARCH-1-6 | m | usercopy window per-CPU, never migrates with the thread — preempted+migrated copy resumes unprotected → kernel #PF → halt |
| F-ARCH-1-7 | m | `timer_tick` injects `trigger_hardware_interrupt(1)` every 50 ticks — phantom IRQ1 to the bound endpoint, a leftover test hook |
| F-ARCH-1-8 | n | `validate_user_window` checks PRESENT only — U/S never verified (latent confused-deputy; all map paths force USER today) |
| F-ARCH-1-9 | n | `svm_vmrun_stub` has STGI but no CLGI — the VMSAVE→VMRUN/VMLOAD transition is not GIF-atomic vs NMI/#MC |
| A-ARCH-1-1 | n | AP user-mode GS.base transiently = `CPU_LOCAL` (kernel pointer leak to ring-3; same fix as F-ARCH-1-1) |
| A-ARCH-1-2 | n | #NM handler takes CQ→THREADS in interrupt context — future T→CQ hold is a cross-CPU ABBA |
| A-ARCH-1-3 | n | `calibrate_lapic_timer` spins on PIT ch2 OUT with no timeout — dead PIT wedges boot silently |
| A-ARCH-1-4 | n | exception stack-dump loops deref unchecked higher-half addrs — can re-fault inside the dying path |
| A-ARCH-1-5 | n | 128 KiB guard-less BSS kernel stacks — deep call chains overflow into the neighbour's stack |

## F. Context register

- Prior fixes verified in place, not re-reported: F-MEM-1-*/F-MEM-REV-1-*
  (vspace registry consults in `copy_to_user_in_vspace`'s EDIT-hold
  path + door gates), F-SCH-1-* + F-SCH-REV-1-* (cursor binding +
  commit-routed fault-forward), F-39-2-* (SLPT retention), F-LLM-1-*,
  the i1/i2 `dying`/`pending_exit` saga, F-VIRT-1-* (virtio queue
  arm ordering, BAR bounds, packed wrap marks). The `ensure_fpu_saved`
  machinery is post-SCHED and not part of any prior finding.
- Held carries: none. Every filed defect's owner sits inside the
  read scope (`kernel/src` + `init/` read for spawn choreography
  evidence only).
- Threat posture: the commissioned adversary is a ring-3 process
  (spawned driver domain or plain user) exercising documented
  syscalls — `SYS_SET_AFFINITY`/`SYS_TCB_MIGRATE`, FPU use,
  `SYS_INTERRUPT_BIND`, `SYS_VCPU_RUN`, and ordinary fault
  production. F-ARCH-1-1 needs no adversary at all once SMP is
  exercised.
- TCG-only evidence; never claim hardware. The AP-ordering defect is
  architectural (documented `mov gs` hidden-base write, identical in
  TCG); the concurrency findings (F-ARCH-1-2/1-5/1-6) are
  mechanism-pinned at source — TCG's run order cannot prove or
  disprove the interleavings, which the report states plainly.

## G. Gaps

- **No boot-side runtime confirmation of F-ARCH-1-1** — the lane is
  read-only on `kernel/src`, so no probe (rdmsr/serial) could be
  added to observe GS.base on a live AP; the claim rests on the
  documented `mov sreg` semantics plus the in-tree ordering — both
  shown verbatim in the finding.
- **`hypervisor/cpu.rs`, `vmx.rs` read at contract level** — the
  VMX path (`VMCS host_*` fields, KERNEL_GS save/restore) was
  inspected for the same class of issues but not line-audited to the
  SVM stub's depth; the SVM arm is the shipped surface
  (`hypervisor-svm`).
- **`smp_bootstrap_model.rs`/`bootstrap_slot.rs`/`bootstrap_deadline.rs`
  are model/protocol code** — audited for the ordering and epoch
  contracts that reach the AP hardware path; their pure-model
  state-machine interior was sampled, not exhaustively traced.
- **No `cargo test` on the kernel itself** — gates are the
  r01a-host pin suite + `check-abi-freeze.sh`, per convention.

## H. Recommendations

1. Reorder the AP init sequence — `gdt::init_core` before
   `syscall::init_core` on both `smp.rs` paths, or re-write
   `IA32_GS_BASE` after the segment reloads. (F-ARCH-1-1)
2. Scope-clear TS around the migration-side `fpu_save` (or move the
   save onto the owning CPU via IPI/defer-to-next-#NM); never run an
   FPU-class instruction under `CORE_QUEUES`. (F-ARCH-1-2,
   F-ARCH-1-3)
3. Give the no-`fault_handler` user-fault path teardown semantics —
   park the thread `Faulted`, never `halt_loop` for ring-3 faults.
   (F-ARCH-1-4)
4. Wrap each IOREGSEL/IOWIN pair in `without_interrupts` (ISR-side
   already runs IF=0; the syscall side is the preemptible context).
   (F-ARCH-1-5)
5. Carry the usercopy window with the thread (or replace it with a
   static exception table over the movsb block). (F-ARCH-1-6)
6. Delete the `tick % 50` IRQ1 test injection; verify the U/S bit in
   `validate_user_window`'s consult. (F-ARCH-1-7, F-ARCH-1-8)
7. Emit `clgi` at the top of `svm_vmrun_stub`. (F-ARCH-1-9)

## I. Verdict command summary

    cd /tmp && RUST_MIN_STACK=16777216 cargo test --manifest-path ~/repos/veridian-os/kernel/tests/r01a-host/Cargo.toml
    tools/check-abi-freeze.sh

Results recorded verbatim in `kernel/logs/solo-integration/audit-arch-1.cmd.txt`.
