//! W1 (vmx-exec-kvm): the VMX arm of `VcpuObject::run` — the twin of
//! `svm_vcpu_run` (vm.rs). The provisioned enable/entry machinery in
//! `vmx.rs` (the r41_1 census set — `init_bsp_vmxon`,
//! `configure_vmcs_host_state`, `configure_vmcs_execution_controls`,
//! `vmlaunch_entry`, `advance_guest_rip`) is consumed **here**, never
//! inside `vmx.rs` itself: the census's uncalled pin scans that file's
//! own lines, so its letter holds while the integrator batches the
//! census re-aim.
//!
//! Arm semantics (the W1 record):
//! - P29-R5 twin gates: typed `MissingCapability`/`ProbeFailed`
//!   refusals BEFORE any guest state is touched (`ept`,
//!   `ept_4_level`, `ept_write_back`, `unrestricted_guest`; backend
//!   mismatch), then the BSP-only bound (cross-CPU run is KI-4's
//!   subject).
//! - First entry authors the real-mode guest image inside the VMCS
//!   (the SVM arm's DQ-30-1(b) create-time authoring twin — a VMCS is
//!   only writable once loaded+active, so the authoring lives in the
//!   arm, not the create path); later entries resume with `vmresume`.
//! - W4 (KI-2): the register door is live — `VcpuBackendState::Vmx`
//!   carries a `VmxRegsImage` whose frame block is restored at every
//!   entry and whose `rip`/`rsp`/`rflags` trio is vmwritten before
//!   each entry; the arm still auto-advances `GUEST_RIP` by
//!   `VM_EXIT_INSTRUCTION_LEN` on every completed exit (the A-29-1
//!   `RIP := NRIP` semantic, kernel-side), then folds the result back
//!   into the image so the next entry — and a `Parked` door read —
//!   observes it.
//! - Guest GPRs persist across entries: the post-exit sync keeps the
//!   regs image equal to the last exit's stashed frame plus any door
//!   writes (SVM `frame:` parity — the stash itself stays untouched).
//! - One arm at a time owns the per-BSP session: `VMX_RUN_GATE`
//!   serializes the whole `ensure_current_vmcs` → `advance_guest_rip`
//!   window (corr F-W1-vmx-exec-kvm-1) — see the gate's own comment.
//! - `staged_inject` stays latched (PG-41-1-5's posture kept): the
//!   `VM_ENTRY_INTR_INFO` field keeps its single pinned zero write —
//!   injection is not armed this lane.
//! - No INVEPT: the census-absent encoding stays absent; maps authored
//!   pre-launch are consistent (the only map-before-first-run shape
//!   the carrier exercises), post-launch edits are the named §9.5
//!   bound (KI-6's record).

use crate::arch::x86_64::context;
use crate::arch::x86_64::vmx;
use crate::vm::{
    GmemBackendState, GuestMemoryObject, VmBackendState, VmExit, VmmError, VmxExitRecord,
    VcpuObject, VmObject, VmxRegsImage,
};
use core::sync::atomic::{AtomicU64, Ordering};
use spin::Mutex;

/// Per-step `ProbeFailed` payloads; the `ProbeFailed` arm additionally
/// prints the stage name on serial — `as_str` collapses every
/// `ProbeFailed` to one fixed string, so the marker stream carries
/// which stage faulted.
/// W7 (linux-guest-init): the CR-access qual[11:8] GPR decode — the
/// stashed frame covers every GPR except RSP (id 4), which lives in
/// the regs-door image.
fn cr_access_source_gpr(frame: &vmx::VmExitFrame, regs: &VmxRegsImage, id: u64) -> u64 {
    match id {
        0 => frame.rax,
        1 => frame.rcx,
        2 => frame.rdx,
        3 => frame.rbx,
        4 => regs.rsp,
        5 => frame.rbp,
        6 => frame.rsi,
        7 => frame.rdi,
        8 => frame.r8,
        9 => frame.r9,
        10 => frame.r10,
        11 => frame.r11,
        12 => frame.r12,
        13 => frame.r13,
        14 => frame.r14,
        _ => frame.r15,
    }
}

/// W7: the write half of the same decode — a mov-from-CR lands its
/// shadow in the guest's destination GPR.
fn cr_access_set_gpr(regs: &mut VmxRegsImage, id: u64, value: u64) {
    match id {
        0 => regs.frame.rax = value,
        1 => regs.frame.rcx = value,
        2 => regs.frame.rdx = value,
        3 => regs.frame.rbx = value,
        4 => regs.rsp = value,
        5 => regs.frame.rbp = value,
        6 => regs.frame.rsi = value,
        7 => regs.frame.rdi = value,
        8 => regs.frame.r8 = value,
        9 => regs.frame.r9 = value,
        10 => regs.frame.r10 = value,
        11 => regs.frame.r11 = value,
        12 => regs.frame.r12 = value,
        13 => regs.frame.r13 = value,
        14 => regs.frame.r14 = value,
        _ => regs.frame.r15 = value,
    }
}

fn vmx_err_to_vmm(err: vmx::VmxError, step: &'static str) -> VmmError {
    use vmx::VmxError::*;
    crate::serial_println!("[HYP] arm step refused: {} ({:?})", step, err);
    match err {
        MissingEptCapability(name) => VmmError::MissingCapability(name),
        OutOfMemory(kind) => VmmError::OutOfMemory(kind),
        UnsupportedCpu => VmmError::UnsupportedCpu,
        FeatureControlLockedOff => VmmError::DisabledByFirmware,
        _ => VmmError::ProbeFailed(step),
    }
}

/// BSP-wide run serialization (corr F-W1-vmx-exec-kvm-1): the VMX
/// session singletons — `BSP_HOST`'s `current_vmcs_phys`/
/// `vmcs_launched` and the `LAST_VMEXIT` stash — are per-BSP, not
/// per-vCPU, while `run()`'s latch is per-vCPU. Without a wider gate
/// two concurrent `SYS_VCPU_RUN`s can interleave mid-arm: a preempted
/// arm's `ensure_current_vmcs`/`peek_last_vmexit`/entry sequence could
/// observe another vCPU's session state, `vmresume` the displaced
/// VMCS with its own stashed GPRs, and `GUEST_RIP`-advance the foreign
/// VMCS (cross-vCPU corruption); the IRQ-masked `handle_vmexit`
/// `LAST_VMEXIT` hold is the deadlock variant. Holding this mutex
/// across the whole session-mutating window keeps each arm's
/// vmload/entry/exit-record sequence atomic w.r.t. other arms.
/// Lock-order: `vcpu.latch → VMX_RUN_GATE` (same direction as the
/// arm's pre-existing `vcpu.latch → BSP_HOST`/`LAST_VMEXIT` edges),
/// then `VMX_RUN_GATE → BSP_HOST/LAST_VMEXIT → PMM/SERIAL` — every
/// target is a downstream leaf, and the gate is never taken in IRQ
/// context (`handle_vmexit` does not touch it).
static VMX_RUN_GATE: Mutex<()> = Mutex::new(());

/// W16 (nohz-broadcast): bounded counter for the inject-defer serial
/// marker -- the first eight defers print verbatim, later ones ride
/// the count alone so a parked-guest loop cannot flood the ring.
static W16_DEFER_SEEN: AtomicU64 = AtomicU64::new(0);

/// W17 (inject-starvation): bound on consecutive consume passes a
/// staged head may re-park without landing before it must demote to
/// `staged_inject_tail` -- the single slot can never starve exception
/// reflection or the commit door on a vector that keeps failing its
/// deliverable boundary (the probe's livelock: a deferred ext-int
/// parked the slot across 40k+ exits, refusing every reflect).
const W17_STAGED_INJECT_MAX_PARK: u32 = 32;

/// W17: starvation-fix censuses -- parked-head demotes and drops on a
/// full tail, silent tail-push drops (the named bonus), preserved
/// pending-door vectors, same-commit shadows, and the fail-closed
/// 0x4824 phantom persisting across entries. Bounded prints; the
/// counters are unbounded.
static W17_STARVE_DEMOTED: AtomicU64 = AtomicU64::new(0);
static W17_STARVE_DROP: AtomicU64 = AtomicU64::new(0);
static W17_TAIL_DROP: AtomicU64 = AtomicU64::new(0);
static W17_TAIL_DUP: AtomicU64 = AtomicU64::new(0);
static W17_RELATCH: AtomicU64 = AtomicU64::new(0);
static W17_PEND_QUEUED: AtomicU64 = AtomicU64::new(0);
static W17_PEND_KEPT: AtomicU64 = AtomicU64::new(0);
static W17_PEND_DUP: AtomicU64 = AtomicU64::new(0);
static W17_PHANTOM: AtomicU64 = AtomicU64::new(0);
/// w25-inj-fixes (F-INJ-3): a blocked retry that found a full tail
/// re-parks on the vacated head slot instead of evicting the
/// youngest accepted element -- counted keeps.
static W17_TAIL_KEEP: AtomicU64 = AtomicU64::new(0);
/// w25-inj-fixes (F-INJ-2): a valid IDT-vectoring word means the
/// entry-armed delivery was interrupted -- the consumed legacy event
/// relatches through the deferred channel (the Claim's IRR restore
/// has no reach there).
static W17_VECTORING_RELATCH: AtomicU64 = AtomicU64::new(0);
/// W21 (efer-door): fold-side refusal count for guest `WRMSR` writes
/// to EFER that silicon rejects with `#GP(0)`.
static W21_EFER_GP: AtomicU64 = AtomicU64::new(0);

