#![allow(missing_docs)]

use crate::component_manifest_types::{
    CapabilityRequest, CapabilityRequestDeclarations, ComputeCapabilityRequest,
    DeviceCapabilityRequest, FilesystemCapabilityRequest, NetworkCapabilityRequest,
    ServiceCapabilityRequest, MAX_CAPABILITY_REQUESTS,
};
use crate::component_manifest_validate::{CapabilityRequestValidationError, ValidatedCapabilityRequests};
use std::mem::size_of;

#[test]
fn records_fixed_footprints_and_bounded_storage() {
    assert_eq!(MAX_CAPABILITY_REQUESTS, 32);
    println!(
        "memory sizes: FilesystemCapabilityRequest={} NetworkCapabilityRequest={} DeviceCapabilityRequest={} ServiceCapabilityRequest={} ComputeCapabilityRequest={} CapabilityRequest={} CapabilityRequestDeclarations={} ValidatedCapabilityRequests={} CapabilityRequestValidationError={}",
        size_of::<FilesystemCapabilityRequest>(),
        size_of::<NetworkCapabilityRequest>(),
        size_of::<DeviceCapabilityRequest>(),
        size_of::<ServiceCapabilityRequest>(),
        size_of::<ComputeCapabilityRequest>(),
        size_of::<CapabilityRequest>(),
        size_of::<CapabilityRequestDeclarations>(),
        size_of::<ValidatedCapabilityRequests>(),
        size_of::<CapabilityRequestValidationError>(),
    );
    assert!(size_of::<CapabilityRequestDeclarations>() > size_of::<CapabilityRequest>());
    assert!(size_of::<ValidatedCapabilityRequests>() >= size_of::<CapabilityRequestDeclarations>());
}
