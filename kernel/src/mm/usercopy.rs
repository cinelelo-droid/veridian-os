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

/// Copy bytes from a kernel buffer into a user pointer in an explicit VSpace.
///
/// All-or-nothing semantics (Wave-9, Lane 7): unlike the pre-fix loop,
/// which wrote each page chunk before translating the next and could
/// leave a written prefix behind a generic failure, this entry point
/// first validates the whole window with [`validate_vspace_copy`] —
/// every page translated, every direct-map address overflow-checked —
/// and only then copies. A validation fault therefore leaves the
/// destination completely untouched. This matches the active-space
/// contract of [`copy_to_user`]/[`copy_from_user`] (validate the full
/// window, then copy) and the expectations of the sole caller chain
/// (`write_recv_output_to_vspace`): on failure the caller logs the
/// error and wakes the receiver anyway, so a coherent untouched buffer
/// is strictly safer than a torn `RecvOutput` prefix.
///
/// Residual TOCTOU, identical to the active-space paths: if the target
/// VSpace is mutated between the validation pass and the copy pass,
/// the copy pass re-walks with the same pure helper and surfaces the
/// fault as an error. Both production callers hold the peer's THREADS
/// lock across the copy, which excludes concurrent unmapping.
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

    // Pass 1: validate the full window; no byte is written on fault.
    validate_vspace_copy(user_ptr, src.len(), PAGE_SIZE, DIRECT_MAP_OFFSET, &translate)?;

    // Pass 2: copy chunk by chunk using the same pure walk.
    let mut copied = 0usize;
    while copied < src.len() {
        let chunk = next_vspace_chunk(
            user_ptr,
            src.len(),
            copied,
            PAGE_SIZE,
            DIRECT_MAP_OFFSET,
            &translate,
        )?
        .expect("chunk validated in pass 1");
        unsafe {
            core::ptr::copy_nonoverlapping(
                src.as_ptr().add(chunk.src_offset),
                chunk.dst_direct as *mut u8,
                chunk.len,
            );
        }
        copied += chunk.len;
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
            crate::serial_println!(
                "[DEBUG USERCOPY] Translation failed for page {:#x} in PML4 {}",
                page,
                active_pml4()
            );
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
