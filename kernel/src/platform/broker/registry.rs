//! Driver registry and hardware signatures (sandbox lib.rs:67-199, verbatim;
//! imports re-rooted).

use super::error::BrokerError;
use super::resource::ResourceBundle;
use crate::platform::device_tree::{DeviceId, DeviceType, PlatformDevice};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HardwareSignature {
    Exact(DeviceId),
    DeviceType(DeviceType),
}

pub trait DriverFactory<const MAX_RANGES: usize> {
    fn signature(&self) -> HardwareSignature;
    fn instantiate(&self, device: &PlatformDevice) -> Result<(), BrokerError>;
    fn activate_matched(&self, bundle: &mut ResourceBundle<MAX_RANGES>) -> Result<(), BrokerError>;
}

pub struct DriverRegistry<'a, const MAX_RANGES: usize, const MAX_DRIVERS: usize> {
    factories: [Option<&'a dyn DriverFactory<MAX_RANGES>>; MAX_DRIVERS],
    count: usize,
}

impl<'a, const MAX_RANGES: usize, const MAX_DRIVERS: usize>
    DriverRegistry<'a, MAX_RANGES, MAX_DRIVERS>
{
    pub fn new() -> Self {
        Self {
            factories: [None; MAX_DRIVERS],
            count: 0,
        }
    }
}

impl<'a, const MAX_RANGES: usize, const MAX_DRIVERS: usize> Default
    for DriverRegistry<'a, MAX_RANGES, MAX_DRIVERS>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, const MAX_RANGES: usize, const MAX_DRIVERS: usize>
    DriverRegistry<'a, MAX_RANGES, MAX_DRIVERS>
{
    pub fn register(
        &mut self,
        factory: &'a dyn DriverFactory<MAX_RANGES>,
    ) -> Result<(), BrokerError> {
        if self.count >= MAX_DRIVERS {
            return Err(BrokerError::InvalidStateTransition);
        }
        self.factories[self.count] = Some(factory);
        self.count += 1;
        Ok(())
    }

    pub fn find_match(&self, device: &PlatformDevice) -> Option<&'a dyn DriverFactory<MAX_RANGES>> {
        for i in 0..self.count {
            if let Some(factory) = self.factories[i] {
                match factory.signature() {
                    HardwareSignature::Exact(id) => {
                        if id == device.id() {
                            return Some(factory);
                        }
                    }
                    HardwareSignature::DeviceType(dt) => {
                        if dt == device.device_type() {
                            return Some(factory);
                        }
                    }
                }
            }
        }
        None
    }
}
