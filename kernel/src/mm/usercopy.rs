//! # User Memory Copy Helpers
//!
//! Validates user pointers before copying to/from kernel buffers.
//! This avoids blind dereferences of Ring 3 pointers in syscall handlers.

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
use crate::mm::user_range::{UserRangeError, validate_user_bounds};
use crate::mm::vmm::{PageTableManager, active_pml4};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserCopyError {
    /// Pointer range overflows `u64`.
    RangeOverflow,
    /// Pointer range is not in canonical lower-half user space.
    NotUserRange,
    /// One or more pages in the range are not mapped in the active user VSpace.
    Unmapped,
    /// Lane 7 Wave-8 (additive): the head of the range is mapped but the
    /// tail extends past the mapped window (length overflows the mapping).
    BufferOverrun,
    /// The copy spans more page chunks than the bounded stored plan can
    /// hold (see `MAX_VSPACE_PLAN_CHUNKS`). Distinct from `BufferOverrun`:
    /// every page may be mapped, so this fault names the plan-capacity
    /// bound itself, not a mapped-window overrun. Fails before any byte
    /// is written.
    PlanOverflow,
    /// Physical address plus `DIRECT_MAP_OFFSET` overflows the canonical range.
    DirectMapOverflow,
}

impl core::fmt::Display for UserCopyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::RangeOverflow => write!(f, "user pointer range overflow"),
            Self::NotUserRange => write!(f, "pointer is outside canonical user range"),
            Self::Unmapped => write!(f, "user pointer range is not fully mapped"),
            Self::BufferOverrun => write!(
                f,
                "user pointer range extends past the mapped window"
            ),
            Self::PlanOverflow => write!(
                f,
                "user pointer range spans too many pages for the bounded copy plan"
            ),
            Self::DirectMapOverflow => write!(f, "physical address outside direct map"),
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
pub fn copy_from_user(user_ptr: u64, dst: &mut [u8]) -> Result<(), UserCopyError> {
    validate_user_window(user_ptr, dst.len())?;
    if dst.is_empty() {
        return Ok(());
    }

    let mut error: u64 = 0;
    let len = dst.len();
    let dst_ptr = dst.as_mut_ptr();

    unsafe {
        core::arch::asm!(
            "mov rax, 0",
            // Arm the per-CPU recovery window so only faults inside the
            // rep movsb region are redirected. `gs:[16]` is the recovery RIP,
            // `gs:[96]` is the start (inclusive) and `gs:[104]` the end
            // (exclusive). Cleared on every exit path.
            "lea rdx, [rip + 3f]",
            "mov gs:[16], rdx",
            "lea r8, [rip + 5f]",
            "mov gs:[96], r8",
            "lea r9, [rip + 2f]",
            "mov gs:[104], r9",

            "5:",
            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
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
            src = in(reg) user_ptr,
            dst = in(reg) dst_ptr,
            len = in(reg) len,
            out("rax") error,
            out("rdx") _,
            out("r8") _, out("r9") _,
            out("rcx") _, out("rsi") _, out("rdi") _,
        );
    }

    if error != 0 {
        Err(UserCopyError::Unmapped)
    } else {
        Ok(())
    }
}

