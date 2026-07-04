//! In-memory DMA domain model.

use heapless::Vec;

use crate::mm::address::PhysAddr;

pub const MAX_DMA_MAPPINGS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaDomainId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaDomainState {
    Blocked,
    ReadOnlyProbe,
    GuestCandidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaPerms {
    pub read: bool,
    pub write: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Iova(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hpa(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DmaMapping {
    pub iova: Iova,
    pub hpa: Hpa,
    pub len: u64,
    pub perms: DmaPerms,
}

#[derive(Debug)]
pub struct DmaDomain {
    pub id: DmaDomainId,
    pub state: DmaDomainState,
    pub second_level_root: Option<PhysAddr>,
    pub mappings: Vec<DmaMapping, MAX_DMA_MAPPINGS>,
}

impl DmaDomain {
    pub fn new(
        id: DmaDomainId,
        state: DmaDomainState,
        second_level_root: Option<PhysAddr>,
    ) -> Self {
        Self {
            id,
            state,
            second_level_root,
            mappings: Vec::new(),
        }
    }
}
