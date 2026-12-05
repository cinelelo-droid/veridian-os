use super::abi::*;
use crate::cap::capability::{CapRights, CapType, Capability};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{PhysAddr, VirtAddr, DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::scheduler;
use veridian_shared::syscall_abi::FaultSnapshotAbi;

pub(super) fn current_cspace_root() -> Result<Capability, &'static str> {
    let idx = scheduler::current_thread_idx().ok_or("no current thread")?;
    let root = scheduler::with_tcb_mut(idx, |tcb| tcb.cspace_root.clone())
        .and_then(|v| v)
        .ok_or("thread has no CSpace root")?;
    if root.cap_type != CapType::CNode {
        return Err("thread CSpace root is not a CNode capability");
    }
    // REV-01: the stored root must still name the exact live CNode on a
    // live edge — a recycled or revoked root can never be walked.
    if !crate::cap::space::cap_still_live(&root) {
        return Err("thread CSpace root is dead or recycled");
    }
    Ok(root)
}

pub(super) fn current_vspace_root() -> Result<PhysAddr, &'static str> {
    let idx = scheduler::current_thread_idx().ok_or("no current thread")?;
    let vspace =
        scheduler::with_tcb_mut(idx, |tcb| tcb.vspace_root).ok_or("thread TCB not found")?;
    if vspace == PhysAddr::ZERO {
        return Err("thread has no VSpace root");
    }
    Ok(vspace)
}

pub(super) fn lookup_cptr(cptr: u64) -> Result<Capability, &'static str> {
    let root = current_cspace_root()?;
    crate::cap::space::lookup_cap(&root, cptr).ok_or("invalid capability pointer")
}

pub(super) fn lookup_typed_cptr(
    cptr: u64,
    expected_type: CapType,
    required_right: CapRights,
) -> Result<Capability, &'static str> {
    let cap = lookup_cptr(cptr)?;
    if cap.cap_type != expected_type {
        return Err("capability has unexpected type");
    }
    if !cap.has_right(required_right) {
        return Err("capability rights check failed");
    }
    Ok(cap)
}

pub(super) fn parse_cap_type(raw: u64) -> Option<CapType> {
    // a-fp-corr (F-FP-1-3): decode the width — a bare `as u8`
    // truncation let a ≥2⁸ raw alias a legal cap type before the
    // range check ran (the sys-corr try_from convention).
    let raw = u8::try_from(raw).ok()?;
    match raw {
        0 => Some(CapType::Null),
        1 => Some(CapType::Untyped),
        2 => Some(CapType::Tcb),
        3 => Some(CapType::CNode),
        4 => Some(CapType::Endpoint),
        5 => Some(CapType::Notification),
        6 => Some(CapType::VSpace),
        7 => Some(CapType::Frame),
        8 => Some(CapType::IoPort),
        9 => Some(CapType::Interrupt),
        10 => Some(CapType::Policy),
        11 => Some(CapType::IoMem),
        12 => Some(CapType::SharedFrame),
        13 => Some(CapType::VirtioDevice),
        14 => Some(CapType::Vm),
        15 => Some(CapType::Vcpu),
        16 => Some(CapType::GuestMemory),
        _ => None,
    }
}

pub(super) fn validate_user_page_vaddr(raw_vaddr: u64) -> Result<VirtAddr, &'static str> {
    if raw_vaddr == 0 {
        return Err("virtual address must be non-zero");
    }
    if raw_vaddr & (PAGE_SIZE - 1) != 0 {
        return Err("virtual address must be page-aligned");
    }
    if raw_vaddr > USER_CANONICAL_TOP || raw_vaddr >= DIRECT_MAP_OFFSET {
        return Err("virtual address is outside canonical user range");
    }
    Ok(VirtAddr::new(raw_vaddr))
}

pub(super) fn decode_frame_page_flags(
    cap: &Capability,
    map_flags: u64,
) -> Result<PageFlags, &'static str> {
    if (map_flags & !FRAME_MAP_KNOWN_BITS) != 0 {
        return Err("invalid frame map flags");
    }
    if !cap.has_right(CapRights::READ) {
        return Err("frame capability missing READ right");
    }

    let wants_write = (map_flags & FRAME_MAP_WRITE) != 0;
    let wants_exec = (map_flags & FRAME_MAP_EXEC) != 0;
    if wants_write && wants_exec {
        return Err("W^X policy forbids WRITE+EXEC mappings");
    }

    if wants_write && !cap.has_right(CapRights::WRITE) {
        return Err("frame capability missing WRITE right");
    }
    if wants_exec && !cap.has_right(CapRights::EXECUTE) {
        return Err("frame capability missing EXECUTE right");
    }

    let mut flags = PageFlags::PRESENT | PageFlags::USER;
    if wants_write {
        flags = flags | PageFlags::WRITABLE;
    }
    if !wants_exec {
        flags = flags | PageFlags::NO_EXECUTE;
    }
    Ok(flags)
}

