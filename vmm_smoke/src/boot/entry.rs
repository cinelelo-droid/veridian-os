//! The 32-bit protected-mode entry contract as data — the CPU state
//! the VMM programs (via `SYS_VCPU_REGS` row 71 now, the A-30-1 sreg
//! block later) before the first `SYS_VCPU_RUN`. Per boot.rst "32-bit
//! Boot Protocol":
//!
//!   * paging disabled, protected mode on — `CR0 = PE` (bit 0);
//!   * `CS = __BOOT_CS(0x10)`, `DS/ES/SS = __BOOT_DS(0x18)` — flat
//!     descriptors in the emitted GDT (`boot::gdt`);
//!   * interrupts masked — `RFLAGS.IF = 0` (bit 1 is the always-1
//!     reserved bit);
//!   * `%rsi` = zero-page GPA (`boot::ZPAGE_GPA`);
//!   * `%rip` = `code32_start` — "the start address of the loaded
//!     32/64-bit kernel" (the bzImage's verified 0x100000);
//!   * `%ebx`, `%ebp`, `%edi` = 0.

use super::{GDT_GPA, KERNEL_GPA, ZPAGE_GPA};

/// `CR0.PE` — protection enable; paging stays off at 32-bit entry.
pub const CR0_PE: u64 = 1 << 0;
/// `EFER` at entry — no long-mode bits (32-bit protected mode).
pub const EFER_ENTRY: u64 = 0;
/// `RFLAGS` at entry — bit 1 reserved-always-1, IF=0.
pub const RFLAGS_ENTRY: u64 = 2;

/// The flat selectors (indices into `boot::gdt`'s image).
pub const BOOT_CS: u16 = super::gdt::BOOT_CS;
pub const BOOT_DS: u16 = super::gdt::BOOT_DS;

/// The record a VMM writes through the register/sreg doors at first
/// entry. All values are guest-state — never host state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryState {
    pub rip: u64,
    pub rsi: u64,
    pub cr0: u64,
    pub efer: u64,
    pub rflags: u64,
    pub cs: u16,
    pub ds: u16,
    pub es: u16,
    pub ss: u16,
    /// `lgdt` operand — the emitted image at `GDT_GPA`.
    pub gdtr_base: u64,
    pub gdtr_limit: u16,
    /// Cleared GPRs per the contract (rbx/rbp/rdi).
    pub rbx: u64,
    pub rbp: u64,
    pub rdi: u64,
}

/// The spec-layout entry state — RSI = zero-page GPA, RIP = the
/// payload's `code32_start` (pinned `KERNEL_GPA`), CR0.PE=1.
pub const fn protected_mode_entry() -> EntryState {
    EntryState {
        rip: KERNEL_GPA as u64,
        rsi: ZPAGE_GPA as u64,
        cr0: CR0_PE,
        efer: EFER_ENTRY,
        rflags: RFLAGS_ENTRY,
        cs: BOOT_CS,
        ds: BOOT_DS,
        es: BOOT_DS,
        ss: BOOT_DS,
        gdtr_base: GDT_GPA as u64,
        gdtr_limit: super::gdt::BOOT_GDT_LIMIT,
        rbx: 0,
        rbp: 0,
        rdi: 0,
    }
}
