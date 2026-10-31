//! Resource bundle handed to drivers (sandbox lib.rs:36-56, verbatim;
//! authority type re-rooted to the kernel adapter).

use super::authority::DmaDomainAuthority;
use crate::platform::interrupt::Route;

/// Lane-08 (MSI-X multi-BAR): bound on MMIO regions a single device may
/// hold grants over. Was 1 — a device whose resources span two BARs
/// (QEMU's virtio-blk-pci keeps the virtio register file in BAR4 but the
/// MSI-X table+PBA in BAR1) could never be handed the second window, so
/// the MSI-X table was unreachable (`TableBarNotGranted`). Two covers a
/// register BAR plus one auxiliary BAR; devices with wider scatter keep
/// the un-granted BARs unmapped (fail-closed, polling fallback). The
/// broker-wide ledger bound (`broker::MAX_ISSUED_MMIO`) is unchanged.
pub const MAX_MMIO_GRANTS_PER_DEVICE: usize = 2;

/// Broker-issued MMIO grant (S6 / INV-SYM): the only mediated form in which
/// a device-facing MMIO region reaches a provider — native or driver-domain.
/// Construction is broker-only (`issue` is `pub(super)`); holding a grant is
/// proof the region passed `DeviceBroker::deliver_mmio` validation
/// (lifecycle-gated, range-checked, globally non-overlapping).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MMIOGrant {
    device: crate::platform::device_tree::DeviceId,
    generation: u64,
    base: u64,
    length: u64,
}

impl MMIOGrant {
    pub(super) const fn issue(
        device: crate::platform::device_tree::DeviceId,
        generation: u64,
        base: u64,
        length: u64,
    ) -> Self {
        Self {
            device,
            generation,
            base,
            length,
        }
    }

    pub(super) fn matches(
        self,
        device: crate::platform::device_tree::DeviceId,
        generation: u64,
    ) -> bool {
        self.device == device && self.generation == generation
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRQGrant {
    device: crate::platform::device_tree::DeviceId,
    generation: u64,
    route: Route,
}

impl IRQGrant {
    pub(super) const fn issue(
        device: crate::platform::device_tree::DeviceId,
        generation: u64,
        route: Route,
    ) -> Self {
        Self {
            device,
            generation,
            route,
        }
    }

    pub(super) fn matches(
        self,
        device: crate::platform::device_tree::DeviceId,
        generation: u64,
    ) -> bool {
        self.device == device && self.generation == generation
    }

    #[must_use]
    pub const fn route(self) -> Route {
        self.route
    }
}

#[derive(Debug)]
pub struct ResourceBundle<const MAX_RANGES: usize> {
    pub(super) dma_authority: DmaDomainAuthority<MAX_RANGES>,
    pub(super) interrupt_route: Option<IRQGrant>,
    /// Broker-issued MMIO grants, first-delivered first (index 0 is the
    /// primary window — the BAR the device's register interface lives
    /// in). Bounded by [`MAX_MMIO_GRANTS_PER_DEVICE`]; lane-08 added the
    /// second slot for the virtio MSI-X table BAR.
    pub(super) mmio: [Option<MMIOGrant>; MAX_MMIO_GRANTS_PER_DEVICE],
}

impl<const MAX_RANGES: usize> ResourceBundle<MAX_RANGES> {
    pub fn dma_authority(&self) -> &DmaDomainAuthority<MAX_RANGES> {
        &self.dma_authority
    }

    pub fn interrupt_route(&self) -> Option<Route> {
        self.interrupt_route.map(IRQGrant::route)
    }

    /// The primary broker-issued MMIO grant carried by this bundle, if
    /// delivered — the first-delivered (register-interface) window.
    /// Consumers that need every granted window iterate
    /// [`Self::mmio_grants`].
    pub fn mmio(&self) -> Option<MMIOGrant> {
        self.mmio.iter().copied().flatten().next()
    }

    /// Every MMIO grant carried by this bundle, in delivery order.
    pub fn mmio_grants(&self) -> impl Iterator<Item = MMIOGrant> + '_ {
        self.mmio.iter().copied().flatten()
    }
}
