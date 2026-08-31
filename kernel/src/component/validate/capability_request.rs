//! Local validation of bounded capability-request declarations (CM-5A).
//!
//! ```text
//! CapabilityRequestDeclarations
//!         ↓ validate_capability_requests
//! ValidatedCapabilityRequests
//! ```
//!
//! The validator checks only local declaration coherence. It never grants a
//! capability, selects a provider, resolves an endpoint, creates a handle, or
//! makes a policy decision.

use core::cmp::Ordering;

use crate::component::types::{
    AcceleratorClass, CapabilityRequest, CapabilityRequestDeclarations, ComputeAccess,
    DependencyId, DeviceAccess, DeviceClass, FilesystemAccess, FilesystemScope, NetworkOperation,
    ServiceId, ServiceOperation, MAX_CAPABILITY_REQUESTS,
};

use super::ValidatedServiceDependencies;

/// Validated, unique, canonically ordered capability requests.
///
/// This type has no public constructor or mutation API. It is produced only by
/// [`validate_capability_requests`] and remains a policy input, not a policy
/// result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedCapabilityRequests {
    entries: [Option<CapabilityRequest>; MAX_CAPABILITY_REQUESTS as usize],
    len: u8,
}

impl ValidatedCapabilityRequests {
    /// Number of validated requests.
    pub const fn len(&self) -> u8 {
        self.len
    }

    /// Whether no requests remain after validation.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Return a request at its canonical output index.
    pub const fn get(&self, index: u8) -> Option<CapabilityRequest> {
        if (index as usize) < self.len as usize {
            self.entries[index as usize]
        } else {
            None
        }
    }

    /// Iterate over validated requests in canonical order.
    pub fn iter(&self) -> impl Iterator<Item = CapabilityRequest> + '_ {
        self.entries[..self.len as usize]
            .iter()
            .filter_map(|entry| *entry)
    }
}

/// Deterministic local validation error for capability requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityRequestValidationError {
    /// A service request has no matching required service dependency.
    ServiceRequestWithoutDependency {
        /// Requested service identity.
        service_id: ServiceId,
        /// Index in the declaration input.
        request_index: u8,
    },
    /// Shared and exclusive requests target one device class.
    ConflictingDeviceAccess {
        /// Device class targeted by both requests.
        device_class: DeviceClass,
        /// First declaration index.
        first_index: u8,
        /// Second declaration index.
        second_index: u8,
        /// Access in the first declaration.
        first_access: DeviceAccess,
        /// Access in the second declaration.
        second_access: DeviceAccess,
    },
    /// Shared and exclusive requests target one accelerator class.
    ConflictingComputeAccess {
        /// Accelerator class targeted by both requests.
        accelerator_class: AcceleratorClass,
        /// First declaration index.
        first_index: u8,
        /// Second declaration index.
        second_index: u8,
        /// Access in the first declaration.
        first_access: ComputeAccess,
        /// Access in the second declaration.
        second_access: ComputeAccess,
    },
    /// Read-only and read-write requests target one filesystem scope.
    RedundantFilesystemAccess {
        /// Filesystem scope targeted by both requests.
        scope: FilesystemScope,
        /// Index of the read-only request.
        read_only_index: u8,
        /// Index of the read-write request.
        read_write_index: u8,
    },
    /// The same complete request appears more than once.
    DuplicateCapabilityRequest {
        /// The duplicated request.
        request: CapabilityRequest,
        /// Index of the first occurrence.
        first_index: u8,
        /// Index of the duplicate occurrence.
        duplicate_index: u8,
    },
}

