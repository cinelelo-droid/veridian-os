//! Shared layout + asm helpers for the in-image test twin payloads.
//!
//! Moved verbatim out of `init/src/main.rs` by wave-a-c2 (Track U Wave A
//! step 2). The shmem queue/buffer structs are the ABI layout the payloads
//! and init's staging/validate legs share over the shared frames.

#[repr(C)]
pub struct AtomicVolatileU64(u64);

impl AtomicVolatileU64 {
    #[inline(always)]
    pub fn load(&self, _order: core::sync::atomic::Ordering) -> u64 {
        let val: u64;
        unsafe {
            core::arch::asm!(
                "mov {}, [{}]",
                out(reg) val,
                in(reg) &self.0,
                options(nostack, preserves_flags, readonly)
            );
        }
        val
    }

    #[inline(always)]
    pub fn store(&self, val: u64, _order: core::sync::atomic::Ordering) {
        unsafe {
            core::arch::asm!(
                "mov [{}], {}",
                in(reg) &self.0,
                in(reg) val,
                options(nostack, preserves_flags)
            );
        }
    }
}

#[inline(always)]
pub unsafe fn asm_read_u64(ptr: *const u64) -> u64 {
    let val: u64;
    unsafe {
        core::arch::asm!(
            "mov {}, [{}]",
            out(reg) val,
            in(reg) ptr,
            options(nostack, preserves_flags, readonly)
        );
    }
    val
}

#[inline(always)]
pub unsafe fn asm_write_u64(ptr: *mut u64, val: u64) {
    unsafe {
        core::arch::asm!(
            "mov [{}], {}",
            in(reg) ptr,
            in(reg) val,
            options(nostack, preserves_flags)
        );
    }
}

#[inline(always)]
pub unsafe fn asm_read_u32(ptr: *const u32) -> u32 {
    let val: u32;
    unsafe {
        core::arch::asm!(
            "mov {:e}, [{}]",
            out(reg) val,
            in(reg) ptr,
            options(nostack, preserves_flags, readonly)
        );
    }
    val
}

#[inline(always)]
pub unsafe fn asm_write_u32(ptr: *mut u32, val: u32) {
    unsafe {
        core::arch::asm!(
            "mov [{}], {:e}",
            in(reg) ptr,
            in(reg) val,
            options(nostack, preserves_flags)
        );
    }
}

#[inline(always)]
pub unsafe fn asm_read_u8(ptr: *const u8) -> u8 {
    let val: u8;
    unsafe {
        core::arch::asm!(
            "mov {}, [{}]",
            out(reg_byte) val,
            in(reg) ptr,
            options(nostack, preserves_flags, readonly)
        );
    }
    val
}

#[inline(always)]
pub unsafe fn asm_write_u8(ptr: *mut u8, val: u8) {
    unsafe {
        core::arch::asm!(
            "mov [{}], {}",
            in(reg) ptr,
            in(reg_byte) val,
            options(nostack, preserves_flags)
        );
    }
}

#[repr(C)]
pub struct ShmemQueue {
    pub write_idx: AtomicVolatileU64,
    pub read_idx: AtomicVolatileU64,
    pub data: [u64; 128],
}

#[repr(C)]
pub struct SharedBuffer {
    pub p2c: ShmemQueue,
    pub c2p: ShmemQueue,
}

#[repr(C)]
pub struct KbSharedBuffer {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub pixel_format: u32,
    pub queue: ShmemQueue,
}
