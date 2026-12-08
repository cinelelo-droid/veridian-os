//! # User Memory Copy Helpers
//!
//! Validates user pointers before copying to/from kernel buffers.
//! This avoids blind dereferences of Ring 3 pointers in syscall handlers.

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
use crate::mm::user_range::{UserRangeError, validate_user_bounds};
use crate::mm::vmm::{PageFlags, PageTableManager, active_pml4};
use core::sync::atomic::{AtomicU64, Ordering};

/// fix-w25-fault-entry (F-FE-9): per-arm epoch allocator. Every copy
/// stamps the slot it arms with a fresh epoch (gs:[136], first store
/// in the arm sequence) so the post-copy sweep can prove slot
/// ownership by epoch-equality before clearing a stale armed triple
/// — an arm that outlives its copy because the thread was migrated
/// off the arming CPU mid-copy dies here instead of outliving it.
static USERCOPY_ARM_EPOCH: AtomicU64 = AtomicU64::new(0);

/// fix-w25-fault-entry (F-FE-9): cpu-indexed stale-arm sweep. A copy
/// that was preempted mid-`rep movsb` and resumed on a different CPU
/// left its armed triple on the vacated CPU's slot — the gs-relative
/// disarm inside the asm cannot reach it. Sweep all four slots and
/// clear the one still tagged with THIS arm's epoch. A foreign live
/// arm flips its slot's epoch FIRST (the epoch is the arm's first
/// store), so this can never clear another thread's in-flight arm.
fn disarm_stale_slots(arm_epoch: u64) {
    // SAFETY: `CPU_LOCAL` is a 4-entry static table; every field is an
    // atomic cell (`UsercopyRecoveryCell`), so shared reads/writes of
    // remote cpus' slots are plain atomic ops.
    unsafe {
        let locals = &*core::ptr::addr_of!(crate::arch::x86_64::syscall::CPU_LOCAL);
        for cl in locals.iter() {
            if cl
                .usercopy_arm_epoch
                .compare_exchange(arm_epoch, 0, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                cl.usercopy_recover_rip.store(0, Ordering::Release);
                cl.usercopy_start_rip.store(0, Ordering::Release);
                cl.usercopy_end_rip.store(0, Ordering::Release);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserCopyError {
    /// Pointer range overflows `u64`.
    RangeOverflow,
    /// Pointer range is not in canonical lower-half user space.
    NotUserRange,
    /// One or more pages in the range are not mapped in the active user VSpace.
    Unmapped,
    /// Physical address plus `DIRECT_MAP_OFFSET` overflows the canonical range.
    DirectMapOverflow,
    /// F-MEM-1-2: the target leaf lacks WRITABLE or USER — a direct-map
    /// store through it would bypass the protection bit it carries.
    NotWritable,
    /// F-MEM-1-1: the stored VSpace root is not a live registered VSpace
    /// (tombstoned, recycled, or never lifecycle-proven) — its tables
    /// must not be walked or written.
    VSpaceNotLive,
}

impl core::fmt::Display for UserCopyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::RangeOverflow => write!(f, "user pointer range overflow"),
            Self::NotUserRange => write!(f, "pointer is outside canonical user range"),
            Self::Unmapped => write!(f, "user pointer range is not fully mapped"),
            Self::DirectMapOverflow => write!(f, "physical address outside direct map"),
            Self::NotWritable => write!(f, "target leaf is not writable+user"),
            Self::VSpaceNotLive => write!(f, "target VSpace is not live"),
        }
    }
}

impl From<UserRangeError> for UserCopyError {
    fn from(value: UserRangeError) -> Self {
        match value {
            UserRangeError::RangeOverflow => Self::RangeOverflow,
            UserRangeError::NotUserRange => Self::NotUserRange,
        }
    }
}

/// Copy bytes from a user pointer into a kernel buffer.
///
/// F-MM-1-10 contract: validate-then-copy is NOT atomic — the window
/// between `validate_user_window` and `rep movsb` lets a concurrent
/// unmap/detach still deliver a partial read (fewer bytes copied, the
/// fault-recovery arm reports the fault). The recovery window covers
/// SAFETY (no ring-0 fault), not atomicity; a caller that needs an
/// all-or-nothing copy must serialize the source mapping itself.
pub fn copy_from_user(user_ptr: u64, dst: &mut [u8]) -> Result<(), UserCopyError> {
    validate_user_window(user_ptr, dst.len(), false)?;
    if dst.is_empty() {
        return Ok(());
    }

    let mut error: u64 = 0;
    let len = dst.len();
    let dst_ptr = dst.as_mut_ptr();
    // fix-w25-fault-entry (F-FE-9): fresh epoch for this arm — the
    // sweep below clears only the slot still carrying it.
    let arm_epoch = USERCOPY_ARM_EPOCH.fetch_add(1, Ordering::Relaxed) + 1;
    // fix-w25-fault-entry (F-FE-3): under SMAP the `rep movsb` must
    // run with AC=1 — stac/clac bracket it inside the armed window,
    // gated on the CPUID-published `smap_active` flag so SMAP-less
    // CPUs (where stac would #UD) keep the un-bracketed shape.
    let smap = u64::from(crate::arch::x86_64::context::smap_active());

    // F-VS-5 (fix-w25-vspace-memory): save the prior armed window
    // BEFORE this copy arms its own. A nested copy on this CPU
    // (preemptible syscall path or an IRQ-context caller) arms over
    // the outer triple and clears it on exit; restoring `prior_arm`
    // after the asm re-arms the outer window instead of leaving the
    // outer rep movsb unguarded.
    // F-VSM-REV-1 (corr-w25-fix-vspace-memory-rev): the snapshot is a
    // QUAD -- it carries gs:[136], the F-FE-9 arm epoch, alongside the
    // triple. Without it a nested copy stamped its own epoch, restored
    // the outer triple, and its own exit `disarm_stale_slots(E_self)`
    // CAS-matched the still-E_self slot, clearing the just-restored
    // outer arm on every same-CPU nested copy.
    let mut prior_arm = (0u64, 0u64, 0u64, 0u64);
    // SAFETY: reads the same per-CPU gs cells the arm writes; pure reads.
    unsafe {
        core::arch::asm!(
            "mov {}, gs:[16]",
            "mov {}, gs:[96]",
            "mov {}, gs:[104]",
            "mov {}, gs:[136]",
            out(reg) prior_arm.0,
            out(reg) prior_arm.1,
            out(reg) prior_arm.2,
            out(reg) prior_arm.3,
            options(nostack, preserves_flags, readonly)
        );
    }

    // SAFETY: `mov rax, 0` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!(
            "mov rax, 0",
            // fix-w25-fault-entry (F-FE-9): the arm's epoch publishes
            // FIRST — a foreign arm flips gs:[136] before touching the
            // triple, so a remote disarm sweep can never mistake a
            // live arm for ours.
            "mov gs:[136], {epoch}",
            // Arm the per-CPU recovery window so only faults inside the
            // rep movsb region are redirected. `gs:[16]` is the recovery RIP,
            // `gs:[96]` is the start (inclusive) and `gs:[104]` the end
            // (exclusive). Cleared on every exit path.
            // F-PU-3 (w25-ucv-aliasing): publication order — the bounds
            // [start, end) store FIRST and `recover_rip` LAST. Each `mov`
            // is an atomic machine store on x86_64 (TSO gives the ordering
            // the Rust model calls release on the recover store), so a
            // remote CPU that reads a nonzero gs:[16] with acquire
            // semantics provably reads the bounds stored before it.
            // `recover_rip == 0` is the disarmed sentinel; disarm clears
            // it first so no reader ever sees armed bounds with a stale
            // recover.
            "lea r8, [rip + 5f]",
            "mov gs:[96], r8",
            "lea r9, [rip + 2f]",
            "mov gs:[104], r9",
            "lea rdx, [rip + 3f]",
            "mov gs:[16], rdx",

            "5:",
            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
            // F-FE-3: raise AC for the copy under SMAP only.
            "test {smap}, {smap}",
            "jz 6f",
            "stac",
            "6:",
            "rep movsb",

            "2:",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",
            "jmp 4f",

            "3:",
            "mov rax, 1",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",

            "4:",
            // F-FE-3: drop AC on every exit — normal (2f) and
            // recovery (3f) alike converge here, so no path leaks
            // AC=1 back into the kernel.
            "test {smap}, {smap}",
            "jz 7f",
            "clac",
            "7:",
            epoch = in(reg) arm_epoch,
            smap = in(reg) smap,
            src = in(reg) user_ptr,
            dst = in(reg) dst_ptr,
            len = in(reg) len,
            out("rax") error,
            out("rdx") _,
            out("r8") _, out("r9") _,
            out("rcx") _, out("rsi") _, out("rdi") _,
        );
    }
    // F-VS-5: restore the prior armed window (0 for a top-level copy --
    // the disarm this copy already wrote). Covers both exit paths.
    // F-VSM-REV-1 (corr-w25-fix-vspace-memory-rev): the epoch cell
    // restores right after the recover cell -- epochs are strictly
    // increasing, so the restored outer epoch can never CAS-match this
    // copy's own `disarm_stale_slots(E_self)` sweep and the outer arm
    // survives verbatim (restoring it early shrinks the window in
    // which the slot still reads this copy's stale epoch).
    // SAFETY: writes the same per-CPU gs cells; pure stores.
    unsafe {
        core::arch::asm!(
            "mov gs:[16], {}",
            "mov gs:[136], {}",
            "mov gs:[96], {}",
            "mov gs:[104], {}",
            in(reg) prior_arm.0,
            in(reg) prior_arm.3,
            in(reg) prior_arm.1,
            in(reg) prior_arm.2,
            options(nostack, preserves_flags)
        );
    }

    // F-FE-9: clear any stale arm this copy left on a vacated CPU.
    // The restored slot carries the outer epoch, never E_self, so
    // this sweep can no longer match the just-restored arm.
    disarm_stale_slots(arm_epoch);

    if error != 0 {
        Err(UserCopyError::Unmapped)
    } else {
        Ok(())
    }
}

