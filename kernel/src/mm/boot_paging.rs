//! Pure policy helpers for retiring the bootloader's identity aliases.
//!
//! The boot image is relocated to a 2 MiB-aligned physical window and mapped
//! there by 2 MiB identity pages. Once the direct physical map is available,
//! those aliases are no longer needed: kernel execution uses the higher-half
//! mapping and boot data is reached through the direct map. Keeping the kernel
//! window identity-mapped would leave a second, writable route to kernel text.

pub const IDENTITY_MAP_END: u64 = 1 << 32;
pub const HUGE_PAGE_SIZE: u64 = 2 * 1024 * 1024;

const PRESENT: u64 = 1 << 0;
const HUGE_PAGE: u64 = 1 << 7;
const NO_EXECUTE: u64 = 1 << 63;
const PTE_ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
const PD_ENTRIES: usize = 512;

/// The contiguous run of 2 MiB identity leaves that alias the kernel window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdentityAliasRange {
    first_huge: usize,
    huge_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityAliasError {
    UnalignedBase,
    InvalidLength,
    AddressOverflow,
    OutsideIdentityMap,
    InvalidPdptIndex,
    UnexpectedEntry {
        pdpt_index: usize,
        pd_index: usize,
        entry: u64,
        expected_phys: u64,
    },
}

impl IdentityAliasRange {
    /// Describe the identity leaves for an aligned, huge-page-sized kernel
    /// window. The length contract matches `KernelWindow::byte_len()`.
    pub fn new(kernel_phys: u64, window_bytes: u64) -> Result<Self, IdentityAliasError> {
        if kernel_phys % HUGE_PAGE_SIZE != 0 {
            return Err(IdentityAliasError::UnalignedBase);
        }
        if window_bytes == 0 || window_bytes % HUGE_PAGE_SIZE != 0 {
            return Err(IdentityAliasError::InvalidLength);
        }
        let end = kernel_phys
            .checked_add(window_bytes)
            .ok_or(IdentityAliasError::AddressOverflow)?;
        if end > IDENTITY_MAP_END {
            return Err(IdentityAliasError::OutsideIdentityMap);
        }

        let first_huge = (kernel_phys / HUGE_PAGE_SIZE) as usize;
        let huge_count = (window_bytes / HUGE_PAGE_SIZE) as usize;
        Ok(Self {
            first_huge,
            huge_count,
        })
    }

    /// PDPT indices containing at least one aliased 2 MiB leaf.
    pub fn pdpt_indices(&self) -> core::ops::Range<usize> {
        let first = self.first_huge / PD_ENTRIES;
        let end = (self.first_huge + self.huge_count).div_ceil(PD_ENTRIES);
        first..end
    }

    /// PD-entry indices aliased within one identity PDPT's 1 GiB region.
    pub fn pd_indices(
        &self,
        pdpt_index: usize,
    ) -> Result<core::ops::Range<usize>, IdentityAliasError> {
        if pdpt_index >= PD_ENTRIES {
            return Err(IdentityAliasError::InvalidPdptIndex);
        }
        let table_first = pdpt_index * PD_ENTRIES;
        let alias_end = self.first_huge + self.huge_count;
        let first = (self.first_huge.max(table_first) - table_first).min(PD_ENTRIES);
        let end = (alias_end.max(table_first) - table_first).min(PD_ENTRIES);
        Ok(first..end.max(first))
    }