/// Copy bytes from a kernel buffer into a user pointer.
///
/// This entry point takes no lock itself: the page-table edit
/// lock is caller-held. The `syscall/mod.rs` active-space sites
/// (Lane 7 sec11, architect-directed split posture) wrap this
/// copy in `mm::vmm::with_page_table_edit_locked`, capturing the
/// result and logging or returning only after the guard drops,
/// so no funnel editor (unmap, remap, protect) can land between
/// validation and the copy, and no serial output runs under EDIT
/// (`validate_user_window` is print-free; Lane 7 sec11 removed
/// its debug print entirely — no gated-print mechanism exists
/// in this tree, and even a debug-gated print could run under
/// EDIT in a debug build). The arch fastpath caller now
/// EDIT-holds-or-bails (Lane 7 sec19; this paragraph fixed
/// in wave-21): `try_fastpath_lookup` try-takes EDIT before
/// `THREADS[current]` and bails to the slowpath holding
/// nothing on contention, then drops the guard right after
/// the peer copy (sec12 option (a) in try+bail form; sec7
/// B1 cycle, sec10–sec12 audits in
/// `docs/validation/2026-12-09-active-copy-usercopy-audit.md`
/// and
/// `docs/validation/2026-12-09-arch-fastpath-edit-audit.md`).
/// Do not internalize EDIT here: a blocking take inside this
/// core would still invert at any caller that reaches the
/// copy already holding `THREADS`.
/// All-or-nothing is preserved: the caller-held EDIT guard spans
/// the existing validate-then-copy window, and the copy core
/// itself still takes no lock.
pub fn copy_to_user(user_ptr: u64, src: &[u8]) -> Result<(), UserCopyError> {
    validate_user_window(user_ptr, src.len())?;
    if src.is_empty() {
        return Ok(());
    }

    let mut error: u64 = 0;
    let len = src.len();
    let src_ptr = src.as_ptr();

    unsafe {
        core::arch::asm!(
            "mov rax, 0",
            // Arm the per-CPU recovery window so only faults inside the
            // rep movsb region are redirected. See `copy_from_user`.
            "lea rdx, [rip + 3f]",
            "mov gs:[16], rdx",
            "lea r8, [rip + 5f]",
            "mov gs:[96], r8",
            "lea r9, [rip + 2f]",
            "mov gs:[104], r9",

            "5:",
            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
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
            src = in(reg) src_ptr,
            dst = in(reg) user_ptr,
            len = in(reg) len,
            out("rax") error,
            out("rdx") _,
            out("r8") _, out("r9") _,
            out("rcx") _, out("rsi") _, out("rdi") _,
        );
    }

    if error != 0 {
        Err(UserCopyError::Unmapped)
    } else {
        Ok(())
    }
}

/// One page-bounded chunk of an in-VSpace copy: `len` bytes from
/// `src[src_offset..src_offset + len]` to the direct-mapped page at
/// `dst_direct` (`phys + DIRECT_MAP_OFFSET`, already overflow-checked).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VSpaceChunk {
    pub src_offset: usize,
    pub dst_direct: u64,
    pub len: usize,
}

/// Pure step of the in-VSpace copy walk: compute the chunk starting at
/// `copied` bytes into a `total_len`-byte copy at `user_ptr`, translating
/// via `translate` (virtual page address -> raw physical address).
///
/// Returns `Ok(None)` when `copied >= total_len`. Fault labeling matches
/// the historical loop: a fault on the first chunk is `Unmapped`, on any
/// later chunk `BufferOverrun`; `user_ptr + copied` overflow is
/// `RangeOverflow` and a direct-map overflow is `DirectMapOverflow`.
/// Pure: performs no writes, so it is safe to run as a pre-validation
/// pass over the whole range before any byte is copied.
pub fn next_vspace_chunk<F>(
    user_ptr: u64,
    total_len: usize,
    copied: usize,
    page_size: u64,
    direct_map_offset: u64,
    translate: F,
) -> Result<Option<VSpaceChunk>, UserCopyError>
where
    F: FnOnce(u64) -> Option<u64>,
{
    if copied >= total_len {
        return Ok(None);
    }
    let vaddr = user_ptr
        .checked_add(copied as u64)
        .ok_or(UserCopyError::RangeOverflow)?;
    let phys = translate(vaddr).ok_or(if copied == 0 {
        UserCopyError::Unmapped
    } else {
        UserCopyError::BufferOverrun
    })?;
    let page_remaining = page_size as usize - (vaddr as usize & (page_size as usize - 1));
    let chunk_len = core::cmp::min(page_remaining, total_len - copied);
    let dst_direct = phys
        .checked_add(direct_map_offset)
        .ok_or(UserCopyError::DirectMapOverflow)?;
    Ok(Some(VSpaceChunk {
        src_offset: copied,
        dst_direct,
        len: chunk_len,
    }))
}