/// Validate and canonically order a bounded capability-request declaration list.
///
/// The declarations are consumed. Service requests are checked only against
/// the supplied [`ValidatedServiceDependencies`]. Errors are considered in
/// this exact precedence order: missing service dependency, device conflict,
/// compute conflict, filesystem redundancy, then exact duplicate.
#[allow(clippy::result_large_err)]
pub fn validate_capability_requests(
    service_dependencies: &ValidatedServiceDependencies,
    declarations: CapabilityRequestDeclarations,
) -> Result<ValidatedCapabilityRequests, CapabilityRequestValidationError> {
    let len = declarations.len();
    let mut entries = [None; MAX_CAPABILITY_REQUESTS as usize];
    let mut index = 0u8;
    while index < len {
        entries[index as usize] = declarations.get(index);
        index += 1;
    }

    // 1. Missing required service dependencies, in declaration order.
    let mut service_index = 0u8;
    while service_index < len {
        if let Some(CapabilityRequest::Service(request)) = entries[service_index as usize] {
            if !has_required_service(service_dependencies, request.service_id()) {
                return Err(
                    CapabilityRequestValidationError::ServiceRequestWithoutDependency {
                        service_id: request.service_id(),
                        request_index: service_index,
                    },
                );
            }
        }
        service_index += 1;
    }

    // Pair categories use second index first, then first index, as specified.
    let mut second = 1u8;
    while second < len {
        let mut first = 0u8;
        while first < second {
            if let (Some(CapabilityRequest::Device(left)), Some(CapabilityRequest::Device(right))) =
                (entries[first as usize], entries[second as usize])
            {
                if left.device_class() == right.device_class() && left.access() != right.access() {
                    return Err(CapabilityRequestValidationError::ConflictingDeviceAccess {
                        device_class: left.device_class(),
                        first_index: first,
                        second_index: second,
                        first_access: left.access(),
                        second_access: right.access(),
                    });
                }
            }
            first += 1;
        }
        second += 1;
    }

    // 3. Conflicting compute access.
    let mut second = 1u8;
    while second < len {
        let mut first = 0u8;
        while first < second {
            if let (
                Some(CapabilityRequest::Compute(left)),
                Some(CapabilityRequest::Compute(right)),
            ) = (entries[first as usize], entries[second as usize])
            {
                if left.accelerator_class() == right.accelerator_class()
                    && left.access() != right.access()
                {
                    return Err(CapabilityRequestValidationError::ConflictingComputeAccess {
                        accelerator_class: left.accelerator_class(),
                        first_index: first,
                        second_index: second,
                        first_access: left.access(),
                        second_access: right.access(),
                    });
                }
            }
            first += 1;
        }
        second += 1;
    }

    // 4. Read-only + read-write for one scope is redundant.
    let mut second = 1u8;
    while second < len {
        let mut first = 0u8;
        while first < second {
            if let (
                Some(CapabilityRequest::Filesystem(left)),
                Some(CapabilityRequest::Filesystem(right)),
            ) = (entries[first as usize], entries[second as usize])
            {
                if left.scope() == right.scope() && left.access() != right.access() {
                    let (read_only_index, read_write_index) =
                        if left.access() == FilesystemAccess::ReadOnly {
                            (first, second)
                        } else {
                            (second, first)
                        };
                    return Err(
                        CapabilityRequestValidationError::RedundantFilesystemAccess {
                            scope: left.scope(),
                            read_only_index,
                            read_write_index,
                        },
                    );
                }
            }
            first += 1;
        }
        second += 1;
    }

    // 5. Exact duplicates across all request classes.
    let mut second = 1u8;
    while second < len {
        let mut first = 0u8;
        while first < second {
            if entries[first as usize] == entries[second as usize] {
                if let Some(request) = entries[second as usize] {
                    return Err(
                        CapabilityRequestValidationError::DuplicateCapabilityRequest {
                            request,
                            first_index: first,
                            duplicate_index: second,
                        },
                    );
                }
            }
            first += 1;
        }
        second += 1;
    }

    insertion_sort(&mut entries, len);
    Ok(ValidatedCapabilityRequests { entries, len })
}

fn has_required_service(
    service_dependencies: &ValidatedServiceDependencies,
    service_id: ServiceId,
) -> bool {
    let target = DependencyId::from_service(service_id);
    service_dependencies
        .required_iter()
        .any(|dependency| dependency == target)
}

fn insertion_sort(
    entries: &mut [Option<CapabilityRequest>; MAX_CAPABILITY_REQUESTS as usize],
    len: u8,
) {
    let mut index = 1usize;
    while index < len as usize {
        let key = entries[index];
        let mut position = index;
        while position > 0 {
            let previous = entries[position - 1];
            if !is_greater(previous, key) {
                break;
            }
            entries[position] = previous;
            position -= 1;
        }
        entries[position] = key;
        index += 1;
    }
}

fn is_greater(left: Option<CapabilityRequest>, right: Option<CapabilityRequest>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => compare_requests(&left, &right) == Ordering::Greater,
        _ => false,
    }
}

fn compare_requests(left: &CapabilityRequest, right: &CapabilityRequest) -> Ordering {
    match (left, right) {
        (CapabilityRequest::Filesystem(left), CapabilityRequest::Filesystem(right)) => {
            compare_filesystem(left.scope(), left.access(), right.scope(), right.access())
        }
        (CapabilityRequest::Network(left), CapabilityRequest::Network(right)) => compare_network(
            left.scope(),
            left.protocol(),
            left.operation(),
            right.scope(),
            right.protocol(),
            right.operation(),
        ),
        (CapabilityRequest::Device(left), CapabilityRequest::Device(right)) => compare_device(
            left.device_class(),
            left.access(),
            right.device_class(),
            right.access(),
        ),
        (CapabilityRequest::Service(left), CapabilityRequest::Service(right)) => {
            let by_id = left
                .service_id()
                .as_bytes()
                .cmp(right.service_id().as_bytes());
            if by_id == Ordering::Equal {
                service_operation_rank(left.operation())
                    .cmp(&service_operation_rank(right.operation()))
            } else {
                by_id
            }
        }
        (CapabilityRequest::Compute(left), CapabilityRequest::Compute(right)) => {
            let by_class = accelerator_rank(left.accelerator_class())
                .cmp(&accelerator_rank(right.accelerator_class()));
            if by_class == Ordering::Equal {
                compute_access_rank(left.access()).cmp(&compute_access_rank(right.access()))
            } else {
                by_class
            }
        }
        _ => capability_class_rank(left).cmp(&capability_class_rank(right)),
    }
}

