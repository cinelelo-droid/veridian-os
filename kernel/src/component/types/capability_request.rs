//! Typed, bounded capability-request declarations (CM-5A).
//!
//! These types describe declarative intent only. They do not identify concrete
//! hardware, select providers, create handles, grant authority, or authorize
//! execution. Semantic checks belong to `component-manifest-validate`.

use super::error::saturating_observed_len;
use super::{CapabilityClass, ServiceId};

/// Maximum number of capability requests in one declaration list.
pub const MAX_CAPABILITY_REQUESTS: u8 = 32;

/// Abstract filesystem scope requested by a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesystemScope {
    /// Component-private persistent data.
    ComponentData,
    /// Component-private cache data.
    ComponentCache,
    /// Temporary component data.
    Temporary,
    /// Policy-defined shared data.
    SharedData,
}

/// Requested filesystem access width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesystemAccess {
    /// Request read access only.
    ReadOnly,
    /// Request read and write access.
    ReadWrite,
}

/// A typed filesystem capability request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FilesystemCapabilityRequest {
    scope: FilesystemScope,
    access: FilesystemAccess,
}

impl FilesystemCapabilityRequest {
    /// Construct a filesystem request without introducing a host path or mount.
    pub const fn new(scope: FilesystemScope, access: FilesystemAccess) -> Self {
        Self { scope, access }
    }

    /// Return the abstract filesystem scope.
    pub const fn scope(&self) -> FilesystemScope {
        self.scope
    }

    /// Return the requested access width.
    pub const fn access(&self) -> FilesystemAccess {
        self.access
    }
}

/// Abstract network scope requested by a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkScope {
    /// The component's loopback scope.
    Loopback,
    /// The local network scope.
    LocalNetwork,
    /// The general Internet scope.
    Internet,
}

/// Network protocol qualifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkProtocol {
    /// Transmission Control Protocol.
    Tcp,
    /// User Datagram Protocol.
    Udp,
}

/// Network operation qualifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkOperation {
    /// Request outbound connection ability.
    Connect,
    /// Request listening ability.
    Listen,
}

/// A typed network capability request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkCapabilityRequest {
    scope: NetworkScope,
    protocol: NetworkProtocol,
    operation: NetworkOperation,
}

impl NetworkCapabilityRequest {
    /// Construct a network request without an endpoint, port, or socket.
    pub const fn new(
        scope: NetworkScope,
        protocol: NetworkProtocol,
        operation: NetworkOperation,
    ) -> Self {
        Self {
            scope,
            protocol,
            operation,
        }
    }

    /// Return the abstract network scope.
    pub const fn scope(&self) -> NetworkScope {
        self.scope
    }

    /// Return the protocol qualifier.
    pub const fn protocol(&self) -> NetworkProtocol {
        self.protocol
    }

    /// Return the operation qualifier.
    pub const fn operation(&self) -> NetworkOperation {
        self.operation
    }
}

/// Abstract device class requested by a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceClass {
    /// Display output.
    Display,
    /// Human input devices.
    HumanInput,
    /// Audio input.
    AudioInput,
    /// Audio output.
    AudioOutput,
    /// Camera input.
    Camera,
    /// Removable storage.
    RemovableStorage,
}

/// Requested device sharing qualifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceAccess {
    /// Shared use is requested.
    Shared,
    /// Exclusive use is requested.
    Exclusive,
}

/// A typed device capability request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceCapabilityRequest {
    device_class: DeviceClass,
    access: DeviceAccess,
}

impl DeviceCapabilityRequest {
    /// Construct a device request without naming a hardware instance.
    pub const fn new(device_class: DeviceClass, access: DeviceAccess) -> Self {
        Self {
            device_class,
            access,
        }
    }

    /// Return the abstract device class.
    pub const fn device_class(&self) -> DeviceClass {
        self.device_class
    }

    /// Return the requested sharing qualifier.
    pub const fn access(&self) -> DeviceAccess {
        self.access
    }
}

/// Service operation requested by a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceOperation {
    /// Invoke the required service.
    Invoke,
    /// Subscribe to the required service.
    Subscribe,
}

/// A typed service capability request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceCapabilityRequest {
    service_id: ServiceId,
    operation: ServiceOperation,
}

impl ServiceCapabilityRequest {
    /// Construct a service request for a logical service identity.
    pub const fn new(service_id: ServiceId, operation: ServiceOperation) -> Self {
        Self {
            service_id,
            operation,
        }
    }

    /// Return the logical service identity.
    pub const fn service_id(&self) -> ServiceId {
        self.service_id
    }

    /// Return the requested service operation.
    pub const fn operation(&self) -> ServiceOperation {
        self.operation
    }
}

/// Abstract accelerator class requested by a component.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcceleratorClass {
    /// Graphics processor.
    Gpu,
    /// Neural processor.
    Npu,
    /// Digital signal processor.
    Dsp,
}

/// Requested accelerator sharing qualifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComputeAccess {
    /// Shared use is requested.
    Shared,
    /// Exclusive use is requested.
    Exclusive,
}

