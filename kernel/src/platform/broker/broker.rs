//! The device broker itself (sandbox lib.rs:201-434, verbatim; imports
//! re-rooted to the kernel platform model and authority adapter).

use super::PlatformManifest;
use super::authority::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaDomainAuthority, DmaDomainGeneration, DmaDomainId, DmaDomainToken, MemoryDomainId,
};
use super::error::BrokerError;
use super::lifecycle::{ActiveState, BoundState, DeviceLifecycle, ProvisionedState};
use super::registry::{DriverFactory, DriverRegistry};
use super::resource::ResourceBundle;
use super::session::{DriverInstance, DriverSession};
use crate::platform::device_tree::DeviceId;
use crate::platform::interrupt::{InterruptSource, Route, Vector};
use crate::platform::topology::LogicalProcessor;

pub struct DeviceBroker<'a> {
    manifest: &'a PlatformManifest,
    pub(super) states: [DeviceLifecycle; 512],
    /// S6 (INV-SYM): all MMIO grants issued by this broker, for global
    /// non-overlap enforcement across brokered devices.
    issued_mmio: [(u64, u64); MAX_ISSUED_MMIO],
    issued_mmio_count: usize,
}

/// Bounded issuance table capacity for broker-wide MMIO grants.
pub const MAX_ISSUED_MMIO: usize = 64;

impl<'a> DeviceBroker<'a> {
    pub fn new(manifest: &'a PlatformManifest) -> Self {
        Self {
            manifest,
            states: [DeviceLifecycle::Unprovisioned; 512],
            issued_mmio: [(0, 0); MAX_ISSUED_MMIO],
            issued_mmio_count: 0,
        }
    }

    /// S8 addition (kernel-facing, read-only; MERGE-MAP section 8): query the
    /// lifecycle state of a device under broker custody. No mutation surface
    /// — the typestate machinery remains the only way to transition.
    pub fn lifecycle_of(&self, id: DeviceId) -> Option<DeviceLifecycle> {
        let index = self.find_index(id).ok()?;
        Some(self.states[index])
    }

    pub(super) fn find_index(&self, id: DeviceId) -> Result<usize, BrokerError> {
        for (i, dev) in self.manifest.devices().enumerate() {
            if dev.id() == id {
                return Ok(i);
            }
        }
        Err(BrokerError::UnknownDevice)
    }

    pub fn provision_device<const MAX_RANGES: usize>(
        &mut self,
        id: DeviceId,
    ) -> Result<DriverSession<MAX_RANGES, ProvisionedState, ()>, BrokerError> {
        let index = self.find_index(id)?;

        if self.states[index] != DeviceLifecycle::Unprovisioned
            && self.states[index] != DeviceLifecycle::Revoked
        {
            return Err(BrokerError::DeviceAlreadyProvisioned);
        }

        self.states[index] = DeviceLifecycle::Provisioned;

        // S6: DMA authority issuance goes through the single delivery path.
        let dma_authority = self.deliver_dma_domain::<MAX_RANGES>(&id)?;

        Ok(DriverSession {
            id,
            bundle: ResourceBundle {
                dma_authority,
                interrupt_route: None,
                mmio: None,
            },
            driver: (),
            _state: core::marker::PhantomData,
            bomb: super::session::DropBomb::armed(),
        })
    }

    /// S6 (INV-SYM) delivery surface — DMA domain authority. The single
    /// issuance path for a brokered device's DMA authority (consumed by
    /// `provision_device`; callable directly by driver-domain provisioning,
    /// which does not hold a native session).
    pub fn deliver_dma_domain<const MAX_RANGES: usize>(
        &mut self,
        id: &DeviceId,
    ) -> Result<DmaDomainAuthority<MAX_RANGES>, BrokerError> {
        let iommu_id = self.manifest.resolve_iommu(id);

        let domain_id_val = iommu_id.map_or(1, |u| {
            let v = u.value() as u64;
            if v == 0 { 1 } else { v }
        });

        let domain_id = DmaDomainId::new(domain_id_val).unwrap();
        let domain_gen = DmaDomainGeneration::new(1).unwrap();
        let domain_token = DmaDomainToken::new(domain_id, domain_gen);

        let index = self.find_index(*id)?;
        let attachment_id = DeviceAttachmentId::new(index as u64 + 1).unwrap();
        let attachment_gen = DeviceAttachmentGeneration::new(1).unwrap();
        let device_identity = DeviceIdentity::new(1, 1).unwrap();
        let attachment_token = DeviceAttachmentToken::new(
            attachment_id,
            attachment_gen,
            domain_token,
            device_identity,
        );

        let memory_domain = MemoryDomainId::allocate().map_err(|_| BrokerError::MemoryDomainExhausted)?;
        DmaDomainAuthority::new(memory_domain, domain_token, attachment_token)
            .map_err(|_| BrokerError::DriverInstantiationFailed)
    }