/// Pure pre-validation of an in-VSpace copy: walk every chunk of
/// `[user_ptr, user_ptr + total_len)` through [`next_vspace_chunk`]
/// without writing anything. `Ok(())` iff the copy would complete;
/// otherwise the error identifies the faulting chunk position exactly
/// as the copy loop would (first chunk `Unmapped`, later
/// `BufferOverrun`, plus `RangeOverflow`/`DirectMapOverflow`).
///
/// Retained as the unbounded pure validator (host-pinned); the
/// production copy path uses the bounded stored plan instead
/// ([`build_vspace_plan`] + [`validate_vspace_plan`]).
#[allow(dead_code)]
pub fn validate_vspace_copy<F>(
    user_ptr: u64,
    total_len: usize,
    page_size: u64,
    direct_map_offset: u64,
    translate: &F,
) -> Result<(), UserCopyError>
where
    F: Fn(u64) -> Option<u64> + ?Sized,
{
    let mut copied = 0usize;
    while let Some(chunk) =
        next_vspace_chunk(user_ptr, total_len, copied, page_size, direct_map_offset, translate)?
    {
        copied += chunk.len;
    }
    Ok(())
}

/// Maximum number of page chunks in a stored [`VSpaceCopyPlan`].
///
/// The production callers copy a 128-byte `RecvOutput` (at most two
/// 4 KiB page chunks) and, in the copy-from direction, an arg block of
/// at most 256 bytes (likewise at most two chunks), so capacity 8 covers
/// those worst cases with headroom (seven full pages plus a straddle,
/// roughly 28 KiB) while keeping the plan a 192-byte stack value — the
/// kernel has no allocator. A copy spanning more chunks fails closed
/// in [`build_vspace_plan`] before any byte is written or copied.
pub const MAX_VSPACE_PLAN_CHUNKS: usize = 8;

/// Bounded stored plan for one in-VSpace copy: the chunk geometry and
/// direct-map destination of every page chunk, frozen in pass 1 by
/// [`build_vspace_plan`].
///
/// Freezing the plan closes the pass-to-pass TOCTOU of the Wave-9
/// two-pass copy, whose copy pass re-walked live translations: pass 2
/// now executes these stored chunks verbatim (after the
/// [`validate_vspace_plan`] re-check), so chunk boundaries and
/// destinations cannot diverge between validation and execution.
/// Construct only via [`build_vspace_plan`]; the private fields keep
/// the chunk-count invariant (`chunk_count <= MAX_VSPACE_PLAN_CHUNKS`,
/// chunks contiguous from `user_ptr`) unbreakable by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VSpaceCopyPlan {
    user_ptr: u64,
    chunks: [VSpaceChunk; MAX_VSPACE_PLAN_CHUNKS],
    chunk_count: usize,
}

impl VSpaceCopyPlan {
    /// Stored chunks in copy order; empty iff the copy length was 0.
    pub fn chunks(&self) -> &[VSpaceChunk] {
        &self.chunks[..self.chunk_count]
    }
}

/// Pass 1 of the stored-plan copy: walk `[user_ptr, user_ptr +
/// total_len)` once through [`next_vspace_chunk`] and freeze every
/// chunk into a [`VSpaceCopyPlan`]. Performs no writes.
///
/// Fault labeling matches [`validate_vspace_copy`] exactly (first
/// chunk `Unmapped`, later chunks `BufferOverrun`, plus
/// `RangeOverflow`/`DirectMapOverflow`), with one addition: a copy
/// spanning more than [`MAX_VSPACE_PLAN_CHUNKS`] chunks fails closed
/// with `PlanOverflow` as soon as the plan fills — before any byte
/// is written and before the over-capacity chunk is translated.
pub fn build_vspace_plan<F>(
    user_ptr: u64,
    total_len: usize,
    page_size: u64,
    direct_map_offset: u64,
    translate: &F,
) -> Result<VSpaceCopyPlan, UserCopyError>
where
    F: Fn(u64) -> Option<u64> + ?Sized,
{
    let mut plan = VSpaceCopyPlan {
        user_ptr,
        chunks: [VSpaceChunk {
            src_offset: 0,
            dst_direct: 0,
            len: 0,
        }; MAX_VSPACE_PLAN_CHUNKS],
        chunk_count: 0,
    };
    let mut copied = 0usize;
    while copied < total_len {
        if plan.chunk_count >= MAX_VSPACE_PLAN_CHUNKS {
            return Err(UserCopyError::PlanOverflow);
        }
        let chunk = next_vspace_chunk(
            user_ptr,
            total_len,
            copied,
            page_size,
            direct_map_offset,
            translate,
        )?
        .expect("copied < total_len guarantees a chunk");
        plan.chunks[plan.chunk_count] = chunk;
        plan.chunk_count += 1;
        copied += chunk.len;
    }
    Ok(plan)
}

