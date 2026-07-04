//! # User Memory Copy Helpers
//!
//! Validates user pointers before copying to/from kernel buffers.
//! This avoids blind dereferences of Ring 3 pointers in syscall handlers.

use crate::mm::address::{DIRECT_MAP_OFFSET, PAGE_SIZE, PhysAddr, VirtAddr};
use crate::mm::vmm::{PageTableManager, active_pml4};

/// Highest canonical user virtual address in 48-bit x86_64 VA mode.
const USER_CANONICAL_TOP: u64 = 0x0000_7FFF_FFFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserCopyError {
    /// Pointer range overflows `u64`.
    RangeOverflow,
    /// Pointer range is not in canonical lower-half user space.
    NotUserRange,
    /// One or more pages in the range are not mapped in the active user VSpace.
    Unmapped,
}

impl core::fmt::Display for UserCopyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::RangeOverflow => write!(f, "user pointer range overflow"),
            Self::NotUserRange => write!(f, "pointer is outside canonical user range"),
            Self::Unmapped => write!(f, "user pointer range is not fully mapped"),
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
            "lea rdx, [rip + 2f]",
            "mov gs:[16], rdx",

            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
            "rep movsb",

            "mov qword ptr gs:[16], 0",
            "jmp 3f",

            "2:",
            "mov rax, 1",
            "mov qword ptr gs:[16], 0",

            "3:",
            src = in(reg) user_ptr,
            dst = in(reg) dst_ptr,
            len = in(reg) len,
            out("rax") error,
            out("rdx") _,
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
            "lea rdx, [rip + 2f]",
            "mov gs:[16], rdx",

            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
            "rep movsb",

            "mov qword ptr gs:[16], 0",
            "jmp 3f",

            "2:",
            "mov rax, 1",
            "mov qword ptr gs:[16], 0",

            "3:",
            src = in(reg) src_ptr,
            dst = in(reg) user_ptr,
            len = in(reg) len,
            out("rax") error,
            out("rdx") _,
            out("rcx") _, out("rsi") _, out("rdi") _,
        );
    }

    if error != 0 {
        Err(UserCopyError::Unmapped)
    } else {
        Ok(())
    }
}

/// Copy bytes from a kernel buffer into a user pointer in an explicit VSpace.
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
    let mut copied = 0usize;

    while copied < src.len() {
        let vaddr = user_ptr
            .checked_add(copied as u64)
            .ok_or(UserCopyError::RangeOverflow)?;
        let phys = vmm
            .translate(VirtAddr::new(vaddr))
            .ok_or(UserCopyError::Unmapped)?;
        let page_remaining = PAGE_SIZE as usize - (vaddr as usize & (PAGE_SIZE as usize - 1));
        let chunk_len = core::cmp::min(page_remaining, src.len() - copied);
        let dst = (phys.as_u64() + DIRECT_MAP_OFFSET) as *mut u8;

        unsafe {
            core::ptr::copy_nonoverlapping(src.as_ptr().add(copied), dst, chunk_len);
        }

        copied += chunk_len;
    }

    Ok(())
}

fn validate_user_window(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    validate_user_bounds(user_ptr, len)?;
    if len == 0 {
        return Ok(());
    }

    // Validate that every page in range is mapped in the active address space.
    let vmm = PageTableManager::new_for_process(active_pml4());
    let end = user_ptr + len as u64 - 1;
    let mut page = VirtAddr::new(user_ptr).align_down().as_u64();
    let last_page = VirtAddr::new(end).align_down().as_u64();

    loop {
        if vmm.translate(VirtAddr::new(page)).is_none() {
            crate::serial_println!(
                "[DEBUG USERCOPY] Translation failed for page {:#x} in PML4 {}",
                page,
                active_pml4()
            );
            return Err(UserCopyError::Unmapped);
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

fn validate_user_bounds(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    if len == 0 {
        return Ok(());
    }

    let end = user_ptr
        .checked_add(len as u64 - 1)
        .ok_or(UserCopyError::RangeOverflow)?;

    // Enforce lower canonical half for user pointers.
    if user_ptr > USER_CANONICAL_TOP || end > USER_CANONICAL_TOP {
        return Err(UserCopyError::NotUserRange);
    }

    // Defense-in-depth: ensure pointers never cross into kernel direct map.
    if user_ptr >= DIRECT_MAP_OFFSET || end >= DIRECT_MAP_OFFSET {
        return Err(UserCopyError::NotUserRange);
    }

    Ok(())
}