/// A typed compute capability request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeCapabilityRequest {
    accelerator_class: AcceleratorClass,
    access: ComputeAccess,
}

impl ComputeCapabilityRequest {
    /// Construct a compute request without naming hardware or reserving units.
    pub const fn new(accelerator_class: AcceleratorClass, access: ComputeAccess) -> Self {
        Self {
            accelerator_class,
            access,
        }
    }

    /// Return the abstract accelerator class.
    pub const fn accelerator_class(&self) -> AcceleratorClass {
        self.accelerator_class
    }

    /// Return the requested sharing qualifier.
    pub const fn access(&self) -> ComputeAccess {
        self.access
    }
}

/// One capability request from one of the five closed capability classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityRequest {
    /// Filesystem request.
    Filesystem(FilesystemCapabilityRequest),
    /// Network request.
    Network(NetworkCapabilityRequest),
    /// Device request.
    Device(DeviceCapabilityRequest),
    /// Service request.
    Service(ServiceCapabilityRequest),
    /// Compute request.
    Compute(ComputeCapabilityRequest),
}

impl CapabilityRequest {
    /// Return the closed capability class represented by this variant.
    pub const fn class(&self) -> CapabilityClass {
        match self {
            Self::Filesystem(_) => CapabilityClass::Filesystem,
            Self::Network(_) => CapabilityClass::Network,
            Self::Device(_) => CapabilityClass::Device,
            Self::Service(_) => CapabilityClass::Service,
            Self::Compute(_) => CapabilityClass::Compute,
        }
    }

    /// Return the filesystem request, if this is a filesystem variant.
    pub const fn as_filesystem(&self) -> Option<&FilesystemCapabilityRequest> {
        match self {
            Self::Filesystem(request) => Some(request),
            _ => None,
        }
    }

    /// Return the network request, if this is a network variant.
    pub const fn as_network(&self) -> Option<&NetworkCapabilityRequest> {
        match self {
            Self::Network(request) => Some(request),
            _ => None,
        }
    }

    /// Return the device request, if this is a device variant.
    pub const fn as_device(&self) -> Option<&DeviceCapabilityRequest> {
        match self {
            Self::Device(request) => Some(request),
            _ => None,
        }
    }

    /// Return the service request, if this is a service variant.
    pub const fn as_service(&self) -> Option<&ServiceCapabilityRequest> {
        match self {
            Self::Service(request) => Some(request),
            _ => None,
        }
    }

    /// Return the compute request, if this is a compute variant.
    pub const fn as_compute(&self) -> Option<&ComputeCapabilityRequest> {
        match self {
            Self::Compute(request) => Some(request),
            _ => None,
        }
    }
}

/// Structural error while constructing a bounded request declaration list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityRequestBuildError {
    /// More than [`MAX_CAPABILITY_REQUESTS`] requests were supplied.
    TooManyCapabilityRequests {
        /// Observed length, saturated at `u32::MAX` when necessary.
        observed: u32,
        /// Whether `observed` was saturated.
        observed_saturated: bool,
        /// Maximum permitted length.
        max: u8,
    },
}

/// Ordered, bounded capability-request declarations.
///
/// The declaration model deliberately preserves input order and duplicates.
/// It permits local conflicts and performs no semantic validation; those
/// concerns belong to `component-manifest-validate`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityRequestDeclarations {
    entries: [Option<CapabilityRequest>; MAX_CAPABILITY_REQUESTS as usize],
    len: u8,
}

impl CapabilityRequestDeclarations {
    /// Construct declarations from a slice, preserving every entry.
    pub fn try_from_slice(
        requests: &[CapabilityRequest],
    ) -> Result<Self, CapabilityRequestBuildError> {
        let len = requests.len();
        if len > MAX_CAPABILITY_REQUESTS as usize {
            let (observed, observed_saturated) = saturating_observed_len(len);
            return Err(CapabilityRequestBuildError::TooManyCapabilityRequests {
                observed,
                observed_saturated,
                max: MAX_CAPABILITY_REQUESTS,
            });
        }

        let mut output = Self {
            entries: [None; MAX_CAPABILITY_REQUESTS as usize],
            len: 0,
        };
        let mut index = 0usize;
        while index < len {
            output.entries[index] = Some(requests[index]);
            index += 1;
        }
        output.len = len as u8;
        Ok(output)
    }

    /// Number of declared requests.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// Whether no requests were declared.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return a request at `index`, preserving declaration order.
    pub const fn get(&self, index: u8) -> Option<CapabilityRequest> {
        if (index as usize) < self.len as usize {
            self.entries[index as usize]
        } else {
            None
        }
    }

    /// Iterate over requests in declaration order, including duplicates.
    pub fn iter(&self) -> impl Iterator<Item = CapabilityRequest> + '_ {
        self.entries[..self.len as usize]
            .iter()
            .filter_map(|entry| *entry)
    }
}

#[cfg(test)]
mod tests;