/// Copy bytes from a kernel buffer into a user pointer.
///
/// F-MM-1-10 contract: validate-then-copy is NOT atomic — the window
/// between `validate_user_window` and `rep movsb` lets a concurrent
/// unmap/detach still commit a partial PREFIX of the writes before the
/// fault-recovery arm fires (safety holds; the bytes already landed
/// stay landed). A caller that needs an all-or-nothing copy must
/// serialize the destination mapping itself.
pub fn copy_to_user(user_ptr: u64, src: &[u8]) -> Result<(), UserCopyError> {
    validate_user_window(user_ptr, src.len(), true)?;
    if src.is_empty() {
        return Ok(());
    }

    let mut error: u64 = 0;
    let len = src.len();
    let src_ptr = src.as_ptr();
    // fix-w25-fault-entry (F-FE-9) + corr-w25-fix-fault-entry-rev
    // (F-FER-1): same arm-epoch contract AND same SMAP stac/clac
    // bracket as `copy_from_user` -- the write door raises AC for the
    // copy under SMAP now, exactly like the read door.
    let arm_epoch = USERCOPY_ARM_EPOCH.fetch_add(1, Ordering::Relaxed) + 1;
    let smap = u64::from(crate::arch::x86_64::context::smap_active());

    // F-VS-5 (fix-w25-vspace-memory): save the prior armed window --
    // see `copy_from_user`. A nested copy's disarm would otherwise
    // clear the outer arm; `prior_arm` is restored after the asm.
    // F-VSM-REV-1 (corr-w25-fix-vspace-memory-rev): the quad covers
    // gs:[136] (the F-FE-9 arm epoch) -- see `copy_from_user`.
    let mut prior_arm = (0u64, 0u64, 0u64, 0u64);
    // SAFETY: reads the same per-CPU gs cells the arm writes; pure reads.
    unsafe {
        core::arch::asm!(
            "mov {}, gs:[16]",
            "mov {}, gs:[96]",
            "mov {}, gs:[104]",
            "mov {}, gs:[136]",
            out(reg) prior_arm.0,
            out(reg) prior_arm.1,
            out(reg) prior_arm.2,
            out(reg) prior_arm.3,
            options(nostack, preserves_flags, readonly)
        );
    }

    // SAFETY: `mov rax, 0` -- privileged op; operands/options declare the effects.
    unsafe {
        core::arch::asm!(
            "mov rax, 0",
            // F-FE-9: epoch publishes first (gs:[136]) — see
            // `copy_from_user` for the ownership contract.
            "mov gs:[136], {epoch}",
            // Arm the per-CPU recovery window so only faults inside the
            // rep movsb region are redirected. See `copy_from_user` — same
            // F-PU-3 publication order (bounds first, recover_rip last).
            "lea r8, [rip + 5f]",
            "mov gs:[96], r8",
            "lea r9, [rip + 2f]",
            "mov gs:[104], r9",
            "lea rdx, [rip + 3f]",
            "mov gs:[16], rdx",

            "5:",
            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
            // F-FER-1: raise AC for the copy under SMAP only -- the
            // same bracket `copy_from_user` runs (a SMAP-less CPU
            // would #UD on stac, so the gate stays).
            "test {smap}, {smap}",
            "jz 6f",
            "stac",
            "6:",
            "rep movsb",

            "2:",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",
            "jmp 4f",

            "3:",
            "mov rax, 1",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",

            "4:",
            // F-FE-3/F-FER-1: drop AC on every exit -- normal (2f) and
            // recovery (3f) alike converge here, so no path leaks
            // AC=1 back into the kernel.
            "test {smap}, {smap}",
            "jz 7f",
            "clac",
            "7:",
            epoch = in(reg) arm_epoch,
            smap = in(reg) smap,
            src = in(reg) src_ptr,
            dst = in(reg) user_ptr,
            len = in(reg) len,
            out("rax") error,
            out("rdx") _,
            out("r8") _, out("r9") _,
            out("rcx") _, out("rsi") _, out("rdi") _,
        );
    }
    // F-VS-5: restore the prior armed window (see `copy_from_user`).
    // F-VSM-REV-1 (corr-w25-fix-vspace-memory-rev): the epoch cell
    // restores right after the recover cell so the restored outer
    // epoch can never CAS-match this copy's own sweep.
    // SAFETY: writes the same per-CPU gs cells; pure stores.
    unsafe {
        core::arch::asm!(
            "mov gs:[16], {}",
            "mov gs:[136], {}",
            "mov gs:[96], {}",
            "mov gs:[104], {}",
            in(reg) prior_arm.0,
            in(reg) prior_arm.3,
            in(reg) prior_arm.1,
            in(reg) prior_arm.2,
            options(nostack, preserves_flags)
        );
    }

    // F-FE-9: clear any stale arm this copy left on a vacated CPU.
    // The restored slot carries the outer epoch, never E_self, so
    // this sweep can no longer match the just-restored arm.
    disarm_stale_slots(arm_epoch);

    if error != 0 {
        Err(UserCopyError::Unmapped)
    } else {
        Ok(())
    }
}

