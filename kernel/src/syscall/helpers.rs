use super::abi::*;
use crate::cap::capability::{CapRights, CapType, Capability, ObjectHandle};
use crate::ipc::message::MessageRegisters;
use crate::mm::address::{PhysAddr, VirtAddr, DIRECT_MAP_OFFSET, PAGE_SIZE};
use crate::mm::vmm::{PageFlags, PageTableManager};
use crate::sched::scheduler;
use veridian_shared::syscall_abi::FaultSnapshotAbi;

pub(super) fn thread_tid(thread_idx: usize) -> Option<u64> {
    scheduler::with_tcb_mut(thread_idx, |tcb| tcb.tid)
}

/// pub(crate) so the host-side sec_capiso suite can compose the
/// dispatch-arm gate sequence — same visibility idiom as
/// `ensure_policy_target_isolation` below.
pub(crate) fn current_cspace_root() -> Result<Capability, &'static str> {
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

/// pub(crate) so the host-side sec_capiso suite can compose the
/// dispatch-arm gate sequence — same visibility idiom as
/// `ensure_policy_target_isolation` below.
pub(crate) fn lookup_typed_cptr(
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
    // Reject values with bits above u8 instead of truncating them — a caller
    // that passes e.g. 0x107 must not silently decode `Frame` (0x07).
    match u8::try_from(raw).ok()? {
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

/// Lane-12: narrow a raw u64 syscall argument to a smaller integer type
/// WITHOUT `as`-truncation — an out-of-range value is rejected, never
/// silently wrapped. A `SYS_VM_INJECT_INTERRUPT` vector of `0x100` must
/// fail closed instead of landing on vector 0; the same rule applies to
/// MSR indices (`u32`), I/O ports (`u16`), and flag bytes (`u8`).
/// Same contract as `decode_priority` / `parse_cap_type` above and as
/// `SYS_DMA_MAP`'s `u8::try_from` on the perms argument.
pub(super) fn narrow_arg<T: TryFrom<u64>>(raw: u64) -> Option<T> {
    T::try_from(raw).ok()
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

/// C2-N1: returns false when the registry is full — the caller must roll
/// the new VSpace back rather than hand out an untracked address space.
/// L13-6: `owner_cspace_root` is the generation-exact handle the
/// VSPACE_CREATE arm resolved — a recycled root id can never inherit
/// the record (or quota slot) of the dead instance.
pub(super) fn register_created_vspace(
    root: PhysAddr,
    owner_cspace_root: ObjectHandle,
) -> bool {
    crate::mm::vmm::register_vspace(root, owner_cspace_root)
}

/// L13-6: `caller_cspace_root` is the caller's generation-exact root —
/// the `CREATED_VSPACES` lookup compares full `(id, generation)` pairs.
pub(super) fn caller_can_use_vspace(
    root: PhysAddr,
    caller_cspace_root: ObjectHandle,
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
    caller_cspace_root: ObjectHandle,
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
/// `pub(crate)` for the same sec_capiso pinning idiom.
pub(crate) fn thread_cspace_root_handle(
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
/// pub(crate) so the host-side sec_capiso suite can compose the
/// dispatch-arm gate sequence — same visibility idiom as
/// `ensure_policy_target_isolation` below.
pub(crate) fn ensure_tcb_target_isolation(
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

/// L14-F1 (lane-14 sec-capiso): the Policy-authority verbs name their
/// target thread by raw TID (`SYS_TCB_MIGRATE`, `SYS_POLICY_INJECT`) —
/// a global namespace with no per-target capability to check, so the
/// presented authority token itself must bound the reach. The rule is
/// the `ensure_tcb_target_isolation` idiom transposed onto the
/// authority cap: a same-root target is in-domain and always allowed;
/// cross-root administration requires the authority token to carry
/// REVOKE, the model's delegated-admin passport. The bootstrap Policy
/// cap (`CapRights::ALL`) keeps the supervisor's full reach; a minted
/// WRITE-only Policy cap is confined to threads under the holder's own
/// CSpace root.
///
/// `pub(crate)` so the host-side sec_capiso suite can pin the predicate
/// — same visibility idiom as `write_recv_output` below.
pub(crate) fn ensure_policy_target_isolation(
    caller_root: crate::cap::capability::ObjectHandle,
    target_root: crate::cap::capability::ObjectHandle,
    authority_cap: &Capability,
) -> Result<(), &'static str> {
    if caller_root == target_root || authority_cap.has_right(CapRights::REVOKE) {
        Ok(())
    } else {
        Err(
            "target thread outside caller CSpace root (REVOKE right required for cross-root policy control)",
        )
    }
}

pub(super) fn release_provisioned_user_stack(
    vspace_root: PhysAddr,
    stack_phys: PhysAddr,
    stack_va: u64,
) {
    // LANE-09 / NEW-2 semantics: never touch a VSpace the registry
    // considers dead. `destroy_vspace` already reclaimed its page tables
    // and every non-cap-owned leaf — the provisioned stack included — so
    // the unmap below would walk freed tables and the free would
    // double-free the stack frame. This is the same liveness rule
    // `delete_thread` applies (scheduler.rs); an unregistered root is
    // dead by that model (component/boot VSpaces are never registered).
    //
    // L13-2: the check alone raced a concurrent destroy between the read
    // and the unmap — pin the record so the tables stay live across the
    // walk. A refused pin means dead / mid-teardown / saturated: the
    // destroyer owns the stack leaf and its tables in every case, so
    // skipping unmap+free stays leak-safe.
    let vspace_pinned =
        vspace_root != PhysAddr::ZERO && crate::mm::vmm::pin_vspace_walk(vspace_root);
    if vspace_root != PhysAddr::ZERO && !vspace_pinned {
        crate::serial_println!(
            "[SYSCALL] release_provisioned_user_stack: vspace {:#x} dead or reclaiming — stack {:#x} was reclaimed with its tables",
            vspace_root.as_u64(),
            stack_phys.as_u64()
        );
        return;
    }
    if vspace_pinned && stack_va != 0 {
        let mut vmm = PageTableManager::new_for_process(vspace_root);
        let unmapped = vmm.unmap_page(VirtAddr::new(stack_va));
        crate::mm::vmm::unpin_vspace_walk(vspace_root);
        match unmapped {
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
    } else if vspace_pinned {
        crate::mm::vmm::unpin_vspace_walk(vspace_root);
    }

    let _ = crate::mm::pmm::PMM.lock().free(stack_phys, 0);
}

/// LANE-09 (SYS_VSPACE_MAP_ANON atomicity): roll back every page a
/// failed anonymous-map loop already installed — unmap each page in
/// `base_vaddr .. base_vaddr + mapped_pages * PAGE_SIZE`, then return
/// its backing frame to the PMM.
///
/// Ownership: those frames were allocated inside the syscall straight
/// from `PMM.allocate` and were never delegated or retyped, so no
/// capability can own them — a `PMM.allocate` result is disjoint from
/// every live untyped range by the R-19-2 provenance rule, and no
/// FrameObject was minted. `cap_owns_phys` is still consulted
/// defensively, matching the `destroy_vspace` leaf rule: a frame that
/// reports cap-owned is retained, never freed.
///
/// A page whose unmap fails keeps its frame: the shootdown may not have
/// reached every CPU, so reuse could be UAF — leak over reuse, the
/// `UnmapError::ShootdownFailed` contract. `cap_owns_phys` locks
/// CAP_SPACE and `free` locks PMM; neither is held across the other
/// (CAP_SPACE → PMM is the only legal order anyway).
#[cfg(feature = "vspace-map-anon")]
pub(super) fn rollback_anon_user_pages(
    vmm: &mut PageTableManager,
    base_vaddr: u64,
    mapped_pages: u64,
) {
    for i in 0..mapped_pages {
        let va = base_vaddr + i * PAGE_SIZE;
        match vmm.unmap_page(VirtAddr::new(va)) {
            Ok(phys) => {
                if crate::cap::space::cap_owns_phys(phys) {
                    // Cannot happen for a frame this call allocated —
                    // fail closed rather than free a foreign frame.
                    crate::serial_println!(
                        "[SYSCALL] MAP_ANON rollback: cap-owned frame {:#x} retained",
                        phys.as_u64()
                    );
                    continue;
                }
                let _ = crate::mm::pmm::PMM.lock().free(phys, 0);
            }
            Err(_) => {
                crate::serial_println!(
                    "[SYSCALL] MAP_ANON rollback: unmap of {:#x} failed — frame retained",
                    va
                );
            }
        }
    }
}

/// pub(crate) so the host-side sec_capiso suite can compose the
/// dispatch-arm gate sequence — same visibility idiom as
/// `ensure_policy_target_isolation` below.
pub(crate) fn bound_tcb_thread_idx(tcb_cap: &Capability) -> Result<usize, &'static str> {
    // L13-5: the binding is a stamped (idx, generation) pair. Resolve the
    // pair under CAP_SPACE, then verify against the scheduler — a bare-idx
    // check ("is the slot occupied?") would let a stale binding alias a
    // recycled THREADS slot. The stale binding itself is left in place:
    // every consumer resolves generation-exact, so it can never fire, and
    // the bind gates (`bound_thread_live_idx`) tombstone it lazily on the
    // re-issue path.
    match crate::cap::space::with_tcb_object_mut(tcb_cap, |tcb_obj| tcb_obj.bound_thread()) {
        Some(Some((idx, bound_gen))) => {
            if scheduler::with_tcb_mut(idx, |tcb| tcb.generation == bound_gen).unwrap_or(false) {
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

/// IPC-CC (cap deposit inside the delivery commit): deposit the message's
/// transferred caps into the receiver's CSpace ATOMICALLY with the
/// delivery's own commit gate.
///
/// `commit(&slots, count)` is the delivery commit point (e.g. the
/// `reply_may_commit` re-check + frame write under the receiver's
/// `THREADS` lock). It returns `(committed, result)`:
/// * `committed == true`  — the delivery happened; the caps are published
///   in the same `CAP_SPACE` hold, at exactly the `slots` the commit
///   wrote. The receiver can only inspect its CSpace through `CAP_SPACE`,
///   so it never observes the reply without its caps.
/// * `committed == false` — the delivery was refused (timeout won, slot
///   turned over, frame moved); the prepared CDT children are revoked in
///   the same hold. Nothing reaches the receiver CSpace, the sender's
///   caps are untouched, no slot or CDT quota leaks.
///
/// `Err` = the transfer itself was refused (no CSpace root, no free slot,
/// stale source, CDT capacity, ...) and `commit` was NOT run — the caller
/// keeps its pre-IPC-CC rejection handling.
///
/// Lock order (see `ipc/reply_wait.rs` "IPC-CC lock order"):
/// `THREADS[rx]` (root read, released) ; `CAP_SPACE` -> `CDT` (prepare,
/// released) -> `THREADS[rx]` (commit, inside `commit`) -> [usercopy:
/// `CREATED_VSPACES` pin + copy-out window] ; `CDT` (abort only, after
/// `THREADS` is released). `commit` must not take `CAP_SPACE` or `CDT`.
/// A cap-less message runs `commit` with no `CAP_SPACE` hold at all,
/// exactly as before.
pub(super) fn deposit_received_caps_at_commit<R>(
    receiver_idx: usize,
    message: &MessageRegisters,
    commit: impl FnOnce(&[u64; 3], usize) -> (bool, R),
) -> Result<R, &'static str> {
    let extra_caps = message.info.extra_caps;
    if extra_caps == 0 {
        return Ok(commit(&[0; 3], 0).1);
    }

    let receiver_root = match scheduler::with_tcb_mut(receiver_idx, |tcb| {
        tcb.cspace_root.as_ref().map(|cap| cap.object_handle())
    })
    .and_then(|v| v)
    {
        Some(id) => id,
        None => return Err("receiver has no CSpace root"),
    };

    let mut space = crate::cap::space::CAP_SPACE.lock();
    let prepared =
        space.prepare_ipc_deposit(receiver_root, &message.cap_transfer, extra_caps)?;
    let slots = prepared.slots();
    let count = prepared.count();
    let (committed, result) = commit(&slots, count);
    if committed {
        let _ = space.publish_ipc_deposit(prepared);
    } else {
        space.abort_ipc_deposit(prepared);
    }
    Ok(result)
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

    // Get receiver's CSpace root as an exact handle — REV-01: the deposit
    // revalidates (id, generation) inside the CAP_SPACE hold, so a
    // recycled root CNode never receives transferred caps.
    let receiver_root = match scheduler::with_tcb_mut(receiver_idx, |tcb| {
        tcb.cspace_root.as_ref().map(|cap| cap.object_handle())
    })
    .and_then(|v| v)
    {
        Some(id) => id,
        None => return Err("receiver has no CSpace root"),
    };

    let mut space = crate::cap::space::CAP_SPACE.lock();
    space.deposit_ipc_caps_transactional(receiver_root, &message.cap_transfer, extra_caps)
}
