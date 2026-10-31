//! Transactional page-table tests over the production `iommu::table` module.
//! Only table memory (read/write/allocate) is a double.

use std::collections::BTreeMap;

use crate::iommu_contract::amd_encoding;
use crate::iommu_contract::domain::DmaPerms;
use crate::iommu_contract::error::IommuError;
use crate::iommu_contract::table::{
    AmdPtCodec, IntelSlptCodec, MAX_OPERATION_PAGES, TableCodec, TableMemory, map_range, read_leaf,
    unmap_range,
};

const PAGE: u64 = 0x1000;
const ROOT: u64 = 0x1000;
const ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;

struct FakeTableMemory {
    pages: BTreeMap<u64, Box<[u64; 512]>>,
    next_alloc: u64,
    capacity: usize,
    reads: usize,
    writes: usize,
    allocs: usize,
    fail_read_at: Option<usize>,
    fail_read_after_writes: Option<usize>,
    fail_write_at: Option<usize>,
    fail_alloc_at: Option<usize>,
}

impl FakeTableMemory {
    fn new(capacity: usize) -> Self {
        let mut pages = BTreeMap::new();
        pages.insert(ROOT, Box::new([0u64; 512]));
        Self {
            pages,
            next_alloc: ROOT + PAGE,
            capacity,
            reads: 0,
            writes: 0,
            allocs: 0,
            fail_read_at: None,
            fail_read_after_writes: None,
            fail_write_at: None,
            fail_alloc_at: None,
        }
    }

    fn entries_allocated(&self) -> usize {
        self.pages.len() - 1
    }
}

impl TableMemory for FakeTableMemory {
    fn read_entry(&mut self, table: u64, index: usize) -> Result<u64, IommuError> {
        self.reads += 1;
        if self.fail_read_at == Some(self.reads) {
            self.fail_read_at = None;
            return Err(IommuError::DeviceUnavailable);
        }
        if let Some(threshold) = self.fail_read_after_writes {
            if self.writes >= threshold {
                self.fail_read_after_writes = None;
                return Err(IommuError::DeviceUnavailable);
            }
        }
        self.pages
            .get(&table)
            .and_then(|page| page.get(index))
            .copied()
            .ok_or(IommuError::ProgramGuardFailed)
    }

    fn write_entry(&mut self, table: u64, index: usize, value: u64) -> Result<(), IommuError> {
        self.writes += 1;
        if self.fail_write_at == Some(self.writes) {
            self.fail_write_at = None;
            return Err(IommuError::DeviceUnavailable);
        }
        let page = self
            .pages
            .get_mut(&table)
            .ok_or(IommuError::ProgramGuardFailed)?;
        *page.get_mut(index).ok_or(IommuError::ProgramGuardFailed)? = value;
        Ok(())
    }

    fn allocate_table(&mut self) -> Result<u64, IommuError> {
        self.allocs += 1;
        if self.fail_alloc_at == Some(self.allocs) {
            self.fail_alloc_at = None;
            return Err(IommuError::OutOfMemory);
        }
        let phys = self.next_alloc;
        self.next_alloc = self
            .next_alloc
            .checked_add(PAGE)
            .ok_or(IommuError::OutOfMemory)?;
        self.pages.insert(phys, Box::new([0u64; 512]));
        Ok(phys)
    }

    fn table_capacity_remaining(&self) -> usize {
        self.capacity.saturating_sub(self.entries_allocated())
    }

    fn tables_allocated(&self) -> usize {
        self.entries_allocated()
    }
}

fn assert_no_leaves<C: TableCodec>(memory: &mut FakeTableMemory, iova: u64, pages: u64) {
    for page in 0..pages {
        assert_eq!(
            read_leaf::<FakeTableMemory, C>(memory, ROOT, iova + page * PAGE).expect("read"),
            None,
            "page {page} must have been rolled back"
        );
    }
}

#[test]
fn intel_map_is_readback_verified_and_unmap_clears() {
    let mut memory = FakeTableMemory::new(16);
    let iova = 0x1000_0000;
    let hpa = 0x4000_0000;
    let len = 4 * PAGE;
    let perms = DmaPerms {
        read: true,
        write: true,
    };

    let outcome = map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        iova,
        hpa,
        len,
        perms,
        PAGE,
    )
    .expect("map");
    assert_eq!(outcome.pages, 4);
    assert_eq!(outcome.new_tables, 3);
    assert_eq!(memory.entries_allocated(), 3);

    for page in 0..4 {
        let leaf =
            read_leaf::<FakeTableMemory, IntelSlptCodec>(&mut memory, ROOT, iova + page * PAGE)
                .expect("read")
                .expect("present");
        assert_eq!(leaf & ADDR_MASK, hpa + page * PAGE);
    }

    let unmap = unmap_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        iova,
        len,
        hpa,
        perms,
        PAGE,
    )
    .expect("unmap");
    assert_eq!(unmap.pages, 4);
    assert_no_leaves::<IntelSlptCodec>(&mut memory, iova, 4);
    assert_eq!(memory.entries_allocated(), 3);

    let again = map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        iova,
        hpa,
        len,
        perms,
        PAGE,
    )
    .expect("re-map");
    assert_eq!(again.new_tables, 0, "existing tables must be reused");
}

