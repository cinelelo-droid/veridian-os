# FIX lane `fix-w25-fault-entry` -- F-FE-1..10

Branch `fix/w25-fault-entry`, cut at `wave1/integration` tip
`ba94bf018ecf9f43d7557c01e905a7ebc76587f0` (integrator merge
tip carrying the audit-fault-entry record lane). Closes the
ten OPEN findings of `w25-audit-fault-entry`
(`docs/tracku/AUDIT_FAULT_ENTRY.md`, merged PR #774; ledger
rows F-FE-1..10 in `docs/tracku/AUDIT_FINDINGS.md`, Fix
cells now name this lane; status cells stay OPEN -- the
integrator flips them at merge).

Scoped grant: the fault/entry machinery the findings name --
`kernel/src/arch/x86_64/{context,idt,interrupts,syscall,vmx}.rs`
+ `kernel/src/cap/space.rs` + `kernel/src/ipc/endpoint.rs` +
`kernel/src/mm/usercopy.rs` + `kernel/src/sched/scheduler.rs`
+ `kernel/src/syscall/mod.rs` -- all ten edited. ZERO other
`kernel/src` production bytes; zero audit-pin re-aims (the
audit module's `defect_fe*` asserts flip green on the heals;
its literal-anchor pin `defective_sites_verbatim_at_pin` and
the pinned censuses go red by construction -- expected-red,
integrator re-aims). Evidence `kernel/logs/fix-w25-fault-entry/`;
sidecar `kernel/logs/solo-integration/fix-w25-fault-entry.cmd.txt`;
pin module
`kernel/tests/r01a-host/src/r_fix_w25_fault_entry.rs` (15
tests).

## F-FE-1 (M) -- fault forward withdrawn when no receiver is parked

**Defect.** `ep.send` queued the faulted thread as a sender
(BlockedOnSend + ipc_message stamp + send node); the
`Blocked` arm then called `remove_thread_from_ipc_queues`
and parked Faulted -- the notification was withdrawn, so a
recv-loop handler missed every fault raised outside its
parked-in-recv window.

**Fix.** The endpoint now owns a persistent fault record:
`IpcEndpoint.pending_fault: Option<FaultNotification>` (the
record carries sender_idx + generation + sender_tid +
message). The fault door calls `ep.send_fault(current_idx,
msg, 0)` -- a parked receiver still resolves identically to
`send` (pop_recv -> Delivered); with no receiver parked the
notification is written to `pending_fault` under the SAME
CAP_SPACE hold and the door returns `SendResult::FaultRecorded`.
Both `receive` and `receive_nb` consume the record FIRST,
ahead of any send-queue pop, so an out-of-window fault is
delivered to the next receiver to arrive rather than
dropped. SYS_RECV, SYS_NBRECV and the SYS_REPLY_RECV
buffered-receive leg each carry a `ReceiveResult::FaultNotification`
arm: copyout via the sibling arm's buffered-or-R14 path, the
receive-contract frame write-set for REPLY_RECV (rdx label /
rsi sender_tid / rdi badge / r8 extra / r9=r12=0), return
word0 -- and none of deposit/reply-link/unblock, none of
which apply to a producer that was never queued.
`cap/space.rs`'s checked-send doors mark `FaultRecorded`
unreachable on ordinary send legs.

**Needle.** `pending_fault: Option<FaultNotification>` +
`pub fn send_fault(` + `SendResult::FaultRecorded` +
`ReceiveResult::FaultNotification` in endpoint.rs;
`ep.send_fault(current_idx, msg, 0)` in interrupts.rs;
three `ReceiveResult::FaultNotification` arms in mod.rs.

## F-FE-2 (m) -- send-queue insert/withdraw node-steal race

**Defect.** The insert (`ep.send` queueing the faulted
thread) and the withdraw (`remove_thread_from_ipc_queues`)
rode two different cap-space holds; a remote `receive` could
pop the fresh send node mid-window, deliver the fault once,
flip the thread Ready + pending_ipc, and `block_current(Faulted)`
then refused (Ready is not parkable): duplicate fault forward
plus a phantom pending_ipc.

