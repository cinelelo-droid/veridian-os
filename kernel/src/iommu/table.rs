//! Transactional second-level page-table operations shared by both backends.
//!
//! The walk, the preflight plan, rollback, and read-back verification are
//! backend-independent. Intel VT-d and AMD-Vi differ only in how a directory
//! entry and a leaf entry are encoded, so those four operations are the whole
//! [`TableCodec`] boundary. Everything else in this module is production code
//! exercised by the host harness with a heap-backed [`TableMemory`] double;
//! only the direct-map/PMM adapter lives in the kernel backend files.

use heapless::Vec;

use super::domain::DmaPerms;
use super::error::IommuError;

pub const TABLE_ENTRIES: usize = 512;
/// Bounded number of new intermediate tables a single range may require.
/// Three levels per page path; eight IOMMU units' worth of domains stay far
/// below the manager's global table-page cap.
pub const MAX_NEW_TABLES_PER_RANGE: usize = 32;
/// Bounded pages per transactional map/unmap. Keeps rollback bookkeeping and
/// per-operation latency bounded; callers split larger windows.
pub const MAX_OPERATION_PAGES: usize = 64;
/// Widest IOVA the 4-level walk can address (48-bit inclusive).
pub const MAX_IOVA_EXCLUSIVE: u64 = 1 << 48;

pub trait TableCodec {
    const PRESENT: u64;
    const ADDR_MASK: u64;
    const RW: u64;

    fn leaf_entry(hpa: u64, perms: DmaPerms) -> u64;
    fn directory_entry(next: u64, level: u8) -> u64;
    fn leaf_permissions(entry: u64) -> DmaPerms;

    fn is_present(entry: u64) -> bool {
        entry & Self::PRESENT != 0
    }

    fn address(entry: u64) -> u64 {
        entry & Self::ADDR_MASK
    }

    fn leaf_hpa(entry: u64) -> u64 {
        entry & Self::ADDR_MASK
    }
}

pub struct IntelSlptCodec;

impl TableCodec for IntelSlptCodec {
    const PRESENT: u64 = 1 << 0;
    const ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
    const RW: u64 = 1 << 1;

    fn leaf_entry(hpa: u64, perms: DmaPerms) -> u64 {
        let mut entry = (hpa & Self::ADDR_MASK) | Self::PRESENT;
        if perms.write {
            entry |= Self::RW;
        }
        entry
    }

    fn directory_entry(next: u64, _level: u8) -> u64 {
        (next & Self::ADDR_MASK) | Self::PRESENT | Self::RW
    }

    fn leaf_permissions(entry: u64) -> DmaPerms {
        DmaPerms {
            // Intel second-level translation has no read-disable bit; a
            // present leaf is always readable.
            read: Self::is_present(entry),
            write: entry & Self::RW != 0,
        }
    }
}

pub struct AmdPtCodec;

impl TableCodec for AmdPtCodec {
    const PRESENT: u64 = 1 << 0;
    const ADDR_MASK: u64 = 0x000F_FFFF_FFFF_F000;
    const RW: u64 = 0;

    fn leaf_entry(hpa: u64, perms: DmaPerms) -> u64 {
        super::amd_encoding::encode_page_leaf_entry(hpa, perms.read, perms.write)
    }

    fn directory_entry(next: u64, level: u8) -> u64 {
        super::amd_encoding::encode_page_dir_entry(next, level)
    }

    fn leaf_permissions(entry: u64) -> DmaPerms {
        const READ: u64 = 1 << 61;
        const WRITE: u64 = 1 << 62;
        DmaPerms {
            read: Self::is_present(entry) && entry & READ != 0,
            write: entry & WRITE != 0,
        }
    }
}