/// Copy bytes from a kernel buffer into a user pointer in an explicit VSpace.
/// `vspace_generation` binds the consult to the incarnation the stored
/// root was taken against (0 = untracked/phys-only).
pub fn copy_to_user_in_vspace(
    vspace_root: PhysAddr,
    vspace_generation: u64,
    user_ptr: u64,
    src: &[u8],
) -> Result<(), UserCopyError> {
    validate_user_bounds(user_ptr, src.len())?;
    if src.is_empty() {
        return Ok(());
    }

    let vmm = PageTableManager::new_for_process(vspace_root);
    let mut copied = 0usize;

    // F-MEM-1-2: the edit lock is held across the registration consult,
    // each leaf-flag check, and each direct-map store, so the leaf that
    // proves WRITABLE+USER is provably the leaf the store lands on — no
    // check-then-store TOCTOU against a concurrent map/unmap/destroy
    // (every PTE mutation path serializes on PAGE_TABLE_EDIT_LOCK, and
    // the F-MEM-1-4 tombstone-first destroy can no longer free the
    // tables out from under a consult-then-copy window).
    let _edit = crate::mm::vmm::PAGE_TABLE_EDIT_LOCK.lock();

    // F-MEM-1-1: the stored root must still be a live VSpace before its
    // tables are walked — a tombstoned or lifecycle-unproven root
    // refuses typed (the door callers surface it as a failed reply
    // write, never a write through a dead table). The caller's running
    // root is structurally live (in CR3): structural roots predate the
    // registry, and a stale record can never name one.
    if vspace_root != crate::mm::vmm::active_pml4()
        && crate::mm::vmm::vspace_registration_state_at(vspace_root, vspace_generation)
            != crate::mm::vmm::VSpaceRegistration::Registered
    {
        return Err(UserCopyError::VSpaceNotLive);
    }

    while copied < src.len() {
        let vaddr = user_ptr
            .checked_add(copied as u64)
            .ok_or(UserCopyError::RangeOverflow)?;
        // inspect_page reports the raw leaf PTE: the flag check and the
        // store both consume the same snapshot taken under the edit
        // hold.
        let inspection = vmm.inspect_page(VirtAddr::new(vaddr));
        let leaf = inspection.leaf.ok_or(UserCopyError::Unmapped)?;
        const REQUIRED_LEAF_FLAGS: u64 = PageFlags::WRITABLE.bits() | PageFlags::USER.bits();
        // F-MM-1-5: U/S at EVERY walked level, the same contract
        // validate_user_window enforces — a user leaf under a
        // supervisor intermediate level is supervisor-only to ring 3
        // regardless of the leaf's own U/S bit.
        if !inspection_all_levels_user(&inspection)
            || leaf & REQUIRED_LEAF_FLAGS != REQUIRED_LEAF_FLAGS
        {
            return Err(UserCopyError::NotWritable);
        }
        let phys = inspection.physical.ok_or(UserCopyError::Unmapped)?;
        let page_remaining = PAGE_SIZE as usize - (vaddr as usize & (PAGE_SIZE as usize - 1));
        let chunk_len = core::cmp::min(page_remaining, src.len() - copied);
        let dst = phys
            .as_u64()
            .checked_add(DIRECT_MAP_OFFSET)
            .ok_or(UserCopyError::DirectMapOverflow)? as *mut u8;

        // SAFETY: `src.as_ptr().add(copied)` names the window/frame mapped or bounded above.
        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr().add(copied), dst, chunk_len);
        }

        copied += chunk_len;
    }

    Ok(())
}

