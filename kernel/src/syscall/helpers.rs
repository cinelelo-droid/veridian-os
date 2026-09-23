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
    match raw as u8 {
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

pub(super) fn register_created_vspace(
    root: PhysAddr,
    owner_cspace_root: crate::cap::capability::ObjectHandle,
) {
    // F-MEM-1-1: the registry write lives in `vmm::register_vspace_record`
    // so kernel-spawned VSpaces (component spawn) register identically to
    // caller-created ones.
    crate::mm::vmm::register_vspace_record(root, owner_cspace_root);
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
pub(super) fn thread_cspace_root_handle(
    thread_idx: usize,
) -> Result<crate::cap::capability::ObjectHandle, &'static str> {
    scheduler::with_tcb_mut(thread_idx, |tcb| {
        tcb.cspace_root.as_ref().map(|cap| cap.object_handle())
    })
    .and_then(|root| root)
    .ok_or("target thread has no CSpace root")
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
    stack_phys: PhysAddr,
    stack_va: u64,
) {
    // F-MEM-1-1: this is a stored-root door — the same tri-state consult
    // the scheduler's stack-release leg performs. A dead root's tables
    // are already reclaimed (leaf died with them → nothing to unmap, and
    // freeing `stack_phys` would double-free); a lifecycle-unproven root
    // defers rather than walking tables it cannot trust.
    if vspace_root != PhysAddr::ZERO && stack_va != 0 {
        match crate::mm::vmm::vspace_registration_state(vspace_root) {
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
            Err(err) => {
                // Shootdown unproven: the PTE is gone but stale translations
                // may persist on another CPU — the frame must not be reused.
                crate::serial_println!(
                    "[SYSCALL] release_provisioned_user_stack: shootdown failed ({:?}); frame NOT reclaimed",
                    err
                );
                return;
            }
        }
    }

    let _ = crate::mm::pmm::PMM.lock().free(stack_phys, 0);
}

pub(super) fn bound_tcb_thread_idx(tcb_cap: &Capability) -> Result<usize, &'static str> {
    match crate::cap::space::with_tcb_object_mut(tcb_cap, |tcb_obj| {
        tcb_obj.bound_thread_idx()
    }) {
        Some(Some(idx)) => {
            if scheduler::with_tcb_mut(idx, |_| ()).is_some() {
                Ok(idx)
            } else {
                Err("TCB object bound thread no longer exists")
            }
        }
        Some(None) => Err("TCB object is not bound to any thread"),
        None => Err("invalid TCB object"),
    }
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

    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const RecvOutput).cast::<u8>(),
            core::mem::size_of::<RecvOutput>(),
        )
    };
    crate::mm::usercopy::copy_to_user_in_vspace(vspace_root, user_ptr, bytes)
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

/// A-V1-1 (a-v1-corr): caps delivered on a REPLY leg are SEND-only
/// channel authority — every resolved channel cap is minted to
/// `rights ∩ {WRITE}` before the reply message is deposited. A
/// reply-path deposit is a send-back channel: WRITE is reply on an
/// Endpoint and signal on a Notification; READ is never the deposit's
/// purpose.
///   * `Endpoint → ∩ {WRITE}`: READ dropped — SYS_RECV's `Endpoint +
///     READ` gate can never be satisfied on the delivered copy, so a
///     resolver can never sit on the service's receive side (drain or
///     spoof other clients' queued calls); GRANT dropped —
///     `resolve_ipc_send_caps`' GRANT gate refuses any onward IPC
///     transfer of the copy, and `Capability::mint`'s own GRANT
///     precondition refuses an in-domain remint, so the door can never
///     be re-deposited.
///   * `Notification → ∩ {WRITE}` (m-REV-3-1, a-cap-corr): the same
///     send-back rule — SYS_WAIT's `Notification + READ` gate would
///     otherwise let a resolver drain the service's armed signals.
/// Every other cap type reaching this arm deposits verbatim —
/// upstream the reply leg runs `resolve_ipc_send_caps` (non-Null +
/// GRANT) and the deposit's own gates still stand behind this arm:
///   * `Authority` — rights are fixed `R|W`, so it can never satisfy
///     the GRANT precondition upstream (and the deposit bans it
///     outright);
///   * `SharedFrame` — refused by the deposit's type gate;
///   * bound device caps — OwningRoot-confined at the deposit;
///   * `Frame` — cross-root transfer requires `REVOKE` upstream;
///   * the remaining object types (Untyped/Tcb/CNode/VSpace/Policy/
///     Vm/Vcpu/GuestMemory/DmaDomain + unbound IoPort/Interrupt/IoMem/
///     VirtioDevice) — non-channel types have no READ-gated receive
///     door, so a verbatim deposit grants no drain surface the
///     channel narrowing exists to close.
/// WRITE survives — the resolver's designed need (send/call on the
/// service's request door). The mint keeps the source's CDT
/// coordinates so `deposit_ipc_caps_transactional`'s `derive` installs
/// the delivered copy as a proper CDT child. Send-leg deposits are
/// untouched: a door deposited *into* a serving domain must arrive
/// RW|GRANT so the domain can re-serve it — the transfer gate
/// requires GRANT on the resident cap, so a GRANT-less copy could
/// never be forwarded by construction. F-CAP-1-3 (a-cap-corr): a mint
/// refusal drops the cap — the deposit faults on the missing slot
/// rather than delivering the verbatim rights (unreachable while the
/// upstream GRANT gate stands; fail-closed against a future arm that
/// makes it reachable). The wire marshals cptrs only, so the
/// narrowing lives entirely in the kernel's reply path — no reply
/// word or reply semantics changes.
pub(super) fn narrow_reply_caps(caps: &mut [Option<Capability>; 3]) {
    for slot in caps.iter_mut() {
        let Some(cap) = slot else { continue };
        let mask = match cap.cap_type {
            CapType::Endpoint | CapType::Notification => CapRights::WRITE,
            _ => continue,
        };
        match cap.mint(mask, cap.badge) {
            Some(mut narrowed) => {
                narrowed.cdt_node = cap.cdt_node;
                narrowed.cdt_gen = cap.cdt_gen;
                *cap = narrowed;
            }
            // F-CAP-1-3: never deliver the verbatim cap on a mint
            // refusal — the empty slot faults the deposit loudly.
            None => *slot = None,
        }
    }
}


