//! Phase 3 tests (DMAR/IVRS golden + negative, DMA-domain authority, IOMMU ownership).
pub mod amd_encoding;
pub mod authority;
pub mod authority_gate;
pub mod dmar_ivrs;
pub mod intel_encoding;
pub mod iommu_bounds;
pub mod ownership_iommu;
pub mod selftest;