pub(super) fn decode_priority(raw: u64) -> Result<u8, &'static str> {
    u8::try_from(raw).map_err(|_| "priority must be in range [0..255]")
}

pub(super) fn validate_user_thread_entry(raw_entry: u64) -> Result<u64, &'static str> {
    if raw_entry == 0 {
        return Err("entry point must be non-zero");
    }
    if raw_entry > USER_CANONICAL_TOP || raw_entry >= DIRECT_MAP_OFFSET {
        return Err("entry point is outside canonical user range");
    }
    Ok(VirtAddr::new(raw_entry).as_u64())
}

pub(super) fn validate_user_stack_top(raw_rsp: u64) -> Result<u64, &'static str> {
    // 0 is a sentinel meaning "kernel auto-provisions the user stack".
    if raw_rsp == 0 {
        return Ok(0);
    }
    if raw_rsp > USER_CANONICAL_TOP || raw_rsp >= DIRECT_MAP_OFFSET {
        return Err("user stack top is outside canonical user range");
    }
    if (raw_rsp & 0xF) != 0 {
        return Err("user stack top must be 16-byte aligned");
    }
    Ok(VirtAddr::new(raw_rsp).as_u64())
}

pub(super) fn validate_user_rflags(raw_rflags: u64) -> Result<u64, &'static str> {
    // Bit 1 is architecturally reserved as 1 in user-mode RFLAGS and is
    // force-set by USER_RFLAGS_REQUIRED_BITS below, so tolerate it in input.
    let allowed_input = USER_RFLAGS_ALLOWED_BITS | USER_RFLAGS_REQUIRED_BITS;
    if (raw_rflags & !allowed_input) != 0 {
        return Err("user RFLAGS contains unsupported bits");
    }
    Ok((raw_rflags & USER_RFLAGS_ALLOWED_BITS) | USER_RFLAGS_REQUIRED_BITS)
}

pub(super) fn parse_vspace_root(raw: u64) -> Result<PhysAddr, &'static str> {
    if raw == 0 {
        return Err("VSpace root must be non-zero");
    }
    let phys = PhysAddr::new(raw);
    if !phys.is_aligned() {
        return Err("VSpace root must be page-aligned");
    }
    Ok(phys)
}

<<<<<<< HEAD
pub(super) fn register_created_vspace(
    root: PhysAddr,
    owner_cspace_root: crate::cap::capability::ObjectHandle,
    generation: u64,
) -> Option<u64> {
    // F-MEM-1-1: the registry write lives in `vmm::register_vspace_record`
    // so kernel-spawned VSpaces (component spawn) register identically to
    // caller-created ones. F-MEM-REV-1-4: forwards the birth generation —
    // a tombstone proving this incarnation died refuses the register
    // (`None`), the tombstone is never un-cleared.
    crate::mm::vmm::register_vspace_record(root, owner_cspace_root, generation)
=======
pub(super) fn register_created_vspace(root: PhysAddr, owner_cspace_root: u64) {
    let mut registry = crate::mm::vmm::CREATED_VSPACES.lock();
    if let Some(entry) = registry.iter_mut().flatten().find(|entry| entry.root == root) {
        if entry.owner_cspace_root == 0 {
            entry.owner_cspace_root = owner_cspace_root;
        }
        return;
    }
    for slot in registry.iter_mut() {
        if slot.is_none() {
            *slot = Some(crate::mm::vmm::VSpaceRecord {
                root,
                owner_cspace_root,
                affinity: crate::mm::tlb::CpuMask::new(0),
                destroying: false,
                thread_admissions: 0,
            });
            return;
        }
    }
    crate::serial_println!("[SYSCALL] CREATED_VSPACES registry full, cannot register new VSpace!");
>>>>>>> origin/solo-integration
}

pub(super) fn caller_can_use_vspace(
    root: PhysAddr,
    caller_cspace_root: crate::cap::capability::ObjectHandle,
) -> Result<bool, &'static str> {
    let caller_vspace = current_vspace_root()?;
    if root == caller_vspace {
        return Ok(true);
    }

    let registry = crate::mm::vmm::CREATED_VSPACES.lock();
    Ok(registry
        .iter()
        .flatten()
        .any(|entry| entry.root == root && entry.owner_cspace_root == caller_cspace_root))
}

