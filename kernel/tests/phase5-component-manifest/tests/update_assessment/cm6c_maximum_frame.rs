#![allow(missing_docs)]
//! CM-6C maximum frame: the exact 21,953-byte global maximum and the
//! 21,826-byte backend-changed profile.

mod common;

use common::dynamic::{base_owned, canonical_owned, OwnedParts};
use common::inspector::inspect;
use common::{
    cpu, display_96, linux_path_192, mem, native_symbol_64, prerelease_32, service_id_128,
};
use crate::component_manifest_types::{
    Architecture, CapabilityRequest, DependencyId, ExecutionBackend, ServiceCapabilityRequest,
    ServiceOperation, SourceEntrypoint,
};
use crate::component_manifest_update_assessment::{
    encode_update_assessment_v1_into, encoded_len_update_assessment_v1,
    fingerprint_update_assessment_v1, update_assessment_v1, MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN,
};

fn service_cap(kind: &str, index: u32) -> CapabilityRequest {
    CapabilityRequest::Service(ServiceCapabilityRequest::new(
        service_id_128(kind, index),
        ServiceOperation::Invoke,
    ))
}

fn service_dep(kind: &str, index: u32) -> DependencyId {
    DependencyId::from_service(service_id_128(kind, index))
}

/// The global-maximum pair: equal Linux backend, two max Linux entrypoints,
/// ten changed dimensions, all set deltas maximum and disjoint.
fn maximum_pair() -> (OwnedParts, OwnedParts) {
    let id = common::id_128("maxcomp", 0);
    let mut before = base_owned(&id);
    let mut after = base_owned(&id);

    before.version = (1, 0, 0, Some(prerelease_32("before", 0)));
    after.version = (2, 0, 0, Some(prerelease_32("after", 0)));
    before.display = Some(display_96("before", 0));
    after.display = Some(display_96("after", 0));
    before.architecture = Architecture::X86_64;
    after.architecture = Architecture::Aarch64;
    before.backend = ExecutionBackend::LinuxGuest;
    after.backend = ExecutionBackend::LinuxGuest;
    before.entrypoint = SourceEntrypoint::Linux(
        crate::component_manifest_types::LinuxGuestExecutable::new(&linux_path_192("before", 0)).unwrap(),
    );
    after.entrypoint = SourceEntrypoint::Linux(
        crate::component_manifest_types::LinuxGuestExecutable::new(&linux_path_192("after", 0)).unwrap(),
    );
    before.memory = mem(1_000);
    after.memory = mem(2_000);
    before.cpu = cpu(100);
    after.cpu = cpu(200);
    before.storage = mem(5_000);
    after.storage = mem(6_000);

    for i in 0..16u32 {
        before.provided.push(service_id_128("prova", i));
        after.provided.push(service_id_128("provb", i));
    }
    for i in 0..32u32 {
        before.required.push(service_dep("reqa", i));
        after.required.push(service_dep("reqb", i));
        before.capabilities.push(service_cap("reqa", i));
        after.capabilities.push(service_cap("reqb", i));
    }

    (before, after)
}

/// The backend-changed profile: Native->LinuxGuest, eleven changed kinds,
/// one max Native entrypoint + one max Linux entrypoint.
fn backend_changed_pair() -> (OwnedParts, OwnedParts) {
    let id = common::id_128("backendchg", 0);
    let mut before = base_owned(&id);
    let mut after = base_owned(&id);

    before.version = (1, 0, 0, Some(prerelease_32("before", 1)));
    after.version = (2, 0, 0, Some(prerelease_32("after", 1)));
    before.display = Some(display_96("before", 1));
    after.display = Some(display_96("after", 1));
    before.architecture = Architecture::X86_64;
    after.architecture = Architecture::Aarch64;
    before.backend = ExecutionBackend::Native;
    after.backend = ExecutionBackend::LinuxGuest;
    before.entrypoint = SourceEntrypoint::Native(
        crate::component_manifest_types::NativeSymbol::new(&native_symbol_64("before", 1)).unwrap(),
    );
    after.entrypoint = SourceEntrypoint::Linux(
        crate::component_manifest_types::LinuxGuestExecutable::new(&linux_path_192("after", 1)).unwrap(),
    );
    before.memory = mem(1_000);
    after.memory = mem(2_000);
    before.cpu = cpu(100);
    after.cpu = cpu(200);
    before.storage = mem(5_000);
    after.storage = mem(6_000);

    for i in 0..16u32 {
        before.provided.push(service_id_128("provc", i));
        after.provided.push(service_id_128("provd", i));
    }
    for i in 0..32u32 {
        before.required.push(service_dep("reqc", i));
        after.required.push(service_dep("reqd", i));
        before.capabilities.push(service_cap("reqc", i));
        after.capabilities.push(service_cap("reqd", i));
    }

    (before, after)
}

#[test]
fn maximum_frame_is_exactly_21953() {
    let (before_parts, after_parts) = maximum_pair();
    let before = canonical_owned(&before_parts);
    let after = canonical_owned(&after_parts);
    let assessment = update_assessment_v1(&before, &after).unwrap();

    let len = encoded_len_update_assessment_v1(&assessment);
    assert_eq!(len, MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN);
    assert_eq!(len, 21_953);

    let mut buffer = vec![0u8; len as usize];
    let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
        .unwrap()
        .to_vec();
    assert_eq!(frame.len(), 21_953);

    // Header length field equals 21,953.
    let header_len = u16::from_le_bytes([frame[6], frame[7]]);
    assert_eq!(header_len, 21_953);

    // Inspector consumes exactly 21,953 bytes.
    let inspected = inspect(&frame).unwrap();
    assert_eq!(inspected.total_len, 21_953);
    assert_eq!(inspected.changed_kinds.len(), 10);

    // Fingerprint is deterministic.
    let fp1 = fingerprint_update_assessment_v1(&assessment);
    let fp2 = fingerprint_update_assessment_v1(&assessment);
    assert_eq!(fp1, fp2);

    println!("maximum_frame_len={len}");
    println!("maximum_changed_kinds={}", inspected.changed_kinds.len());
}

#[test]
fn backend_changed_profile_is_exactly_21826() {
    let (before_parts, after_parts) = backend_changed_pair();
    let before = canonical_owned(&before_parts);
    let after = canonical_owned(&after_parts);
    let assessment = update_assessment_v1(&before, &after).unwrap();

    let len = encoded_len_update_assessment_v1(&assessment);
    assert_eq!(len, 21_826);
    assert!(len < MAX_UPDATE_ASSESSMENT_BINARY_V1_LEN);

    let mut buffer = vec![0u8; len as usize];
    let frame = encode_update_assessment_v1_into(&assessment, &mut buffer)
        .unwrap()
        .to_vec();
    let inspected = inspect(&frame).unwrap();
    assert_eq!(inspected.total_len, 21_826);
    assert_eq!(assessment.delta().changed_len(), 11);
    assert_eq!(inspected.changed_kinds.len(), 11);

    println!("backend_changed_len={len}");
    println!("backend_changed_kinds={}", inspected.changed_kinds.len());
}
