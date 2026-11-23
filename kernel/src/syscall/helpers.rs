use super::abi::*;
use crate::cap::capability::{CapRights, CapType, Capability};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::scheduler;
use veridian_shared::syscall_abi::{
    FaultSnapshotAbi, PMM_STAT_MAGIC, PMM_STAT_VERSION, PmmStatAbi, THREAD_SNAPSHOT_MAGIC,
    THREAD_SNAPSHOT_MAX_ENTRIES, THREAD_SNAPSHOT_VERSION, ThreadSnapshotAbi,
    ThreadSnapshotEntryAbi,
};

pub(super) fn thread_tid(thread_idx: usize) -> Option<u64> {
    scheduler::with_tcb_mut(thread_idx, |tcb| tcb.tid)
}

pub(super) fn current_cspace_root() -> Result<Capability, &'static str> {
    let idx = scheduler::current_thread_idx().ok_or("no current thread")?;
    let root = scheduler::with_tcb_mut(idx, |tcb| tcb.cspace_root.clone())
        .and_then(|v| v)
        .ok_or("thread has no CSpace root")?;
    if root.cap_type != CapType::CNode {
        return Err("thread CSpace root is not a CNode capability");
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
    crate::cap::space::lookup_cap(root.object_ref, cptr).ok_or("invalid capability pointer")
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

pub(super) fn register_created_vspace(root: PhysAddr, owner_cspace_root: u64) {
    let mut registry = crate::mm::vmm::CREATED_VSPACES.lock();
    if let Some(entry) = registry
        .iter_mut()
        .flatten()
        .find(|entry| entry.root == root)
    {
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
}

pub(super) fn caller_can_use_vspace(
    root: PhysAddr,
    caller_cspace_root: u64,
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
    caller_cspace_root: u64,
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

pub(super) fn thread_cspace_root_id(thread_idx: usize) -> Result<u64, &'static str> {
    scheduler::with_tcb_mut(thread_idx, |tcb| {
        tcb.cspace_root.as_ref().map(|cap| cap.object_ref)
    })
    .and_then(|root| root)
    .ok_or("target thread has no CSpace root")
}

pub(super) fn ensure_tcb_target_isolation(
    caller_root: u64,
    target_root: u64,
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
    if vspace_root != PhysAddr::ZERO && stack_va != 0 {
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

    crate::mm::pmm::PMM.lock().free(stack_phys, 0);
}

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

pub(super) fn write_thread_snapshot_output(
    user_ptr: u64,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    let mut output = ThreadSnapshotAbi {
        magic: THREAD_SNAPSHOT_MAGIC,
        version: THREAD_SNAPSHOT_VERSION,
        entry_size: core::mem::size_of::<ThreadSnapshotEntryAbi>() as u16,
        capacity: THREAD_SNAPSHOT_MAX_ENTRIES as u16,
        ..ThreadSnapshotAbi::default()
    };
    let mut total = 0u16;
    for index in 0..scheduler::MAX_THREADS {
        let thread = scheduler::THREADS[index].lock();
        let Some(entry) = thread.as_ref() else {
            continue;
        };
        let tcb = &entry.tcb;
        if tcb.tid == crate::sched::tcb::Tcb::PLACEHOLDER_TID
            || tcb.dying
            || tcb.state == crate::sched::lifetime::ThreadState::Inactive
        {
            continue;
        }
        total = total.saturating_add(1);
        if output.count as usize >= THREAD_SNAPSHOT_MAX_ENTRIES {
            continue;
        }
        let name_len = tcb.name_len.min(tcb.name.len());
        output.entries[output.count as usize] = ThreadSnapshotEntryAbi::new(
            tcb.tid,
            tcb.priority,
            tcb.state as u8,
            &tcb.name[..name_len],
        );
        output.count += 1;
    }
    output.total = total;

    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const ThreadSnapshotAbi).cast::<u8>(),
            core::mem::size_of::<ThreadSnapshotAbi>(),
        )
    };
    crate::mm::usercopy::copy_to_user(user_ptr, bytes)
}

pub(super) fn write_pmm_stat_output(
    user_ptr: u64,
) -> Result<(), crate::mm::usercopy::UserCopyError> {
    // Read both counters under one short lock, then release PMM before the
    // validated user copy so page-table work never runs under the allocator lock.
    let (total_frames, free_frames) = {
        let pmm = crate::mm::pmm::PMM.lock();
        (pmm.total_frames() as u64, pmm.free_frames() as u64)
    };
    let output = PmmStatAbi {
        magic: PMM_STAT_MAGIC,
        version: PMM_STAT_VERSION,
        entry_size: core::mem::size_of::<PmmStatAbi>() as u16,
        reserved: 0,
        total_frames,
        free_frames,
    };

    let bytes = unsafe {
        core::slice::from_raw_parts(
            (&output as *const PmmStatAbi).cast::<u8>(),
            core::mem::size_of::<PmmStatAbi>(),
        )
    };
    crate::mm::usercopy::copy_to_user(user_ptr, bytes)
}

/// Resolve cap CPtrs from sender, clone capabilities into message.
pub(super) fn resolve_send_caps(
    root_cnode_id: u64,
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
        .resolve_ipc_send_caps(root_cnode_id, &cptr_buf[..num_caps])
}

/// Deposit transferred caps into receiver's CSpace, returning the slot CPtrs.
pub(super) fn try_deposit_received_caps(
    _sender_idx: usize,
    receiver_idx: usize,
    message: &MessageRegisters,
) -> Result<([u64; 3], usize), &'static str> {
    let extra_caps = message.info.extra_caps;
    if extra_caps == 0 {
        return Ok(([0; 3], 0));
    }

    // Get receiver's CSpace root
    let receiver_root_id = match scheduler::with_tcb_mut(receiver_idx, |tcb| {
        tcb.cspace_root.as_ref().map(|cap| cap.object_ref)
    })
    .and_then(|v| v)
    {
        Some(id) => id,
        None => return Err("receiver has no CSpace root"),
    };

    let mut space = crate::cap::space::CAP_SPACE.lock();
    space.deposit_ipc_caps_transactional(receiver_root_id, &message.cap_transfer, extra_caps)
}