#[test]
fn amd_codec_preserves_explicit_read_write_bits() {
    let mut memory = FakeTableMemory::new(16);
    let iova = 0x2000_0000;
    let hpa = 0x5000_0000;

    let ro = DmaPerms {
        read: true,
        write: false,
    };
    map_range::<FakeTableMemory, AmdPtCodec>(&mut memory, ROOT, iova, hpa, PAGE, ro, PAGE)
        .expect("map ro");
    let leaf = read_leaf::<FakeTableMemory, AmdPtCodec>(&mut memory, ROOT, iova)
        .expect("read")
        .expect("present");
    assert_eq!(
        leaf & amd_encoding::AMD_PT_PERM_READ,
        amd_encoding::AMD_PT_PERM_READ
    );
    assert_eq!(leaf & amd_encoding::AMD_PT_PERM_WRITE, 0);
    unmap_range::<FakeTableMemory, AmdPtCodec>(&mut memory, ROOT, iova, PAGE, hpa, ro, PAGE)
        .expect("unmap ro");

    let rw = DmaPerms {
        read: true,
        write: true,
    };
    map_range::<FakeTableMemory, AmdPtCodec>(&mut memory, ROOT, iova, hpa, PAGE, rw, PAGE)
        .expect("map rw");
    let leaf = read_leaf::<FakeTableMemory, AmdPtCodec>(&mut memory, ROOT, iova)
        .expect("read")
        .expect("present");
    assert_eq!(
        leaf & amd_encoding::AMD_PT_PERM_READ,
        amd_encoding::AMD_PT_PERM_READ
    );
    assert_eq!(
        leaf & amd_encoding::AMD_PT_PERM_WRITE,
        amd_encoding::AMD_PT_PERM_WRITE
    );
}

#[test]
fn invalid_ranges_are_rejected_before_any_allocation() {
    let mut memory = FakeTableMemory::new(16);
    let perms = DmaPerms {
        read: true,
        write: true,
    };
    let cases = [
        (0x1001, 0x4000_0000, PAGE),
        (0x1000_0000, 0x4000_0001, PAGE),
        (0x1000_0000, 0x4000_0000, 0),
        (0x1000_0000, 0x4000_0000, PAGE + 1),
        ((1 << 48) - PAGE, 0x4000_0000, 2 * PAGE),
        (0x1000_0000, u64::MAX - PAGE + 1, 2 * PAGE),
    ];
    for (iova, hpa, len) in cases {
        let result = map_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            iova,
            hpa,
            len,
            perms,
            PAGE,
        );
        assert_eq!(
            result,
            Err(IommuError::AddressOverflow),
            "case {iova:#x}/{hpa:#x}/{len:#x}"
        );
        assert_eq!(memory.entries_allocated(), 0);
    }
}

#[test]
fn overlap_is_rejected_before_install_and_changes_nothing() {
    let mut memory = FakeTableMemory::new(16);
    let perms = DmaPerms {
        read: true,
        write: true,
    };
    map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        0x1000_0000,
        0x4000_0000,
        PAGE,
        perms,
        PAGE,
    )
    .expect("first map");
    let allocations = memory.entries_allocated();
    let result = map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        0x1000_0000,
        0x5000_0000,
        PAGE,
        perms,
        PAGE,
    );
    assert_eq!(result, Err(IommuError::MappingOverlap));
    assert_eq!(memory.entries_allocated(), allocations);
    let leaf = read_leaf::<FakeTableMemory, IntelSlptCodec>(&mut memory, ROOT, 0x1000_0000)
        .expect("read")
        .expect("original leaf");
    assert_eq!(leaf & ADDR_MASK, 0x4000_0000);
}

#[test]
fn allocation_failure_at_each_step_rolls_back_all_leaves() {
    for fail_at in 1..=3usize {
        let mut memory = FakeTableMemory::new(16);
        memory.fail_alloc_at = Some(fail_at);
        let result = map_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            0x1000_0000,
            0x4000_0000,
            2 * PAGE,
            DmaPerms {
                read: true,
                write: true,
            },
            PAGE,
        );
        assert_eq!(
            result,
            Err(IommuError::OutOfMemory),
            "alloc failure {fail_at}"
        );
        memory.fail_alloc_at = None;
        assert_no_leaves::<IntelSlptCodec>(&mut memory, 0x1000_0000, 2);
        assert!(memory.entries_allocated() <= fail_at);
    }
}

