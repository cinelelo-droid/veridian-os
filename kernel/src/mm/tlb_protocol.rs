//! Deterministic state machine for an acknowledged TLB shootdown.
//!
//! This module deliberately contains no APIC or page-table access so the
//! protocol can be regression-tested on the host.  The kernel coordinator
//! serializes producers and mirrors this state with atomics for IPI handlers.

pub const MAX_PROTOCOL_CPUS: usize = 8;
pub const VALID_CPU_MASK: u64 = (1u64 << MAX_PROTOCOL_CPUS) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ShootdownState {
    Idle = 0,
    Preparing = 1,
    Published = 2,
    IpisSent = 3,
    WaitingForAcks = 4,
    Completed = 5,
    TimedOut = 6,
    Faulted = 7,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShootdownOperation {
    Map = 1,
    Unmap = 2,
    Protect = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShootdownRequest {
    pub id: u64,
    pub vspace_id: u64,
    pub generation: u64,
    pub virtual_address: u64,
    pub page_count: u16,
    pub initiator_cpu: u8,
    pub target_mask: u64,
    pub operation: ShootdownOperation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    Busy,
    InvalidTargetMask,
    NotPublished,
    NotTarget,
    StaleId,
    DuplicateAck,
    Incomplete,
    TimedOut,
}

/// Single-request host model.  A production request is serialized by the
/// coordinator lock; this model rejects a second prepare until terminal state.
pub struct ShootdownModel {
    next_id: u64,
    request: Option<ShootdownRequest>,
    acknowledged_mask: u64,
    state: ShootdownState,
}

impl ShootdownModel {
    pub const fn new() -> Self {
        Self {
            next_id: 0,
            request: None,
            acknowledged_mask: 0,
            state: ShootdownState::Idle,
        }
    }

    pub fn prepare(
        &mut self,
        vspace_id: u64,
        generation: u64,
        virtual_address: u64,
        page_count: u16,
        initiator_cpu: u8,
        target_mask: u64,
        operation: ShootdownOperation,
    ) -> Result<ShootdownRequest, ProtocolError> {
        if !matches!(
            self.state,
            ShootdownState::Idle
                | ShootdownState::Completed
                | ShootdownState::TimedOut
                | ShootdownState::Faulted
        ) {
            return Err(ProtocolError::Busy);
        }
        if target_mask & !VALID_CPU_MASK != 0 || page_count == 0 {
            return Err(ProtocolError::InvalidTargetMask);
        }
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        let request = ShootdownRequest {
            id: self.next_id,
            vspace_id,
            generation,
            virtual_address,
            page_count,
            initiator_cpu,
            target_mask,
            operation,
        };
        self.request = Some(request);
        self.acknowledged_mask = 0;
        self.state = ShootdownState::Preparing;
        Ok(request)
    }

    pub fn publish(&mut self, id: u64) -> Result<(), ProtocolError> {
        self.require_current(id)?;
        if self.state != ShootdownState::Preparing {
            return Err(ProtocolError::NotPublished);
        }
        self.state = ShootdownState::Published;
        Ok(())
    }

    pub fn ipis_sent(&mut self, id: u64) -> Result<(), ProtocolError> {
        self.require_current(id)?;
        if self.state != ShootdownState::Published {
            return Err(ProtocolError::NotPublished);
        }
        self.state = ShootdownState::IpisSent;
        self.state = ShootdownState::WaitingForAcks;
        Ok(())
    }

    pub fn acknowledge(&mut self, id: u64, cpu: usize) -> Result<(), ProtocolError> {
        self.require_current(id)?;
        if self.state != ShootdownState::WaitingForAcks {
            return Err(ProtocolError::NotPublished);
        }
        let bit = 1u64
            .checked_shl(cpu as u32)
            .ok_or(ProtocolError::NotTarget)?;
        let target_mask = self.request.expect("request checked").target_mask;
        if target_mask & bit == 0 {
            return Err(ProtocolError::NotTarget);
        }
        if self.acknowledged_mask & bit != 0 {
            return Err(ProtocolError::DuplicateAck);
        }
        self.acknowledged_mask |= bit;
        Ok(())
    }

    pub fn complete(&mut self, id: u64) -> Result<(), ProtocolError> {
        self.require_current(id)?;
        let target_mask = self.request.expect("request checked").target_mask;
        if self.acknowledged_mask != target_mask {
            return Err(ProtocolError::Incomplete);
        }
        self.state = ShootdownState::Completed;
        Ok(())
    }

    pub fn timeout(&mut self, id: u64) -> Result<(), ProtocolError> {
        self.require_current(id)?;
        if self.state != ShootdownState::WaitingForAcks {
            return Err(ProtocolError::NotPublished);
        }
        self.state = ShootdownState::TimedOut;
        Ok(())
    }

    pub const fn state(&self) -> ShootdownState {
        self.state
    }
    pub const fn acknowledged_mask(&self) -> u64 {
        self.acknowledged_mask
    }
    pub const fn request(&self) -> Option<ShootdownRequest> {
        self.request
    }

    fn require_current(&self, id: u64) -> Result<(), ProtocolError> {
        match self.request {
            Some(request) if request.id == id => Ok(()),
            _ => Err(ProtocolError::StaleId),
        }
    }
}

impl Default for ShootdownModel {
    fn default() -> Self {
        Self::new()
    }
}