pub(super) fn decode_vspace_root_for_caller(
    raw: u64,
    caller_cspace_root: crate::cap::capability::ObjectHandle,
) -> Result<PhysAddr, &'static str> {
    let root = parse_vspace_root(raw)?;
    if caller_can_use_vspace(root, caller_cspace_root)? {
        return Ok(root);
    }
    if crate::cap::space::CAP_SPACE
        .lock()
        .caller_has_tcb_write_cap_for_vspace(caller_cspace_root, root)
    {
        return Ok(root);
    }
    Err(
        "VSpace root is not owned by caller, and caller does not hold a WRITE-enabled TCB capability for it",
    )
}

/// REV-01: the target's stored CSpace root as an exact `ObjectHandle` —
/// generation-exact comparison, so a recycled root id can never alias.
///
/// a-tcb-corr (F-TCB-1-4): the read is incarnation-exact too — when
/// `expected_generation` is given (every bound door), the root is read
/// only while the probed incarnation still occupies the slot.
pub(super) fn thread_cspace_root_handle(
    thread_idx: usize,
    expected_generation: Option<u64>,
) -> Result<crate::cap::capability::ObjectHandle, &'static str> {
    match scheduler::with_tcb_mut(thread_idx, |tcb| {
        if expected_generation.is_some_and(|expected| tcb.generation != expected) {
            return Err("thread incarnation changed since the capability probe");
        }
        tcb.cspace_root
            .as_ref()
            .map(|cap| cap.object_handle())
            .ok_or("target thread has no CSpace root")
    }) {
        Some(result) => result,
        None => Err("target thread has no CSpace root"),
    }
}

/// Root identity is a full-handle compare: `(id, generation)` — a
/// recycled CNode slot never aliases the caller's root.
pub(super) fn ensure_tcb_target_isolation(
    caller_root: crate::cap::capability::ObjectHandle,
    target_root: crate::cap::capability::ObjectHandle,
    tcb_cap: &Capability,
) -> Result<(), &'static str> {
    if caller_root == target_root || tcb_cap.has_right(CapRights::REVOKE) {
        Ok(())
    } else {
        Err(
            "target thread outside caller CSpace root (REVOKE right required for cross-root control)",
        )
    }
}

