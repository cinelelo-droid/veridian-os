//! The device broker itself (sandbox lib.rs:201-434, verbatim; imports
//! re-rooted to the kernel platform model and authority adapter).

use super::PlatformManifest;
use super::authority::{
    DeviceAttachmentGeneration, DeviceAttachmentId, DeviceAttachmentToken, DeviceIdentity,
    DmaDomainAuthority, DmaDomainGeneration, DmaDomainId, DmaDomainToken, MemoryDomainId,
};
use super::error::BrokerError;
use super::lifecycle::{ActiveState, BoundState, DeviceLifecycle, ProvisionedState};
use super::policy::{IommuAssignmentInput, IommuAssignmentPolicy, IommuAssignmentResult};
use super::registry::{DriverFactory, DriverRegistry};
use super::resource::ResourceBundle;
use super::session::{DriverInstance, DriverSession};
use crate::platform::device_tree::DeviceId;
use crate::platform::interrupt::{InterruptSource, Route, Vector};
use crate::platform::topology::LogicalProcessor;

pub struct DeviceBroker<'a> {
    manifest: &'a PlatformManifest,
    pub(super) states: [DeviceLifecycle; 512],
    generations: [u64; 512],
    issued_dma: [bool; 512],
    issued_irq: [bool; 512],
    /// A-18-1: per-device DMA attachment token issuance.  Single-issuance
    /// per attachment cycle; cleared by `clear_dma_attachment`,
    /// `revoke_device`, `release_provisioned`, and by `provision_device`'s
    /// re-provision dissolve — all four doors also bump
    /// `attachment_epoch`, so a re-issued token is never byte-identical
    /// to a retired one (F-9).
    pub(super) attachment_issued: [bool; 512],
    /// F-9: per-device attachment-cycle epoch. Monotone — never reset;
    /// every clearing door advances it (`clear_dma_attachment` /
    /// `revoke_device` / `release_provisioned` / `provision_device`'s
    /// re-provision dissolve) — so a detached, revoked, un-provisioned,
    /// or re-provisioned device's old tokens stay distinguishable
    /// forever.
    attachment_epoch: [u64; 512],
    /// F-10: the domain token the live attachment was issued against —
    /// the (device, domain, generation) scope `clear_dma_attachment`
    /// must match before re-arming issuance.
    attachment_domain: [Option<DmaDomainToken>; 512],
    /// S6 (INV-SYM): all MMIO grants issued by this broker, for global
    /// non-overlap enforcement across brokered devices.
    issued_mmio: [(Option<DeviceId>, u64, u64); MAX_ISSUED_MMIO],
    issued_mmio_count: usize,
}

/// Bounded issuance table capacity for broker-wide MMIO grants.
pub const MAX_ISSUED_MMIO: usize = 64;