fn compare_filesystem(
    left_scope: FilesystemScope,
    left_access: FilesystemAccess,
    right_scope: FilesystemScope,
    right_access: FilesystemAccess,
) -> Ordering {
    let by_scope = filesystem_scope_rank(left_scope).cmp(&filesystem_scope_rank(right_scope));
    if by_scope == Ordering::Equal {
        filesystem_access_rank(left_access).cmp(&filesystem_access_rank(right_access))
    } else {
        by_scope
    }
}

fn compare_network(
    left_scope: crate::component::types::NetworkScope,
    left_protocol: crate::component::types::NetworkProtocol,
    left_operation: NetworkOperation,
    right_scope: crate::component::types::NetworkScope,
    right_protocol: crate::component::types::NetworkProtocol,
    right_operation: NetworkOperation,
) -> Ordering {
    let by_scope = network_scope_rank(left_scope).cmp(&network_scope_rank(right_scope));
    if by_scope != Ordering::Equal {
        return by_scope;
    }
    let by_protocol =
        network_protocol_rank(left_protocol).cmp(&network_protocol_rank(right_protocol));
    if by_protocol != Ordering::Equal {
        return by_protocol;
    }
    network_operation_rank(left_operation).cmp(&network_operation_rank(right_operation))
}

fn compare_device(
    left_class: DeviceClass,
    left_access: DeviceAccess,
    right_class: DeviceClass,
    right_access: DeviceAccess,
) -> Ordering {
    let by_class = device_class_rank(left_class).cmp(&device_class_rank(right_class));
    if by_class == Ordering::Equal {
        device_access_rank(left_access).cmp(&device_access_rank(right_access))
    } else {
        by_class
    }
}

fn capability_class_rank(request: &CapabilityRequest) -> u8 {
    match request {
        CapabilityRequest::Filesystem(_) => 0,
        CapabilityRequest::Network(_) => 1,
        CapabilityRequest::Device(_) => 2,
        CapabilityRequest::Service(_) => 3,
        CapabilityRequest::Compute(_) => 4,
    }
}

fn filesystem_scope_rank(value: FilesystemScope) -> u8 {
    match value {
        FilesystemScope::ComponentData => 0,
        FilesystemScope::ComponentCache => 1,
        FilesystemScope::Temporary => 2,
        FilesystemScope::SharedData => 3,
    }
}

fn filesystem_access_rank(value: FilesystemAccess) -> u8 {
    match value {
        FilesystemAccess::ReadOnly => 0,
        FilesystemAccess::ReadWrite => 1,
    }
}

fn network_scope_rank(value: crate::component::types::NetworkScope) -> u8 {
    match value {
        crate::component::types::NetworkScope::Loopback => 0,
        crate::component::types::NetworkScope::LocalNetwork => 1,
        crate::component::types::NetworkScope::Internet => 2,
    }
}

fn network_protocol_rank(value: crate::component::types::NetworkProtocol) -> u8 {
    match value {
        crate::component::types::NetworkProtocol::Tcp => 0,
        crate::component::types::NetworkProtocol::Udp => 1,
    }
}

fn network_operation_rank(value: NetworkOperation) -> u8 {
    match value {
        NetworkOperation::Connect => 0,
        NetworkOperation::Listen => 1,
    }
}

fn device_class_rank(value: DeviceClass) -> u8 {
    match value {
        DeviceClass::Display => 0,
        DeviceClass::HumanInput => 1,
        DeviceClass::AudioInput => 2,
        DeviceClass::AudioOutput => 3,
        DeviceClass::Camera => 4,
        DeviceClass::RemovableStorage => 5,
    }
}

fn device_access_rank(value: DeviceAccess) -> u8 {
    match value {
        DeviceAccess::Shared => 0,
        DeviceAccess::Exclusive => 1,
    }
}

fn service_operation_rank(value: ServiceOperation) -> u8 {
    match value {
        ServiceOperation::Invoke => 0,
        ServiceOperation::Subscribe => 1,
    }
}

fn accelerator_rank(value: AcceleratorClass) -> u8 {
    match value {
        AcceleratorClass::Gpu => 0,
        AcceleratorClass::Npu => 1,
        AcceleratorClass::Dsp => 2,
    }
}

fn compute_access_rank(value: ComputeAccess) -> u8 {
    match value {
        ComputeAccess::Shared => 0,
        ComputeAccess::Exclusive => 1,
    }
}

#[cfg(test)]
mod tests;