    /// S6 (INV-SYM) delivery surface — MMIO. The only path by which a
    /// device-facing MMIO region reaches a provider (native or
    /// driver-domain). Validates the device lifecycle, the range shape
    /// (page-aligned base, non-zero page-multiple length, no overflow,
    /// within the physical address space), and enforces broker-wide
    /// non-overlap: two devices never hold overlapping MMIO.
    pub fn deliver_mmio(
        &mut self,
        id: DeviceId,
        base: u64,
        length: u64,
    ) -> Result<super::resource::MMIOGrant, BrokerError> {
        let index = self.find_index(id)?;
        let state = self.states[index];
        if state != DeviceLifecycle::Provisioned
            && state != DeviceLifecycle::Bound
            && state != DeviceLifecycle::Active
        {
            return Err(BrokerError::InvalidStateTransition);
        }

        if base % 4096 != 0 || length == 0 || length % 4096 != 0 {
            return Err(BrokerError::InvalidMmioRange);
        }
        let end = base
            .checked_add(length)
            .ok_or(BrokerError::InvalidMmioRange)?;
        // Physical address space bound (x86-64 architectural).
        if end > (1u64 << 52) {
            return Err(BrokerError::InvalidMmioRange);
        }

        for i in 0..self.issued_mmio_count {
            let (b, l) = self.issued_mmio[i];
            // Half-open interval overlap: [base, end) vs [b, b + l).
            if base < b + l && b < end {
                return Err(BrokerError::MmioRangeConflict);
            }
        }

        if self.issued_mmio_count >= MAX_ISSUED_MMIO {
            return Err(BrokerError::DeviceCapacityExceeded);
        }
        self.issued_mmio[self.issued_mmio_count] = (base, length);
        self.issued_mmio_count += 1;

        Ok(super::resource::MMIOGrant::issue(base, length))
    }

    /// S6 (INV-SYM) delivery surface — IRQ routing. The requested source
    /// must be the device's DECLARED interrupt source in the platform
    /// manifest: a device can never receive another device's IRQ through
    /// this interface.
    pub fn deliver_irq(
        &mut self,
        id: DeviceId,
        source: InterruptSource,
        processor: LogicalProcessor,
        vector: Vector,
    ) -> Result<Route, BrokerError> {
        let index = self.find_index(id)?;
        let state = self.states[index];
        if state != DeviceLifecycle::Provisioned
            && state != DeviceLifecycle::Bound
            && state != DeviceLifecycle::Active
        {
            return Err(BrokerError::InvalidStateTransition);
        }

        let declared = self
            .manifest
            .devices()
            .find(|dev| dev.id() == id)
            .map(|dev| dev.interrupt_source())
            .ok_or(BrokerError::UnknownDevice)?;
        if declared != source {
            return Err(BrokerError::IrqNotDeclared);
        }

        Ok(Route::new(source, processor, vector))
    }

    pub fn bind_driver<const MAX_RANGES: usize, D>(
        &mut self,
        session: DriverSession<MAX_RANGES, ProvisionedState, ()>,
        driver: D,
    ) -> Result<
        DriverSession<MAX_RANGES, BoundState, D>,
        (BrokerError, DriverSession<MAX_RANGES, ProvisionedState, ()>),
    > {
        let index = match self.find_index(session.id) {
            Ok(idx) => idx,
            Err(e) => return Err((e, session)),
        };

        if self.states[index] != DeviceLifecycle::Provisioned {
            return Err((BrokerError::InvalidStateTransition, session));
        }

        self.states[index] = DeviceLifecycle::Bound;

        Ok(session.transition(driver))
    }