impl<'a> DeviceBroker<'a> {
    pub fn new(manifest: &'a PlatformManifest) -> Self {
        Self {
            manifest,
            states: [DeviceLifecycle::Unprovisioned; 512],
            generations: [0; 512],
            issued_dma: [false; 512],
            issued_irq: [false; 512],
            attachment_issued: [false; 512],
            attachment_epoch: [1; 512],
            attachment_domain: [None; 512],
            issued_mmio: [(None, 0, 0); MAX_ISSUED_MMIO],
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

    /// Phase 17.3 (A3): typed, fail-closed `may_be_assigned` gate.
    ///
    /// Combines the broker ownership/lifecycle predicate (`may-be`) with the
    /// platform `IommuAssignmentPolicy` predicate (`can-be`). The input is a
    /// gathered evidence record; the broker validates that the device is under
    /// its custody and is not already assigned, then evaluates the pure policy.
    /// No `IommuManager` call, no DTE write, no attach.
    pub fn may_be_assigned(
        &self,
        input: &IommuAssignmentInput,
    ) -> Result<IommuAssignmentResult, BrokerError> {
        // Broker ownership: the device must be registered in this manifest.
        let index = self.find_index(input.device_id)?;

        // Broker lifecycle: a failed device cannot be assigned, and a DMA
        // authority must not already be issued for this slot (re-assignment
        // requires quiesce + detach first). Unprovisioned/Revoked devices may
        // pass this gate and then be provisioned.
        let state = self.states[index];
        if state == DeviceLifecycle::Failed {
            return Err(BrokerError::InvalidStateTransition);
        }
        if self.issued_dma[index] {
            return Err(BrokerError::ResourceAlreadyDelivered);
        }

        // Platform truth: pure policy over the gathered input.
        Ok(IommuAssignmentPolicy::evaluate(input))
    }

    /// Provision a device. Admits `Unprovisioned`, and — deliberately —
    /// `Revoked`: `Revoked → Provisioned` is a ratified re-provisioning
    /// transition (see `lifecycle.rs`); the session's generation bumps,
    /// so every token and grant minted under the old cycle is stale.
    /// `Failed` is NOT admitted: it is terminal.
    pub fn provision_device<const MAX_RANGES: usize>(
        &mut self,
        id: DeviceId,
    ) -> Result<DriverSession<MAX_RANGES, ProvisionedState, ()>, BrokerError> {
        let index = self.find_index(id)?;

        let previous_state = self.states[index];
        if previous_state != DeviceLifecycle::Unprovisioned
            && previous_state != DeviceLifecycle::Revoked
        {
            return Err(BrokerError::DeviceAlreadyProvisioned);
        }

        let previous_generation = self.generations[index];
        let generation = previous_generation
            .checked_add(1)
            .ok_or(BrokerError::DeviceCapacityExceeded)?;
        let previous_issued = self.attachment_issued[index];
        let previous_domain = self.attachment_domain[index];
        let previous_epoch = self.attachment_epoch[index];
        // F-COMP-REV-1-1 (comp-r1-corr): the dissolve below retires the
        // attachment epoch — the `DeviceAttachmentToken`'s
        // `attachment_epoch` field reads this counter, so advancing it
        // is what makes a re-issued token never byte-identical to the
        // dissolved one (F-9). Computed here, before any field commits,
        // so a `checked_add` refusal leaves every field untouched.
        let next_epoch = previous_epoch
            .checked_add(1)
            .ok_or(BrokerError::DeviceCapacityExceeded)?;
        self.generations[index] = generation;
        self.states[index] = DeviceLifecycle::Provisioned;
        // A-18-1/F-COMP-1-2 (a-comp-corr): a new provisioning cycle
        // dissolves any prior attachment — a re-provision on a
        // claim-attached device must not inherit the old binding — so
        // the pair is cleared SYMMETRICALLY (the §6.6 rule keeps both
        // fields consistent: issue sets both, every exit clears both).
        // comp-r1-corr: the epoch commit rides beside the pair clear —
        // the fourth retirement door.
        self.attachment_issued[index] = false;
        self.attachment_domain[index] = None;
        self.attachment_epoch[index] = next_epoch;

        // S6: DMA authority issuance goes through the single delivery path.
        let dma_authority = match self.deliver_dma_domain::<MAX_RANGES>(&id) {
            Ok(authority) => authority,
            Err(error) => {
                self.states[index] = previous_state;
                self.generations[index] = previous_generation;
                self.attachment_issued[index] = previous_issued;
                self.attachment_domain[index] = previous_domain;
                self.attachment_epoch[index] = previous_epoch;
                return Err(error);
            }
        };

        Ok(DriverSession {
            id,
            generation,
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
        let index = self.find_index(*id)?;
        let state = self.states[index];
        if state != DeviceLifecycle::Provisioned
            && state != DeviceLifecycle::Bound
            && state != DeviceLifecycle::Active
        {
            return Err(BrokerError::InvalidStateTransition);
        }
        if self.issued_dma[index] {
            return Err(BrokerError::ResourceAlreadyDelivered);
        }

        let memory_domain =
            MemoryDomainId::allocate().map_err(|_| BrokerError::MemoryDomainExhausted)?;
        let domain_id = DmaDomainId::new(memory_domain.get())
            .map_err(|_| BrokerError::DriverInstantiationFailed)?;
        // F-10: the delivered domain token carries the domain-binding
        // epoch (the attachment cycle it lives within), not the device
        // provisioning counter.
        let domain_gen = DmaDomainGeneration::new(self.attachment_epoch[index])
            .map_err(|_| BrokerError::InvalidStateTransition)?;
        let domain_token = DmaDomainToken::new(domain_id, domain_gen);
        let attachment_id =
            DeviceAttachmentId::from_device_id(*id).map_err(|_| BrokerError::DriverInstantiationFailed)?;
        let attachment_gen = DeviceAttachmentGeneration::new(domain_gen.get())
            .map_err(|_| BrokerError::InvalidStateTransition)?;
        let epoch = DeviceAttachmentGeneration::new(self.attachment_epoch[index])
            .map_err(|_| BrokerError::InvalidStateTransition)?;
        let device_identity =
            DeviceIdentity::from_device_id(*id).map_err(|_| BrokerError::DriverInstantiationFailed)?;
        let attachment_token = DeviceAttachmentToken::new(
            attachment_id,
            attachment_gen,
            epoch,
            domain_token,
            device_identity,
        );
        let authority = DmaDomainAuthority::new(memory_domain, domain_token, attachment_token)
            .map_err(|_| BrokerError::DriverInstantiationFailed)?;
        self.issued_dma[index] = true;
        Ok(authority)
    }

    /// A-18-1/F-9/F-10: issue a device→domain attachment token bound to
    /// the LIVE `domain`.  Lifecycle-gated like `deliver_dma_domain`;
    /// single-issuance per attachment cycle; generation-bound.
    ///
    /// The caller presents the token it believes names the domain; it is
    /// validated byte-for-byte against the live domain object's own
    /// `broker_token()` — a forged token, or one minted by a dead/recycled
    /// domain instance, is refused (F-10).  The §6.6 "already attached
    /// elsewhere" guard lives HERE (not only in the syscall): a live
    /// `attachment_domain` refuses any second issuance until the binding
    /// is cleared.  The minted token's `generation()` is the domain's own
    /// epoch and `attachment_epoch()` the device's current cycle.
    pub fn issue_dma_attachment(
        &mut self,
        id: DeviceId,
        domain: &crate::dma_domain::DmaDomainObject,
        presented: DmaDomainToken,
    ) -> Result<DeviceAttachmentToken, BrokerError> {
        let index = self.find_index(id)?;
        let state = self.states[index];
        // 33.4b (claim→broker bridge): session-driven devices pass
        // Provisioned → Bound → Active before assignment. Under the claim
        // model nothing ever provisions — the claim IS the provisioning:
        // it publishes the device's owner in the ownership ledger, and the
        // claim-minted `Authority(DeviceDma)` binds a DMA domain to that
        // claim (`DmaDomainObject::claim_binding`). For `Unprovisioned`/
        // `Revoked` devices a LIVE claim record on the device admits
        // issuance when the presenting domain is bound to a claim held by
        // the SAME owner root — the claim-minted authority verified as
        // the domain binding. `Failed` stays terminal: no claim revives
        // it. The Provisioned/Bound/Active arm is verbatim.
        let admitted = match state {
            DeviceLifecycle::Provisioned
            | DeviceLifecycle::Bound
            | DeviceLifecycle::Active => true,
            DeviceLifecycle::Failed => false,
            DeviceLifecycle::Unprovisioned | DeviceLifecycle::Revoked => {
                match (
                    crate::platform::ownership::owner_of(&id),
                    domain.claim_binding,
                ) {
                    (Some((_, owner)), Some((bound_device, bound_gen))) => {
                        crate::platform::ownership::owner_of(&bound_device)
                            .is_some_and(|(live_gen, bound_owner)| {
                                live_gen == bound_gen && bound_owner == owner
                            })
                    }
                    _ => false,
                }
            }
        };
        if !admitted {
            return Err(BrokerError::InvalidStateTransition);
        }
        // §6.6 (moved into the broker): a device already attached to a
        // domain — this one or another — cannot be re-issued until the
        // binding is cleared.
        if self.attachment_issued[index] || self.attachment_domain[index].is_some() {
            return Err(BrokerError::ResourceAlreadyDelivered);
        }
        // F-10: the presented token must equal the live domain's own
        // broker token — anything else is forged or stale.
        if presented != domain.broker_token() {
            return Err(BrokerError::ResourceGrantMismatch);
        }

        let attachment_id =
            DeviceAttachmentId::from_device_id(id).map_err(|_| BrokerError::DriverInstantiationFailed)?;
        let attachment_gen =
            DeviceAttachmentGeneration::new(domain.broker_token().generation().get())
                .map_err(|_| BrokerError::InvalidStateTransition)?;
        let epoch = DeviceAttachmentGeneration::new(self.attachment_epoch[index])
            .map_err(|_| BrokerError::InvalidStateTransition)?;
        let device_identity =
            DeviceIdentity::from_device_id(id).map_err(|_| BrokerError::DriverInstantiationFailed)?;
        let attachment_token = DeviceAttachmentToken::new(
            attachment_id,
            attachment_gen,
            epoch,
            domain.broker_token(),
            device_identity,
        );

        self.attachment_issued[index] = true;
        self.attachment_domain[index] = Some(presented);
        Ok(attachment_token)
    }

    /// A-18-1/F-9/F-10: retire the single-issuance attachment token for a
    /// device — scoped to `(device, domain, generation)`: the presented
    /// `domain_token` must equal the token the live attachment was issued
    /// against. A detach driven against the wrong domain — or a dead
    /// domain epoch — is refused and does NOT re-arm issuance.
    ///
    /// On success the per-device `attachment_epoch` advances, so a
    /// re-issued token can never be byte-identical to the retired one.
    /// Called by `SYS_DMA_DETACH_DEVICE` after a successful detach (so the
    /// §6.6 re-assignment rule can pass); `revoke_device` performs the
    /// same epoch bump on its own path.
    pub fn clear_dma_attachment(
        &mut self,
        id: DeviceId,
        domain_token: DmaDomainToken,
    ) -> Result<(), BrokerError> {
        let index = self.find_index(id)?;
        if self.attachment_domain[index] != Some(domain_token) {
            return Err(BrokerError::ResourceGrantMismatch);
        }
        // Fallible first: the epoch bump must succeed before any clear
        // commits — a `u64::MAX` epoch leaves the attachment intact.
        let next_epoch = self.attachment_epoch[index]
            .checked_add(1)
            .ok_or(BrokerError::DeviceCapacityExceeded)?;
        self.attachment_domain[index] = None;
        self.attachment_issued[index] = false;
        self.attachment_epoch[index] = next_epoch;
        Ok(())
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

        let device = self
            .manifest
            .devices()
            .find(|dev| dev.id() == id)
            .ok_or(BrokerError::UnknownDevice)?;
        // F-PLT-1 (S6/INV-SYM): the granted range must lie inside a
        // window the manifest declares for this device -- the MMIO
        // counterpart of `IrqNotDeclared`. An undeclared physical range
        // (kernel RAM, firmware regions, another device's
        // declared-but-ungranted BAR) never reaches a provider.
        let declared = device
            .resources()
            .mmio_windows()
            .any(|window| base >= window.phys() && end <= window.end());
        if !declared {
            return Err(BrokerError::MmioNotDeclared);
        }

        for i in 0..self.issued_mmio_count {
            let (owner, b, l) = self.issued_mmio[i];
            if owner == Some(id) {
                return Err(BrokerError::ResourceAlreadyDelivered);
            }
            // Half-open interval overlap: [base, end) vs [b, b + l).
            if base < b + l && b < end {
                return Err(BrokerError::MmioRangeConflict);
            }
        }

        if self.issued_mmio_count >= MAX_ISSUED_MMIO {
            return Err(BrokerError::DeviceCapacityExceeded);
        }
        self.issued_mmio[self.issued_mmio_count] = (Some(id), base, length);
        self.issued_mmio_count += 1;

        Ok(super::resource::MMIOGrant::issue(
            id,
            self.generations[index],
            base,
            length,
        ))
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
    ) -> Result<super::resource::IRQGrant, BrokerError> {
        let index = self.find_index(id)?;
        let state = self.states[index];
        if state != DeviceLifecycle::Provisioned
            && state != DeviceLifecycle::Bound
            && state != DeviceLifecycle::Active
        {
            return Err(BrokerError::InvalidStateTransition);
        }
        if self.issued_irq[index] {
            return Err(BrokerError::ResourceAlreadyDelivered);
        }

        let device = self
            .manifest
            .devices()
            .find(|dev| dev.id() == id)
            .ok_or(BrokerError::UnknownDevice)?;
        // A synthetic primary (the DMAR join's unverified `PciMsi{bdf,0}`
        // placeholder) declares nothing — only verified evidence can
        // satisfy the declared-source check. F-PLT-2: the declared set is
        // wider than the primary -- `resources().irq_sources()` carries
        // the join's authored non-synthetic entries (e.g. the endpoint's
        // `LegacyIsaLine{gsi}`), which are declared and deliverable.
        let declared = (!device.interrupt_source_synthetic()
            && device.interrupt_source() == source)
            || device
                .resources()
                .irq_sources()
                .any(|entry| !entry.synthetic() && entry.source() == source);
        if !declared {
            return Err(BrokerError::IrqNotDeclared);
        }

        self.issued_irq[index] = true;
        Ok(super::resource::IRQGrant::issue(
            id,
            self.generations[index],
            Route::new(source, processor, vector),
        ))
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
                    generation: session.generation,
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
                    generation: session.generation,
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

    /// F-11: revocation applies to `Bound`/`Active` devices only — the
    /// documented revocation set. `Failed` is terminal (see
    /// `lifecycle.rs`): a failed device can never be laundered back to
    /// `Revoked`/`Provisioned`. A `Provisioned` session exits via
    /// `release_provisioned`, not here.
    ///
    /// A refused revoke still retires the session: the DropBomb is
    /// defused and the session dropped — the caller's handle is spent
    /// either way — but the device state is left untouched.
    pub fn revoke_device<const MAX_RANGES: usize, S, D>(
        &mut self,
        session: DriverSession<MAX_RANGES, S, D>,
    ) -> Result<(), BrokerError> {
        let mut session = session;
        // F-PU-5: every error return between the armed session's
        // move-in and the commit defuse below must disarm the
        // DropBomb first -- an early `?` drops the session and
        // panics instead of returning the error.
        let index = match self.find_index(session.id) {
            Ok(index) => index,
            Err(e) => {
                session.bomb.defuse();
                return Err(e);
            }
        };
        if self.states[index] != DeviceLifecycle::Bound
            && self.states[index] != DeviceLifecycle::Active
        {
            session.bomb.defuse();
            return Err(BrokerError::InvalidStateTransition);
        }
        if session.generation != self.generations[index] {
            session.bomb.defuse();
            return Err(BrokerError::ResourceGrantMismatch);
        }
        // F-9: the revoked device's attachment epoch advances — a token
        // minted before revocation can never equal a later one.
        // F-PLT-3 / F-PU-5: fallible first (the `clear_dma_attachment`
        // convention) -- the epoch bump must succeed before any field
        // commits, and the overflow arm is also an error return: disarm
        // before returning so a refused revoke commits nothing.
        let next_epoch = match self.attachment_epoch[index].checked_add(1) {
            Some(epoch) => epoch,
            None => {
                session.bomb.defuse();
                return Err(BrokerError::DeviceCapacityExceeded);
            }
        };
        self.states[index] = DeviceLifecycle::Revoked;
        self.issued_dma[index] = false;
        self.issued_irq[index] = false;
        self.attachment_issued[index] = false;
        self.attachment_domain[index] = None;
        self.attachment_epoch[index] = next_epoch;
        let mut retained = 0;
        for read in 0..self.issued_mmio_count {
            if self.issued_mmio[read].0 != Some(session.id) {
                self.issued_mmio[retained] = self.issued_mmio[read];
                retained += 1;
            }
        }
        for slot in &mut self.issued_mmio[retained..self.issued_mmio_count] {
            *slot = (None, 0, 0);
        }
        self.issued_mmio_count = retained;
        // Defuse the Drop bomb and drop the session: revocation is the legal
        // exit for a live session, and this releases its resources (rather than
        // leaking them via core::mem::forget) while still guaranteeing that any
        // other accidental drop aborts.
        session.bomb.defuse();
        drop(session);
        Ok(())
    }

    /// F-11: abort path for a device that never got a driver —
    /// `Provisioned → Unprovisioned`. Distinct from `revoke_device`
    /// (which is Bound/Active-only): a Provisioned device was never
    /// granted a live driver session's authority domain, so its exit is
    /// an un-provisioning, not a revocation. Used by `bootstrap_devices`
    /// when instantiation or binding fails, and is the legal exit for
    /// any caller holding a `ProvisionedState` session it will not bind.
    pub fn release_provisioned<const MAX_RANGES: usize>(
        &mut self,
        session: DriverSession<MAX_RANGES, ProvisionedState, ()>,
    ) {
        if let Ok(index) = self.find_index(session.id) {
            if session.generation == self.generations[index]
                && self.states[index] == DeviceLifecycle::Provisioned
            {
                self.states[index] = DeviceLifecycle::Unprovisioned;
                self.issued_dma[index] = false;
                self.issued_irq[index] = false;
                self.attachment_issued[index] = false;
                self.attachment_domain[index] = None;
                // F-9: ending the provisioning cycle retires the
                // attachment epoch as well. F-PLT-5: the overflow arm is
                // never a silent discard -- debug-visible, with a
                // saturating store so the epoch can never rewind.
                let next_epoch = self.attachment_epoch[index].checked_add(1);
                debug_assert!(next_epoch.is_some(), "attachment epoch exhausted");
                self.attachment_epoch[index] = next_epoch.unwrap_or(u64::MAX);
                let mut retained = 0;
                for read in 0..self.issued_mmio_count {
                    if self.issued_mmio[read].0 != Some(session.id) {
                        self.issued_mmio[retained] = self.issued_mmio[read];
                        retained += 1;
                    }
                }
                for slot in &mut self.issued_mmio[retained..self.issued_mmio_count] {
                    *slot = (None, 0, 0);
                }
                self.issued_mmio_count = retained;
            }
        }
        let mut session = session;
        session.bomb.defuse();
        drop(session);
    }

    /// F-11: consume a session without any lifecycle transition — used
    /// when `activate_*` already moved the device to the terminal
    /// `Failed` state: the Bound session must still be dropped (defused)
    /// but the state must NOT be laundered to `Revoked`.
    fn retire_session<const MAX_RANGES: usize, S, D>(
        &mut self,
        mut session: DriverSession<MAX_RANGES, S, D>,
    ) {
        session.bomb.defuse();
        drop(session);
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
                                        // F-11: activation failure left the
                                        // device `Failed` — terminal. The
                                        // session is retired in place; no
                                        // laundering back to `Revoked`.
                                        self.retire_session(bound_session);
                                    }
                                }
                            }
                            Err((_err, prov_session)) => {
                                // F-11: bind failure before any driver ran —
                                // un-provision, not revoke.
                                self.release_provisioned(prov_session);
                            }
                        },
                        Err(_) => {
                            self.release_provisioned(prov_session);
                        }
                    }
                }
            }
        }

        Ok(results)
    }
}
