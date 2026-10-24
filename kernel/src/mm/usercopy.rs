//! # User Memory Copy Helpers
//!
//! Validates user pointers before copying to/from kernel buffers.
//! This avoids blind dereferences of Ring 3 pointers in syscall handlers.
//!
//! F-1b (SMAP): `copy_from_user` / `copy_to_user` are the ONLY places ring 0
//! dereferences a user VA. Each `rep movsb` is bracketed by `stac`/`clac`
//! (runtime-gated on `cpu_hardening::smap_active()`), with `clac` on both the
//! success and the fault-recovery exit. `copy_to_user_in_vspace` writes via
//! the kernel direct map and needs no `stac`. Any other ring-0 access to a
//! user page faults under CR4.SMAP — by design.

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
    /// Physical address plus `DIRECT_MAP_OFFSET` overflows the canonical range.
    DirectMapOverflow,
}

impl core::fmt::Display for UserCopyError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::RangeOverflow => write!(f, "user pointer range overflow"),
            Self::NotUserRange => write!(f, "pointer is outside canonical user range"),
            Self::Unmapped => write!(f, "user pointer range is not fully mapped"),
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

    let smap = u32::from(crate::arch::x86_64::cpu_hardening::smap_active());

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

            // F-1b SMAP: open the user-access window (AC=1) only inside
            // the recovery window, right before the copy. `stac`/`clac`
            // #UD without SMAP, hence the runtime gate.
            "test {smap:e}, {smap:e}",
            "jz 6f",
            "stac",
            "6:",
            "5:",
            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
            "rep movsb",

            "2:",
            "test {smap:e}, {smap:e}",
            "jz 7f",
            "clac",
            "7:",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",
            "jmp 4f",

            "3:",
            // Recovery: the #PF/#GP handler already cleared AC in the
            // redirected frame; clac again so the fault path can never
            // return to Rust with user access open.
            "test {smap:e}, {smap:e}",
            "jz 8f",
            "clac",
            "8:",
            "mov rax, 1",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",

            "4:",
            src = in(reg) user_ptr,
            dst = in(reg) dst_ptr,
            len = in(reg) len,
            smap = in(reg) smap,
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
    validate_user_window_write(user_ptr, src.len())?;
    if src.is_empty() {
        return Ok(());
    }

    let mut error: u64 = 0;
    let len = src.len();
    let src_ptr = src.as_ptr();

    let smap = u32::from(crate::arch::x86_64::cpu_hardening::smap_active());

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

            // F-1b SMAP: open the user-access window (AC=1) only inside
            // the recovery window, right before the copy. `stac`/`clac`
            // #UD without SMAP, hence the runtime gate.
            "test {smap:e}, {smap:e}",
            "jz 6f",
            "stac",
            "6:",
            "5:",
            "mov rcx, {len}",
            "mov rsi, {src}",
            "mov rdi, {dst}",
            "rep movsb",

            "2:",
            "test {smap:e}, {smap:e}",
            "jz 7f",
            "clac",
            "7:",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",
            "jmp 4f",

            "3:",
            // Recovery: the #PF/#GP handler already cleared AC in the
            // redirected frame; clac again so the fault path can never
            // return to Rust with user access open.
            "test {smap:e}, {smap:e}",
            "jz 8f",
            "clac",
            "8:",
            "mov rax, 1",
            "mov qword ptr gs:[16], 0",
            "mov qword ptr gs:[96], 0",
            "mov qword ptr gs:[104], 0",

            "4:",
            src = in(reg) src_ptr,
            dst = in(reg) user_ptr,
            len = in(reg) len,
            smap = in(reg) smap,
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

    // L13-2: the receiver's VSpace is foreign — it can die mid-IPC while
    // this walk is live. Pin the registry record so a concurrent
    // destroy/sweep cannot free the page tables between the liveness
    // proof and each translate; a refused pin means dead or tearing
    // down — nothing to copy into, report Unmapped.
    if !crate::mm::vmm::pin_vspace_walk(vspace_root) {
        return Err(UserCopyError::Unmapped);
    }
    let vmm = PageTableManager::new_for_process(vspace_root);
    let mut copied = 0usize;
    let mut outcome = Ok(());

    while copied < src.len() {
        let vaddr = match user_ptr.checked_add(copied as u64) {
            Some(v) => v,
            None => {
                outcome = Err(UserCopyError::RangeOverflow);
                break;
            }
        };
        let page_remaining = PAGE_SIZE as usize - (vaddr as usize & (PAGE_SIZE as usize - 1));
        let chunk_len = core::cmp::min(page_remaining, src.len() - copied);
        // Hark F-2: translate + direct-map write run inside ONE copy-out
        // window (`vmm::direct_map_copyout_window`, interrupts off). Every
        // leaf clear (`unmap_page`) waits for an open window on this root
        // before its caller may reclaim the frame, so a receiver sibling
        // on another CPU cannot unmap + free (PMM / untyped reclaim) the
        // page between our translate and our write. A window that opens
        // after the clear sees the empty PTE and fails closed below.
        let step = crate::mm::vmm::direct_map_copyout_window(vspace_root, || {
            // SEC-15: the write below goes through the DIRECT MAP — a kernel
            // mapping — so the target PTE's own U/S and R/W bits are NOT
            // enforced by hardware here (unlike the active-VSpace `rep movsb`
            // paths, where CR0.WP faults a read-only page). Require an
            // effective USER+WRITABLE walk or a caller could name a read-only
            // (e.g. shared-RO frame) or supervisor-only user-half page and the
            // kernel would write straight through its direct-map alias.
            let phys = match vmm.translate_user(VirtAddr::new(vaddr), true) {
                Some(p) => p,
                None => return Err(UserCopyError::Unmapped),
            };
            let dst = match phys
                .as_u64()
                .checked_add(DIRECT_MAP_OFFSET)
            {
                Some(a) => a as *mut u8,
                None => return Err(UserCopyError::DirectMapOverflow),
            };
            crate::mm::vmm::f2_copyout_injection_delay();
            unsafe {
                core::ptr::copy_nonoverlapping(src.as_ptr().add(copied), dst, chunk_len);
            }
            Ok(())
        });
        match step {
            Some(Ok(())) => {}
            Some(Err(err)) => {
                outcome = Err(err);
                break;
            }
            None => {
                outcome = Err(UserCopyError::Unmapped);
                break;
            }
        }

        copied += chunk_len;
    }

    crate::mm::vmm::unpin_vspace_walk(vspace_root);
    outcome
}

