# AUDIT-FAULT-ENTRY -- w25-audit-fault-entry

Record-only deep static audit of the exception/fault/interrupt
entry-exit machinery plus the syscall entry boundary in
`kernel/src/arch/x86_64/**`, at `wave1/integration` tip
`ed65093ae4f6b73ca99f76bc512213b3ece4f7c3` (`ed65093ae`). Zero
production bytes: this doc, the `AUDIT_FINDINGS.md` rows, the host
pin `kernel/tests/r01a-host/src/r_audit_fault_entry.rs`, the
TRACK-U END row, the lib.rs junction admits, the `.gitignore`
negations, the evidence dir and the sidecar are the entire authored
surface.

**Verdict: 0c / 2M / 3m / 5n** -- no critical holes in the
privilege-transition spine; two real contract defects (a lossy
fault-forward arm and the absent SMEP/SMAP hardware gate), three
minor sequencing/windows defects, five notes. The machinery is in
much better shape than the class usually is: the ucv-aliasing lane's
atomic UsercopyRecoveryCell triple + the InterruptFrame stacked-
borrows heal removed the classic confused-deputy shape, and the
syscall entry boundary is audited-clean on GS/MSR/stack handling.

## Findings

### F-FE-1 (M, confidence high) -- the fault forward is lossy when no receiver is parked

`handle_user_fault` (interrupts.rs:735) forwards the fault through
`with_endpoint_mut(&fault_handler, |ep| ep.send(current_idx, msg, 0))`
at interrupts.rs:801-802. `Endpoint::send`
(kernel/src/ipc/endpoint.rs:1273-1291) with no parked receiver does
the full blocking-send contract: it writes
`entry.tcb.state = ThreadState::BlockedOnSend`, stamps
`tcb.ipc_message`/`ipc_badge`, pushes the thread onto the endpoint's
send queue, and returns `SendResult::Blocked`. The handler's
`Blocked` arm (interrupts.rs:862-874) then calls
`remove_thread_from_ipc_queues(current_idx)` (:871), withdrawing the
just-queued node and clearing the stamp, and `park_faulted`
(:713-733) parks the thread `Faulted`.

Failure sequence:

1. Thread T faults (say #GP in ring3) while handler H is doing
   anything other than sitting in `SYS_RECV` on the fault endpoint
   (processing fault A, in a different syscall, preempted).
2. `ep.send` queues T as a sender and returns `Blocked`.
3. The `Blocked` arm withdraws the node; T parks `Faulted`.
4. H eventually returns to `SYS_RECV` and waits. T is no longer
   queued: the fault notification is gone. T stays `Faulted` until
   some out-of-band issuer runs `SYS_TCB_FAULT_REPLY`; if T's owner
   is H, the pair silently deadlocks.

The comment calls this "park_faulted-equivalent semantics" and the
park itself is faithful (the thread IS reapable via the TCB door) --
but the *notification* is withdrawn by construction, which makes the
endpoint cap registration useless outside the receiver's parked
window. The fix is either to leave the send node queued (ordinary
IPC semantics: the next `receive` harvests the fault and unblocks T)
or to record the fault on the endpoint so a later recv can harvest
it. Site: interrupts.rs:801-810 + :862-874; endpoint.rs:1273-1291.

### F-FE-2 (m, confidence medium) -- node-steal race in the Blocked-arm withdraw window

`with_endpoint_mut` releases the cap-space hold before
`remove_thread_from_ipc_queues` re-takes it (interrupts.rs:801-810
vs :871; space.rs:14813). Between the two acquisitions a remote
`receive` on another CPU can pop the faulted thread's fresh send
node:

1. T faults; `ep.send` queues T (BlockedOnSend, stamp written).
2. Remote CPU's `receive` pops T's node, delivers the fault message
   to H once, commits `pending_ipc` for T and flips T `Ready`.
3. Our `remove_thread_from_ipc_queues` runs, finds nothing queued,
   returns.
4. `park_faulted` -> `block_current(Faulted)` ->
   `block_current_inner` (scheduler.rs:2680-2722) refuses the park:
   `Ready` is not in the parkable-state accept list
   (Running/BlockedOnSend/BlockedOnReceive/BlockedOnNotification/
   BlockedOnException/BlockedOnReclaim/Faulted), so it returns
   without switching.
5. `handle_user_fault` returns; the stub iretqs; T resumes at the
   faulting RIP with a stale `pending_ipc` completion and
   immediately re-faults. The handler sees the fault twice (once via
   the stolen node, once via the refault), and T's next IPC door
   consumes the phantom send-completion.

Bounded (duplicate fault report + one consumed phantom completion;
the refault parks correctly), but real: the send-queue insert and
the withdraw are not atomic. Site: interrupts.rs:801-810, 862-874;
scheduler.rs:2688-2712; endpoint.rs:1283-1291.

### F-FE-3 (M, confidence high on absence / medium on chain) -- SMEP|SMAP never enabled in host CR4

`context::init_fpu` (context.rs:340-360) is the only host CR4 writer
and sets only OSFXSR|OSXMMEXCPT (+OSXSAVE). SMEP (bit 20), SMAP
(bit 21), PKE/PKS are never set on the host. Consequences:

- Every user page is readable/writable by ring0 with no fault. The
  user/kernel data boundary exists only in the software
  all-levels-U/S walk in `validate_user_window` and
  `copy_to_user_in_vspace` (usercopy.rs). A stray kernel pointer
  into user VA dereferences silently -- no #PF, and it is outside
  the armed recovery window so nothing catches it.
- A corrupted kernel RIP into a user-mapped page executes attacker
  content at ring0 (no SMEP).

Not a standalone trigger -- it needs a companion memory-safety bug
to bite -- but the hardware gate that should underwrite the whole
entry/exit boundary story is absent, which lands squarely in this
lane's priority-1 class. Note SMAP is load-bearing for the current
`rep movsb` design (FMASK clears AC and no `stac` regions exist), so
enabling SMAP requires `stac`/`clac` around the armed copies; SMEP
can be set unconditionally today. Sites: context.rs:340-360; grep
confirms no other host CR4 write (`mov cr4` appears only there and
inside vmx guest-state emulation).

### F-FE-4 (m, confidence medium) -- fastpath commit/consume crosses a lock boundary

`try_fastpath_lookup` (syscall.rs:469) commits under the THREADS and
CAP_SPACE holds: receiver flipped Ready, `pending_ipc` committed,
`CPU_LOCAL[cpu].target_{cr3,rsp,rip,rflags,rax,rsi,rdi,rdx,kframe}`
written (CALL leg :731-747, REPLY_RECV leg :1020-1041, pull leg
:1299). It then releases every lock and returns 1, and only then the
naked-asm leg (`20:` at :217-252, `10:` at :174) executes
`mov rax, gs:[24]; mov cr3, rax; mov rsp, gs:[88]` plus the frame
field loads. Between the lock release and the asm consume, a remote
SYS_TCB destroy that wins the multi-lock sequence reclaims the
receiver TCB, and `target_kframe` (the receiver's live SyscallFrame
VA) then names a kernel stack that can be freed; the leg proceeds to
read `target_cr3` / `target_rsp` / `target_rip` / `target_rflags`
and the frame fields off a stale mapping and resumes the receiver's
context with forged content, inside the (also reclaimable) target
vspace. The window is ~20 instructions and the loser must win a
CAP_SPACE->THREADS destroy sequence on a remote CPU inside it, so
the practical race width is tens of nanoseconds -- narrow, but the
commit/execute split crosses a lock boundary: nothing re-validates
the receiver's generation after the fastpath's own check. A cheap
heal is to re-check `THREADS[rx].generation`/liveness inside the asm
consume window or to hold one lock across the leg. Sites:
syscall.rs:174-186, 217-252, 469, 731-747, 1020-1041, 1277-1299;
tcb destroy path for the reclamation side.

### F-FE-5 (m, confidence medium) -- diagnostics and feature-gated probes precede the usercopy redirect in both fault handlers

`page_fault_handler` order (interrupts.rs:533-600): emergency
write -> `#[cfg(r01e)] r01e_note_page_fault` (:553-554) ->
unconditional locked `serial_println!` "#PF DEBUG" (:557-564) ->
`usercopy_redirect_target` (:571-581). `general_protection_handler`
(:480): unconditional locked "#GP DEBUG" (:482-488) -> redirect
(:494-503) -> `handle_user_fault` -> the big formatted box ->
`bounded_stack_dump`. Today this is safe: the only lock reachable
before the redirect is SERIAL (the copier cannot hold it mid-movsb),
`r01e_note_page_fault` uses `try_lock` throughout, and the
F-ARCH-A2 page-bound makes `bounded_stack_dump` incapable of
missing. The ordering is nonetheless inverted relative to the
F-ARCH-A3 discipline the rest of the file already enforces --
recovery must run before anything that can block or fault -- and the
next diagnostic added ahead of the redirect inherits a wedge-class
bug for free. Fix direction: hoist `usercopy_redirect_target` (and
the `cs&3` gate that wraps it) to the top of both handlers, before
the DEBUG prints. Sites: interrupts.rs:482-503, 533-581.

### F-FE-6 (n) -- `unhandled_interrupt` fail-open

`interrupt_dispatch`'s catch-all (idt.rs:255-283) routes reserved
exception vectors 21-31 and uncovered high vectors 168-249/255 to
`unhandled_interrupt` (interrupts.rs:699), which prints and RETURNS.
For a real exception vector that means return-to-faulting-RIP ->
immediate re-delivery -> permanent livelock. Today unreachable
(reserved exceptions are never delivered; the IRQ space is bounded
at 33-167 + 250-254), but the shape is fail-open for the next
architected vector (e.g. #CP=21 if CET lands): the IDT wires a stub
for 0-167 regardless, so enabling the vector turns the catch-all
into the loop. Fix direction: halt on vectors < 32; keep
print+return for the stray-IRQ space.

### F-FE-7 (n) -- the GS=user window post-swapgs->pre-sysretq is a documented-but-unenforced invariant on the stub side

The syscall-exit `swapgs; sysretq` legs run with GS.base = user
(F-22-12 note, syscall.rs:204-213 + the leg-20 parallel note). An
NMI/#MC/#DF landing inside that window gets a kernel-cs frame, so
`isr_common_stub` (idt.rs:101-153) skips its own `swapgs` and the
handler runs with GS.base = user. Verified benign today: every
handler reachable on that path emits through port-only
`emergency_write_*` (serial.rs:130-209), `current_cpu_index` is
LAPIC-MMIO based (tlb.rs:220-289), and `bounded_stack_dump` is not
reachable from NMI/#MC/#DF. The invariant exists only in comments
on the syscall-exit legs; the IDT stub entry (kernel-context
delivery with GS already user/0) carries no such note, and a future
gs-relative access on any reachable path silently reads/writes the
user GS page. Site: idt.rs:95-156; syscall.rs:204-213.

### F-FE-8 (n) -- `tcb.syscall_frame` is never cleared on syscall exit

`dispatch` writes `tcb.syscall_frame = frame_ptr` at every syscall
entry (mod.rs:~50). Nothing resets it when the syscall returns, so
the field holds a pointer into a dead stack region between syscalls.
Every current consumer is sound because it also gates on
`state == BlockedOnReceive` and re-verifies the pointer in-hold
(mod.rs:397-407, 438, 5162, 5698-5713; syscall.rs:668/872/955/1299
writers), but the field is effectively a "live parked frame" marker
whose validity is entirely implicit. A future consumer that forgets
the state gate dereferences a dead frame. Fix direction: clear it on
the syscall-exit path or rename/scope it to the parked state.

### F-FE-9 (n) -- a stale armed usercopy triple outlives its copy on a vacated CPU

Arm writes the [start,end)+recover triple into the current CPU's
GS slots; `usercopy_recover`/disarm clears only the CURRENT cpu's
slots (usercopy.rs). `usercopy_redirect_target`
(interrupts.rs:354-412) scans all 4 slots to support a copy that
migrated CPUs mid-copy (F-ARCH-1-6) with a full-triple Acquire
re-confirm (F-CVU-REV-3). A thread migrated mid-copy leaves the
OLD cpu's triple armed indefinitely -- the armed window on that CPU
outlives the owning copy until the next copy re-arms the slot.
Benign today: the armed [start,end) is the copy function's code
range, RIP inside it means a copy is executing on that CPU (which
will have armed its own triple), and every slot's recover_rip
converges on the same label, so a stale match redirects to
identical code. Recorded as lifecycle residue: the window the
scan-all-4 design deliberately opens is wider than the owning
copy's lifetime.

### F-FE-10 (n) -- dead legacy KERNEL_GS_BASE save pair in vmx.rs

`save_kernel_gs_base_for_launch` (vmx.rs:38-42) is never called;
`restore_kernel_gs_base_after_launch` (vmx.rs:44-48) `swap(0)`s the
static, always reads 0, and no-ops. The F-E3-2 comment claims the
value is "saved before the guest cycle and restored by vmxoff_bsp,
which every launch path reaches" -- the save claim is false; the
real handoff is the W15_SWAP_MSRS per-VMCS MSR load/store area
(vmx.rs:68-78, installed :1772-1799), which does cover
IA32_KERNEL_GS_BASE. Cosmetic but misleading: a reader can believe
KGS round-trips through this pair when it actually rides the VMCS
swap area.

## Coverage / limitations

Deep-walked end-to-end (every line read, invariants traced):
interrupts.rs (936), syscall.rs (1310), idt.rs (571), tss.rs (152),
gdt.rs (281), context.rs (461), mm/usercopy.rs (365), serial.rs
(435). Targeted deep-walk (the fault/entry-adjacent surface only,
not a full-file audit): syscall/mod.rs (9408; dispatch boundary,
SYS_TCB_SET_FAULT_HANDLER / SYS_TCB_FAULT_GET_SNAPSHOT /
SYS_TCB_FAULT_REPLY, SYS_IRQ_ACK), syscall/helpers.rs (658;
validators), syscall/abi.rs (1628; SyscallFrame + rflags masks +
door consts), ipc/endpoint.rs (1406; send/receive semantics),
sched/scheduler.rs (6082; block_current_inner, execute_switch,
fault_reply_thread, r01e), mm/tlb.rs (1231; current_cpu_index,
vspace sync), smp.rs (2562; AP bring-up order), vmx.rs (3009; host
GS/MSR state). Total census: 16 files, 30,495 lines.

| File | Lines | Walked |
|------|-------|--------|
| kernel/src/arch/x86_64/interrupts.rs | 936 | full |
| kernel/src/arch/x86_64/syscall.rs | 1310 | full |
| kernel/src/arch/x86_64/idt.rs | 571 | full |
| kernel/src/arch/x86_64/tss.rs | 152 | full |
| kernel/src/arch/x86_64/gdt.rs | 281 | full |
| kernel/src/arch/x86_64/context.rs | 461 | full |
| kernel/src/mm/usercopy.rs | 365 | full |
| kernel/src/serial.rs | 435 | full |
| kernel/src/syscall/mod.rs | 9408 | fault doors + dispatch boundary |
| kernel/src/syscall/helpers.rs | 658 | validators |
| kernel/src/syscall/abi.rs | 1628 | frame layout + masks |
| kernel/src/ipc/endpoint.rs | 1406 | send/receive semantics |
| kernel/src/sched/scheduler.rs | 6082 | fault/park/switch/reply paths |
| kernel/src/mm/tlb.rs | 1231 | current_cpu_index + vspace |
| kernel/src/arch/x86_64/smp.rs | 2562 | AP bring-up ordering |
| kernel/src/arch/x86_64/vmx.rs | 3009 | host GS/MSR state |

Limitations (what this audit does NOT claim): no execution (static
read only); the vmrun GIF/SVM window and the ioapic/pic/timer
peripherals were enumerated, not deep-walked; cap/space lock
interiors were read only where the fault chain touches them; the
hypervisor backend surface is covered only at the host-GS/MSR
boundary.

## Recommended fix order

1. F-FE-1 -- the lossy fault-forward arm (a fault handler in the
   wild will miss faults deterministically; the fix is small:
   leave the queued send, or record it for the next recv).
2. F-FE-3 -- set SMEP unconditionally (one bit, no design change);
   SMAP is a bigger change because the copy paths need stac/clac.
3. F-FE-5 -- re-check receiver liveness inside the fastpath consume
   leg (or hold the lock across it); narrow but the fix is local.
4. F-FE-4 -- hoist the redirect check above the DEBUG prints (two
   lines moved in each handler).
5. F-FE-2 -- fold the withdraw under the same cap-space hold as the
   send, or accept the race and document the duplicate-fault shape.
6. F-FE-6 -- halt on reserved exception vectors in the catch-all.
7. F-FE-7/8/9/10 -- notes; hygiene, no urgency.

## Honest negatives (verified, not bugs)

- `cs & 3` ring gate is present on every user-fault path
  (handle_user_fault :737) and on the usercopy redirect
  (kernel-context only); `int N` from ring3 can't reach the kernel
  handlers because DPL=0 on every exception gate.
- InterruptFrame layout (r15..rax@0..112, vector@120, error@128,
  rip@136, cs@144, rflags@152, rsp@160, ss@168) is consistent with
  the stub push order for both error/no-error vectors.
- Syscall entry: `cld` + `swapgs` + GS-relative stack switch;
  FMASK=0x47700 masks IF|TF|DF|IOPL|NT|AC; STAR/LSTAR/sysret
  selectors match the GDT; both GS_BASE and KERNEL_GS_BASE are
  written to CpuLocal at init; AP bring-up orders TSS->GDT->MSRs
  because `mov gs` zeroes GS.base (smp.rs:1951-1965). The fastpath
  legs use the correct field offsets and re-stage through
  CPU_LOCAL. dispatch records `tcb.syscall_frame` before any
  consumer can look.
- Resumption: `validate_user_thread_entry` /
  `validate_user_stack_top` / `validate_user_rflags` reject
  non-canonical/ring0-crafting values; USER_RFLAGS_ALLOWED_BITS
  excludes IOPL/NT/VM86 and REQUIRED forces IF+bit1, so a handler
  cannot forge ring0 RFLAGS into a resumed thread. RESUME replays
  the untouched InterruptFrame; RESTART_AT/PATCH_CONTEXT rebuild a
  fresh frame at `kernel_stack_top`.
- fault_snapshot is written under `with_tcb_mut` before the handler
  cap is consulted, read back under the same lock with a generation
  check, and the parked thread cannot run while it is read.
- IST coverage: DF=IST1, NMI=IST2, MC=IST3, 16KiB per core; the
  nested-fault policy is "halt after record" on kernel faults and
  IST on the three vectors that can arrive in a kernel-with-bad-GS
  window. `#PF`/`#GP`/`#UD` have no IST, which is correct (they run
  on the faulting stack).
- NMI/#MC/#DF handlers use only port-absolute emergency writes and
  LAPIC-id-based cpu indexing -- no gs-relative access reachable in
  the post-swapgs window today (F-FE-7 is about that being implicit).
- ucv-aliasing heals verified in place: UsercopyRecoveryCell atomic
  triple, InterruptFrame &mut borrow discipline, redirect target
  full-triple re-confirm, arm-before-bounds ordering.
- F-SCHED-5 (#NM lazy-FPU locks) is covered by the sibling audit;
  this lane does not re-report it.

## Gates

- `cd /tmp && RUST_MIN_STACK=16777216 R01A_HOST_REPO_ROOT=<repo>
  CARGO_TARGET_DIR=<iso> cargo test --manifest-path
  <repo>/kernel/tests/r01a-host/Cargo.toml --lib` -- host suite
  (defect pins red by design until a fix lane lands).
- `bash tools/check-abi-freeze.sh` -- must PASS.
- US-ASCII on every authored file.