/// Pass 2a of the stored-plan copy: re-validate a stored plan against
/// the live translator, before any byte is written.
///
/// Every stored chunk's virtual address (`user_ptr + src_offset`) is
/// re-translated and must still resolve to exactly the stored
/// `dst_direct`. An unmapping surfaces positionally (first chunk
/// `Unmapped`, later chunks `BufferOverrun`, as in pass 1); a remap
/// to a different frame — the divergence the stored plan exists to
/// catch — surfaces with the same positional error; a direct-map
/// overflow is `DirectMapOverflow`, and a `user_ptr + src_offset`
/// overflow is `RangeOverflow`. `Ok(())` therefore means the plan's
/// frozen destinations were still the mapping's destinations at
/// re-validation time. The plan must come from [`build_vspace_plan`]
/// with the same `direct_map_offset`.
pub fn validate_vspace_plan<F>(
    plan: &VSpaceCopyPlan,
    direct_map_offset: u64,
    translate: &F,
) -> Result<(), UserCopyError>
where
    F: Fn(u64) -> Option<u64> + ?Sized,
{
    for (index, chunk) in plan.chunks().iter().enumerate() {
        let positional = if index == 0 {
            UserCopyError::Unmapped
        } else {
            UserCopyError::BufferOverrun
        };
        let vaddr = plan
            .user_ptr
            .checked_add(chunk.src_offset as u64)
            .ok_or(UserCopyError::RangeOverflow)?;
        let phys = translate(vaddr).ok_or(positional)?;
        let dst_direct = phys
            .checked_add(direct_map_offset)
            .ok_or(UserCopyError::DirectMapOverflow)?;
        if dst_direct != chunk.dst_direct {
            return Err(positional);
        }
    }
    Ok(())
}