/// Shared page-range walk for `validate_user_window{,_write}`.
///
/// SEC-15 (zc-ptr residual): presence alone is NOT authority. The
/// `rep movsb` copies below dereference user VAs as supervisor; without
/// SMAP the U/S bit never blocks a supervisor access, and the R/W bit
/// blocks supervisor writes only when CR0.WP is set — a firmware state
/// this kernel must not assume. Every page in the range therefore has
/// to satisfy an effective-permission walk: USER always (a
/// supervisor-only user-half page must never be read into a syscall
/// result or written behind the caller's back), plus WRITABLE when the
/// copy produces bytes for the user.
fn validate_user_window_perms(
    user_ptr: u64,
    len: usize,
    for_write: bool,
) -> Result<(), UserCopyError> {
    validate_user_bounds(user_ptr, len).map_err(UserCopyError::from)?;
    if len == 0 {
        return Ok(());
    }

    // Validate that every page in range is mapped — with the required
    // effective permissions — in the active address space.
    // `validate_user_bounds` already proved this addition does not overflow,
    // but we recompute it with `checked_add` to keep the local D10 invariant.
    let vmm = PageTableManager::new_for_process(active_pml4());
    let end = user_ptr
        .checked_add((len - 1) as u64)
        .ok_or(UserCopyError::RangeOverflow)?;
    let mut page = VirtAddr::new(user_ptr).align_down().as_u64();
    let last_page = VirtAddr::new(end).align_down().as_u64();

    loop {
        if vmm
            .translate_user(VirtAddr::new(page), for_write)
            .is_none()
        {
            // Hark F-5(d): the kernel log is ring-3 readable
            // (SYS_KLOG_READ), so the page-table root's PHYSICAL address
            // is only printed on an opt-in `usercopy-debug` build. The
            // user VA and direction are the caller's own data.
            #[cfg(feature = "usercopy-debug")]
            crate::serial_println!(
                "[DEBUG USERCOPY] Translation/perms failed for page {:#x} in PML4 {} (write={})",
                page,
                active_pml4(),
                for_write
            );
            #[cfg(not(feature = "usercopy-debug"))]
            crate::serial_println!(
                "[DEBUG USERCOPY] Translation/perms failed for page {:#x} (write={})",
                page,
                for_write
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

/// Validate a user READ window (e.g. `copy_from_user` source): canonical,
/// non-overflowing, and every page effectively USER-accessible.
pub fn validate_user_window(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    validate_user_window_perms(user_ptr, len, false)
}

/// Validate a user WRITE window (e.g. `copy_to_user` destination):
/// canonical, non-overflowing, every page effectively USER+WRITABLE.
pub fn validate_user_window_write(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    validate_user_window_perms(user_ptr, len, true)
}

/// Validate a receive-output destination before dequeueing or matching IPC.
/// A zero destination intentionally means that the caller requested no output.
pub fn validate_optional_user_output(user_ptr: u64, len: usize) -> Result<(), UserCopyError> {
    if user_ptr == 0 {
        return Ok(());
    }
    validate_user_window_write(user_ptr, len)
}
