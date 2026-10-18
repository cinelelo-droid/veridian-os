//! Driver sessions: Drop bomb + typestate session type + driver trait
//! (sandbox lib.rs:58-148, verbatim; imports re-rooted).

use super::error::BrokerError;
use super::resource::ResourceBundle;
use crate::platform::device_tree::DeviceId;
use core::marker::PhantomData;

pub trait DriverInstance<const MAX_RANGES: usize> {
    fn activate(&mut self, bundle: &mut ResourceBundle<MAX_RANGES>) -> Result<(), BrokerError>;
}

/// Drop bomb enforcing linear consumption of `DriverSession`.
///
/// A session is created armed and the bomb is *moved* (never re-armed)
/// through every typestate transition. Because Rust forbids moving fields out
/// of a type that itself implements `Drop` (E0509), the bomb lives on an inner
/// field so the broker's zero-cost typestate transitions keep compiling. The
/// only legal exit for a live session is being consumed by value in
/// `DeviceBroker::revoke_device`, which defuses the bomb before dropping;
/// any other drop of a live session is a programming error and aborts the
/// process.
#[derive(Debug)]
pub(super) struct DropBomb {
    armed: bool,
}

impl DropBomb {
    pub(super) fn armed() -> Self {
        Self { armed: true }
    }

    pub(super) fn defuse(&mut self) {
        self.armed = false;
    }
}

impl Drop for DropBomb {
    fn drop(&mut self) {
        if self.armed {
            panic!("DriverSession dropped without being revoked by the broker (lifecycle leak)");
        }
    }
}

#[must_use = "DriverSessions must be explicitly revoked via the broker"]
#[derive(Debug)]
pub struct DriverSession<const MAX_RANGES: usize, S, D = ()> {
    pub(super) id: DeviceId,
    pub(super) generation: u64,
    pub(super) bundle: ResourceBundle<MAX_RANGES>,
    pub(super) driver: D,
    pub(super) _state: PhantomData<S>,
    pub(super) bomb: DropBomb,
}

impl<const MAX_RANGES: usize, S, D> DriverSession<MAX_RANGES, S, D> {
    pub fn id(&self) -> DeviceId {
        self.id
    }
    pub fn bundle(&self) -> &ResourceBundle<MAX_RANGES> {
        &self.bundle
    }
    pub fn driver(&self) -> &D {
        &self.driver
    }

    /// S6 (INV-SYM): store a broker-issued MMIO grant in the session
    /// bundle. Lane-08 (MSI-X multi-BAR): up to
    /// [`MAX_MMIO_GRANTS_PER_DEVICE`](super::resource::MAX_MMIO_GRANTS_PER_DEVICE)
    /// DISTINCT grants per session — re-receiving an already-carried
    /// grant is a duplicate delivery and rejected, as is a receive into
    /// a full bundle. The broker-side `deliver_mmio` bound is what makes
    /// two distinct grants to one device issuable at all.
    pub fn receive_mmio(&mut self, grant: super::resource::MMIOGrant) -> Result<(), BrokerError> {
        if !grant.matches(self.id, self.generation) {
            return Err(BrokerError::ResourceGrantMismatch);
        }
        if self.bundle.mmio.iter().any(|held| *held == Some(grant)) {
            return Err(BrokerError::ResourceAlreadyDelivered);
        }
        for slot in self.bundle.mmio.iter_mut() {
            if slot.is_none() {
                *slot = Some(grant);
                return Ok(());
            }
        }
        Err(BrokerError::ResourceAlreadyDelivered)
    }

    pub fn receive_irq(&mut self, grant: super::resource::IRQGrant) -> Result<(), BrokerError> {
        if !grant.matches(self.id, self.generation) {
            return Err(BrokerError::ResourceGrantMismatch);
        }
        if self.bundle.interrupt_route.is_some() {
            return Err(BrokerError::ResourceAlreadyDelivered);
        }
        self.bundle.interrupt_route = Some(grant);
        Ok(())
    }

    pub(super) fn transition<NewS, NewD>(
        self,
        new_driver: NewD,
    ) -> DriverSession<MAX_RANGES, NewS, NewD> {
        DriverSession {
            id: self.id,
            generation: self.generation,
            bundle: self.bundle,
            driver: new_driver,
            _state: PhantomData,
            bomb: self.bomb,
        }
    }
}