    pub fn activate_device<const MAX_RANGES: usize, D: DriverInstance<MAX_RANGES>>(
        &mut self,
        mut session: DriverSession<MAX_RANGES, BoundState, D>,
    ) -> Result<
        DriverSession<MAX_RANGES, ActiveState, D>,
        (BrokerError, DriverSession<MAX_RANGES, BoundState, D>),
    > {
        let index = match self.find_index(session.id) {
            Ok(idx) => idx,
            Err(e) => return Err((e, session)),
        };

        if self.states[index] != DeviceLifecycle::Bound {
            return Err((BrokerError::InvalidStateTransition, session));
        }

        match session.driver.activate(&mut session.bundle) {
            Ok(()) => {
                self.states[index] = DeviceLifecycle::Active;
                Ok(DriverSession {
                    id: session.id,
                    bundle: session.bundle,
                    driver: session.driver,
                    _state: core::marker::PhantomData,
                    bomb: session.bomb,
                })
            }
            Err(e) => {
                self.states[index] = DeviceLifecycle::Failed;
                Err((e, session))
            }
        }
    }

    #[allow(clippy::type_complexity)]
    pub fn activate_factory_device<'f, const MAX_RANGES: usize>(
        &mut self,
        mut session: DriverSession<MAX_RANGES, BoundState, &'f dyn DriverFactory<MAX_RANGES>>,
    ) -> Result<
        DriverSession<MAX_RANGES, ActiveState, &'f dyn DriverFactory<MAX_RANGES>>,
        (
            BrokerError,
            DriverSession<MAX_RANGES, BoundState, &'f dyn DriverFactory<MAX_RANGES>>,
        ),
    > {
        let index = match self.find_index(session.id) {
            Ok(idx) => idx,
            Err(e) => return Err((e, session)),
        };

        if self.states[index] != DeviceLifecycle::Bound {
            return Err((BrokerError::InvalidStateTransition, session));
        }

        match session.driver.activate_matched(&mut session.bundle) {
            Ok(()) => {
                self.states[index] = DeviceLifecycle::Active;
                Ok(DriverSession {
                    id: session.id,
                    bundle: session.bundle,
                    driver: session.driver,
                    _state: core::marker::PhantomData,
                    bomb: session.bomb,
                })
            }
            Err(e) => {
                self.states[index] = DeviceLifecycle::Failed;
                Err((e, session))
            }
        }
    }

    pub fn revoke_device<const MAX_RANGES: usize, S, D>(
        &mut self,
        session: DriverSession<MAX_RANGES, S, D>,
    ) -> Result<(), BrokerError> {
        let index = self.find_index(session.id)?;
        self.states[index] = DeviceLifecycle::Revoked;
        // Defuse the Drop bomb and drop the session: revocation is the legal
        // exit for a live session, and this releases its resources (rather than
        // leaking them via core::mem::forget) while still guaranteeing that any
        // other accidental drop aborts.
        let mut session = session;
        session.bomb.defuse();
        drop(session);
        Ok(())
    }

    pub fn bootstrap_devices<'f, const MAX_RANGES: usize, const MAX_DRIVERS: usize>(
        &mut self,
        registry: &'f DriverRegistry<'f, MAX_RANGES, MAX_DRIVERS>,
    ) -> Result<
        [Option<DriverSession<MAX_RANGES, ActiveState, &'f dyn DriverFactory<MAX_RANGES>>>; 512],
        BrokerError,
    > {
        let mut results = core::array::from_fn(|_| None);

        for (i, device) in self.manifest.devices().enumerate() {
            if i >= results.len() {
                return Err(BrokerError::DeviceCapacityExceeded);
            }
            if let Some(factory) = registry.find_match(device) {
                if let Ok(prov_session) = self.provision_device::<MAX_RANGES>(device.id()) {
                    match factory.instantiate(device) {
                        Ok(()) => match self.bind_driver(prov_session, factory) {
                            Ok(bound_session) => {
                                match self.activate_factory_device(bound_session) {
                                    Ok(active_session) => {
                                        results[i] = Some(active_session);
                                    }
                                    Err((_err, bound_session)) => {
                                        let _ = self.revoke_device(bound_session);
                                    }
                                }
                            }
                            Err((_err, prov_session)) => {
                                let _ = self.revoke_device(prov_session);
                            }
                        },
                        Err(_) => {
                            let _ = self.revoke_device(prov_session);
                        }
                    }
                }
            }
        }

        Ok(results)
    }
}