/// Copy bytes from a kernel buffer into a user pointer in an explicit VSpace.
///
/// All-or-nothing semantics (Wave-9, Lane 7): unlike the pre-fix loop,
/// which wrote each page chunk before translating the next and could
/// leave a written prefix behind a generic failure, this entry point
/// first validates the whole window and only then copies. A validation
/// fault therefore leaves the destination completely untouched. This
/// matches the active-space contract of
/// [`copy_to_user`]/[`copy_from_user`] (validate the full window, then
/// copy) and the expectations of the sole caller chain
/// (`write_recv_output_to_vspace`): on failure the caller logs the
/// error and wakes the receiver anyway, so a coherent untouched buffer
/// is strictly safer than a torn `RecvOutput` prefix.
///
/// Stored-plan execution (Wave-10, Lane 7), closing the Wave-9
/// pass-to-pass TOCTOU residual: pass 1 freezes chunk geometry and
/// direct-map destinations into a bounded [`VSpaceCopyPlan`] (no
/// allocation; a copy spanning more than [`MAX_VSPACE_PLAN_CHUNKS`]
/// page chunks fails closed with [`UserCopyError::PlanOverflow`]
/// before any write — the sole caller copies 128 bytes, at most two
/// chunks). Pass 2 re-validates the stored plan against the live
/// mapping ([`validate_vspace_plan`]) and only then executes the
/// stored chunks verbatim, without consulting the translator again.
///
/// What is now impossible: chunk-boundary or destination divergence
/// between validation and execution being silently followed. The
/// Wave-9 copy pass re-walked live translations, so a remap between
/// passes would redirect later chunks to different frames than the
/// ones validated (or fault mid-copy behind a written prefix). Now
/// any unmap/remap between pass 1 and the pass-2 re-check aborts
/// before the first byte is written, and execution cannot be
/// redirected at all because it never translates.
///
/// Edit-lock hold closing the post-recheck window (Lane 7 sec9;
/// sec7 fix (a) in
/// `docs/validation/2026-12-09-page-table-edit-lock-audit.md`):
/// the syscall callers acquire the page-table edit lock BEFORE
/// the peer THREADS lock and hold it across the whole
/// `with_tcb_mut` section, so EDIT is held across pass 2a
/// ([`validate_vspace_plan`]) and the pass-2b write loop below.
/// Every user-space funnel edit (unmap, remap, protect) takes
/// that same lock, so no funnel mutation can land between
/// re-validation and execution: the former residual window (an
/// independent unmap of the peer frame by a capability holder,
/// e.g. `SYS_FRAME_UNMAP`, in the same class as the active-space
/// `copy_to_user` validate-then-copy window) is closed for the
/// funnel-editor class; peer mutation, destruction, and reuse
/// remain excluded by the peer THREADS lock held across the copy
/// (`with_tcb_mut` at the `SYS_CALL`/`SYS_REPLY_RECV` sites), so
/// the peer cannot run, be reaped, or be reused mid-copy.
/// Bypass editors in the sec7 audit never edit peer user pages:
/// `map_page_no_flush` writers touch direct-map kernel VAs only,
/// and `destroy_vspace` is excluded by its claiming and
/// quiescence preconditions plus the THREADS scan blocking on
/// the copier's slot.
///
/// Precondition (sec7 B1): callers MUST hold the edit lock
/// (`mm::vmm::with_page_table_edit_locked`), acquired BEFORE the
/// peer THREADS lock. Taking EDIT while holding THREADS would
/// close an AB-BA cycle against the shootdown sweep
/// (`EDIT -> THREADS` in `mark_inactive_threads_stale`). The sole
/// production caller chain (`write_recv_output_to_vspace` from
/// the `SYS_CALL`/`SYS_REPLY_RECV` sites) wraps accordingly; the
/// copy path itself takes no lock, allocates nothing, sleeps
/// never, and issues no shootdown.
pub fn copy_to_user_in_vspace(
    vspace_root: PhysAddr,
    user_ptr: u64,
    src: &[u8],
) -> Result<(), UserCopyError> {
    validate_user_bounds(user_ptr, src.len())?;
    if src.is_empty() {
        return Ok(());
    }

    let vmm = PageTableManager::new_for_process(vspace_root);
    let translate = |vaddr: u64| vmm.translate(VirtAddr::new(vaddr)).map(|phys| phys.as_u64());

    // Pass 1: freeze chunk geometry + destinations into the bounded
    // stored plan (one translation per chunk; no byte written on fault).
    let plan = build_vspace_plan(
        user_ptr,
        src.len(),
        PAGE_SIZE,
        DIRECT_MAP_OFFSET,
        &translate,
    )?;

    // Pass 2a: re-check the stored plan against live mappings. Any
    // unmap/remap since pass 1 aborts here, before the first write.
    // The caller-held EDIT guard (sec7 fix (a), see doc above)
    // spans this re-check and the write loop, so no funnel edit
    // can land between them.
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate)?;

    // Pass 2b: execute the stored plan verbatim; the translator is
    // not consulted again, so execution cannot be redirected.
    for chunk in plan.chunks() {
        unsafe {
            core::ptr::copy_nonoverlapping(
                src.as_ptr().add(chunk.src_offset),
                chunk.dst_direct as *mut u8,
                chunk.len,
            );
        }
    }

    Ok(())
}