    /// Remove this range from one identity page directory.
    ///
    /// Every non-empty target must already be the expected present 2 MiB
    /// mapping. Validation completes before mutation, so an unexpected entry
    /// cannot cause a partial clear within this page directory. Empty entries
    /// are accepted to make the operation idempotent.
    pub fn clear_pd_aliases(
        &self,
        pd: &mut [u64; PD_ENTRIES],
        pdpt_index: usize,
    ) -> Result<usize, IdentityAliasError> {
        let indices = self.pd_indices(pdpt_index)?;
        for pd_index in indices.clone() {
            let entry = pd[pd_index];
            if entry == 0 {
                continue;
            }
            let expected_phys = (pdpt_index * PD_ENTRIES + pd_index) as u64 * HUGE_PAGE_SIZE;
            if entry & PTE_ADDR_MASK != expected_phys
                || entry & (PRESENT | HUGE_PAGE) != (PRESENT | HUGE_PAGE)
            {
                return Err(IdentityAliasError::UnexpectedEntry {
                    pdpt_index,
                    pd_index,
                    entry,
                    expected_phys,
                });
            }
        }

        let mut removed = 0;
        for pd_index in indices {
            if pd[pd_index] != 0 {
                pd[pd_index] = 0;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

/// Add NX to a present identity leaf while preserving its physical address and
/// all other flags. Non-leaf and non-present entries are left untouched.
pub const fn nx_identity_leaf(entry: u64) -> u64 {
    if entry & (PRESENT | HUGE_PAGE) == (PRESENT | HUGE_PAGE) {
        entry | NO_EXECUTE
    } else {
        entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEAF_FLAGS: u64 = PRESENT | (1 << 1) | HUGE_PAGE | (1 << 5);

    fn filled_pds() -> [[u64; PD_ENTRIES]; 2] {
        let mut pds = [[0; PD_ENTRIES]; 2];
        for (pdpt_index, pd) in pds.iter_mut().enumerate() {
            for (pd_index, entry) in pd.iter_mut().enumerate() {
                *entry = (pdpt_index * PD_ENTRIES + pd_index) as u64 * HUGE_PAGE_SIZE | LEAF_FLAGS;
            }
        }
        pds
    }

    #[test]
    fn describes_the_typical_2_mib_kernel_window() {
        let aliases = IdentityAliasRange::new(0x20_0000, 108 << 20).unwrap();
        assert_eq!(aliases.pdpt_indices(), 0..1);
        assert_eq!(aliases.pd_indices(0).unwrap(), 1..55);
        assert_eq!(aliases.pd_indices(1).unwrap(), 0..0);
        assert_eq!(
            aliases.pd_indices(PD_ENTRIES),
            Err(IdentityAliasError::InvalidPdptIndex)
        );
        assert_eq!(
            aliases.clear_pd_aliases(&mut filled_pds()[0], 0).unwrap(),
            54
        );
    }

    #[test]
    fn clears_only_the_kernel_aliases_across_a_pdpt_boundary() {
        let aliases = IdentityAliasRange::new(1020 << 20, 8 << 20).unwrap();
        assert_eq!(aliases.pdpt_indices(), 0..2);
        assert_eq!(aliases.pd_indices(0).unwrap(), 510..512);
        assert_eq!(aliases.pd_indices(1).unwrap(), 0..2);

        let mut pds = filled_pds();
        let before_pd0 = pds[0][509];
        let before_pd1 = pds[1][2];
        assert_eq!(aliases.clear_pd_aliases(&mut pds[0], 0).unwrap(), 2);
        assert_eq!(aliases.clear_pd_aliases(&mut pds[1], 1).unwrap(), 2);
        assert_eq!(pds[0][509], before_pd0);
        assert_eq!(pds[1][2], before_pd1);
        assert_eq!(pds[0][510], 0);
        assert_eq!(pds[0][511], 0);
        assert_eq!(pds[1][0], 0);
        assert_eq!(pds[1][1], 0);
        assert_eq!(aliases.clear_pd_aliases(&mut pds[0], 0).unwrap(), 0);
        assert_eq!(aliases.clear_pd_aliases(&mut pds[1], 1).unwrap(), 0);
    }

    #[test]
    fn rejects_invalid_or_non_identity_windows() {
        assert_eq!(
            IdentityAliasRange::new(0x20_1000, 2 << 20),
            Err(IdentityAliasError::UnalignedBase)
        );
        assert_eq!(
            IdentityAliasRange::new(0x20_0000, 0),
            Err(IdentityAliasError::InvalidLength)
        );
        assert_eq!(
            IdentityAliasRange::new(0x20_0000, 4096),
            Err(IdentityAliasError::InvalidLength)
        );
        assert_eq!(
            IdentityAliasRange::new(u64::MAX - (2 << 20) + 1, 2 << 20),
            Err(IdentityAliasError::AddressOverflow)
        );
        assert_eq!(
            IdentityAliasRange::new(IDENTITY_MAP_END - (2 << 20), 4 << 20),
            Err(IdentityAliasError::OutsideIdentityMap)
        );
        assert!(IdentityAliasRange::new(IDENTITY_MAP_END - (2 << 20), 2 << 20).is_ok());
    }

    #[test]
    fn unexpected_entry_is_rejected_before_any_mutation() {
        let aliases = IdentityAliasRange::new(0x20_0000, 4 << 20).unwrap();
        let mut pd = filled_pds()[0];
        let first = pd[1];
        pd[2] = 0x60_0000 | LEAF_FLAGS;
        let second = pd[2];
        assert!(matches!(
            aliases.clear_pd_aliases(&mut pd, 0),
            Err(IdentityAliasError::UnexpectedEntry {
                pdpt_index: 0,
                pd_index: 2,
                ..
            })
        ));
        assert_eq!(pd[1], first);
        assert_eq!(pd[2], second);
    }

    #[test]
    fn nx_policy_preserves_leaf_address_and_flags() {
        let leaf = 0x20_0000 | LEAF_FLAGS;
        assert_eq!(nx_identity_leaf(leaf), leaf | NO_EXECUTE);
        let table = 0x20_0000 | PRESENT | (1 << 1);
        assert_eq!(nx_identity_leaf(table), table);
        let absent = HUGE_PAGE;
        assert_eq!(nx_identity_leaf(absent), absent);
    }
}
