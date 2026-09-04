//! Resource bundle handed to drivers (sandbox lib.rs:36-56, verbatim;
//! authority type re-rooted to the kernel adapter).

use super::authority::DmaDomainAuthority;
use crate::platform::interrupt::Route;

/// Broker-issued MMIO grant (S6 / INV-SYM): the only mediated form in which
/// a device-facing MMIO region reaches a provider — native or driver-domain.
/// Construction is broker-only (`issue` is `pub(super)`); holding a grant is
/// proof the region passed `DeviceBroker::deliver_mmio` validation
/// (lifecycle-gated, range-checked, globally non-overlapping).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MMIOGrant {
    base: u64,
    length: u64,
}

impl MMIOGrant {
    pub(super) const fn issue(base: u64, length: u64) -> Self {
        Self { base, length }
    }

    /// Physical base of the granted region (page-aligned).
    #[must_use]
    pub const fn base(self) -> u64 {
        self.base
    }

    /// Length in bytes (non-zero, page multiple).
    #[must_use]
    pub const fn length(self) -> u64 {
        self.length
    }
}

#[derive(Debug)]
pub struct ResourceBundle<const MAX_RANGES: usize> {
    pub(super) dma_authority: DmaDomainAuthority<MAX_RANGES>,
    pub(super) interrupt_route: Option<Route>,
    pub(super) mmio: Option<MMIOGrant>,
}

impl<const MAX_RANGES: usize> ResourceBundle<MAX_RANGES> {
    pub fn dma_authority(&self) -> &DmaDomainAuthority<MAX_RANGES> {
        &self.dma_authority
    }

    pub fn interrupt_route(&self) -> Option<Route> {
        self.interrupt_route
    }

    /// The broker-issued MMIO grant carried by this bundle, if delivered.
    pub fn mmio(&self) -> Option<MMIOGrant> {
        self.mmio
    }
}