pub(super) fn release_provisioned_user_stack(
    vspace_root: PhysAddr,
    vspace_generation: u64,
    stack_phys: PhysAddr,
    stack_va: u64,
) {
    // F-MEM-REV-1-2 + F-MEM-REV-1-1: consult→walk under ONE CAP_SPACE
    // hold — the same serializing hold `destroy_vspace` takes — so a
    // destroy cannot tombstone+reclaim the tables between the liveness
    // check and the unmap+free. Generation-exact: the consult names the
    // incarnation the stored stack binding was taken against, so a
    // re-issued phys can never pass it for a stale record.
    if vspace_root != PhysAddr::ZERO && stack_va != 0 {
        let _cap_space = crate::cap::space::CAP_SPACE.lock();
        match crate::mm::vmm::vspace_registration_state_at(
            vspace_root,
            vspace_generation,
        ) {
            crate::mm::vmm::VSpaceRegistration::Destroyed => {
                crate::serial_println!(
                    "[SYSCALL] release_provisioned_user_stack: vspace {:x} destroyed — leaf reclaimed with the tables; skipping unmap+free",
                    vspace_root.as_u64()
                );
                return;
            }
            crate::mm::vmm::VSpaceRegistration::NeverRegistered => {
                crate::serial_println!(
                    "[SYSCALL] release_provisioned_user_stack: vspace {:x} never registered — reclaim DEFERRED (fail-closed)",
                    vspace_root.as_u64()
                );
                return;
            }
            crate::mm::vmm::VSpaceRegistration::Registered => {}
        }
        let mut vmm = PageTableManager::new_for_process(vspace_root);
        match vmm.unmap_page(VirtAddr::new(stack_va)) {
            Ok(_) => {}
            Err(crate::mm::vmm::UnmapError::NotMapped) => {
                crate::serial_println!(
                    "[SYSCALL] release_provisioned_user_stack: stack VA {:#x} was not mapped",
                    stack_va
                );
            }
            Err(crate::mm::vmm::UnmapError::ShootdownFailed(phys, e)) => {
                // Shootdown unproven: the PTE is gone but stale translations
                // may persist on another CPU — the frame must not be reused.
                // F-VSM-REV-2 (corr-w25-fix-vspace-memory-rev): name the
                // frame + error, re-drive the acknowledged shootdown
                // once -- only a persistent wedge still retains it.
                crate::serial_println!(
                    "[SYSCALL] release_provisioned_user_stack: shootdown failed ({:?}) at {:#x} frame {:#x}; retrying once",
                    e,
                    stack_va,
                    phys.as_u64()
                );
                match PageTableManager::retry_vspace_shootdown(
                    vspace_root,
                    VirtAddr::new(stack_va),
                ) {
                    Ok(()) => {}
                    Err(e) => {
                        crate::serial_println!(
                            "[SYSCALL] release_provisioned_user_stack: stack frame {:#x} RETAINED ({:?}); frame NOT reclaimed",
                            stack_phys.as_u64(),
                            e
                        );
                        return;
                    }
                }
            }
            Err(err) => {
                crate::serial_println!(
                    "[SYSCALL] release_provisioned_user_stack: shootdown failed ({:?}); frame NOT reclaimed",
                    err
                );
                return;
            }
        }

        if let Err(err) = crate::mm::pmm::PMM.lock().free(stack_phys, 0) {
            crate::serial_println!(
                "[SYSCALL] release_provisioned_user_stack: stack frame free refused ({:?})",
                err
            );
        }
        return;
    }

    if let Err(err) = crate::mm::pmm::PMM.lock().free(stack_phys, 0) {
        crate::serial_println!(
            "[SYSCALL] release_provisioned_user_stack: stack frame free refused ({:?})",
            err
        );
    }
}

<<<<<<< HEAD
/// Resolve a bound TCB cap to its thread's (idx, generation) pair.
///
/// a-tcb-corr (F-TCB-1-4): the probe binds the RECORDED incarnation —
/// both halves were written under the bind's own holds, so the pair
/// describes a single thread identity. The occupancy revalidation
/// compares the live slot's generation, not just "an occupant": a
/// recycled index's next thread never resolves for a stale record.
/// Every door carries the pair into its mutator, which re-checks the
/// generation inside the mutation hold.
pub(super) fn bound_tcb_thread_idx(
    tcb_cap: &Capability,
) -> Result<(usize, u64), &'static str> {
    match crate::cap::space::with_tcb_object_mut(tcb_cap, |tcb_obj| {
        tcb_obj.bound_thread()
    }) {
        Some(Some((idx, generation))) => {
            if scheduler::with_tcb_mut(idx, |tcb| tcb.generation == generation)
                .unwrap_or(false)
            {
                Ok((idx, generation))
=======

pub(super) fn bound_tcb_identity(
    tcb_cap: &Capability,
) -> Result<crate::sched::lifetime::TcbIdentity, &'static str> {
    match crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
        tcb_obj.bound_thread()
    }) {
        Some(Some(identity)) => {
            let current = scheduler::with_tcb_mut(identity.index, |tcb| tcb.generation);
            if current == Some(identity.generation) {
                Ok(identity)
>>>>>>> origin/solo-integration
            } else {
                Err("TCB object bound thread no longer exists")
            }
        }
        Some(None) => Err("TCB object is not bound to any thread"),
        None => Err("invalid TCB object"),
    }
}

/// IPC-FASE1: the delivery-output sink for the RECEIVER — a bound IPC
/// buffer takes the `out_*` block via phys (infallible, `user_ptr`
/// ignored); an unbuffered receiver takes the legacy `copy_to_user`.
/// `ipc_buffer_phys` is `tcb.ipc_buffer`'s recorded phys — read from
/// the receiver's TCB under the delivery hold.
pub(crate) fn write_recv_output_buffered_or(
    ipc_buffer_phys: Option<PhysAddr>,
    user_ptr: u64,
    sender_tid: u64,
    message: &MessageRegisters,
    deposited_slots: &[u64; 3],
    deposited_count: usize,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    if let Some(phys) = ipc_buffer_phys {
        crate::ipc::buffer::write_output(
            phys,
            sender_tid,
            message.badge,
            message.info.label,
            message.info.length as u64,
            &message.words,
            deposited_count as u64,
            deposited_slots,
        );
        return Ok(());
    }
    write_recv_output(
        user_ptr,
        sender_tid,
        message,
        deposited_slots,
        deposited_count,
    )
}