/// §9.4's VMX arm — entered with the vCPU latch held `Entered`,
/// `kick_pending` already consumed by the generic entry (a parked-kick
/// run reports `Kick` having dispatched no backend). Returns the
/// decoded `VmExit` of this entry; typed errors leave `ever_entered`
/// unwritten exactly like a refused arm (§9.5 currency is entry-commit
/// only).
///
/// The raw-pointer params are `run()`'s own contract — the caller is
/// the vCPU object's sole entry point and the objects resolve pinned,
/// live `CAP_SPACE`-respected lifetimes; `cpu` is the caller's logical
/// index (must be 0 — the arm is BSP-bound; the `vmxon` session and
/// the loaded VMCS are per-BSP state). The deref sites carry their own
/// `unsafe` blocks, same as the SVM twin's plain `fn` shape.
pub(crate) fn vcpu_run(
    vcpu: *mut VcpuObject,
    vm: *mut VmObject,
    gmem: *mut GuestMemoryObject,
    cpu: u8,
    vmcs: &mut vmx::Vmcs,
    regs: &mut VmxRegsImage,
) -> Result<VmExit, VmmError> {
    // SAFETY: `vm` names the pinned live `VmObject` per `vcpu_run`'s contract; shared reborrow for the capability probe.
    let caps = match unsafe { &(*vm).backend_state } {
        VmBackendState::Vmx { caps } => *caps,
        _ => return Err(VmmError::ProbeFailed("vmx vcpu on non-vmx vm")),
    };
    // P29-R5 twin gates (VMX alphabet): every required capability is
    // refused typed before any guest state is touched — EPT itself
    // plus the leaf shape the `Ept` tables were built in.
    if !caps.ept {
        return Err(VmmError::MissingCapability("ept"));
    }
    if !caps.ept_4_level {
        return Err(VmmError::MissingCapability("ept_4_level"));
    }
    if !caps.ept_write_back {
        return Err(VmmError::MissingCapability("ept_write_back"));
    }
    if !caps.unrestricted_guest {
        return Err(VmmError::MissingCapability("unrestricted_guest"));
    }
    // SAFETY: `gmem` names the pinned live `GuestMemoryObject` per `vcpu_run`'s contract; exclusive reborrow for the EPT pointer.
    let ept = match unsafe { &mut (*gmem).backend_state } {
        GmemBackendState::Vmx { ept } => ept,
        _ => return Err(VmmError::ProbeFailed("vmx vcpu on non-vmx gmem")),
    };
    if cpu != 0 {
        return Err(VmmError::UnsupportedBackendFeature("vmx run arm is BSP-only"));
    }

    // The typed gates above mutate nothing; everything below touches
    // the per-BSP session. The guard's spin is preemptible (IF=1
    // dispatch context), so a descheduled arm cannot deadlock the
    // queue — it resumes, finishes, and releases.
    let _run_gate = VMX_RUN_GATE.lock();

    vmx::init_bsp_vmxon().map_err(|e| vmx_err_to_vmm(e, "vmx enable chain failed"))?;
    vmx::ensure_vmx_stack().map_err(|e| vmx_err_to_vmm(e, "vmx stack alloc failed"))?;
    // `vmcs_clear` = the VMCS is in the clear state — the next entry
    // must `vmlaunch`, never `vmresume` (a launched VMCS resumes).
    let vmcs_clear = vmx::ensure_current_vmcs(vmcs)
        .map_err(|e| vmx_err_to_vmm(e, "vmcs load failed"))?;
    vmx::configure_vmcs_execution_controls(caps, ept, vmcs.vpid())
        .map_err(|e| vmx_err_to_vmm(e, "vmcs exec controls failed"))?;
    // W15 (syscall-delivery): the kernel-owned MSR machinery -- the
    // per-VMCS bitmap + swap lists live on the `Vmcs` itself, so the
    // wiring runs in its own call next to the (signature-frozen)
    // controls block rather than inside it.
    vmx::configure_vmcs_msr_swap(vmcs).map_err(|e| vmx_err_to_vmm(e, "vmcs msr swap failed"))?;

    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `init_pending` read under the latch `run` holds.
    let init_pending = unsafe { (*vcpu).init_pending };
    if init_pending {
        vmcs.sregs.reset_init_delivery();
    }
    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `ever_entered` read under the held latch.
    let first_entry = vmcs_clear || !unsafe { (*vcpu).ever_entered } || init_pending;
    if first_entry {
        // W15 (syscall-delivery): the arm marker -- the swap machinery
        // is live from this entry; guest STAR/LSTAR/... writes stop
        // exiting (they land in the VMCS-owned swap image).
        crate::serial_println!("[HYP] VMCS msr swap ok: n=8 armed");
        // The host-state fields are written each time a *different*
        // VMCS displaced this one (vmclear+vmptrld above) as well as at
        // first launch — idempotent rewrite, same as the SVM arm's
        // per-entry VMCB controls.
        vmx::with_bsp_vmx_stack(|stack| vmx::configure_vmcs_host_state(stack))
            .ok_or(VmmError::ProbeFailed("vmx stack missing"))?
            .map_err(|e| vmx_err_to_vmm(e, "vmcs host state failed"))?;
        // A-30-1 (row 72): the authored door image IS the guest-state
        // program — every field lands (real-mode defaults for
        // untouched fields); the marker records how much the door
        // programmed pre-entry (counted before apply clears it).
        let door_fields = vmcs.sregs.dirty_count();
        vmx::configure_vmcs_guest_state(&mut vmcs.sregs)
            .map_err(|e| vmx_err_to_vmm(e, "vmcs guest state failed"))?;
        // W4: the regs-door trio lands verbatim on the first entry
        // too — the create image equals the literals
        // `configure_vmcs_guest_state` just wrote; a door-authored
        // program replaces them.
        vmx::apply_regs_to_vmcs(regs)
            .map_err(|e| vmx_err_to_vmm(e, "vmcs regs apply failed"))?;
        crate::serial_println!(
            "[HYP] VMCS guest state ok: real-mode rip=0x0",
        );
        crate::serial_println!(
            "[HYP] vmcs guest sregs: {} door fields applied (first-entry image)",
            door_fields
        );
    } else {
        // A-30-1 (row 72): resume entries apply only what the door
        // wrote since the last apply — guest-evolved state is never
        // clobbered.
        let applied = vmx::apply_sregs_to_vmcs(&mut vmcs.sregs)
            .map_err(|e| vmx_err_to_vmm(e, "vmcs sregs apply failed"))?;
        if applied > 0 {
            crate::serial_println!("[HYP] vmcs guest sregs: {} door fields applied", applied);
        }
        // W4: the regs trio follows the same contract — the image is
        // synced post-exit, so an unconditional apply is
        // guest-evolution-safe (door writes landed in the image).
        vmx::apply_regs_to_vmcs(regs)
            .map_err(|e| vmx_err_to_vmm(e, "vmcs regs apply failed"))?;
    }

    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `init_pending` write under the held latch.
    unsafe {
        (*vcpu).init_pending = false;
    }

    // §9.4 pause twin: the pending pause is consumed at entry and folds
    // a HLT exit into `VmExit::Pause` (the VMX analogue of the SVM
    // arm's HLT-intercept fold — unconditional HLT exiting is already
    // armed, so no control write is needed).
    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `pause_pending` read under the held latch.
    let pause_consumed = unsafe { (*vcpu).pause_pending };
    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `pause_pending` write under the held latch.
    unsafe { (*vcpu).pause_pending = false; }

    // W9 (native-halt-console): consume the injected-interrupt doors
    // into VM-entry interruption-information — type-0 external
    // interrupt, valid bit set — once per entry, cleared
    // unconditionally so a stale valid bit can never double-deliver.
    // The leg only stages while the guest's RFLAGS.IF is set, so the
    // event is offered exactly when the guest can take it; an
    // IF-clear window simply carries no entry event.
    // F-W10GT-REV-3 (corr-w10-guest-tick): a reflected exception's
    // error code rides `reported_exception` — intr-info bit 11 marks
    // error-code delivery (HW-exception type only), 0x4018 the write.
    // W16 (pf-delivery) delivery order: door calls landing in one leg
    // iteration can outnumber the single head slot, so the tail queue
    // (`staged_inject_tail`) preserves them -- but an exception reflect
    // is synchronous to the trapping instruction, while an armed
    // external interrupt is async. Real hardware takes the exception
    // first regardless of commit order, so the head promotes any
    // queued exception ahead of an armed async event.
    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; the staged-channel consume mutates fields under the held latch.
    let (inject_vector, exc, staged_slot) = unsafe {
        let staged = (*vcpu).staged_inject.take();
        let mut head_code = if staged.is_some() {
            (*vcpu).staged_inject_code.take()
        } else {
            None
        };
        // corr-deep-audit-2 (F-DA-4): the Vm latch shadows a
        // commit, it is not a second event -- every live vCPU the
        // door committed to already holds the same staged copy, so
        // the first consume clears the latch as the counted dup.
        // A synchronous commit (<32) the door targeted at a
        // REPORTING sibling is not this vCPU's event: it staged
        // nothing here and this vCPU reported no matching vector.
        // Taking the latch arms a code-free exception on the wrong
        // instruction stream AND destroys the faulting vCPU's
        // shadow -- leave it latched for its owner's consume, which
        // still coalesces it verbatim.
        let mut pending_dest_restore = None;
        let pending = match (*vm).irq_injection.pending_vector {
            Some(pv)
                if pv < 32
                    && staged != Some(pv)
                    && !matches!(
                        (*vcpu).reported_exception,
                        Some((reported, _)) if reported == pv
                    ) =>
            {
                None
            }
            // F-IRQ-7 (corr-w25-irq-delivery-fixes): a designated latch
            // (`pending_dest`) is this vCPU's only when `table_slot`
            // matches -- the sibling's consume leaves it latched.
            _ if matches!(
                (*vm).irq_injection.pending_dest,
                Some(d) if d != (*vcpu).table_slot
            ) =>
            {
                None
            }
            _ => {
                // F-IRQ-7: hold the designation across the take -- a
                // tail-full relatch restores it verbatim so a queued
                // designated vector still cannot reach a sibling.
                pending_dest_restore = (*vm).irq_injection.pending_dest;
                (*vm).irq_injection.pending_dest = None;
                (*vm).irq_injection.pending_vector.take()
            }
        };
        let mut head = staged.or(pending);
        // W17 (inject-starvation): the `or` above eats `pending`
        // whenever a staged head exists -- while a deferred vector
        // parks the slot, a VM-door inject (the LAPIC tick's `w10
        // inject` commit) latches `pending_vector` and dies silently
        // at this take. A pending equal to the staged vector is the
        // same commit's shadow (the door writes both) and rides it;
        // any other value is a real second inject -- queue it behind
        // the staged head, or restore the latch when the tail cannot
        // take it. It is never dropped uncounted.
        if let Some(pv) = pending {
            if let Some(sv) = staged {
                if sv != pv {
                    // F-W16PF-REV-7: the same vector never lives
                    // twice -- a tail already holding pv absorbs
                    // this latch (dup census), else it queues.
                    if (*vcpu)
                        .staged_inject_tail
                        .iter()
                        .any(|(v, _)| *v == pv)
                    {
                        let n =
                            W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!(
                                "[HYP] w17 tail dup vec={:#x}",
                                pv
                            );
                        }
                    } else if (*vcpu)
                        .staged_inject_tail
                        .push((pv, None))
                        .is_err()
                    {
                        (*vm).irq_injection.pending_vector = Some(pv);
                        (*vm).irq_injection.pending_dest =
                            pending_dest_restore;
                        let n =
                            W17_PEND_KEPT.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!(
                                "[HYP] w17 pend keep vec={:#x}",
                                pv
                            );
                        }
                    } else {
                        let n = W17_PEND_QUEUED
                            .fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!(
                                "[HYP] w17 pend queued vec={:#x}",
                                pv
                            );
                        }
                    }
                } else {
                    W17_PEND_DUP.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        // corr-deep-audit (F-DA-1): an eligible older tail event must
        // compete ahead of a fresh commit. A head taken from the staged
        // slot at age 0 -- or a latched pending head, whose door was
        // the last successful commit -- is always the youngest
        // undelivered vector: the door refuses behind an occupied
        // slot, so nothing queued here can postdate it. It therefore
        // appends at the tail end (its true FIFO position) while the
        // oldest queued element takes this entry. A reparked head
        // (age > 0) was already the selected oldest and does not
        // rotate; a <32 head keeps class priority in the block below.
        if let Some(h) = head {
            let fresh =
                staged.map_or(true, |_| (*vcpu).staged_inject_age == 0);
            if h >= 32 && fresh {
                if let Some(next) =
                    (*vcpu).staged_inject_tail.first().copied()
                {
                    let _ = (*vcpu).staged_inject_tail.remove(0);
                    if (*vcpu).staged_inject_tail.push((h, None)).is_err() {
                        let n =
                            W17_TAIL_DROP.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!(
                                "[HYP] w17 tail drop vec={:#x}",
                                h
                            );
                        } else if n % 8 == 0 {
                            crate::serial_println!(
                                "[HYP] w17 tail drop vec={:#x} n={}",
                                h,
                                n + 1
                            );
                        }
                    }
                    head = Some(next.0);
                    head_code = next.1;
                }
            }
        }
        if head.is_none() {
            if let Some(next) = (*vcpu).staged_inject_tail.first().copied() {
                let _ = (*vcpu).staged_inject_tail.remove(0);
                head = Some(next.0);
                head_code = next.1;
            }
        }
        if let Some(h) = head {
            if h >= 32 {
                if let Some(pos) = (*vcpu).staged_inject_tail.iter().position(|(v, _)| *v < 32) {
                    let ahead = (*vcpu).staged_inject_tail.remove(pos);
                    let _ = (*vcpu).staged_inject_tail.insert(0, (h, None));
                    head = Some(ahead.0);
                    head_code = ahead.1;
                }
            }
        }
        // The error-code pairing survives while its vector is still
        // queued: `reported_exception` is only consumed when it will
        // actually be paired this entry -- a queued reflect's code
        // rides the tail element itself (an interleaved non-Exception
        // exit clears the report), so a deferred #PF still arrives
        // with the error-code bit VM-entry requires.
        let exc = match ((*vcpu).reported_exception, head) {
            (Some((v, _)), Some(hv)) if v == hv => (*vcpu).reported_exception.take(),
            _ => None,
        }
        .or_else(|| head.map(|hv| (hv, head_code)));
        (head, exc, staged)
    };
    // W16 (nohz-broadcast): VM-entry rejects a vectoring event while
    // guest interruptibility blocks it -- the rejection is the guest
    // non-register-state check at SDM Vol.3C 26.3.1.5 (26.6.1 defines
    // the interruptibility-state field's semantics). Every committed
    // wake into the parked guest's `sti; hlt` shadow was a
    // reason-0x8000_0021 entry-fail, the `take()` above dropped the
    // vector, and the halt re-armed: the lane's verbatim bound. The
    // door now keeps an undeliverable inject staged instead -- no
    // entry event is written, and CPU_BASED bit 2 (the
    // interrupt-window exit) is armed so the vCPU exits at its first
    // interruptible boundary; the next entry then carries the vector
    // through the same single inject path. Deliverability per the
    // 26.3.1.5 bullets: an external interrupt needs bits[1:0] clear
    // plus RFLAGS.IF, an NMI needs bits 1 and 3 clear, a hardware
    // exception needs no bits; the mask `intst & 0b0111 == 0` applies
    // bits[2:0] to every type as an intentional superset -- an
    // over-block only defers the vector a boundary, never loses it.
    // A platform folding the window bit off keeps the staged latch --
    // the vector then waits at the next deliverable exit rather than
    // dying in the entry-fail image.
    let mut deferred_vector = None;
    let mut deferred_ext = false;
    let (intr_info, exc_code) = match inject_vector {
        Some(vector) => {
            // Bits[10:8] carry the VM-entry event type: 0 external,
            // 2 NMI, 3 hardware-exception. Vectors 0-31 are
            // architecturally exception space — no OS sources an
            // external interrupt there — so a leg reflecting a trapped
            // guest fault (the w9 deadly-exception bitmap exits it
            // here) encodes HW-exception; vector 2 stays NMI (not
            // IF-maskable — a guest parked IF=0 awaiting an ICR
            // self-NMI would deadlock under ext-int staging).
            let ty = if vector == 2 {
                2u64
            } else if vector < 32 {
                3
            } else {
                0
            };
            let code = exc.and_then(|(v, c)| if v == vector { c } else { None });
            // W16 union (merge pf-delivery x corr-nohz-broadcast): three
            // shapes preserved.
            //   ext-int: pf's halt-swallow (a halted `sti;hlt` site reads a
            //     stale block-by-STI shadow that swallows the wake; clear
            //     it, and only on a good read -- u64::MAX is the
            //     F-W16NB-REV-3 fail-closed value, never a real shadow to
            //     clear), then the nohz deliverability gate (clean
            //     interruptibility + RFLAGS.IF). A running guest's real
            //     block re-queues on the pf tail for the next consume
            //     pass (window-exit armed to pull the boundary exit
            //     forward); a still-blocked halted guest takes the nohz
            //     staged park instead. Both defer channels are exclusive
            //     -- a vector never lives in two places.
            //   NMI: not IF-maskable, but blocked-by-NMI defers -- staged
            //     UNARMED (the window exit certifies ext-int readiness
            //     only, F-W16NB-REV-2).
            //   exceptions: pf's unconditional delivery with the SDM
            //     26.2.1.3 code pairing (event injection of a hardware
            //     exception is not interruptibility-blocked; bit11 rides
            //     `code.is_some()`).
            if ty == 0 {
                // VMCS_GUEST_INTERRUPTIBILITY = 0x4824 (module-private in
                // vmx.rs); RFLAGS rides the regs image already applied.
                // F-W16NB-REV-3: the read fails CLOSED -- u64::MAX has
                // every block bit set, so a phantom read defers.
                // SAFETY: callee contract -- executing in VMX operation; a current VMCS was loaded by `ensure_current_vmcs` above.
                let guest_intst = unsafe { vmx::vmread_field(0x4824) }.unwrap_or(u64::MAX);
                if guest_intst == u64::MAX {
                    // W17: the fail-closed phantom persisted across an
                    // entry -- every block bit set, never deliverable,
                    // and correctly never window-armed (bit2 is set in
                    // MAX, so `deferred_ext` refuses the arm below).
                    let n = W17_PHANTOM.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 phantom vec={:#x}",
                            vector
                        );
                    }
                }
                // W16 (pf-delivery): the halted edge comes from the
                // recorded exit kind -- the VMCS activity field reads
                // ACTIVE after a HLT exit, so 0x4826 cannot tell a parked
                // guest.
                // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `last_exit_hlt` read under the held latch.
                let halted = unsafe { (*vcpu).last_exit_hlt };
                let mut intst = guest_intst;
                if halted && guest_intst & 0xf != 0 {
                    // W16 (pf-delivery) halt-swallow: a halted `sti;hlt`
                    // site reports a stale block-by-STI shadow that
                    // swallows the wake -- clear it. Only a real shadow
                    // clears: u64::MAX is the fail-closed phantom, not a
                    // block state to lift (acting on it would fabricate
                    // a deliverable image).
                    // corr-deep-audit-2 (F-DA-3): the clear covers the
                    // stale instruction shadows (STI/MOV-SS) plus the
                    // legacy SMI-block bit, NOT blocking-by-NMI -- bit3
                    // is the architectural mark that an NMI handler is
                    // in flight, and only the handler's own IRET
                    // releases it (SDM Vol.3C: blocking by NMI). A
                    // halted NMI-handler's wake must leave bit3 armed
                    // or a second NMI nests inside the first.
                    if guest_intst != u64::MAX {
                        // SAFETY: callee contract -- executing in VMX operation with the current VMCS; 0x4824 is the guest-interruptibility field.
                        // corr-w25-arch (F-ARCH-2): the write's
                        // refusal propagates like every sibling
                        // vmwrite in this file and the local shadow
                        // only clears on success -- a refused write
                        // under a cleared shadow would diverge the
                        // deliverability gate below from the VMCS.
                        unsafe {
                            vmx::vmwrite_field(0x4824, guest_intst & !0x7)
                                .map_err(|e| vmx_err_to_vmm(e, "halt-swallow intst clear"))?;
                        }
                        intst = guest_intst & !0x7;
                    }
                }
                // corr-nohz deliverability gate (SDM 26.6.1 superset):
                // clean interruptibility bits + RFLAGS.IF.
                let deliverable = intst & 0b0111 == 0 && regs.rflags & 0x200 != 0;
                if deliverable {
                    ((vector as u64) | (ty << 8) | (1u64 << 31), 0)
                } else if !halted && guest_intst & 0xf != 0 {
                    // W16 (pf-delivery): a running guest's real block
                    // re-queues to the tail -- the consume pass promotes
                    // it at the next entry, and the window-exit arm pulls
                    // that boundary exit forward. The tail and the staged
                    // park are exclusive defer channels -- a vector never
                    // lives in two places.
                    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; tail requeue mutates staged fields under the held latch.
                    unsafe {
                        // F-W16PF-REV-7: the same vector never lives
                        // twice in the tail -- a copy already queued
                        // absorbs this requeue (dup census). And a
                        // tail push that still silently drops on a
                        // full Vec<_,4> is now counted (the bound
                        // stays a named follow-up).
                        if (*vcpu)
                            .staged_inject_tail
                            .iter()
                            .any(|(v, _)| *v == vector)
                        {
                            let n =
                                W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!(
                                    "[HYP] w17 tail dup vec={:#x}",
                                    vector
                                );
                            }
                        } else if (&(*vcpu).staged_inject_tail).is_empty() {
                            if (*vcpu).staged_inject_tail.push((vector, None)).is_err() {
                                let n =
                                    W17_TAIL_DROP.fetch_add(1, Ordering::Relaxed);
                                if n < 8 {
                                    crate::serial_println!(
                                        "[HYP] w17 tail drop vec={:#x}",
                                        vector
                                    );
                                }
                            }
                        // corr-deep-audit (F-DA-2): a blocked retry
                        // keeps its tail ordinal -- re-insert at
                        // index 0, the slot a tail-origin head just
                        // vacated (a reparked or pending head equally
                        // predates the queued elements).
                        // w25-inj-fixes (F-INJ-3): a full tail must
                        // NOT evict the youngest element to make room
                        // -- its door already reported Ok, so the drop
                        // is an accepted-queue capacity loss, not a
                        // bounded one. The retried vector was the
                        // selected oldest this pass, so the head park
                        // slot it just vacated (the consume take above
                        // guarantees it is free) is its true ordinal:
                        // re-park there -- the same defer channel the
                        // nohz park uses -- and the next consume takes
                        // it first. Age 0 keeps it a fresh head so the
                        // rotate still cycles the queue fairly when
                        // the block persists.
                        } else if (*vcpu)
                            .staged_inject_tail
                            .insert(0, (vector, None))
                            .is_err()
                        {
                            (*vcpu).staged_inject = Some(vector);
                            (*vcpu).staged_inject_code = exc
                                .and_then(|(v, c)| if v == vector { c } else { None });
                            (*vcpu).staged_inject_age = 0;
                            let n =
                                W17_TAIL_KEEP.fetch_add(1, Ordering::Relaxed);
                            if n < 8 {
                                crate::serial_println!(
                                    "[HYP] w17 tail keep vec={:#x}",
                                    vector
                                );
                            }
                        }
                    }
                    deferred_ext = ty == 0 && intst & 0b0100 == 0;
                    static W16_DEFERRED: core::sync::atomic::AtomicU64 =
                        core::sync::atomic::AtomicU64::new(0);
                    let n =
                        W16_DEFERRED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                    if n < 400 {
                        crate::serial_println!(
                            "[HYP] w16 def vec={:#x} intst={:#x} hlt={} rip={:#x}",
                            vector,
                            intst,
                            halted as u64,
                            // SAFETY: callee contract -- VMX operation, current VMCS; 0x681E is the guest-RIP field.
                            unsafe { vmx::vmread_field(0x681E) }.unwrap_or(0)
                        );
                    }
                    (0, 0)
                } else {
                    // nohz park slot: halted-and-still-blocked (a `cli;hlt`
                    // class guest), a running guest masked on IF alone, or
                    // the fail-closed phantom -- stage the vector and arm
                    // the window on the same SDM rule.
                    deferred_ext = ty == 0 && intst & 0b0100 == 0;
                    deferred_vector = Some(vector);
                    (0, 0)
                }
            } else if ty == 2 {
                // NMI: not IF-maskable, but a blocked-by-NMI shadow defers
                // -- staged UNARMED (the window exit certifies ext-int
                // readiness only, F-W16NB-REV-2).
                // SAFETY: callee contract -- VMX operation, current VMCS; 0x4824 is the guest-interruptibility field.
                let intst = unsafe { vmx::vmread_field(0x4824) }.unwrap_or(u64::MAX);
                if intst == u64::MAX {
                    // W17: same fail-closed phantom, NMI arm.
                    let n = W17_PHANTOM.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 phantom vec={:#x}",
                            vector
                        );
                    }
                }
                if intst & 0b1111 != 0 {
                    deferred_vector = Some(vector);
                    (0, 0)
                } else {
                    ((vector as u64) | (ty << 8) | (1u64 << 31), 0)
                }
            } else {
                (
                    (vector as u64)
                        | (ty << 8)
                        | (((ty == 3 && code.is_some()) as u64) << 11)
                        | (1u64 << 31),
                    code.map_or(0, u64::from),
                )
            }
        }
        None => (0, 0),
    };
    if deferred_vector.is_some() {
        // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; deferred-vector park writes under the held latch.
        unsafe {
            // W17 (inject-starvation): a parked vector that survives a
            // bounded number of consume passes without landing demotes
            // to `staged_inject_tail` -- the single slot frees so a
            // mandatory exception reflect or a fresh door inject can
            // stage, and the demoted vector re-competes through the
            // consume path's own priority rules. A different vector's
            // park restarts the count; a full tail drops the vector
            // with census rather than re-parking it forever.
            let age = if deferred_vector == staged_slot {
                (*vcpu).staged_inject_age.saturating_add(1)
            } else {
                1
            };
            if age <= W17_STAGED_INJECT_MAX_PARK {
                (*vcpu).staged_inject = deferred_vector;
                (*vcpu).staged_inject_age = age;
                if exc.is_some() {
                    (*vcpu).reported_exception = exc;
                }
            } else if (*vcpu)
                .staged_inject_tail
                .iter()
                .any(|(v, _)| Some(*v) == deferred_vector)
            {
                // F-W16PF-REV-7: a copy already queued absorbs the
                // demote -- the slot frees either way.
                (*vcpu).staged_inject_age = 0;
                let n = W17_TAIL_DUP.fetch_add(1, Ordering::Relaxed);
                if n < 8 {
                    crate::serial_println!(
                        "[HYP] w17 tail dup vec={:#x}",
                        deferred_vector.unwrap_or(0)
                    );
                }
            } else {
                // corr-deep-audit (F-DA-2): the demote keeps the
                // parked head's tail ordinal -- it was the selected
                // oldest (the tail froze while it parked: doors
                // refuse behind the occupied slot), so it re-takes
                // the front rather than rotating behind the elements
                // it predates. An empty tail's index 0 is its end.
                let queued = if (&(*vcpu).staged_inject_tail).is_empty() {
                    (*vcpu)
                        .staged_inject_tail
                        .push((deferred_vector.unwrap_or(0), None))
                        .is_ok()
                } else {
                    (*vcpu)
                        .staged_inject_tail
                        .insert(0, (deferred_vector.unwrap_or(0), None))
                        .is_ok()
                };
                if queued {
                    (*vcpu).staged_inject_age = 0;
                    let n =
                        W17_STARVE_DEMOTED.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 demote vec={:#x} age={}",
                            deferred_vector.unwrap_or(0),
                            age
                        );
                    }
                } else {
                    (*vcpu).staged_inject_age = 0;
                    let n = W17_STARVE_DROP.fetch_add(1, Ordering::Relaxed);
                    if n < 8 {
                        crate::serial_println!(
                            "[HYP] w17 starve drop vec={:#x}",
                            deferred_vector.unwrap_or(0)
                        );
                    } else if n % 8 == 0 {
                        crate::serial_println!(
                            "[HYP] w17 starve drop vec={:#x} n={}",
                            deferred_vector.unwrap_or(0),
                            n + 1
                        );
                    }
                }
            }
        }
        let n = W16_DEFER_SEEN.fetch_add(1, Ordering::Relaxed);
        if n < 8 {
            crate::serial_println!(
                "[HYP] w16 inject defer vec={:#x} window={}",
                deferred_vector.unwrap_or(0),
                caps.int_window
            );
        }
    }
    // VMCS_CTRL_CPU_BASED = 0x4002; the interrupt-window arm lives in
    // bit 2. `configure_vmcs_execution_controls` rewrote the field
    // this run, so the arm is per-entry: set only while a deferred
    // EXTERNAL interrupt waits (F-W16NB-REV-2 -- the exit certifies
    // exactly ext-int readiness), clear otherwise. The capability
    // fold decides whether the bit is writable at all.
    // F-W16NB-REV-3: a failed controls read skips the RMW entirely --
    // building `want` on a phantom zero would wipe every other
    // CPU_BASED bit.
    if caps.int_window {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        if let Ok(proc) = unsafe { vmx::vmread_field(0x4002) } {
            let want = if deferred_ext {
                proc | 0b100
            } else {
                proc & !0b100u64
            };
            if want != proc {
                // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
                unsafe { vmx::vmwrite_field(0x4002, want) }
                    .map_err(|e| vmx_err_to_vmm(e, "cpu-based window arm failed"))?;
            }
        }
    }
    // VMCS_CTRL_VM_ENTRY_INTR_INFO = 0x4016 and
    // VM_ENTRY_EXCEPTION_ERROR_CODE = 0x4018 (module-private in vmx.rs).
    // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
    unsafe {
        vmx::vmwrite_field(0x4016, intr_info)
            .map_err(|e| vmx_err_to_vmm(e, "entry intr info failed"))?;
        vmx::vmwrite_field(0x4018, exc_code)
            .map_err(|e| vmx_err_to_vmm(e, "entry exc error code failed"))?;
    }
    // W16 (pf-delivery): delivery-side census -- commits print in the
    // leg but the armed event itself was invisible; name the first 64
    // events the entry actually writes so a dropped/deferred inject
    // shows in the record instead of being inferred.
    if intr_info & (1 << 31) != 0 {
        static W16_DELIVERED: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
        let n = W16_DELIVERED.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        if n < 64 {
            crate::serial_println!(
                "[HYP] w16 del vec={:#x} ty={} rip={:#x}",
                intr_info & 0xff,
                (intr_info >> 8) & 7,
                // SAFETY: callee contract -- VMX operation, current VMCS; 0x681E is the guest-RIP field.
                unsafe { vmx::vmread_field(0x681E) }.unwrap_or(0)
            );
        }
    }

    #[cfg(feature = "guest-apic-bus")]
    let mut apic_claim = crate::vm::guest_apic_runtime::claim(vm,
        // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `table_slot` read under the held latch.
        unsafe { (*vcpu).table_slot as usize },
        // SAFETY: callee contract -- VMX operation, current VMCS; 0x6820 is the guest-RFLAGS field.
        unsafe { vmx::vmread_field(0x6820) }.map_err(|e| vmx_err_to_vmm(e, "ICR flags read"))?,
        // SAFETY: callee contract -- VMX operation, current VMCS; 0x4824 is the guest-interruptibility field.
        unsafe { vmx::vmread_field(0x4824) }.map_err(|e| vmx_err_to_vmm(e, "ICR shadow read"))?,
        intr_info & (1 << 31) != 0);
    #[cfg(feature = "guest-apic-bus")]
    let intr_info = if apic_claim.encoding() != 0 {
        let info = apic_claim.encoding();
        // SAFETY: callee contract -- VMX operation, current VMCS; 0x4016 is the VM-entry interruption-information write.
        unsafe { vmx::vmwrite_field(0x4016, info) }
            .map_err(|e| vmx_err_to_vmm(e, "ICR entry write"))?;
        info
    } else { intr_info };

    crate::serial_println!(
        "[HYP] VM-entry {} phys={:#x}",
        if first_entry { "vmlaunch" } else { "vmresume" },
        vmcs.phys().as_u64()
    );

    // W20 (pdptr-shadow): the reload-on-entry decision -- SDM 26.3.2.4:
    // a VM entry into PAE-active paging (CR0.PG && CR4.PAE && !EFER.LME)
    // loads the guest's four PDPTEs from the VMCS PDPTR fields while EPT
    // is armed (from guest memory at CR3 when it is not). The fields are
    // a hypervisor-authored shadow: refresh them from the PDPT at the
    // landed CR3 on every PAE-active entry -- the EPT=0 reload rule
    // applied to the shadow -- so a guest CR3/CR0/CR4/EFER write can
    // never carry a stale walk into the composed entry. The census
    // print shows the pre-write shadow against the fresh load.
    {
        static W20_PDPTR_CENSUS: AtomicU64 = AtomicU64::new(0);
        // SAFETY: callee contract -- VMX operation, current VMCS; `f` names an encoded VMCS field.
        let rd = |f: u64| unsafe { vmx::vmread_field(f) }.unwrap_or(0);
        let cr0_l = rd(vmx::VMCS_GUEST_CR0);
        let cr4_l = rd(vmx::VMCS_GUEST_CR4);
        let efer_l = rd(vmx::VMCS_GUEST_EFER);
        // SDM PAE predicate: CR0.PG && CR4.PAE && !IA32_EFER.LME (bit 8).
        let pae_active = cr0_l & 0x8000_0000 != 0
            && cr4_l & 0x20 != 0
            && efer_l & 0x100 == 0;
        if pae_active {
            let cr3_l = rd(vmx::VMCS_GUEST_CR3);
            let read_gq = |gpa: u64| -> Option<u64> {
                // SAFETY: callee contract -- EPT table frames are PMM-owned.
                unsafe { ept.translate_gpa(gpa) }
                    .ok()
                    .and_then(|h| crate::acpi::phys_to_virt(h).ok())
                    .map(|v| {
                        // SAFETY: `v` names the mapped guest frame.
                        unsafe { (v as *const u64).read_volatile() }
                    })
            };
            let pdpt = cr3_l & !0x1f;
            let fr = [
                read_gq(pdpt),
                read_gq(pdpt + 8),
                read_gq(pdpt + 16),
                read_gq(pdpt + 24),
            ];
            let sh = [
                rd(vmx::VMCS_GUEST_PDPTR0),
                rd(vmx::VMCS_GUEST_PDPTR1),
                rd(vmx::VMCS_GUEST_PDPTR2),
                rd(vmx::VMCS_GUEST_PDPTR3),
            ];
            // rl: 0 = shadow already faithful, 1 = fields refreshed,
            // 2 = refresh not done: a PDPT read missed through the
            // EPT (write skipped), or a vmwrite failure partway
            // through the four-field write (an earlier field may
            // already have been refreshed; the next entry retries
            // -- sh != frv re-triggers).
            let mut rl = 0u64;
            if let [Some(f0), Some(f1), Some(f2), Some(f3)] = fr {
                let frv = [f0, f1, f2, f3];
                if sh != frv {
                    // SAFETY: callee contract -- executing in VMX
                    // operation with a current VMCS.
                    let wr = unsafe {
                        vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR0, f0)
                            .and_then(|_| {
                                vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR1, f1)
                            })
                            .and_then(|_| {
                                vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR2, f2)
                            })
                            .and_then(|_| {
                                vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR3, f3)
                            })
                    };
                    rl = if wr.is_ok() { 1 } else { 2 };
                }
            } else {
                rl = 2;
            }
            if W20_PDPTR_CENSUS.fetch_add(1, Ordering::Relaxed) < 64 {
                let n = W20_PDPTR_CENSUS.load(Ordering::Relaxed) - 1;
                crate::serial_println!(
                    "[HYP] w20 pdptr n={} cr0={:#x} cr3={:#x} cr4={:#x} efer={:#x} rip={:#x}",
                    n, cr0_l, cr3_l, cr4_l, efer_l, rd(0x681E)
                );
                crate::serial_println!(
                    "[HYP] w20 pdptr sh=[{:#x},{:#x},{:#x},{:#x}] fr=[{:#x},{:#x},{:#x},{:#x}] rl={}",
                    sh[0],
                    sh[1],
                    sh[2],
                    sh[3],
                    fr[0].unwrap_or(0xffff_ffff_ffff_ffff),
                    fr[1].unwrap_or(0xffff_ffff_ffff_ffff),
                    fr[2].unwrap_or(0xffff_ffff_ffff_ffff),
                    fr[3].unwrap_or(0xffff_ffff_ffff_ffff),
                    rl
                );
            }
        }
    }

    // W16 (pf-delivery): the guest CR2 shadow -- CR2 has no VMCS
    // field, so the register is host-owned for the whole exit->entry
    // span (the syscall return, the leg's userspace turn, and this
    // entry path's own fault surface can all clobber it). Restore the
    // stashed qualification inside the interrupts-off window so the
    // delivered/re-delivered #PF -- and any in-handler continuation
    // entry -- lands with guest CR2 intact.
    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `reported_pf_qual` read under the held latch.
    let guest_cr2 = unsafe { (*vcpu).reported_pf_qual };
    // fix-w25-vmx-worldswitch (F-VWS-2/3/5): the IRQ-off window is
    // now the full host-side world switch, not just the entry call --
    // host CR2 saved and restored, DR0-3/DR6/CR8 swapped to the guest
    // image and back (DR7 stays on the VMCS field path), and the
    // FXSAVE footprint swapped to `guest_xstate`/`host_xstate`. The
    // guest CR2 shadow is written every entry (INIT state is 0) and
    // the live register captured back post-exit, which also tracks
    // guest `mov cr2` writes.
    let status = if first_entry {
        // SAFETY: callee contract -- `vmlaunch_entry` asm entry; `frame` names the live exit image.
        crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
            let host_cr2 = vmx::read_cr2();
            vmx::write_cr2(guest_cr2.unwrap_or(0));
            let host_debug_regs = vmx::save_debug_regs();
            vmx::restore_debug_regs(&regs.guest_debug_regs);
            // corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-2): host
            // XCR0/PKRU pinned -- the guest runs under the
            // host-provisioned pair and the host pair is restored
            // first post-exit, so a guest xsetbv/wrpkru program never
            // reaches the host xsave/xrstor consumers.
            let host_xcr0 = context::xcr0();
            let host_pkru = context::pkru();
            if let Some(mask) = host_xcr0 {
                context::xcr0_write(mask);
            }
            if let Some(value) = host_pkru {
                context::pkru_write(value);
            }
            vmx::fxsave_vcpu(regs.host_xstate.0.as_mut_ptr() as *mut u8);
            vmx::fxrstor_vcpu(regs.guest_xstate.0.as_ptr() as *const u8);
            let status = vmx::vmlaunch_entry(&regs.frame);
            if let Some(mask) = host_xcr0 {
                context::xcr0_write(mask);
            }
            if let Some(value) = host_pkru {
                context::pkru_write(value);
            }
            vmx::fxsave_vcpu(regs.guest_xstate.0.as_mut_ptr() as *mut u8);
            vmx::fxrstor_vcpu(regs.host_xstate.0.as_ptr() as *const u8);
            regs.guest_debug_regs = vmx::save_debug_regs();
            vmx::restore_debug_regs(&host_debug_regs);
            // F-VWS-5: the live register IS the guest's CR2 now --
            // stash it before restoring the host's value.
            (*vcpu).reported_pf_qual = Some(vmx::read_cr2());
            vmx::write_cr2(host_cr2);
            status
        })
    } else {
        // The resume program is the regs image's frame — synced to the
        // previous exit's stash post-exit (plus any door writes), it
        // is always the authoritative GPR block; VMX keeps no
        // VMCS-resident GPR state.
        // SAFETY: callee contract -- `vmresume_entry` asm entry; `frame` names the live exit image.
        crate::arch::x86_64::interrupts::without_interrupts(|| unsafe {
            let host_cr2 = vmx::read_cr2();
            vmx::write_cr2(guest_cr2.unwrap_or(0));
            let host_debug_regs = vmx::save_debug_regs();
            vmx::restore_debug_regs(&regs.guest_debug_regs);
            // corr-w25-fix-vmx-worldswitch-rev (F-VWS-REV-2): host
            // XCR0/PKRU pinned -- same contract as the launch leg.
            let host_xcr0 = context::xcr0();
            let host_pkru = context::pkru();
            if let Some(mask) = host_xcr0 {
                context::xcr0_write(mask);
            }
            if let Some(value) = host_pkru {
                context::pkru_write(value);
            }
            vmx::fxsave_vcpu(regs.host_xstate.0.as_mut_ptr() as *mut u8);
            vmx::fxrstor_vcpu(regs.guest_xstate.0.as_ptr() as *const u8);
            let status = vmx::vmresume_entry(&regs.frame);
            if let Some(mask) = host_xcr0 {
                context::xcr0_write(mask);
            }
            if let Some(value) = host_pkru {
                context::pkru_write(value);
            }
            vmx::fxsave_vcpu(regs.guest_xstate.0.as_mut_ptr() as *mut u8);
            vmx::fxrstor_vcpu(regs.host_xstate.0.as_ptr() as *const u8);
            regs.guest_debug_regs = vmx::save_debug_regs();
            vmx::restore_debug_regs(&host_debug_regs);
            (*vcpu).reported_pf_qual = Some(vmx::read_cr2());
            vmx::write_cr2(host_cr2);
            status
        })
    };
    crate::serial_println!("[HYP] VM-entry returned status={:#x}", status);
    if status != 0 {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        let error = unsafe { vmx::vm_instruction_error() };
        crate::serial_println!(
            "[HYP] VM-entry failed phys={:#x} vm_instruction_error={:#x}",
            vmcs.phys().as_u64(),
            error
        );
        // W16 (pf-delivery): an invalid-control-field entry failure
        // (error 7) names a write this run path just made -- dump the
        // event-delivery + entry-control surfaces so the bad field is
        // evidence, not a guess.
        // SAFETY: callee contract -- VMX operation, current VMCS; `f` names an encoded VMCS field.
        let rd = |f: u64| unsafe { vmx::vmread_field(f) }.unwrap_or(0xffff_ffff_ffff_ffff);
        crate::serial_println!(
            "[HYP] entry-fail ctl: ii={:#x} ec={:#x} intst={:#x} act={:#x} pdbg={:#x} proc={:#x} proc2={:#x} bmp={:#x} ent={:#x} ptm={:#x} msl={:#x}",
            rd(0x4016),
            rd(0x4018),
            rd(0x4824),
            rd(0x4826),
            rd(0x6322),
            rd(0x4002),
            rd(0x401E),
            rd(0x4004),
            rd(0x4012),
            rd(0x482E),
            rd(0x4014),
        );
        crate::serial_println!(
            "[HYP] entry-fail gst: rip={:#x} rsp={:#x} rfl={:#x} efer={:#x} dbg={:#x}",
            rd(0x681E),
            rd(0x681C),
            rd(0x6820),
            rd(0x2806),
            rd(0x2802),
        );
        // W17 (pf-rev F-W16PF-REV-2): an armed event whose entry
        // failed at the instruction level never delivered --
        // re-latch it (with its paired code) before the error
        // propagates so a retried run re-presents it rather than
        // silently losing the inject. Same silent-loss class as
        // the deferred latch, on the surface that contract missed.
        if intr_info & (1u64 << 31) != 0 && inject_vector.is_some() {
            // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; entry-fail relatch writes staged fields under the held latch.
            unsafe {
                (*vcpu).staged_inject = inject_vector;
                (*vcpu).staged_inject_code = exc
                    .and_then(|(v, c)| if Some(v) == inject_vector { c } else { None });
                (*vcpu).staged_inject_age = 0;
            }
            let n = W17_RELATCH.fetch_add(1, Ordering::Relaxed);
            if n < 8 {
                crate::serial_println!(
                    "[HYP] w17 relatch vec={:#x}",
                    intr_info & 0xff
                );
            }
        }
        // fix-w25-vmx-worldswitch (F-VWS-8): the consumed pendings
        // lapse with the failed entry -- re-latch both so a retried
        // run re-presents the INIT delivery and the pause fold
        // instead of silently dropping them.
        if init_pending {
            // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `init_pending` write under the held latch.
            unsafe {
                (*vcpu).init_pending = true;
            }
        }
        if pause_consumed {
            // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `pause_pending` write under the held latch.
            unsafe {
                (*vcpu).pause_pending = true;
            }
        }
        return Err(VmmError::ProbeFailed("vmx entry failed"));
    }
    vmx::mark_vmcs_launched();
    // Peek — never consume: the same stash carries the fresh exit's
    // frame into the NEXT `vmresume` (each new exit overwrites it, so
    // this record is always the exit just completed).
    let (ctx, frame) =
        vmx::peek_last_vmexit().ok_or(VmmError::ProbeFailed("vmx exit record missing"))?;

    // W1 semantic (register door stays host-gated): the arm itself
    // moves the guest past the exited instruction — the A-29-1
    // `RIP := NRIP` contract, kernel-side. A zero length (fetch-fault
    // EPT violations carry no reliable length) leaves RIP in place:
    // the next entry re-faults at the same RIP — bounded by the
    // caller's run budget.
    // W4: skip the advance and the regs fold on a VM-entry FAILURE
    // (reason bit 31 — invalid guest state is a launch failure, not
    // an exit): the stash below then describes the *previous* exit,
    // and advancing/syncing here would load the guest with the stale
    // instruction length — observed: RIP corrupted to a mid-image
    // garbage address and the guest resumed executing unmapped or
    // probe-stub pages.
    // W9 (native-halt-console): the advance is only valid for exits
    // caused by an executed instruction. Asynchronous exits —
    // EXTERNAL_INTERRUPT first of all — retire nothing, and the
    // exit-instruction-length field is undefined for them (observed:
    // a stale 3). With PIN_BASED_EXT_INT_EXITING armed, an ext-int
    // pending at every entry bumped GUEST_RIP by 3 per entry/exit
    // cycle while the guest retired zero instructions — RIP marched
    // linearly from 0x100003 through memory, the lane's silent
    // stall. Gate the advance on the instruction-executed reasons
    // (SDM Vol.3C basic-exit-reason table): every other reason
    // leaves RIP pointing at the instruction the guest still owes.
    let entry_failed = ctx.reason & (1u64 << 31) != 0;
    #[cfg(feature = "guest-apic-bus")]
    if !entry_failed {
        // SAFETY: callee contract -- VMX operation, current VMCS; 0x4408 is the IDT-vectoring field.
        let vectoring = unsafe { vmx::vmread_field(0x4408) }
            .map_err(|e| vmx_err_to_vmm(e, "ICR vectoring read"))?;
        // w25-inj-fixes (F-INJ-2): a valid IDT-vectoring word means
        // the delivery this entry armed was still in flight when the
        // exit fired -- the event never landed. The Claim below
        // restores a bus event's IRR on this same signal, but a
        // consumed legacy event has no Claim: relatch it through the
        // deferred channel the refused-entry arms already use (the
        // consume take above dropped it before delivery). Head slot
        // first -- the consume just vacated it -- else the tail's
        // end; dup-absorbed; never a silent drop. An occupied Claim
        // owns this path itself: `encoding() != 0` means the
        // vectoring names the CLAIMED bus delivery, which the
        // complete below restores -- a legacy copy would double it.
        if apic_claim.encoding() == 0 && vectoring & (1u64 << 31) != 0 {
            // SAFETY: callee contract -- VMX operation + current VMCS for the vmread; `vcpu` pinned live, relatch writes under the held latch.
            unsafe {
                let interrupted = (vectoring & 0xff) as u8;
                let code = if vectoring & 0x800 != 0 {
                    vmx::vmread_field(0x440a).ok().map(|c| c as u32)
                } else {
                    None
                };
                if (*vcpu).staged_inject.is_none() {
                    (*vcpu).staged_inject = Some(interrupted);
                    (*vcpu).staged_inject_code = code;
                    (*vcpu).staged_inject_age = 0;
                } else if !(*vcpu)
                    .staged_inject_tail
                    .iter()
                    .any(|(v, _)| *v == interrupted)
                {
                    if (*vcpu)
                        .staged_inject_tail
                        .push((interrupted, code))
                        .is_err()
                    {
                        let n =
                            W17_TAIL_DROP.fetch_add(1, Ordering::Relaxed);
                        if n < 8 {
                            crate::serial_println!(
                                "[HYP] w17 tail drop vec={:#x}",
                                interrupted
                            );
                        }
                    }
                }
                let n =
                    W17_VECTORING_RELATCH.fetch_add(1, Ordering::Relaxed);
                if n < 8 {
                    crate::serial_println!(
                        "[HYP] w17 vectoring relatch vec={:#x}",
                        interrupted
                    );
                }
            }
        }
        apic_claim.complete(vectoring & (1 << 31) != 0);
    }
    // W17 (pf-rev F-W16PF-REV-2): an armed event whose entry
    // bounced on invalid guest state (reason bit31 -- the
    // 0x80000021 image) never delivered; the head consume already
    // took the vector, so the slot re-latches it verbatim -- the
    // retry's own consume re-presents it through the same single
    // inject path. A deferred vector is never armed, so this can
    // never collide with the re-park above.
    if entry_failed && intr_info & (1u64 << 31) != 0 && inject_vector.is_some() {
        // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; entry-fail relatch writes staged fields under the held latch.
        unsafe {
            (*vcpu).staged_inject = inject_vector;
            (*vcpu).staged_inject_code = exc
                .and_then(|(v, c)| if Some(v) == inject_vector { c } else { None });
            (*vcpu).staged_inject_age = 0;
        }
        let n = W17_RELATCH.fetch_add(1, Ordering::Relaxed);
        if n < 8 {
            crate::serial_println!(
                "[HYP] w17 relatch vec={:#x}",
                intr_info & 0xff
            );
        }
    }
    // A-36-1 twin: a kick latched mid-flight is consumed at the exit
    // fold, exactly like the SVM arm's `svm_exitcode_to_vmexit`
    // precedence -- but VMX has no host INTR intercept this lane, so the
    // mid-flight kick only lands via the next entry's generic consume.
    // w25-fix-vmexit-dispatch (F-VXD-3): the consume runs BEFORE the
    // guest-RIP advance, not after -- a pending kick then simply
    // re-takes the exit on the next entry (the instruction was never
    // retired, so the re-run produces the same record) instead of
    // dropping the decoded event of an instruction the arm already
    // retired.
    // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; atomic kick consume under the held latch.
    if unsafe { (*vcpu).kick_pending.swap(false, Ordering::AcqRel) } {
        // w25-inj-fixes (F-INJ-4): same designation lifetime as the
        // SVM twin and the entry consumes -- `inject_dest` is
        // commit-consumed, never wake-consumed.
        return Ok(VmExit::Kick);
    }
    // W21 (efer-door): a guest `WRMSR` to EFER gets silicon's
    // legality here at the fold -- the layer that already emulates
    // instruction legality for the masked CR accesses below. A
    // reserved-bit operand or an `LME` change under `CR0.PG` faults
    // `#GP(0)`: the write does not retire (the `RIP := NRIP` fold is
    // skipped, so the delivered fault frame lands on the wrmsr
    // itself) and the exit reports the exception the instruction
    // architecturally raises rather than the MSR the leg would have
    // applied verbatim. `reported_exception` then pairs the zero
    // error code through the proven inject door -- the same channel a
    // trapped guest fault already uses, so the w19 delivery machinery
    // carries it without a new ABI. The sreg door keeps verbatim
    // semantics deliberately: authoring an image is not executing an
    // instruction. The legality gate fails closed: a vmread error
    // cannot prove the write legal, so it refuses rather than passes.
    let w21_efer_gp = !entry_failed
        && ctx.basic_reason == crate::vm::VM_VMX_EXIT_REASON_WRMSR
        && frame.rcx as u32 == vmx::IA32_EFER
        && vmx::efer_wrmsr_illegal((frame.rdx << 32) | (frame.rax & 0xffff_ffff)).unwrap_or(true);
    if w21_efer_gp {
        let n = W21_EFER_GP.fetch_add(1, Ordering::Relaxed);
        if n < 8 {
            crate::serial_println!(
                "[HYP] w21 efer wrmsr #GP val={:#x} rip={:#x}",
                (frame.rdx << 32) | (frame.rax & 0xffff_ffff),
                ctx.guest_rip
            );
        }
    }
    // W4: fold the exit's GPR stash and the VMCS-resident trio back
    // into the regs-door image — a `Parked` door read observes the
    // parked state and the next entry restores it verbatim.
    // w25-fix-vmexit-dispatch (F-VXD-6): the sync runs BEFORE the
    // retire now -- every fallible emulation below lands before the
    // instruction commits, so a propagated failure re-faults cleanly
    // instead of reporting a run error after retirement.
    // corr-w25-vmx-rip-order (F-VR-1): `rip` is the only trio field
    // the retire writes -- it re-folds below from the post-advance
    // VMCS truth, so the parked image still IS the next instruction.
    vmx::sync_regs_from_vmcs(regs, &frame)
        .map_err(|e| vmx_err_to_vmm(e, "vmcs regs sync failed"))?;

    // W4 (bzimage-consumer): CR0.PG is masked (see the `cr0_mask`
    // site), so a guest `mov cr0` reaches this arm as a CR-access
    // exit — qual[3:0] = CR index, [5:4] = access type (0 = mov to
    // CR), [11:8] = source GPR. w25-fix-vmexit-dispatch (F-VXD-6):
    // the write is emulated BEFORE the retire now -- a failure
    // propagates with RIP still on the `mov cr0`, so the reported
    // state and the guest-visible state cannot diverge. The advance
    // below then commits the (un)paged image atomically.
    if ctx.basic_reason == crate::vm::VM_VMX_EXIT_REASON_CR_ACCESS
        && (ctx.qualification & 0xf) == 0
        && (ctx.qualification >> 4) & 0x3 == 0
    {
        let value = cr_access_source_gpr(&frame, regs, (ctx.qualification >> 8) & 0xf);
        vmx::emulate_cr0_write(value)
            .map_err(|e| vmx_err_to_vmm(e, "cr0 write emulate failed"))?;
        if value & 0x8000_0000 != 0 {
            // W4: under nested KVM the composed L2 runs PAE — the L0
            // does not carry ia32e — so the entry's PDPTRs must be
            // valid (the guest's own 4-level-format PDPT entries trip
            // the PDPE reserved-bit check and every fetch not-present
            // faults). The guest's PD is already a PAE directory of
            // identity 2 MiB leaves: point PDPTR0 at it, and repair
            // the in-memory PDPT[0] for the L0's mem-at-CR3 load.
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let cr3 = unsafe { vmx::vmread_field(vmx::VMCS_GUEST_CR3) }
                .map_err(|e| vmx_err_to_vmm(e, "guest cr3 read failed"))?;
            let read_gq = |gpa: u64| -> Result<u64, VmmError> {
                // SAFETY: callee contract -- EPT table frames are PMM-owned.
                let h = unsafe { ept.translate_gpa(gpa) }
                    .map_err(|_| VmmError::ProbeFailed("pdpt repair gpa translate failed"))?;
                let v = crate::acpi::phys_to_virt(h)
                    .map_err(|_| VmmError::ProbeFailed("pdpt repair phys_to_virt failed"))?;
                // SAFETY: `u64)` names the window/frame mapped or bounded above.
                Ok(unsafe { (v as *const u64).read_volatile() })
            };
            // The guest's PML4E[0] points at its PDP page; PDPE[0]
            // points at a PD — derive the PAE PD base from the
            // guest's own tables rather than assuming an address.
            let pdp_base = read_gq(cr3 & !0xfff)? & 0x000f_ffff_ffff_f000;
            let pd_base = read_gq(pdp_base)? & 0x000f_ffff_ffff_f000;
            let pdpte = if pd_base != 0 { pd_base | 0x1 } else { 0 };
            // corr F-W4BZ-REV-5: the in-memory PDPT[0] repair is
            // PAE-only — its slot-0 write is correct only while the
            // composed L2 runs PAE (the L0 does not carry ia32e).
            // On an ia32e-carrying carrier the CR3 page is a PML4 and
            // the same write is a PML4[0] clobber — gate the repair on
            // the authored guest EFER's LMA bit.
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let guest_efer = unsafe { vmx::vmread_field(vmx::VMCS_GUEST_EFER) }
                .map_err(|e| vmx_err_to_vmm(e, "guest efer read failed"))?;
            if guest_efer & vmx::EFER_LMA == 0 {
                // SAFETY: callee contract -- EPT table frames are PMM-owned.
                let pdpt_h = unsafe { ept.translate_gpa(cr3 & !0x1f) }
                    .map_err(|_| VmmError::ProbeFailed("pdpt page translate failed"))?;
                // PAE-only write — the EFER.LMA gate above is the
                // precondition that keeps this from being a PML4[0]
                // clobber on an ia32e carrier.
                let v = crate::acpi::phys_to_virt(pdpt_h)
                    .map_err(|_| VmmError::ProbeFailed("pdpt page phys_to_virt failed"))?;
                // SAFETY: `pdpte` names the window/frame mapped or bounded above.
                unsafe {
                    (v as *mut u64).write_volatile(pdpte);
                }
            }
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            unsafe {
                vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR0, pdpte)
                    .and_then(|_| vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR1, 0))
                    .and_then(|_| vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR2, 0))
                    .and_then(|_| vmx::vmwrite_field(vmx::VMCS_GUEST_PDPTR3, 0))
            }
            .map_err(|e| vmx_err_to_vmm(e, "pdptr vmwrite failed"))?;
            // W7 (linux-guest-init): the authored VMCS12 image at the
            // transition resume — the evidence line the L0-compose
            // bound needs (the stock-KVM control on this carrier runs
            // an ia32e L2, so whether the L1's entry image carries the
            // bit is the open question).
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let efer2 = unsafe { vmx::vmread_field(vmx::VMCS_GUEST_EFER) }.unwrap_or(0);
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let ctls = unsafe { vmx::vmread_field(vmx::VMCS_CTRL_VM_ENTRY_CONTROLS) }.unwrap_or(0);
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let cr0 = unsafe { vmx::vmread_field(vmx::VMCS_GUEST_CR0) }.unwrap_or(0);
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let cr4 = unsafe { vmx::vmread_field(vmx::VMCS_GUEST_CR4) }.unwrap_or(0);
            // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
            let cs_ar = unsafe { vmx::vmread_field(vmx::VMCS_GUEST_CS_AR) }.unwrap_or(0);
            crate::serial_println!(
                "[HYP] w7 entry image: efer={:#x} entry_ctls={:#x} cr0={:#x} cr4={:#x} cs.ar={:#x}",
                efer2, ctls, cr0, cr4, cs_ar
            );
        }
    }

    // W7 (linux-guest-init): the CR4 twin — cr4_mask covers VMXE|SMXE
    // (the forced set KVM's nested guest-state check binds into the
    // field), so a guest `mov cr4` touching them reaches this arm
    // instead of #GP-ing in L2.
    if ctx.basic_reason == crate::vm::VM_VMX_EXIT_REASON_CR_ACCESS
        && (ctx.qualification & 0xf) == 4
        && (ctx.qualification >> 4) & 0x3 == 0
    {
        let value = cr_access_source_gpr(&frame, regs, (ctx.qualification >> 8) & 0xf);
        vmx::emulate_cr4_write(value)
            .map_err(|e| vmx_err_to_vmm(e, "cr4 write emulate failed"))?;
    }

    vmx::sync_sregs_from_vmcs(&mut vmcs.sregs)
        .map_err(|e| vmx_err_to_vmm(e, "vmcs sregs sync failed"))?;

    // W7: mov-from-CR reads always exit — serve the read shadow so the
    // guest sees its authored value, not the fixed0-forced effective.
    if ctx.basic_reason == crate::vm::VM_VMX_EXIT_REASON_CR_ACCESS
        && (ctx.qualification >> 4) & 0x3 == 1
        && ((ctx.qualification & 0xf) == 0 || (ctx.qualification & 0xf) == 4)
    {
        // SAFETY: callee contract -- executing in VMX operation with a current VMCS.
        let shadow = unsafe {
            vmx::vmread_field(if (ctx.qualification & 0xf) == 0 {
                vmx::VMCS_CTRL_CR0_READ_SHADOW
            } else {
                vmx::VMCS_CTRL_CR4_READ_SHADOW
            })
        }
        .map_err(|e| vmx_err_to_vmm(e, "cr read shadow failed"))?;
        cr_access_set_gpr(regs, (ctx.qualification >> 8) & 0xf, shadow);
    }

    // w25-fix-vmexit-dispatch (F-VXD-6): the retire is the LAST
    // fallible emulation of the fold -- every emulation above
    // committed or refused before this point, so a failure here
    // leaves the guest re-faulting at the same RIP with no partial
    // commit to misread. The advance's own `Err` propagates rather
    // than being swallowed. (The rip re-fold immediately below is the
    // commit's own read-back, kept adjacent to the retire.)
    if !entry_failed && !w21_efer_gp && exit_advances_rip(ctx.basic_reason) {
        vmx::advance_guest_rip()
            .map_err(|e| vmx_err_to_vmm(e, "guest rip advance failed"))?;
    }
    // corr-w25-vmx-rip-order (F-VR-1): re-fold `regs.rip` from the
    // post-retire VMCS truth -- the trio sync above latched the fault
    // RIP before the retire (F-VXD-6 ordering kept), so the next
    // entry's unconditional `apply_regs_to_vmcs` would rewind
    // `VMCS_GUEST_RIP` onto the instruction that just exited and every
    // arm-advanced instruction would re-execute forever. `rsp` and
    // `rflags` need no re-fold -- the retire writes `VMCS_GUEST_RIP`
    // only; a non-advancing exit simply re-reads the field the sync
    // parked. This runs before the HLT/Pause early return, an
    // arm-advanced exit that would otherwise skip the re-fold.
    regs.rip = vmx::read_guest_rip()
        .map_err(|e| vmx_err_to_vmm(e, "vmcs rip re-fold failed"))?;
    if ctx.basic_reason == crate::vm::VM_VMX_EXIT_REASON_HLT && pause_consumed {
        return Ok(VmExit::Pause);
    }

    // The 41.2 decode contract's named plug point (DQ-41-5): the absent
    // RO fields record `None`, never fabricated; no LAPIC-vector
    // accessor exists under the vmx-only build so `vector` is 0.
    let record = VmxExitRecord {
        reason: ctx.reason,
        basic_reason: ctx.basic_reason,
        qualification: ctx.qualification,
        instruction_len: ctx.instruction_len,
        guest_rip: ctx.guest_rip,
        guest_physical_address: ctx.guest_physical_address,
        interruption_info: Some(ctx.interruption_info),
        interruption_error_code: Some(ctx.interruption_error_code),
        guest_linear_address: None,
        rax: frame.rax,
        rcx: frame.rcx,
        rdx: frame.rdx,
        vector: 0,
    };
    // W16 (pf-delivery): a trapped #PF's qualification IS the
    // faulting linear address -- the value hardware wrote to guest
    // CR2 at fault time. Shadow it on the vCPU so the next entry can
    // restore CR2 (host-owned between exits) before the guest's #PF
    // handler reads it.
    // W21: the refused EFER write reports the fault it
    // architecturally raises -- `#GP(0)`. Returning
    // `VmExit::Exception` arms `reported_exception` so the leg's
    // reflect injects the vector WITH its error code (the synthesized
    // fault the inject door otherwise cannot express).
    let exit = if w21_efer_gp {
        VmExit::Exception {
            vector: 0x0d,
            error_code: Some(0),
        }
    } else {
        crate::vm::vmx_exit_reason_to_vmexit(&record)
    };
    if let VmExit::Exception { vector: 14, .. } = exit {
        // SAFETY: `vcpu` names the pinned live object per `vcpu_run`'s contract; `reported_pf_qual` write under the held latch.
        unsafe { (*vcpu).reported_pf_qual = Some(record.qualification) };
    }
    Ok(exit)
}