/// F-MM-1-5: U/S at every walked level of one inspected page — the
/// contract both usercopy doors enforce. Entries that were not walked
/// are None and skipped; `pml4e` is always read.
fn inspection_all_levels_user(
    inspection: &crate::mm::vmm::PageTableInspection,
) -> bool {
    [
        Some(inspection.pml4e),
        inspection.pdpte,
        inspection.pde,
        inspection.pte,
    ]
    .into_iter()
    .flatten()
    .all(|entry| entry & PageFlags::USER.bits() != 0)
}

/// Validate every page in `[user_ptr, user_ptr + len)` in the ACTIVE
/// address space. F-ARCH-1-8 (a-arch-corr): the old presence-only
/// `translate` consult admitted supervisor leaves — U/S was never
/// checked — so ring-0 would happily copy to/from pages the user
/// itself cannot touch. A page is a valid user window only when U/S is
/// set at EVERY walked level (x86 requires it for ring-3 access); for
/// `for_write` the leaf must additionally carry WRITABLE, mirroring
/// `copy_to_user_in_vspace`'s REQUIRED_LEAF_FLAGS.
pub fn validate_user_window(
    user_ptr: u64,
    len: usize,
    for_write: bool,
) -> Result<(), UserCopyError> {
    validate_user_bounds(user_ptr, len).map_err(UserCopyError::from)?;
    if len == 0 {
        return Ok(());
    }

    // Validate that every page in range is mapped in the active address space.
    // `validate_user_bounds` already proved this addition does not overflow,
    // but we recompute it with `checked_add` to keep the local D10 invariant.
    let vmm = PageTableManager::new_for_process(active_pml4());
    let end = user_ptr
        .checked_add((len - 1) as u64)
        .ok_or(UserCopyError::RangeOverflow)?;
    let mut page = VirtAddr::new(user_ptr).align_down().as_u64();
    let last_page = VirtAddr::new(end).align_down().as_u64();

    let mut required_leaf = PageFlags::USER.bits();
    if for_write {
        required_leaf |= PageFlags::WRITABLE.bits();
    }

    // F-VS-9 (fix-w25-vspace-memory): ONE diagnostic per call, not
    // per page -- a large bad window used to run ~262K locked
    // serial_println sites inside a single syscall, serializing every
    // CPU's diagnostics. The first failure's detail is captured and
    // emitted once; the return value is unchanged.
    let mut fail: Option<(UserCopyError, u64, u64)> = None;
    loop {
        let inspection = vmm.inspect_page(VirtAddr::new(page));
        let Some(leaf) = inspection.leaf else {
            fail = Some((UserCopyError::Unmapped, page, 0));
            break;
        };
        // U/S must hold at every walked level: a user-leaf PTE under a
        // supervisor PD/PDPT is still supervisor-only to ring 3. Entries
        // that were not walked are None and skipped; `pml4e` is always read.
        let levels_user = inspection_all_levels_user(&inspection);
        if !levels_user || leaf & required_leaf != required_leaf {
            fail = Some((UserCopyError::NotWritable, page, leaf));
            break;
        }
        if page == last_page {
            break;
        }
        page = page
            .checked_add(PAGE_SIZE)
            .ok_or(UserCopyError::RangeOverflow)?;
    }
    if let Some((error, page, leaf)) = fail {
        crate::serial_println!(
            "[DEBUG USERCOPY] {:?} at page {:#x} in PML4 {} (leaf={:#x})",
            error,
            page,
            active_pml4(),
            leaf
        );
        return Err(error);
    }

    Ok(())
}

