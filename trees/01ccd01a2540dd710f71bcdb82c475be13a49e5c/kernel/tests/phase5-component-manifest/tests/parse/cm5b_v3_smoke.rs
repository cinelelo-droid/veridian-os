#![allow(missing_docs)]

use crate::component_manifest_parse::{
    parse_manifest, parse_manifest_document_default, ParseErrorDetail, ParseErrorKind, SourceField,
};
use crate::component_manifest_types::{
    AcceleratorClass, CapabilityRequest, ComputeAccess, DeviceAccess, DeviceClass,
    FilesystemAccess, FilesystemScope, NetworkOperation, NetworkProtocol, NetworkScope,
    ServiceOperation,
};

fn base(extra: &str) -> String {
    format!(
        "manifest_version = \"3.0\"\ncomponent_id = \"org.example.app\"\ncomponent_version = \"1.0.0\"\narchitecture = \"x86_64\"\nexecution_backend = \"native\"\n{extra}[entrypoint]\nkind = \"native_symbol\"\ntarget = \"main\"\n"
    )
}

fn v3(input: &str) -> crate::component_manifest_types::SourceManifestV3 {
    parse_manifest_document_default(input.as_bytes())
        .unwrap()
        .into_v3()
        .unwrap()
}

#[test]
fn dispatches_3_0_and_preserves_v1_only_api() {
    let source = base("capability_requests = [\"compute:gpu:shared\"]\n");
    let parsed = parse_manifest_document_default(source.as_bytes()).unwrap();
    assert!(parsed.as_v3().is_some());
    assert_eq!(
        parsed.manifest_version(),
        crate::component_manifest_types::ManifestVersion::new(3, 0).unwrap()
    );
    assert_eq!(
        parse_manifest(
            source.as_bytes(),
            crate::component_manifest_parse::ParseLimits::default_profile()
        )
        .unwrap_err()
        .kind(),
        ParseErrorKind::UnsupportedManifestVersion
    );
}