/// Hardware boundary for table memory.
///
/// The production adapter performs volatile direct-map reads/writes and asks
/// the PMM for a zeroed page. Tests provide a heap-backed implementation and
/// can inject failure at any read, write, or allocation.
pub trait TableMemory {
    fn read_entry(&mut self, table: u64, index: usize) -> Result<u64, IommuError>;
    fn write_entry(&mut self, table: u64, index: usize, value: u64) -> Result<(), IommuError>;
    fn allocate_table(&mut self) -> Result<u64, IommuError>;
    fn table_capacity_remaining(&self) -> usize;

    /// Number of tables allocated by this operation so far. Used for evidence
    /// and domain accounting; the default keeps test doubles simple.
    fn tables_allocated(&self) -> usize {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapPlan {
    pub pages: u64,
    pub new_tables: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapOutcome {
    pub pages: u64,
    pub new_tables: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnmapOutcome {
    pub pages: u64,
}

fn index_for(iova: u64, level: usize) -> usize {
    ((iova >> (12 + 9 * level)) & 0x1FF) as usize
}

fn table_key(iova: u64, level: usize) -> u64 {
    ((level as u64) << 48) | (iova >> (12 + 9 * level))
}

fn validate_range(iova: u64, hpa: u64, len: u64, page_size: u64) -> Result<u64, IommuError> {
    if len == 0 || page_size == 0 || len % page_size != 0 {
        return Err(IommuError::AddressOverflow);
    }
    if iova % page_size != 0 || hpa % page_size != 0 {
        return Err(IommuError::AddressOverflow);
    }
    let end = iova.checked_add(len).ok_or(IommuError::AddressOverflow)?;
    if end > MAX_IOVA_EXCLUSIVE {
        return Err(IommuError::AddressOverflow);
    }
    hpa.checked_add(len).ok_or(IommuError::AddressOverflow)?;
    Ok(len / page_size)
}

fn note_missing(
    missing: &mut Vec<u64, MAX_NEW_TABLES_PER_RANGE>,
    iova: u64,
    from_level: usize,
) -> Result<(), IommuError> {
    for level in (1..=from_level).rev() {
        let key = table_key(iova, level);
        if !missing.contains(&key) {
            missing.push(key).map_err(|_| IommuError::CapacityFull)?;
        }
    }
    Ok(())
}

/// Preflight a range without modifying memory.
///
/// Rejects any leaf that is already present (`MappingOverlap`) and counts the
/// exact set of intermediate tables that do not exist yet. A missing parent
/// implies every deeper table on that path is missing too; keys are deduped
/// across pages so the count is not a per-page worst case.
pub fn plan_range<M: TableMemory, C: TableCodec>(
    memory: &mut M,
    root: u64,
    iova: u64,
    hpa: u64,
    len: u64,
    page_size: u64,
) -> Result<MapPlan, IommuError> {
    let pages = validate_range(iova, hpa, len, page_size)?;
    if pages > MAX_OPERATION_PAGES as u64 {
        return Err(IommuError::CapacityFull);
    }
    let mut missing: Vec<u64, MAX_NEW_TABLES_PER_RANGE> = Vec::new();

    for page in 0..pages {
        let page_iova = iova + page * page_size;
        let mut table = root;
        let mut stopped = false;
        for level in (1..=3usize).rev() {
            let index = index_for(page_iova, level);
            let entry = memory.read_entry(table, index)?;
            if !C::is_present(entry) {
                note_missing(&mut missing, page_iova, level)?;
                stopped = true;
                break;
            }
            table = C::address(entry);
        }
        if stopped {
            continue;
        }
        let index = ((page_iova >> 12) & 0x1FF) as usize;
        let leaf = memory.read_entry(table, index)?;
        if C::is_present(leaf) {
            return Err(IommuError::MappingOverlap);
        }
    }

    if missing.len() > memory.table_capacity_remaining() {
        return Err(IommuError::CapacityFull);
    }

    Ok(MapPlan {
        pages,
        new_tables: missing.len(),
    })
}

fn rollback_leaves<M: TableMemory>(
    memory: &mut M,
    leaves: &[(u64, usize)],
) -> Result<(), IommuError> {
    let mut failed = false;
    for &(table, index) in leaves.iter().rev() {
        if memory.write_entry(table, index, 0).is_err() {
            failed = true;
        }
    }
    if failed {
        Err(IommuError::MappingRollbackFailed)
    } else {
        Ok(())
    }
}

/// Install a range only after a complete preflight. On any failure every leaf
/// this call wrote is cleared again. Newly allocated intermediate tables stay
/// linked, zeroed, and accounted by the caller: a contained, recoverable
/// state (no leaf can translate through them).
pub fn map_range<M: TableMemory, C: TableCodec>(
    memory: &mut M,
    root: u64,
    iova: u64,
    hpa: u64,
    len: u64,
    perms: DmaPerms,
    page_size: u64,
) -> Result<MapOutcome, IommuError> {
    let plan = plan_range::<M, C>(memory, root, iova, hpa, len, page_size)?;
    let allocated_before = memory.tables_allocated();
    let mut written: Vec<(u64, usize), MAX_OPERATION_PAGES> = Vec::new();

    for page in 0..plan.pages {
        let page_iova = iova + page * page_size;
        let page_hpa = hpa + page * page_size;
        let mut table = root;

        for level in (1..=3usize).rev() {
            let index = index_for(page_iova, level);
            let entry = match memory.read_entry(table, index) {
                Ok(entry) => entry,
                Err(error) => {
                    rollback_leaves(memory, &written)?;
                    return Err(error);
                }
            };
            if C::is_present(entry) {
                table = C::address(entry);
                continue;
            }
            let next = match memory.allocate_table() {
                Ok(next) => next,
                Err(error) => {
                    rollback_leaves(memory, &written)?;
                    return Err(error);
                }
            };
            // The plan guaranteed capacity, but the hardware boundary can
            // still refuse; contain the failure instead of installing a leaf.
            if next % page_size != 0 {
                rollback_leaves(memory, &written)?;
                return Err(IommuError::AddressOverflow);
            }
            let directory = C::directory_entry(next, level as u8);
            if let Err(error) = memory.write_entry(table, index, directory) {
                rollback_leaves(memory, &written)?;
                return Err(error);
            }
            table = next;
        }

        let index = ((page_iova >> 12) & 0x1FF) as usize;
        let leaf = match memory.read_entry(table, index) {
            Ok(leaf) => leaf,
            Err(error) => {
                rollback_leaves(memory, &written)?;
                return Err(error);
            }
        };
        if C::is_present(leaf) {
            rollback_leaves(memory, &written)?;
            return Err(IommuError::MappingOverlap);
        }
        if let Err(error) = memory.write_entry(table, index, C::leaf_entry(page_hpa, perms)) {
            rollback_leaves(memory, &written)?;
            return Err(error);
        }
        if written.push((table, index)).is_err() {
            let _ = memory.write_entry(table, index, 0);
            rollback_leaves(memory, &written)?;
            return Err(IommuError::CapacityFull);
        }
    }

    // Read-back verification before the mapping becomes committed metadata.
    for page in 0..plan.pages {
        let page_iova = iova + page * page_size;
        let expected = C::leaf_entry(hpa + page * page_size, perms);
        match read_leaf::<M, C>(memory, root, page_iova) {
            Ok(Some(actual)) if actual == expected => {}
            _ => {
                rollback_leaves(memory, &written)?;
                return Err(IommuError::MappingInstallFailed);
            }
        }
    }

    Ok(MapOutcome {
        pages: plan.pages,
        new_tables: memory.tables_allocated().saturating_sub(allocated_before),
    })
}

/// Preflight and clear a range. The committed mapping is supplied so a stale
/// or corrupted leaf is detected before anything is modified. On a partial
/// write failure the expected leaves are restored; a failed restore is
/// reported as [`IommuError::MappingRollbackFailed`].
pub fn unmap_range<M: TableMemory, C: TableCodec>(
    memory: &mut M,
    root: u64,
    iova: u64,
    len: u64,
    expected_hpa: u64,
    expected_perms: DmaPerms,
    page_size: u64,
) -> Result<UnmapOutcome, IommuError> {
    let pages = validate_range(iova, expected_hpa, len, page_size)?;
    if pages > MAX_OPERATION_PAGES as u64 {
        return Err(IommuError::CapacityFull);
    }

    for page in 0..pages {
        let page_iova = iova + page * page_size;
        let page_hpa = expected_hpa + page * page_size;
        match read_leaf::<M, C>(memory, root, page_iova)? {
            Some(entry) if C::leaf_hpa(entry) == page_hpa => {
                if C::leaf_permissions(entry) != expected_perms {
                    return Err(IommuError::MappingNotInstalled);
                }
            }
            _ => return Err(IommuError::MappingNotFound),
        }
    }

    let mut failed = None;
    for page in 0..pages {
        let page_iova = iova + page * page_size;
        if let Some((table, index)) = leaf_slot::<M, C>(memory, root, page_iova)? {
            if let Err(error) = memory.write_entry(table, index, 0) {
                failed = Some(error);
                break;
            }
        } else {
            failed = Some(IommuError::MappingNotInstalled);
            break;
        }
    }
    if let Some(error) = failed {
        restore_range::<M, C>(
            memory,
            root,
            iova,
            expected_hpa,
            len,
            expected_perms,
            page_size,
        )?;
        return Err(error);
    }

    for page in 0..pages {
        let page_iova = iova + page * page_size;
        if read_leaf::<M, C>(memory, root, page_iova)?.is_some() {
            restore_range::<M, C>(
                memory,
                root,
                iova,
                expected_hpa,
                len,
                expected_perms,
                page_size,
            )?;
            return Err(IommuError::MappingNotInstalled);
        }
    }

    Ok(UnmapOutcome { pages })
}

fn restore_range<M: TableMemory, C: TableCodec>(
    memory: &mut M,
    root: u64,
    iova: u64,
    hpa: u64,
    len: u64,
    perms: DmaPerms,
    page_size: u64,
) -> Result<(), IommuError> {
    let pages = len / page_size;
    let mut failed = false;
    for page in 0..pages {
        let page_iova = iova + page * page_size;
        match leaf_slot::<M, C>(memory, root, page_iova)? {
            Some((table, index)) => {
                let value = C::leaf_entry(hpa + page * page_size, perms);
                if memory.write_entry(table, index, value).is_err() {
                    failed = true;
                }
            }
            None => failed = true,
        }
    }
    if failed {
        Err(IommuError::MappingRollbackFailed)
    } else {
        Ok(())
    }
}

/// Return the leaf slot without allocating intermediate tables.
pub fn leaf_slot<M: TableMemory, C: TableCodec>(
    memory: &mut M,
    root: u64,
    iova: u64,
) -> Result<Option<(u64, usize)>, IommuError> {
    if iova >= MAX_IOVA_EXCLUSIVE {
        return Err(IommuError::AddressOverflow);
    }
    let mut table = root;
    for level in (1..=3usize).rev() {
        let index = index_for(iova, level);
        let entry = memory.read_entry(table, index)?;
        if !C::is_present(entry) {
            return Ok(None);
        }
        table = C::address(entry);
    }
    Ok(Some((table, ((iova >> 12) & 0x1FF) as usize)))
}

pub fn read_leaf<M: TableMemory, C: TableCodec>(
    memory: &mut M,
    root: u64,
    iova: u64,
) -> Result<Option<u64>, IommuError> {
    match leaf_slot::<M, C>(memory, root, iova)? {
        Some((table, index)) => {
            let entry = memory.read_entry(table, index)?;
            if C::is_present(entry) {
                Ok(Some(entry))
            } else {
                Ok(None)
            }
        }
        None => Ok(None),
    }
}