**Fix.** Structural: `send_fault` never creates a send node,
so no insert-then-withdraw pair exists to race. The record
arm runs atomically inside the same endpoint hold the
pop-consult already holds; the faulting thread parks Faulted
directly off the `FaultRecorded` match arm with nothing to
withdraw. `ep.send`'s queueing shape is untouched for real
senders (the `BlockedOnSend` stamp + `push_send` stay green
as the audit's verbatim anchor).

**Needle.** `remove_thread_from_ipc_queues(current_idx)`
absent from `handle_user_fault`'s window; `send_fault` lacks
`push_send`; the `FaultRecorded` arm calls
`block_current(ThreadState::Faulted)` directly.

## F-FE-3 (M) -- SMEP|SMAP never enabled in host CR4

**Defect.** `context::init_fpu` set only OSFXSR|OSXMMEXCPT
(+OSXSAVE): every user page was ring0-readable/writable and
ring0-executable -- the user/kernel page boundary existed
only in the software U/S walk, so stray kernel derefs of a
user VA were silent and a corrupted kernel RIP into a user
page ran attacker content.

**Fix.** `init_fpu` now gates on CPUID.7.0:EBX[7] (SMEP) and
EBX[20] (SMAP) and ORs CR4 bits 20/21 into the same `cr4`
the `mov cr4` commits -- host-side only (the guest-visible
CR4 is a VMCS guest-state field this never touches). On SMAP
silicon `SMAP_ACTIVE.store(true)` publishes the bit; both
usercopy doors read `smap_active()` and gate a `stac`/`clac`
bracket around `rep movsb` (un-bracketed on SMAP-less CPUs,
where `stac` would #UD). TC-G's zero-feature EBX keeps the
old shape under the smoke harness; KVM-class hosts get the
real boundary.

**Needle.** `1 << 20` + `1 << 21` + `__cpuid_count(7, 0)`
inside the init_fpu window before `mov cr4`; `SMAP_ACTIVE`
static + `smap_active()`; `"stac"`/`"clac"` + `jz`-gated
brackets in both usercopy doors.

## F-FE-4 (m) -- fastpath commit/consume crosses the lock boundary

**Defect.** `try_fastpath_lookup` wrote CPU_LOCAL target_*
and flipped the receiver Ready under THREADS+CAP_SPACE,
released every lock, and only then did the asm leg run
`mov cr3` + `mov rsp, gs:[88]` + the frame loads -- a remote
TCB destroy winning the inter-leg race left `target_kframe`
naming a reclaimable kernel stack.

**Fix.** A committed-fastpath epoch binds the window:
`CpuLocal` grew `fastpath_rx_idx` (gs:[112]) +
`fastpath_rx_gen` (gs:[120]) + `fastpath_armed` (gs:[128]),
all `UsercopyRecoveryCell`-typed. All three commit sites
(rx_frame / tx_frame / next-server frame) store idx+1 and
the consumed thread's generation, then `fastpath_armed` LAST
with Ordering::Release, inside the same unsafe block that
writes `target_kframe`. The consume leg's asm clears gs:[112]
immediately after its last kframe read (before swapgs +
sysretq), and the syscall-entry stub clears it as a backstop
for a consume that faulted mid-leg. `delete_thread_impl_inner`'s
Registered arm scans all four CPU slots for
(armed==1, rx_idx==idx+1, rx_gen==generation) and defers the
stack reclaim with a counted report while the marker verifies.

**Needle.** `fastpath_armed.store(1, Ordering::Release)`
after each `target_kframe` write; two `"mov qword ptr
gs:[112], 0"` asm lines (entry backstop + consume leg);
`consume_in_flight` + `reclaim DEFERRED` + `generation
re-verify` in scheduler.rs; offset asserts pinning
112/120/128/136.

## F-FE-5 (m) -- diagnostics precede the usercopy redirect

**Defect.** `page_fault_handler` ran `r01e_note_page_fault`
plus the locked `[#PF DEBUG]` print before the
`usercopy_redirect_target` consult; `general_protection_handler`
ran the locked `[#GP DEBUG]` first. A `rep movsb` fault
taken through the print path could deadlock on the serial
lock with the copy's own recovery arm standing armed -- the
F-ARCH-A3 recovery-first discipline ended at handler entry.

**Fix.** The redirect consult moved above the diagnostic
block in both handlers. The #PF emergency writes
(`emergency_write_*`) legitimately stay first -- they are
lock-free by contract, not diagnostics. The r01e note + the
DEBUG prints now run only after the armed window was
consulted and refused.

**Needle.** In `page_fault_handler`'s window the
`usercopy_redirect_target` offset precedes `[#PF DEBUG]`;
same ordering in `general_protection_handler`.

## F-FE-6 (n) -- unhandled_interrupt fail-open

**Defect.** The catch-all printed and RETURNED for reserved
vectors 21-31 and uncovered IRQ space -- a real
exception-vector delivery livelocked on the faulting RIP.

**Fix.** `if frame.vector < 32 { halt_loop(); }` after the
print: architected vectors fail closed like every wired
door; vectors 32+ (stray IRQ lines, EOI already issued)
keep the print-and-return record.

**Needle.** `frame.vector < 32` + `halt_loop();` inside the
`unhandled_interrupt` window.

## F-FE-7 (n) -- post-swapgs -> pre-sysretq window implicit on the stub side

**Defect.** The F-22-12 invariant (post-swapgs, GS.base=user
under a kernel-cs frame: no gs-relative access may run)
was documented only on the syscall-exit legs, not on the
IDT stub side.

**Fix.** `isr_common_stub` carries the contract in text:
KERNEL_GS names the USER's GS base in both windows
(exit-side swapgs->iretq and entry-side
swapgs->first-gs-relative-load), the stub performs none
(the only gs-touching instruction is `swapgs` itself, gated
on the iretq frame's cs&3), and adding one is called out as
a fault-class bug -- the structurally-asserted discipline
the syscall door already documents.

**Needle.** `F-22-12` + `gs-relative` inside the
`isr_common_stub` window.

## F-FE-8 (n) -- tcb.syscall_frame never cleared on exit

**Defect.** The field held a dead-frame pointer between
syscalls; sound only because every consumer also gated on
`state == BlockedOnReceive` + in-hold re-verify -- the
live-frame contract was implicit.

**Fix.** `dispatch` is now a thin wrapper: it calls
`dispatch_inner` (the unchanged door) and clears
`current.syscall_frame` on return, so the field never names
a completed frame once the syscall is done. A thread that
blocked mid-dispatch resumes INSIDE `dispatch_inner`, so the
clear cannot fire under a live park. The three fastpath
consume legs additionally clear the consumed thread's frame
at commit (`receiver_entry`/`client_entry`/`current_entry`),
which is where the pin's `syscall_frame = 0` literal lands in
the arch file too.

**Needle.** `fn dispatch_inner(` + `t.syscall_frame = 0;` in
mod.rs; `*_entry.tcb.syscall_frame = 0;` x3 in syscall.rs.

## F-FE-9 (n) -- stale armed usercopy triple on a vacated CPU

**Defect.** Disarm/recover cleared only the CURRENT cpu's
slots while `usercopy_redirect_target` scans all four -- a
copy that migrated mid-copy left a stale armed triple on
the vacated CPU whose redirect window outlived the owning
copy.

**Fix.** Epoch-scoped slots: each copy publishes
`USERCOPY_ARM_EPOCH.fetch_add()+1` into gs:[136]
(`usercopy_arm_epoch`) FIRST in its arm sequence, and
`disarm_stale_slots(arm_epoch)` after the copy sweeps all
four `CPU_LOCAL` slots -- each slot's epoch is CAS-cleared
(`compare_exchange(arm_epoch, 0, AcqRel, Acquire)`) and only
then its recover/start/end triple. A vacated-CPU slot still
carrying THIS arm's epoch is cleared; a slot re-armed by
another copy (foreign epoch) is left live -- the sweep can
never kill another thread's arm. `UsercopyRecoveryCell`
grew the `compare_exchange` passthrough.

**Needle.** `static USERCOPY_ARM_EPOCH` +
`fn disarm_stale_slots(arm_epoch: u64)` + `for cl in
locals.iter()` + the epoch CAS; `gs:[136]` arm store in both
doors' asm.

## F-FE-10 (n) -- dead KERNEL_GS_BASE save pair in vmx.rs

**Defect.** `save_kernel_gs_base_for_launch` was defined but
never called; `restore_kernel_gs_base_after_launch`'s
`swap(0)` on `SAVED_KERNEL_GS_BASE` could only ever observe
0 -- a dead pair whose comment claimed a save path that does
not run.

**Fix.** The static, both fns, and the `vmxoff_bsp` call are
removed; the comment now records that IA32_KERNEL_GS_BASE is
covered by the W15 swap list's per-VMCS MSR load/store areas
(the real mechanism), so no separate save is owed.

**Needle.** zero occurrences of
`save_kernel_gs_base_for_launch`, `restore_kernel_gs_base_after_launch`,
`SAVED_KERNEL_GS_BASE`; `IA32_KERNEL_GS_BASE,` still in
`W15_SWAP_MSRS`.

## Expected-red pins (integrator re-aims)

`defective_sites_verbatim_at_pin` keeps green literal
anchors for the defected text and goes red on the heals
(`ep.send(current_idx, msg, 0)`,
`remove_thread_from_ipc_queues(current_idx);`,
`fn save_kernel_gs_base_for_launch`, and
`restore_kernel_gs_base_after_launch();` are gone -- the
`entry.tcb.state = ThreadState::BlockedOnSend;`,
`cr4 |= (1 << 9) | (1 << 10);`,
`CPU_LOCAL[cpu].target_kframe = rx_frame_addr;`,
`tcb.syscall_frame = frame_ptr;`, the gs:[16] usercopy
clears, `[#PF DEBUG]`, and `fn unhandled_interrupt` anchors
stay green). `lexical_spine_recount` (30,903 scope lines at
pin) and `census_re_derived_at_pin_point` (TRACK-U rows
1,190 -> 1,191 after this lane's END row; decls 1,403 ->
1,404; kernel/src loc 169,665 -> ~170,4xx; also drifts for
interim lanes) are census-class expected-reds -- every pin
is classified in the sidecar's PAIRED ATTRIBUTION.

## Gates

* `cd /tmp && RUST_MIN_STACK=16777216
  R01A_HOST_REPO_ROOT=<wt> CARGO_TARGET_DIR=<isolated>
  cargo test --manifest-path
  <wt>/kernel/tests/r01a-host/Cargo.toml --lib
  r_fix_w25_fault_entry` -- 15 tests (2 LANE_HEAD-frozen
  scope pins assert the literal window; they hatch
  `PENDING_` until the freeze commit).
* `cargo test --lib r_audit_fault_entry` -- all ten
  `defect_fe*` green; three expected-reds classified above.
* `cargo check` (default) + `cargo check --features
  pci-program` in `kernel/` -- both clean.
* `bash tools/check-abi-freeze.sh` -- PASS.
* `rustfmt --edition 2021` on the pin file; US-ASCII on every
  authored file.
