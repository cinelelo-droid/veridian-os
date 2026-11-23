pub const HANDOFF_TRAMPOLINE_CODE: [u8; 12] = [
    0x48, 0x0f, 0x22, 0xdf, // mov cr3, rdi
    0x48, 0x89, 0xd4, // mov rsp, rdx
    0x48, 0x89, 0xcf, // mov rdi, rcx
    0xff, 0xe6, // jmp rsi
];

const PRESENT: u64 = 1 << 0;
const WRITABLE: u64 = 1 << 1;
const NO_EXECUTE: u64 = 1 << 63;
const IDENTITY_MAP_END: u64 = 1 << 32;
const PAGE_SIZE: u64 = 4096;

pub fn identity_4k_location(phys: u64) -> Option<(usize, usize, usize)> {
    if phys >= IDENTITY_MAP_END || phys % PAGE_SIZE != 0 {
        return None;
    }
    Some((
        (phys >> 30) as usize,
        ((phys >> 21) & 0x1ff) as usize,
        ((phys >> 12) & 0x1ff) as usize,
    ))
}

pub fn identity_4k_entry(phys: u64, trampoline_phys: u64) -> u64 {
    assert_eq!(phys % PAGE_SIZE, 0);
    assert_eq!(trampoline_phys % PAGE_SIZE, 0);
    let flags = if phys == trampoline_phys {
        PRESENT
    } else {
        PRESENT | WRITABLE | NO_EXECUTE
    };
    phys | flags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trampoline_switches_cr3_before_loading_kernel_arguments() {
        assert_eq!(
            HANDOFF_TRAMPOLINE_CODE,
            [
                0x48, 0x0f, 0x22, 0xdf, 0x48, 0x89, 0xd4, 0x48, 0x89, 0xcf, 0xff, 0xe6
            ]
        );
    }

    #[test]
    fn identity_locations_cover_the_low_four_gib() {
        assert_eq!(identity_4k_location(0), Some((0, 0, 0)));
        assert_eq!(identity_4k_location(0x3fff_f000), Some((0, 511, 511)));
        assert_eq!(identity_4k_location(0x4000_0000), Some((1, 0, 0)));
        assert_eq!(identity_4k_location(0xffff_f000), Some((3, 511, 511)));
        assert_eq!(identity_4k_location(1 << 32), None);
        assert_eq!(identity_4k_location(1), None);
    }

    #[test]
    fn only_the_trampoline_page_is_executable_and_read_only() {
        let trampoline = 0x1234_5000;
        let trampoline_entry = identity_4k_entry(trampoline, trampoline);
        assert_eq!(
            trampoline_entry & (PRESENT | WRITABLE | NO_EXECUTE),
            PRESENT
        );
        assert_eq!(trampoline_entry & 0x000f_ffff_ffff_f000, trampoline);

        for phys in [0, 0x1234_4000, 0x1234_6000] {
            let entry = identity_4k_entry(phys, trampoline);
            assert_eq!(
                entry & (PRESENT | WRITABLE | NO_EXECUTE),
                PRESENT | WRITABLE | NO_EXECUTE
            );
            assert_eq!(entry & 0x000f_ffff_ffff_f000, phys);
        }
    }
}