/// Validate a receive-output destination before dequeueing or matching IPC.
/// A zero destination intentionally means that the caller requested no output.
pub fn validate_optional_user_output(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    if user_ptr == 0 {
        return Ok(());
    }
    validate_user_window(user_ptr, len, true)
}

/// leo7-M1 (port, F-22-13 class): scrub one 4 KiB user-bound frame through the
/// direct physical map. `pmm::BuddyAllocator::allocate` hands frames out
/// verbatim, so any caller that maps a fresh frame into ring 3 must
/// zero it first. Safe wrapper for modules that `forbid(unsafe_code)`
/// (e.g. `component::consumer`). Lives here, not in `mm::pmm`: the
/// PMM stays scrub-free by design (F-UR-1 pins its lone `write_bytes`).
///
/// Refuses a misaligned address or one whose direct-map translation
/// would wrap. The caller must own `phys` (just allocated from the PMM
/// and not yet published in any page table) -- that ownership is the
/// contract that makes the store sound; the PMM is not consulted here.
/// Gated to its only caller today (the component spawn path); widen
/// the cfg when another ring-3 mapping path adopts it.
#[cfg(all(target_os = "none", feature = "component-manifest"))]
pub fn zero_owned_frame_4k(phys: PhysAddr) -> Result<(), &'static str> {
    if phys.as_u64() & (PAGE_SIZE as u64 - 1) != 0 {
        return Err("zero_owned_frame_4k: misaligned frame");
    }
    let virt = phys
        .as_u64()
        .checked_add(DIRECT_MAP_OFFSET)
        .ok_or("zero_owned_frame_4k: direct-map overflow")?;
    // SAFETY: `phys` is a page-aligned frame the caller owns (contract
    // above); usable RAM is resident in the direct map and the checked
    // add refused a wrapping translation.
    unsafe { core::ptr::write_bytes(virt as *mut u8, 0, PAGE_SIZE as usize) };
    Ok(())
}