/// IPC-FASE4 (ADR-IPC-FASE4, decision B.10): the signal-class output —
/// a bound-notification delivery reports through the same `out_*`
/// block as a message, distinguishable by `out_sender_tid =
/// u64::MAX` (a kernel sentinel no sender can produce): `out_badge`
/// and `out_words[0]` carry the delivered word, `out_label = 0`,
/// `out_length = 1`, `out_extra_caps_count = 0`.
pub(crate) fn write_notification_output_buffered_or(
    ipc_buffer_phys: Option<PhysAddr>,
    user_ptr: u64,
    word: u64,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    let mut words = [0u64; crate::ipc::message::MAX_MSG_WORDS];
    words[0] = word;
    if let Some(phys) = ipc_buffer_phys {
        crate::ipc::buffer::write_output(phys, u64::MAX, word, 0, 1, &words, 0, &[0; 3]);
        return Ok(());
    }
    if user_ptr == 0 {
        return Ok(());
    }
    let output = RecvOutput {
        sender_tid: u64::MAX,
        label: 0,
        length: 1,
        badge: word,
        words,
        extra_caps_count: 0,
        cap_slots: [0; 3],
    };
    // SAFETY: base+len span the region sized or checked directly above.
    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const RecvOutput).cast::<u8>(),
            core::mem::size_of::<RecvOutput>(),
        )
    };
    crate::mm::usercopy::copy_to_user(user_ptr, bytes)
}

/// IPC-FASE1: same sink decision for the vspace-scoped copyout (the
/// caller already fetched the receiver's `ipc_buffer` phys in-hold).
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_recv_output_to_vspace_buffered_or(
    ipc_buffer_phys: Option<PhysAddr>,
    vspace_root: PhysAddr,
    vspace_generation: u64,
    user_ptr: u64,
    sender_tid: u64,
    message: &MessageRegisters,
    deposited_slots: &[u64; 3],
    deposited_count: usize,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    if let Some(phys) = ipc_buffer_phys {
        crate::ipc::buffer::write_output(
            phys,
            sender_tid,
            message.badge,
            message.info.label,
            message.info.length as u64,
            &message.words,
            deposited_count as u64,
            deposited_slots,
        );
        return Ok(());
    }
    write_recv_output_to_vspace(
        vspace_root,
        vspace_generation,
        user_ptr,
        sender_tid,
        message,
        deposited_slots,
        deposited_count,
    )
}

/// IPC-FASE1 — the `SYS_ERR_IPC_COPYOUT` mitigation registers: an
/// unbuffered receiver whose copyout failed still had its caps
/// deposited — the frame carries the cleanup triage: rdi = sender
/// badge, rsi = label, r9 = deposited cap count, r12 = first
/// deposited slot. Only the legacy path reaches this; the buffered
/// phys write is infallible.
pub(crate) fn ipc_copyout_mitigate(
    frame: &mut SyscallFrame,
    message: &MessageRegisters,
    cap_count: usize,
    cap_slots: &[u64; 3],
) {
    frame.rdi = message.badge;
    frame.rdx = message.info.label;
    frame.r9 = cap_count as u64;
    frame.r12 = cap_slots[0];
}

pub(crate) fn write_recv_output(
    user_ptr: u64,
    sender_tid: u64,
    message: &MessageRegisters,
    deposited_slots: &[u64; 3],
    deposited_count: usize,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    if user_ptr == 0 {
        return Ok(());
    }

    let output = RecvOutput {
        sender_tid,
        label: message.info.label,
        length: message.info.length as u64,
        badge: message.badge,
        words: message.words,
        extra_caps_count: deposited_count as u64,
        cap_slots: *deposited_slots,
    };

    // SAFETY: base+len span the region sized or checked directly above.
    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const RecvOutput).cast::<u8>(),
            core::mem::size_of::<RecvOutput>(),
        )
    };
    crate::mm::usercopy::copy_to_user(user_ptr, bytes)
}

