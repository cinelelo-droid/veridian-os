//! Phase 22.4 — F-22-11 corrective pins (RFLAGS smuggling).
//!
//! The defect: `IA32_FMASK = 0x200` masked only IF. A Ring-3 `std`
//! (DF=1) crossed `syscall` into the kernel, where `copy_from_user`'s
//! `rep movsb` ran backwards — writing *below* the kernel destination
//! buffer (kernel-memory corruption primitive via SYS_SEND/SYS_CALL
//! extra-words, SYS_PRINT, SYS_POLICY_INJECT). TF=1 produced a
//! `#DB`-per-instruction livelock. The IDT door compounded it: hardware
//! interrupt delivery clears TF/NT/RF but NOT DF, so `cld` in
//! `syscall_entry` alone does not cover `isr_common_stub`.
//!
//! The ratified fix (22.4a):
//!   - `IA32_FMASK = 0x47700` = IF|TF|DF|IOPL|NT|AC (NOT the audit's
//!     arithmetically-wrong `0x6400`, which omits IF);
//!   - `cld` as the first instruction of `syscall_entry`;
//!   - `cld` in `isr_common_stub` immediately after the conditional
//!     `swapgs` label, before the register pushes.
//!
//! Mutation criteria: dropping any of DF/TF/NT/IF from the FMASK
//! literal, or deleting either `cld`, fails a pin.

#[cfg(test)]
mod tests {
    use crate::source_pins::read_anchor;

    const SYSCALL_RS: &str = "kernel/src/arch/x86_64/syscall.rs";
    const IDT_RS: &str = "kernel/src/arch/x86_64/idt.rs";

    /// The FMASK literal present in init_core and carrying every
    /// required bit: IF 0x200 | TF 0x100 | DF 0x400 | IOPL 0x3000 |
    /// NT 0x4000 | AC 0x40000 = 0x47700.
    #[test]
    fn fmask_covers_df_tf_nt() {
        let src = read_anchor(SYSCALL_RS);
        let flat: String = src.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            flat.contains("letfmask=0x47700"),
            "IA32_FMASK must be 0x47700 (IF|TF|DF|IOPL|NT|AC) — the audit's \
             0x6400 omits IF; the pre-fix 0x200 masked IF only"
        );
        // Bit-level proof, not just literal match.
        const FMASK: u64 = 0x47700;
        for (bit, name) in [
            (0x0200u64, "IF"),
            (0x0100, "TF"),
            (0x0400, "DF"),
            (0x3000, "IOPL"),
            (0x4000, "NT"),
            (0x40000, "AC"),
        ] {
            assert_eq!(FMASK & bit, bit, "FMASK missing {name}");
        }
    }

    /// `cld` is the FIRST instruction of `syscall_entry` (before swapgs
    /// or any push) — DF hygiene must not depend on the MSR alone.
    #[test]
    fn syscall_entry_starts_with_cld() {
        let src = read_anchor(SYSCALL_RS);
        let start = src
            .find("fn syscall_entry")
            .expect("syscall_entry missing");
        let body = &src[start..];
        let naked = body.find("naked_asm!").expect("naked_asm missing");
        let after = &body[naked..];
        // First instruction string in the naked block.
        let first_inst = after
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with('"'))
            .expect("no instructions in syscall_entry");
        assert!(
            first_inst.contains("cld"),
            "syscall_entry's first instruction must be `cld` (F-22-11), \
             found: {first_inst}"
        );
    }

    /// `cld` in `isr_common_stub` right after the conditional-swapgs
    /// label — the IDT door the audit missed (hardware clears TF/NT/RF
    /// on delivery but NOT DF).
    #[test]
    fn isr_common_stub_clears_df_after_swapgs_branch() {
        let src = read_anchor(IDT_RS);
        let start = src
            .find("fn isr_common_stub")
            .expect("isr_common_stub missing");
        let body = &src[start..];
        // Locate the swapgs branch: "swapgs", then the "1:" label, then
        // the first instruction must be cld before any push.
        let swapgs = body.find("\"swapgs\"").expect("swapgs missing");
        let after = &body[swapgs..];
        let label = after.find("\"1:\"").expect("1: label missing");
        let after_label = &after[label..];
        let first_inst = after_label
            .lines()
            .map(str::trim)
            .skip(1) // the "1:" line itself
            .find(|l| l.starts_with('"') && !l.starts_with("\"1:"))
            .expect("no instruction after 1: label");
        assert!(
            first_inst.contains("cld"),
            "isr_common_stub must `cld` immediately after the swapgs \
             branch label (F-22-11 IDT door), found: {first_inst}"
        );
        // …and before any push.
        let push_pos = after_label.find("\"push").unwrap_or(usize::MAX);
        let cld_pos = after_label.find("\"cld\"").expect("cld missing");
        assert!(
            cld_pos < push_pos,
            "cld must precede the register pushes in isr_common_stub"
        );
    }
}