/// W19 (vm-reset-op): `SYS_VM_RESET` backend half -- clear this
/// vCPU's armed VM-entry surface: `VM_ENTRY_INTR_INFO` (0x4016), the
/// paired exception error code (0x4018), and the CPU_BASED
/// interrupt-window arm (0x4002 bit 2). Runs under `VMX_RUN_GATE`
/// (the caller already holds the vCPU latch, so the lock order is
/// the run arm's `vcpu.latch -> VMX_RUN_GATE` verbatim) and returns
/// the number of armed surfaces discarded (0..=2 -- the paired code
/// rides the intr-info cell, not a separate arm). Non-fatal on any
/// VMX failure: the entry arm rewrites all three fields
/// unconditionally at the next entry, so a residue is provably dead;
/// the census names the refusal rather than pretending the surface
/// is clean.
pub(crate) fn reset_entry_surface(vmcs: &vmx::Vmcs) -> Result<u64, VmmError> {
    let _run_gate = VMX_RUN_GATE.lock();
    vmx::init_bsp_vmxon().map_err(|e| vmx_err_to_vmm(e, "reset vmxon ensure failed"))?;
    vmx::ensure_vmx_stack().map_err(|e| vmx_err_to_vmm(e, "reset stack ensure failed"))?;
    vmx::ensure_current_vmcs(vmcs).map_err(|e| vmx_err_to_vmm(e, "reset vmcs load failed"))?;
    let mut armed = 0u64;
    // SAFETY: callee contract -- executing in VMX operation with a
    // current VMCS.
    unsafe {
        if vmx::vmread_field(0x4016)
            .map(|v| v & (1 << 31) != 0)
            .unwrap_or(false)
        {
            armed += 1;
        }
        vmx::vmwrite_field(0x4016, 0)
            .map_err(|e| vmx_err_to_vmm(e, "reset entry intr info clear failed"))?;
        vmx::vmwrite_field(0x4018, 0)
            .map_err(|e| vmx_err_to_vmm(e, "reset entry exc code clear failed"))?;
        if let Ok(proc) = vmx::vmread_field(0x4002) {
            if proc & 0b100 != 0 {
                armed += 1;
                vmx::vmwrite_field(0x4002, proc & !0b100u64)
                    .map_err(|e| vmx_err_to_vmm(e, "reset window arm clear failed"))?;
            }
        }
    }
    Ok(armed)
}