#[test]
fn recognizes_every_request_class_and_qualifier() {
    let requests = [
        (
            "filesystem:component-data:read-only",
            CapabilityRequest::Filesystem(
                crate::component_manifest_types::FilesystemCapabilityRequest::new(
                    FilesystemScope::ComponentData,
                    FilesystemAccess::ReadOnly,
                ),
            ),
        ),
        (
            "filesystem:component-cache:read-write",
            CapabilityRequest::Filesystem(
                crate::component_manifest_types::FilesystemCapabilityRequest::new(
                    FilesystemScope::ComponentCache,
                    FilesystemAccess::ReadWrite,
                ),
            ),
        ),
        (
            "filesystem:temporary:read-only",
            CapabilityRequest::Filesystem(
                crate::component_manifest_types::FilesystemCapabilityRequest::new(
                    FilesystemScope::Temporary,
                    FilesystemAccess::ReadOnly,
                ),
            ),
        ),
        (
            "filesystem:shared-data:read-write",
            CapabilityRequest::Filesystem(
                crate::component_manifest_types::FilesystemCapabilityRequest::new(
                    FilesystemScope::SharedData,
                    FilesystemAccess::ReadWrite,
                ),
            ),
        ),
        (
            "network:loopback:tcp:connect",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                NetworkScope::Loopback,
                NetworkProtocol::Tcp,
                NetworkOperation::Connect,
            )),
        ),
        (
            "network:local-network:udp:listen",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                NetworkScope::LocalNetwork,
                NetworkProtocol::Udp,
                NetworkOperation::Listen,
            )),
        ),
        (
            "network:internet:tcp:listen",
            CapabilityRequest::Network(crate::component_manifest_types::NetworkCapabilityRequest::new(
                NetworkScope::Internet,
                NetworkProtocol::Tcp,
                NetworkOperation::Listen,
            )),
        ),
        (
            "device:display:shared",
            CapabilityRequest::Device(crate::component_manifest_types::DeviceCapabilityRequest::new(
                DeviceClass::Display,
                DeviceAccess::Shared,
            )),
        ),
        (
            "device:human-input:exclusive",
            CapabilityRequest::Device(crate::component_manifest_types::DeviceCapabilityRequest::new(
                DeviceClass::HumanInput,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "device:audio-input:shared",
            CapabilityRequest::Device(crate::component_manifest_types::DeviceCapabilityRequest::new(
                DeviceClass::AudioInput,
                DeviceAccess::Shared,
            )),
        ),
        (
            "device:audio-output:exclusive",
            CapabilityRequest::Device(crate::component_manifest_types::DeviceCapabilityRequest::new(
                DeviceClass::AudioOutput,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "device:camera:shared",
            CapabilityRequest::Device(crate::component_manifest_types::DeviceCapabilityRequest::new(
                DeviceClass::Camera,
                DeviceAccess::Shared,
            )),
        ),
        (
            "device:removable-storage:exclusive",
            CapabilityRequest::Device(crate::component_manifest_types::DeviceCapabilityRequest::new(
                DeviceClass::RemovableStorage,
                DeviceAccess::Exclusive,
            )),
        ),
        (
            "service:org.example.logging:invoke",
            CapabilityRequest::Service(crate::component_manifest_types::ServiceCapabilityRequest::new(
                crate::component_manifest_types::ServiceId::new("org.example.logging").unwrap(),
                ServiceOperation::Invoke,
            )),
        ),
        (
            "service:org.example.logging:subscribe",
            CapabilityRequest::Service(crate::component_manifest_types::ServiceCapabilityRequest::new(
                crate::component_manifest_types::ServiceId::new("org.example.logging").unwrap(),
                ServiceOperation::Subscribe,
            )),
        ),
        (
            "compute:gpu:shared",
            CapabilityRequest::Compute(crate::component_manifest_types::ComputeCapabilityRequest::new(
                AcceleratorClass::Gpu,
                ComputeAccess::Shared,
            )),
        ),
        (
            "compute:npu:exclusive",
            CapabilityRequest::Compute(crate::component_manifest_types::ComputeCapabilityRequest::new(
                AcceleratorClass::Npu,
                ComputeAccess::Exclusive,
            )),
        ),
        (
            "compute:dsp:shared",
            CapabilityRequest::Compute(crate::component_manifest_types::ComputeCapabilityRequest::new(
                AcceleratorClass::Dsp,
                ComputeAccess::Shared,
            )),
        ),
    ];
    for (token, expected) in requests {
        let parsed = v3(&base(&format!("capability_requests = [\"{token}\"]\n")));
        assert_eq!(
            parsed.capability_requests().get(0),
            Some(expected),
            "{token}"
        );
    }
}

#[test]
fn preserves_order_duplicates_conflicts_and_v2_declarations() {
    let source = base(
        "provided_services = [\"org.example.logging\"]\nrequired_dependencies = [\"service:org.example.logging\"]\ncapability_requests = [\"compute:gpu:shared\", \"filesystem:temporary:read-only\", \"compute:gpu:shared\", \"filesystem:temporary:read-write\"]\n",
    );
    let parsed = v3(&source);
    assert_eq!(
        parsed
            .service_dependencies()
            .provided()
            .get(0)
            .unwrap()
            .as_str(),
        "org.example.logging"
    );
    assert_eq!(parsed.capability_requests().len(), 4);
    assert_eq!(
        parsed.capability_requests().get(0),
        parsed.capability_requests().get(2)
    );
}

#[test]
fn single_and_multiline_arrays_accept_comments_crlf_and_blanks() {
    let source = "manifest_version = \"3.0\"\r\ncomponent_id = \"org.example.app\"\r\ncomponent_version = \"1.0.0\"\r\narchitecture = \"x86_64\" # root\r\nexecution_backend = \"native\"\r\ncapability_requests = [\r\n  # comment\r\n  \"filesystem:component-data:read-write\", # trailing\r\n\r\n  \"network:internet:tcp:connect\",\r\n]\r\n[entrypoint]\r\nkind = \"native_symbol\"\r\ntarget = \"main\"\r\n";
    let parsed = v3(source);
    assert_eq!(parsed.capability_requests().len(), 2);
}

fn assert_detail(source: &str, detail: ParseErrorDetail) {
    let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
    assert_eq!(error.kind(), ParseErrorKind::InvalidFieldValue);
    assert_eq!(error.field(), Some(SourceField::CapabilityRequests));
    assert_eq!(error.detail(), detail);
}

#[test]
fn malformed_capability_tokens_have_integral_details() {
    let cases = [
        (
            "capability_requests = [\"filesystem:bad:read-only\"]\n",
            ParseErrorDetail::UnknownFilesystemScope,
            90,
        ),
        (
            "capability_requests = [\"filesystem:temporary:bad\"]\n",
            ParseErrorDetail::UnknownFilesystemAccess,
            99,
        ),
        (
            "capability_requests = [\"network:bad:tcp:connect\"]\n",
            ParseErrorDetail::UnknownNetworkScope,
            85,
        ),
        (
            "capability_requests = [\"network:internet:bad:connect\"]\n",
            ParseErrorDetail::UnknownNetworkProtocol,
            94,
        ),
        (
            "capability_requests = [\"network:internet:tcp:bad\"]\n",
            ParseErrorDetail::UnknownNetworkOperation,
            98,
        ),
        (
            "capability_requests = [\"device:bad:shared\"]\n",
            ParseErrorDetail::UnknownDeviceClass,
            84,
        ),
        (
            "capability_requests = [\"device:camera:bad\"]\n",
            ParseErrorDetail::UnknownDeviceAccess,
            91,
        ),
        (
            "capability_requests = [\"service:org.example.logging:bad\"]\n",
            ParseErrorDetail::UnknownServiceOperation,
            105,
        ),
        (
            "capability_requests = [\"compute:bad:shared\"]\n",
            ParseErrorDetail::UnknownAcceleratorClass,
            84,
        ),
        (
            "capability_requests = [\"compute:gpu:bad\"]\n",
            ParseErrorDetail::UnknownComputeAccess,
            88,
        ),
    ];
    for (suffix, detail, _) in cases {
        let source = base(suffix);
        let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
        assert_eq!(error.field(), Some(SourceField::CapabilityRequests));
        assert_eq!(error.detail(), detail, "{suffix}");
    }
}

#[test]
fn malformed_shapes_and_version_fields_are_rejected_without_fallback() {
    let source = base("capability_requests = [\"filesystem:temporary\"]\n");
    assert_detail(&source, ParseErrorDetail::CapabilitySegmentCountMismatch);
    for version in ["1.0", "2.0"] {
        let source =
            base("capability_requests = [\"compute:gpu:shared\"]\n").replace("3.0", version);
        let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
        assert_eq!(error.kind(), ParseErrorKind::UnknownField);
    }
}

#[test]
fn empty_maximum_and_excess_arrays_are_bounded() {
    assert!(v3(&base("capability_requests = []\n"))
        .capability_requests()
        .is_empty());
    let tokens = (0..32)
        .map(|_| "    \"compute:gpu:shared\",\n")
        .collect::<String>();
    assert_eq!(
        v3(&base(&format!("capability_requests = [\n{tokens}]\n")))
            .capability_requests()
            .len(),
        32
    );
    let tokens = (0..33)
        .map(|_| "    \"compute:gpu:shared\",\n")
        .collect::<String>();
    let source = base(&format!("capability_requests = [\n{tokens}]\n"));
    let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
    assert_eq!(error.detail(), ParseErrorDetail::TooManyArrayItems);
}

#[test]
fn v1_and_v2_reject_capability_requests_as_unknown_fields() {
    for version in ["1.0", "2.0"] {
        let source =
            base("capability_requests = [\"compute:gpu:shared\"]\n").replace("3.0", version);
        let error = parse_manifest_document_default(source.as_bytes()).unwrap_err();
        assert_eq!(error.kind(), ParseErrorKind::UnknownField);
    }
}