#[test]
fn write_failure_at_each_step_rolls_back_all_leaves() {
    for fail_at in 1..=5usize {
        let mut memory = FakeTableMemory::new(16);
        memory.fail_write_at = Some(fail_at);
        let result = map_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            0x1000_0000,
            0x4000_0000,
            2 * PAGE,
            DmaPerms {
                read: true,
                write: true,
            },
            PAGE,
        );
        assert!(
            matches!(
                result,
                Err(IommuError::DeviceUnavailable)
                    | Err(IommuError::ProgramGuardFailed)
                    | Err(IommuError::MappingRollbackFailed)
            ),
            "write failure {fail_at}: {result:?}"
        );
        memory.fail_write_at = None;
        assert_no_leaves::<IntelSlptCodec>(&mut memory, 0x1000_0000, 2);
    }
}

#[test]
fn readback_failure_rolls_back_installed_leaves() {
    let mut memory = FakeTableMemory::new(16);
    memory.fail_read_after_writes = Some(5);
    let result = map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        0x1000_0000,
        0x4000_0000,
        2 * PAGE,
        DmaPerms {
            read: true,
            write: true,
        },
        PAGE,
    );
    assert_eq!(result, Err(IommuError::MappingInstallFailed));
    memory.fail_read_after_writes = None;
    assert_no_leaves::<IntelSlptCodec>(&mut memory, 0x1000_0000, 2);
}

#[test]
fn unmap_preflight_rejects_absent_and_wrong_projection_without_changes() {
    let mut memory = FakeTableMemory::new(16);
    let perms = DmaPerms {
        read: true,
        write: true,
    };
    assert_eq!(
        unmap_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            0x1000_0000,
            PAGE,
            0x4000_0000,
            perms,
            PAGE,
        ),
        Err(IommuError::MappingNotFound)
    );
    map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        0x1000_0000,
        0x4000_0000,
        PAGE,
        perms,
        PAGE,
    )
    .expect("map");
    let writes = memory.writes;
    assert_eq!(
        unmap_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            0x1000_0000,
            PAGE,
            0x5000_0000,
            perms,
            PAGE,
        ),
        Err(IommuError::MappingNotFound)
    );
    assert_eq!(memory.writes, writes, "preflight must not write");
    assert_eq!(
        unmap_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            0x1000_0000,
            PAGE,
            0x4000_0000,
            DmaPerms {
                read: true,
                write: false,
            },
            PAGE,
        ),
        Err(IommuError::MappingNotInstalled)
    );
    assert!(
        read_leaf::<FakeTableMemory, IntelSlptCodec>(&mut memory, ROOT, 0x1000_0000)
            .expect("read")
            .is_some()
    );
}

#[test]
fn unmap_write_failure_restores_committed_leaves() {
    let mut memory = FakeTableMemory::new(16);
    let perms = DmaPerms {
        read: true,
        write: true,
    };
    let iova = 0x1000_0000;
    let hpa = 0x4000_0000;
    map_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        iova,
        hpa,
        2 * PAGE,
        perms,
        PAGE,
    )
    .expect("map");
    memory.fail_write_at = Some(memory.writes + 2);
    let result = unmap_range::<FakeTableMemory, IntelSlptCodec>(
        &mut memory,
        ROOT,
        iova,
        2 * PAGE,
        hpa,
        perms,
        PAGE,
    );
    assert_eq!(result, Err(IommuError::DeviceUnavailable));
    memory.fail_write_at = None;
    for page in 0..2 {
        let leaf =
            read_leaf::<FakeTableMemory, IntelSlptCodec>(&mut memory, ROOT, iova + page * PAGE)
                .expect("read")
                .expect("restored");
        assert_eq!(leaf & ADDR_MASK, hpa + page * PAGE);
    }
}

#[test]
fn operation_bounds_and_table_capacity_fail_closed() {
    let mut memory = FakeTableMemory::new(16);
    let too_many = (MAX_OPERATION_PAGES as u64 + 1) * PAGE;
    assert_eq!(
        map_range::<FakeTableMemory, IntelSlptCodec>(
            &mut memory,
            ROOT,
            0x1000_0000,
            0x4000_0000,
            too_many,
            DmaPerms {
                read: true,
                write: true,
            },
            PAGE,
        ),
        Err(IommuError::CapacityFull)
    );

    let mut exhausted = FakeTableMemory::new(0);
    assert_eq!(
        map_range::<FakeTableMemory, IntelSlptCodec>(
            &mut exhausted,
            ROOT,
            0x1000_0000,
            0x4000_0000,
            PAGE,
            DmaPerms {
                read: true,
                write: true,
            },
            PAGE,
        ),
        Err(IommuError::CapacityFull)
    );
    assert_eq!(exhausted.entries_allocated(), 0);
}