/// Copy bytes from a user pointer in an explicit VSpace into a kernel
/// buffer, mirroring [`copy_to_user_in_vspace`] with the direction
/// reversed (Lane 3 proc12).
///
/// Stored-plan execution is identical to the copy-to direction: pass 1
/// freezes chunk geometry and direct-map destinations into a bounded
/// [`VSpaceCopyPlan`] (a copy spanning more than
/// [`MAX_VSPACE_PLAN_CHUNKS`] page chunks fails closed with
/// [`UserCopyError::PlanOverflow`] before any byte is copied), pass 2a
/// re-validates the stored plan against the live mapping
/// ([`validate_vspace_plan`]), and pass 2b executes the stored chunks
/// verbatim without consulting the translator again. Only the pointer
/// roles swap: in this direction each chunk's `dst_direct` field is the
/// direct-mapped source page and its `src_offset` field is the offset
/// into the kernel destination buffer. The plan builders are
/// direction-agnostic, so the same frozen geometry and fault labeling
/// (first chunk `Unmapped`, later chunks `BufferOverrun`) apply.
///
/// All-or-nothing semantics match the copy-to direction: a validation
/// fault leaves the kernel destination completely untouched, so the
/// caller never observes a torn prefix of the copied block.
///
/// Edit-lock hold (sec7 fix (a), the sec9 caller pattern): the syscall
/// caller acquires the page-table edit lock BEFORE the source-owner
/// THREADS lock and holds it across the whole `with_tcb_mut` section,
/// mirroring the `SYS_CALL`/`SYS_REPLY_RECV` wrapper shape, so EDIT is
/// held across pass 2a re-validation and the pass-2b copy loop. Every
/// user-space funnel edit (unmap, remap, protect) takes that same lock,
/// so no funnel mutation can land between re-validation and execution;
/// owner mutation, destruction, and reuse of the source space remain
/// excluded by the owner THREADS lock held across the copy.
///
/// Precondition (sec7 B1): callers MUST hold the edit lock, acquired
/// BEFORE the source-owner THREADS lock. Taking EDIT while holding
/// THREADS would close an AB-BA cycle against the shootdown sweep
/// (`EDIT -> THREADS` in `mark_inactive_threads_stale`). The sole
/// production caller (`SYS_TCB_CONFIGURE` arg copy-in, from the
/// caller's own address space) wraps accordingly; the copy path itself
/// takes no lock, allocates nothing, sleeps never, and issues no
/// shootdown.
pub fn copy_from_user_in_vspace(
    vspace_root: PhysAddr,
    user_ptr: u64,
    dst: &mut [u8],
) -> Result<(), UserCopyError> {
    validate_user_bounds(user_ptr, dst.len())?;
    if dst.is_empty() {
        return Ok(());
    }

    let vmm = PageTableManager::new_for_process(vspace_root);
    let translate = |vaddr: u64| vmm.translate(VirtAddr::new(vaddr)).map(|phys| phys.as_u64());

    // Pass 1: freeze chunk geometry + destinations into the bounded
    // stored plan (one translation per chunk; no byte copied on fault).
    let plan = build_vspace_plan(
        user_ptr,
        dst.len(),
        PAGE_SIZE,
        DIRECT_MAP_OFFSET,
        &translate,
    )?;

    // Pass 2a: re-check the stored plan against live mappings. Any
    // unmap/remap since pass 1 aborts here, before the first byte is
    // copied. The caller-held EDIT guard spans this re-check and the
    // copy loop, so no funnel edit can land between them.
    validate_vspace_plan(&plan, DIRECT_MAP_OFFSET, &translate)?;

    // Pass 2b: execute the stored plan verbatim; the translator is
    // not consulted again, so execution cannot be redirected. Roles
    // swap versus the copy-to direction: `dst_direct` is the source.
    for chunk in plan.chunks() {
        unsafe {
            core::ptr::copy_nonoverlapping(
                chunk.dst_direct as *const u8,
                dst.as_mut_ptr().add(chunk.src_offset),
                chunk.len,
            );
        }
    }

    Ok(())
}

pub fn validate_user_window(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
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
    let first_page = VirtAddr::new(user_ptr).align_down().as_u64();
    let mut page = first_page;
    let last_page = VirtAddr::new(end).align_down().as_u64();

    loop {
        if vmm.translate(VirtAddr::new(page)).is_none() {
            // Lane 7 sec11: quiet validator — no serial output here,
            // so this walk is safe to run under the caller-held EDIT
            // guard (the removed debug print would have taken SERIAL
            // under EDIT on exactly this fault path).
            // Lane 7 Wave-8: an unmapped head is an unmapped buffer; a
            // mapped head with an unmapped tail is a length overrun.
            return Err(if page == first_page {
                UserCopyError::Unmapped
            } else {
                UserCopyError::BufferOverrun
            });
        }
        if page == last_page {
            break;
        }
        page = page
            .checked_add(PAGE_SIZE)
            .ok_or(UserCopyError::RangeOverflow)?;
    }

    Ok(())
}

/// Validate a receive-output destination before dequeueing or matching IPC.
/// A zero destination intentionally means that the caller requested no output.
pub fn validate_optional_user_output(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    if user_ptr == 0 {
        return Ok(());
    }
    validate_user_window(user_ptr, len)
}
