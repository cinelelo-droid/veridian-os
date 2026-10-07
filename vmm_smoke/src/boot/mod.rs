//! Phase 30.3 — guest-boot artifact builders for the future Linux
//! runner (the `vmm` domain; DQ-30-3 keeps `vmm_smoke` as the vehicle
//! crate, DQ-30-7 fixes this location).
//!
//! Pure `no_std` byte builders — domain-side data emitters per P30-R6
//! (no device model, no instruction decoder, no Linux boot protocol in
//! the kernel; these run in the VMM domain, not ring 0). The host pin
//! suite `r30_3` exercises them against the checked-in Alpine payload;
//! correctness against a real `vmrun` entry is K-parked.
//!
//! Guest-physical layout (the `vmm_smoke`/`vmm` staging shape —
//! `BOOT-SPEC.md` §2 is the prose):
//!
//! | GPA            | Artifact                                      |
//! |----------------|-----------------------------------------------|
//! | `0x0000_7000`  | zero page (`struct boot_params`, 4 KiB)        |
//! | `0x0000_8000`  | kernel cmdline (NUL-terminated, ≤ 2048 B)      |
//! | `0x0000_9000`  | flat GDT image (4 descriptors, 32 B)           |
//! | `0x000F_0000`  | ACPI band -- RSDP/XSDT/FADT/MADT/DSDT/HPET     |
//! | `0x0010_0000`  | protected-mode kernel (code32_start)           |
//! | `ram_end`−initrd (4 KiB-aligned) | `initramfs.cpio`        |
//!
//! Low memory below the zero page is kept free for the VMM's own
//! staging scratch (the real-mode window the no-BIOS fork skips).

pub mod acpi;
pub mod bzimage;
pub mod consumer;
pub mod entry;
pub mod enumeration;
pub mod eoi_bus;
pub mod gdt;
pub mod hpet;
pub mod insn;
pub mod ioapic_guest;
pub mod pcihost;
pub mod pic;
pub mod pit;
pub mod rtc;
#[cfg(feature = "ext-smp-ipi")]
pub mod smp;
pub mod uart16550;
pub mod zeropage;

/// Zero page (`struct boot_params`) guest-physical address — RSI at
/// 32-bit entry (boot.rst: `%esi` holds `&boot_params`).
pub const ZPAGE_GPA: u32 = 0x0000_7000;
/// Kernel command-line buffer GPA (protocol ≥ 2.02 lets it live outside
/// the real-mode segment; above our staging window, below the kernel).
pub const CMDLINE_GPA: u32 = 0x0000_8000;
/// Flat GDT image GPA — GDTR.base at entry (boot.rst: `__BOOT_CS`=0x10,
/// `__BOOT_DS`=0x18 descriptors must be present when entering).
pub const GDT_GPA: u32 = 0x0000_9000;
/// ACPI band base — the e820 `[0xF0000, 0x100000)` reserved window; the
/// five-table emit lives here (see `acpi::layout`).
pub const ACPI_GPA: u32 = 0x000F_0000;
/// End of the ACPI reserved band (exclusive).
pub const ACPI_BAND_END: u64 = 0x0010_0000;
/// Protected-mode kernel load GPA — must equal the payload's
/// `code32_start` (verified `0x100000` on the checked-in Alpine image).
pub const KERNEL_GPA: u32 = 0x0010_0000;
/// Target guest RAM for the spec layout (128 MiB — the roadmap boot
/// target; the TCG ceiling is decided by the map-range lane, DQ-30-6).
pub const GUEST_RAM_SIZE: u64 = 0x0800_0000;

/// initrd placement rule (BOOT-SPEC.md §3): top-of-RAM, 4 KiB-aligned
/// down. Returns `None` when the payload does not fit or would cross
/// `initrd_addr_max` (the caller checks against the parsed header).
pub const fn initrd_gpa(ram_size: u64, initrd_len: u64) -> Option<u32> {
    if initrd_len == 0 || initrd_len > ram_size {
        return None;
    }
    let top = ram_size - initrd_len;
    let gpa = top & !0xFFFu64;
    if gpa > u32::MAX as u64 {
        return None;
    }
    Some(gpa as u32)
}