pub(crate) fn write_recv_output_to_vspace(
    vspace_root: PhysAddr,
    vspace_generation: u64,
    user_ptr: u64,
    sender_tid: u64,
    message: &MessageRegisters,
    deposited_slots: &[u64; 3],
    deposited_count: usize,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    if user_ptr == 0 {
        return Ok(());
    }

    let output = RecvOutput {
        sender_tid,
        label: message.info.label,
        length: message.info.length as u64,
        badge: message.badge,
        words: message.words,
        extra_caps_count: deposited_count as u64,
        cap_slots: *deposited_slots,
    };

    // SAFETY: base+len span the region sized or checked directly above.
    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const RecvOutput).cast::<u8>(),
            core::mem::size_of::<RecvOutput>(),
        )
    };
    crate::mm::usercopy::copy_to_user_in_vspace(
        vspace_root,
        vspace_generation,
        user_ptr,
        bytes,
    )
}

pub(super) fn write_fault_snapshot_output(
    user_ptr: u64,
    snapshot: crate::sched::tcb::FaultSnapshot,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    if user_ptr == 0 {
        return Err(crate::mm::usercopy::UserCopyError::NotUserRange);
    }

    let output = FaultSnapshotAbi {
        vector: snapshot.vector,
        fault_addr: snapshot.fault_addr,
        error_code: snapshot.error_code,
        rax: snapshot.rax,
        rip: snapshot.rip,
        rsp: snapshot.rsp,
        rflags: snapshot.rflags,
    };

    // SAFETY: base+len span the region sized or checked directly above.
    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const FaultSnapshotAbi).cast::<u8>(),
            core::mem::size_of::<FaultSnapshotAbi>(),
        )
    };
    crate::mm::usercopy::copy_to_user(user_ptr, bytes)
}

/// Resolve cap CPtrs from sender, clone capabilities into message.
/// REV-01: `root` is the retained sender root `Capability` — the walk
/// starts only for the exact live instance inside the CAP_SPACE hold.
pub(super) fn resolve_send_caps(
    root: &Capability,
    num_caps: usize,
    cptrs_user_ptr: u64,
) -> Result<[Option<Capability>; 3], &'static str> {
    use crate::ipc::message::MAX_EXTRA_CAPS;

    if num_caps == 0 {
        return Ok([None, None, None]);
    }
    if num_caps > MAX_EXTRA_CAPS {
        return Err("too many extra caps (max 3)");
    }
    if cptrs_user_ptr == 0 {
        return Err("cap CPtrs pointer is null");
    }

    let mut cptr_buf = [0u64; 3];
    // SAFETY: base+len span the region sized or checked directly above.
    let bytes = unsafe {
        core::slice::from_raw_parts_mut(
            cptr_buf.as_mut_ptr().cast::<u8>(),
            core::mem::size_of::<u64>() * num_caps,
        )
    };
    crate::mm::usercopy::copy_from_user(cptrs_user_ptr, bytes)
        .map_err(|_| "failed to copy cap CPtrs from user")?;

    crate::cap::space::CAP_SPACE
        .lock()
        .resolve_ipc_send_caps(root, &cptr_buf[..num_caps])
}

/// IPC-FASE1: the buffered-sender envelope — cap CPtrs come from
/// `send_cptrs` inside the caller's own bound buffer (R12 ignored),
/// resolved under the same `CAP_SPACE` hold as the user-pointer path.
pub(super) fn resolve_send_caps_buffered(
    root: &Capability,
    num_caps: usize,
    buffer_phys: PhysAddr,
) -> Result<[Option<Capability>; 3], &'static str> {
    use crate::ipc::message::MAX_EXTRA_CAPS;

    if num_caps == 0 {
        return Ok([None, None, None]);
    }
    if num_caps > MAX_EXTRA_CAPS {
        return Err("too many extra caps (max 3)");
    }
    let cptr_buf = crate::ipc::buffer::read_send_cptrs(buffer_phys, num_caps);
    crate::cap::space::CAP_SPACE
        .lock()
        .resolve_ipc_send_caps(root, &cptr_buf[..num_caps])
}

// IPC-FASE3 (ADR-IPC-FASE3): the reply-leg cap narrowing of
// F-CAP-REV-1-1 (`reply_leg_delivered_cap`) is removed — a reply
// delivers the resident cap verbatim exactly like a send (rights are
// the sender's to delegate; the kernel keeps only the global gates:
// Authority ban, GRANT, OwningRoot confinement, cross-root REVOKE).
// A server that wants to hand fewer rights derives a reduced cap
// before sending it.