/// W9 (native-halt-console): whether a basic exit reason names an
/// instruction the guest actually executed — the only class whose
/// `RIP := NRIP` advance is valid (SDM Vol.3C §33.2.1 basic-exit
/// reasons). Event-driven reasons — external interrupt, NMI/exception
/// delivery, interrupt/NMI windows, task switch, APIC-access, the
/// vmentry-failure triple, TPR-threshold, EOI, preemption timer,
/// PML-full, bus lock — retire no guest instruction and carry no
/// reliable exit-instruction-length, so advancing past them skips
/// real code (the lane's `ext-int` +3-per-cycle RIP march).
/// EPT-violation/misconfig are likewise excluded: the faulting
/// instruction must re-run after the VMM services the GPA, not be
/// skipped. An instruction reason missing from the table leaves the
/// guest re-executing at the same RIP — a bounded, honest loop a
/// caller can see, instead of silently discarded instructions.
/// w25-fix-vmexit-dispatch (F-VXD-1): the table now names ONLY the
/// exit classes the fold or the leg actually emulates -- CPUID/HLT,
/// scalar I/O, RDMSR/WRMSR (incl. the W21 EFER-reflect), and the
/// masked CR accesses. The never-emulated unconditional instruction
/// exits (VMCALL/GETSEC/INVD, the VMX instruction window, INVEPT,
/// INVVPID, VMFUNC, and every other instruction-caused reason that
/// cannot form a real record) no longer retire: they re-fault at the
/// same RIP in a bounded, leg-visible loop instead of reporting
/// `Unknown{raw}` on a silently retired instruction.
fn exit_advances_rip(basic_reason: u64) -> bool {
    use crate::vm as v;
    matches!(
        basic_reason,
        v::VM_VMX_EXIT_REASON_CPUID
            | v::VM_VMX_EXIT_REASON_HLT
            | v::VM_VMX_EXIT_REASON_IO_INSTRUCTION
            | v::VM_VMX_EXIT_REASON_RDMSR
            | v::VM_VMX_EXIT_REASON_WRMSR
            | v::VM_VMX_EXIT_REASON_CR_ACCESS
    )
}
