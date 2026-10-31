#![allow(dead_code)]

use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, ComputeAccess, ComputeCapabilityRequest, DeviceAccess,
    DeviceCapabilityRequest, DeviceClass, FilesystemAccess, FilesystemCapabilityRequest,
    FilesystemScope, NetworkOperation, NetworkProtocol, NetworkScope, ServiceCapabilityRequest,
    ServiceId, ServiceOperation,
};

pub fn provided_set_a_16() -> [ServiceId; 16] {
    std::array::from_fn(|index| {
        ServiceId::new(&format!("org.example.max.provided.a{index}")).unwrap()
    })
}

pub fn provided_set_b_16() -> [ServiceId; 16] {
    std::array::from_fn(|index| {
        ServiceId::new(&format!("org.example.max.provided.b{index}")).unwrap()
    })
}

pub fn required_set_a_32() -> [crate::component_manifest_types::DependencyId; 32] {
    std::array::from_fn(|index| {
        if index < 13 {
            crate::component_manifest_types::DependencyId::from_service(
                ServiceId::new(&format!("org.example.max.service.a{index}")).unwrap(),
            )
        } else {
            crate::component_manifest_types::DependencyId::from_component(
                crate::component_manifest_types::ComponentId::new(&format!(
                    "org.example.max.required.a{index}"
                ))
                .unwrap(),
            )
        }
    })
}

pub fn required_set_b_32() -> [crate::component_manifest_types::DependencyId; 32] {
    std::array::from_fn(|index| {
        if index < 13 {
            crate::component_manifest_types::DependencyId::from_service(
                ServiceId::new(&format!("org.example.max.service.b{index}")).unwrap(),
            )
        } else {
            crate::component_manifest_types::DependencyId::from_component(
                crate::component_manifest_types::ComponentId::new(&format!(
                    "org.example.max.required.b{index}"
                ))
                .unwrap(),
            )
        }
    })
}

pub fn required_union_32() -> [crate::component_manifest_types::DependencyId; 32] {
    std::array::from_fn(|index| {
        if index < 13 {
            crate::component_manifest_types::DependencyId::from_service(
                ServiceId::new(&format!("org.example.max.service.a{index}")).unwrap(),
            )
        } else if index < 26 {
            crate::component_manifest_types::DependencyId::from_service(
                ServiceId::new(&format!("org.example.max.service.b{}", index - 13)).unwrap(),
            )
        } else {
            crate::component_manifest_types::DependencyId::from_component(
                crate::component_manifest_types::ComponentId::new(&format!(
                    "org.example.max.required.union{index}"
                ))
                .unwrap(),
            )
        }
    })
}

pub fn capability_set_a_32() -> [CapabilityRequest; 32] {
    std::array::from_fn(|index| match index {
        0 => fs(FilesystemScope::ComponentData),
        1 => fs(FilesystemScope::ComponentCache),
        2 => fs(FilesystemScope::Temporary),
        3 => fs(FilesystemScope::SharedData),
        4 => net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        5 => net(
            NetworkScope::Loopback,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ),
        6 => net(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        7 => net(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ),
        8 => net(
            NetworkScope::Internet,
            NetworkProtocol::Tcp,
            NetworkOperation::Connect,
        ),
        9 => net(
            NetworkScope::Internet,
            NetworkProtocol::Tcp,
            NetworkOperation::Listen,
        ),
        10 => device(DeviceClass::Display, DeviceAccess::Shared),
        11 => device(DeviceClass::HumanInput, DeviceAccess::Shared),
        12 => device(DeviceClass::AudioInput, DeviceAccess::Shared),
        13 => device(DeviceClass::AudioOutput, DeviceAccess::Shared),
        14 => device(DeviceClass::Camera, DeviceAccess::Shared),
        15 => device(DeviceClass::RemovableStorage, DeviceAccess::Shared),
        16 => compute(AcceleratorClass::Gpu, ComputeAccess::Shared),
        17 => compute(AcceleratorClass::Npu, ComputeAccess::Shared),
        18 => compute(AcceleratorClass::Dsp, ComputeAccess::Shared),
        index => service(index - 19, 'a', ServiceOperation::Invoke),
    })
}

pub fn capability_set_b_32() -> [CapabilityRequest; 32] {
    std::array::from_fn(|index| match index {
        0 => fs_b(FilesystemScope::ComponentData),
        1 => fs_b(FilesystemScope::ComponentCache),
        2 => fs_b(FilesystemScope::Temporary),
        3 => fs_b(FilesystemScope::SharedData),
        4 => net(
            NetworkScope::Loopback,
            NetworkProtocol::Udp,
            NetworkOperation::Connect,
        ),
        5 => net(
            NetworkScope::Loopback,
            NetworkProtocol::Udp,
            NetworkOperation::Listen,
        ),
        6 => net(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Udp,
            NetworkOperation::Connect,
        ),
        7 => net(
            NetworkScope::LocalNetwork,
            NetworkProtocol::Udp,
            NetworkOperation::Listen,
        ),
        8 => net(
            NetworkScope::Internet,
            NetworkProtocol::Udp,
            NetworkOperation::Connect,
        ),
        9 => net(
            NetworkScope::Internet,
            NetworkProtocol::Udp,
            NetworkOperation::Listen,
        ),
        10 => device(DeviceClass::Display, DeviceAccess::Exclusive),
        11 => device(DeviceClass::HumanInput, DeviceAccess::Exclusive),
        12 => device(DeviceClass::AudioInput, DeviceAccess::Exclusive),
        13 => device(DeviceClass::AudioOutput, DeviceAccess::Exclusive),
        14 => device(DeviceClass::Camera, DeviceAccess::Exclusive),
        15 => device(DeviceClass::RemovableStorage, DeviceAccess::Exclusive),
        16 => compute(AcceleratorClass::Gpu, ComputeAccess::Exclusive),
        17 => compute(AcceleratorClass::Npu, ComputeAccess::Exclusive),
        18 => compute(AcceleratorClass::Dsp, ComputeAccess::Exclusive),
        index => service(index - 19, 'b', ServiceOperation::Subscribe),
    })
}

fn fs(scope: FilesystemScope) -> CapabilityRequest {
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
        scope,
        FilesystemAccess::ReadOnly,
    ))
}

fn fs_b(scope: FilesystemScope) -> CapabilityRequest {
    CapabilityRequest::Filesystem(FilesystemCapabilityRequest::new(
        scope,
        FilesystemAccess::ReadWrite,
    ))
}

fn net(
    scope: NetworkScope,
    protocol: NetworkProtocol,
    operation: NetworkOperation,
) -> CapabilityRequest {
    CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
        scope, protocol, operation,
    ))
}

fn device(class: DeviceClass, access: DeviceAccess) -> CapabilityRequest {
    CapabilityRequest::Device(DeviceCapabilityRequest::new(class, access))
}

fn compute(class: AcceleratorClass, access: ComputeAccess) -> CapabilityRequest {
    CapabilityRequest::Compute(ComputeCapabilityRequest::new(class, access))
}

fn service(index: usize, side: char, operation: ServiceOperation) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(
        ServiceId::new(&format!("org.example.max.service.{side}{index}")).unwrap(),
        operation,
    ))
}
