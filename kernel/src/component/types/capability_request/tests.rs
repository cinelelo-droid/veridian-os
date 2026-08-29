use super::*;
use super::super::ServiceId;

fn service(value: &str) -> ServiceId {
    ServiceId::new(value).unwrap()
}

fn fs(scope: FilesystemScope, access: FilesystemAccess) -> CapabilityRequest {
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(scope, access))
}

fn net(
    scope: NetworkScope,
    protocol: NetworkProtocol,
    operation: NetworkOperation,
) -> CapabilityRequest {
    CapabilityRequest::Network(NetworkCapabilityRequest::new(scope, protocol, operation))
}

fn device(class: DeviceClass, access: DeviceAccess) -> CapabilityRequest {
    CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access))
}

fn service_request(name: &str, operation: ServiceOperation) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(service(name), operation))
}

fn compute(class: AcceleratorClass, access: ComputeAccess) -> CapabilityRequest {
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}

#[test]
fn every_vocabulary_variant_has_const_getters() {
    let filesystem =
        FilesystemCapabilityRequest::new(FilesystemScope::SharedData, FilesystemAccess::ReadWrite);
    assert_eq!(filesystem.scope(), FilesystemScope::SharedData);
    assert_eq!(filesystem.access(), FilesystemAccess::ReadWrite);

    let network = NetworkCapabilityRequest::new(
        NetworkScope::Internet,
        NetworkProtocol::Udp,
        NetworkOperation::Listen,
    );
    assert_eq!(network.scope(), NetworkScope::Internet);
    assert_eq!(network.protocol(), NetworkProtocol::Udp);
    assert_eq!(network.operation(), NetworkOperation::Listen);

    let device_value = DeviceCapabilityRequest::new(DeviceClass::Camera, DeviceAccess::Exclusive);
    assert_eq!(device_value.device_class(), DeviceClass::Camera);
    assert_eq!(device_value.access(), DeviceAccess::Exclusive);

    let service_value = ServiceCapabilityRequest::new(
        service("org.example.service.audio"),
        ServiceOperation::Subscribe,
    );
    assert_eq!(
        service_value.service_id(),
        service("org.example.service.audio")
    );
    assert_eq!(service_value.operation(), ServiceOperation::Subscribe);

    let compute_value = ComputeCapabilityRequest::new(AcceleratorClass::Dsp, ComputeAccess::Shared);
    assert_eq!(compute_value.accelerator_class(), AcceleratorClass::Dsp);
    assert_eq!(compute_value.access(), ComputeAccess::Shared);
}

#[test]
fn capability_variants_map_to_the_existing_closed_classes() {
    let requests = [
        fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly),
        net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        device(DeviceClass::Display, DeviceAccess::Shared),
        service_request("org.example.service.a", ServiceOperation::Invoke),
        compute(AcceleratorClass::Gpu, ComputeAccess::Shared),
    ];
    let classes = [
        CapabilityClass::Filesystem,
        CapabilityClass::Network,
        CapabilityClass::Device,
        CapabilityClass::Service,
        CapabilityClass::Compute,
    ];
    for (request, class) in requests.iter().zip(classes) {
        assert_eq!(request.class(), class);
    }
}

#[test]
fn as_variant_accessors_are_class_separated() {
    let requests = [
        fs(FilesystemScope::Temporary, FilesystemAccess::ReadOnly),
        net(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        device(DeviceClass::HumanInput, DeviceAccess::Shared),
        service_request("org.example.service.a", ServiceOperation::Invoke),
        compute(AcceleratorClass::Npu, ComputeAccess::Exclusive),
    ];
    assert!(requests[0].as_filesystem().is_some());
    assert!(requests[0].as_network().is_none());
    assert!(requests[1].as_network().is_some());
    assert!(requests[1].as_device().is_none());
    assert!(requests[2].as_device().is_some());
    assert!(requests[2].as_service().is_none());
    assert!(requests[3].as_service().is_some());
    assert!(requests[3].as_compute().is_none());
    assert!(requests[4].as_compute().is_some());
    assert!(requests[4].as_filesystem().is_none());
}

#[test]
fn declaration_empty_and_get_bounds() {
    let declarations = CapabilityRequestDeclarations::try_from_slice(&[]).unwrap();
    assert_eq!(declarations.len(), 0);
    assert!(declarations.is_empty());
    assert_eq!(declarations.get(0), None);
}

#[test]
fn declaration_preserves_order_duplicates_and_conflicts() {
    let duplicate = fs(FilesystemScope::ComponentData, FilesystemAccess::ReadOnly);
    let conflict = device(DeviceClass::Display, DeviceAccess::Exclusive);
    let requests = [duplicate, conflict, duplicate];
    let declarations = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap();
    assert_eq!(declarations.len(), 3);
    assert_eq!(declarations.get(0), Some(duplicate));
    assert_eq!(declarations.get(1), Some(conflict));
    assert_eq!(declarations.get(2), Some(duplicate));
    assert_eq!(declarations.get(3), None);
    assert_eq!(declarations.iter().collect::<std::vec::Vec<_>>(), requests);
}

#[test]
fn declaration_accepts_exact_maximum() {
    let request = net(
        NetworkScope::Loopback,
        NetworkProtocol::Tcp,
        NetworkOperation::Connect,
    );
    let requests = [request; MAX_CAPABILITY_REQUESTS as usize];
    let declarations = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap();
    assert_eq!(declarations.len(), MAX_CAPABILITY_REQUESTS);
    assert_eq!(declarations.get(MAX_CAPABILITY_REQUESTS - 1), Some(request));
}

#[test]
fn declaration_all_lengths_have_dense_getters_and_iterators() {
    let request = net(
        NetworkScope::Internet,
        NetworkProtocol::Udp,
        NetworkOperation::Listen,
    );
    let requests = [request; MAX_CAPABILITY_REQUESTS as usize];
    for length in 0..=MAX_CAPABILITY_REQUESTS as usize {
        let declarations =
            CapabilityRequestDeclarations::try_from_slice(&requests[..length]).unwrap();
        assert_eq!(declarations.len(), length as u8);
        assert_eq!(declarations.iter().count(), length);
        for index in 0..length as u8 {
            assert_eq!(declarations.get(index), Some(request));
        }
        assert_eq!(declarations.get(length as u8), None);
    }
}

#[test]
fn declaration_rejects_overflow_before_copying() {
    let request = fs(FilesystemScope::ComponentCache, FilesystemAccess::ReadOnly);
    let requests = [request; MAX_CAPABILITY_REQUESTS as usize + 1];
    let error = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap_err();
    assert_eq!(
        error,
        CapabilityRequestBuildError::TooManyCapabilityRequests {
            observed: 33,
            observed_saturated: false,
            max: MAX_CAPABILITY_REQUESTS,
        }
    );
}

#[test]
fn declaration_clone_and_equality_are_integral() {
    let requests = [
        service_request("org.example.service.a", ServiceOperation::Invoke),
        compute(AcceleratorClass::Gpu, ComputeAccess::Shared),
    ];
    let declarations = CapabilityRequestDeclarations::try_from_slice(&requests).unwrap();
    assert_eq!(declarations.clone(), declarations);
    assert_ne!(
        declarations,
        CapabilityRequestDeclarations::try_from_slice(&[requests[1], requests[0]]).unwrap()
    );
}
