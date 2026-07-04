use super::abi::*;
use crate::cap::capability::{CapRights, CapType, Capability};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::scheduler;
use veridian_shared::syscall_abi::FaultSnapshotAbi;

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
    if registry.iter().flatten().any(|entry| entry.root == root) {
        return;
    }
    for slot in registry.iter_mut() {
        if slot.is_none() {
            *slot = Some(crate::mm::vmm::VSpaceRecord {
                root,
                owner_cspace_root,
                affinity: crate::mm::tlb::CpuMask::new(0),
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
        if vmm.unmap_page(VirtAddr::new(stack_va)).is_none() {
            crate::serial_println!(
                "[SYSCALL] release_provisioned_user_stack: stack VA {:#x} was not mapped",
                stack_va
            );
        }
    }

    crate::mm::pmm::PMM.lock().free(stack_phys, 0);
}

pub(super) fn bound_tcb_thread_idx(tcb_cap: &Capability) -> Result<usize, &'static str> {
    match crate::cap::space::with_tcb_object_mut(tcb_cap.object_ref, |tcb_obj| {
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

    let mut caps: [Option<Capability>; 3] = [None, None, None];
    for i in 0..num_caps {
        let cap = crate::cap::space::lookup_cap(root_cnode_id, cptr_buf[i])
            .ok_or("invalid cap CPtr in IPC send")?;
        if cap.cap_type == CapType::Null {
            return Err("null capability in IPC cap transfer");
        }
        if !cap.has_right(CapRights::GRANT) {
            return Err("capability missing GRANT right for IPC transfer");
        }
        caps[i] = Some(cap);
    }
    Ok(caps)
}

/// Deposit transferred caps into receiver's CSpace, returning the slot CPtrs.
pub(super) fn deposit_received_caps(
    sender_idx: usize,
    receiver_idx: usize,
    message: &MessageRegisters,
) -> ([u64; 3], usize) {
    use crate::cap::capability::CDT_NODE_NONE;
    use crate::cap::cdt::CDT;

    let extra_caps = message.info.extra_caps;
    let mut slots = [0u64; 3];
    let mut deposited = 0usize;

    if extra_caps == 0 {
        return (slots, 0);
    }

    // Get receiver's CSpace root
    let receiver_root_id = match scheduler::with_tcb_mut(receiver_idx, |tcb| {
        tcb.cspace_root.as_ref().map(|cap| cap.object_ref)
    })
    .and_then(|v| v)
    {
        Some(id) => id,
        None => {
            crate::serial_println!("[IPC] deposit_received_caps: receiver has no CSpace root");
            return (slots, 0);
        }
    };

    let mut space = crate::cap::space::CAP_SPACE.lock();

    for i in 0..extra_caps {
        let Some(ref src_cap) = message.cap_transfer[i] else {
            continue;
        };

        if src_cap.cap_type == CapType::Frame {
            let Some(owner_root) = space.frame_owner_cspace_root(src_cap.object_ref) else {
                crate::serial_println!(
                    "[IPC] deposit_received_caps: invalid frame object in cap transfer"
                );
                continue;
            };
            // Cross-root Frame transfer is opt-in: sender must transfer a Frame cap
            // that still carries REVOKE right, acting as an explicit share token.
            if owner_root != receiver_root_id && !src_cap.has_right(CapRights::REVOKE) {
                crate::serial_println!(
                    "[IPC] deposit_received_caps: rejecting Frame cap transfer across CSpace roots without REVOKE share right"
                );
                continue;
            }
        } else if src_cap.cap_type == CapType::SharedFrame {
            // Zero-Copy IPC: Unmap from sender, Map to receiver using receiver's window
            let phys_addr = src_cap.object_ref;
            let sender_virt = message.words[i];

            let rx_info = crate::sched::scheduler::with_tcb_mut(receiver_idx, |tcb| {
                (tcb.vspace_root, tcb.ipc_receive_window)
            });

            if let Some((vspace_phys, Some(window_base))) = rx_info {
                let receiver_virt = window_base + (i as u64 * crate::mm::address::PAGE_SIZE);
                let mut rx_ptm = crate::mm::vmm::PageTableManager::new_for_process(vspace_phys);

                // Safety check: verify the target virtual address is unmapped
                if rx_ptm
                    .translate(crate::mm::address::VirtAddr::new(receiver_virt))
                    .is_none()
                {
                    // 1. Unmap from sender
                    let sender_vspace =
                        crate::sched::scheduler::with_tcb_mut(sender_idx, |tcb| tcb.vspace_root);
                    if let Some(tx_vspace_phys) = sender_vspace {
                        let mut tx_ptm =
                            crate::mm::vmm::PageTableManager::new_for_process(tx_vspace_phys);
                        tx_ptm.unmap_page(crate::mm::address::VirtAddr::new(sender_virt));
                        // TLB shootdown is automatically triggered by unmap_page batched flush
                    }

                    // 2. Map to receiver
                    let flags = crate::mm::vmm::PageFlags::PRESENT
                        | crate::mm::vmm::PageFlags::WRITABLE
                        | crate::mm::vmm::PageFlags::USER;
                    rx_ptm.map_page(
                        crate::mm::address::VirtAddr::new(receiver_virt),
                        crate::mm::address::PhysAddr::new(phys_addr),
                        flags,
                    );
                } else {
                    crate::serial_println!(
                        "[IPC] deposit_received_caps: receiver window at {:#x} is already mapped, skipping map",
                        receiver_virt
                    );
                }
            } else {
                crate::serial_println!(
                    "[IPC] deposit_received_caps: receiver has no receive window or vspace, skipping map"
                );
            }
        }

        // Find a free slot in the receiver's root CNode (scan from slot 16 onwards
        // to avoid stomping bootstrap slots)
        let Some(root_cnode) = space.cnode(receiver_root_id) else {
            crate::serial_println!("[IPC] deposit_received_caps: invalid receiver root CNode");
            break;
        };

        let mut free_slot = None;
        for s in 16..root_cnode.num_slots() {
            if root_cnode.is_empty(s) {
                free_slot = Some(s);
                break;
            }
        }

        let Some(slot) = free_slot else {
            crate::serial_println!("[IPC] deposit_received_caps: no free slot in receiver CSpace");
            break;
        };

        // Derive a CDT child for the transferred cap
        let mut new_cap = src_cap.clone();
        if new_cap.cdt_node != CDT_NODE_NONE {
            if let Some(child_node) = CDT.lock().derive(new_cap.cdt_node) {
                new_cap.cdt_node = child_node;
            } else {
                let mut cdt = CDT.lock();
                if let Some(root_node) = cdt.create_root() {
                    new_cap.cdt_node = root_node;
                }
            }
        } else {
            let mut cdt = CDT.lock();
            if let Some(root_node) = cdt.create_root() {
                new_cap.cdt_node = root_node;
            }
        }

        if let Some(root_cnode) = space.cnode_mut(receiver_root_id) {
            root_cnode.insert(slot, new_cap);
            slots[i] = slot as u64;
            deposited += 1;
        }
    }

    (slots, deposited)
}
