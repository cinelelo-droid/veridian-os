//! Host coverage for the Guest Control Protocol validation vocabulary
//! (Lane 4, Wave-6).
//!
//! Exercises the production wire validation in
//! `kernel/src/guest_control/wire.rs`, mounted by `#[path]` in this harness
//! (see `lib.rs`): flag admission, per-message flag intrinsic rules,
//! message-type and role vocabularies, the feature dependency matrix and
//! version-set validation, version ranges, and `HelloPayload` validation.
//! This is vocabulary coverage only: the Guest Control plane has no
//! production caller in the kernel boot path (see
//! `docs/validation/2026-12-09-linux-guest-boot-blockers.md`), and nothing
//! here claims a guest boots.

use crate::guest_control::wire::{
    DecodeError, FEATURE_BIDIRECTIONAL_REQUESTS, FEATURE_COMPONENT_LIFECYCLE,
    FEATURE_RESOURCE_GRANTS, FEATURE_RESOURCE_REVOCATION, FEATURE_SERVICE_REGISTRY, Flags,
    HelloPayload, MAX_ACTIVE_EPOCH, MAX_MESSAGE_LEN, MessageType, PayloadError, Role, Version,
    VersionRange, validate_feature_dependencies, validate_feature_set, validate_message_flags,
};

fn version(major: u16, minor: u16) -> Version {
    Version { major, minor }
}

fn good_hello() -> HelloPayload {
    HelloPayload {
        role: Role::Supervisor,
        versions: VersionRange::new(version(1, 0), version(1, 1)),
        minimum_acceptable: version(1, 0),
        epoch: 1,
        instance_id: 7,
        features: FEATURE_BIDIRECTIONAL_REQUESTS,
        max_message_len: MAX_MESSAGE_LEN,
        max_pending_requests: 4,
        session_nonce: 9,
    }
}

#[test]
fn flags_reject_unknown_bits_and_incompatible_pairs() {
    assert_eq!(
        Flags::from_bits(1 << 5),
        Err(DecodeError::UnknownFlags),
        "bit 5 is outside the known flag vocabulary"
    );
    assert_eq!(
        Flags::from_bits(Flags::RESPONSE | Flags::EVENT),
        Err(DecodeError::IncompatibleFlags),
        "RESPONSE and EVENT are mutually exclusive"
    );
    assert_eq!(Flags::from_bits(0), Ok(Flags::empty()));
    let all_known = Flags::RESPONSE | Flags::ACK | Flags::CANCEL | Flags::EXTENSION;
    assert!(Flags::from_bits(all_known).is_ok());
}

#[test]
fn message_flags_must_match_message_kind() {
    let event = Flags::from_bits(Flags::EVENT).expect("EVENT flag");
    let response_ack = Flags::from_bits(Flags::RESPONSE | Flags::ACK).expect("RESPONSE|ACK flags");
    let cancel = Flags::from_bits(Flags::CANCEL).expect("CANCEL flag");
    let extension = Flags::from_bits(Flags::EVENT | Flags::EXTENSION).expect("EXTENSION flag");
    let empty = Flags::empty();

    assert_eq!(validate_message_flags(MessageType::Hello, event), Ok(()));
    assert_eq!(
        validate_message_flags(MessageType::Hello, response_ack),
        Err(DecodeError::InvalidMessageFlags),
        "HELLO must be an unsolicited EVENT"
    );
    assert_eq!(
        validate_message_flags(MessageType::Hello, empty),
        Err(DecodeError::InvalidMessageFlags)
    );
    assert_eq!(
        validate_message_flags(MessageType::Heartbeat, extension),
        Err(DecodeError::InvalidMessageFlags),
        "EXTENSION is rejected for every known message kind"
    );
    assert_eq!(
        validate_message_flags(MessageType::CancelRequest, cancel),
        Ok(())
    );
    assert_eq!(
        validate_message_flags(MessageType::CancelRequest, response_ack),
        Ok(())
    );
    assert_eq!(
        validate_message_flags(MessageType::CancelRequest, empty),
        Err(DecodeError::InvalidMessageFlags)
    );
    assert_eq!(
        validate_message_flags(MessageType::StartComponent, empty),
        Ok(())
    );
    assert_eq!(
        validate_message_flags(MessageType::ShutdownGuest, response_ack),
        Ok(())
    );
}

#[test]
fn message_type_and_role_vocabularies_are_closed() {
    assert_eq!(MessageType::from_raw(0), None);
    assert_eq!(MessageType::from_raw(1), Some(MessageType::Hello));
    assert_eq!(MessageType::from_raw(14), Some(MessageType::ShutdownGuest));
    assert_eq!(MessageType::from_raw(15), None);
    for raw in 1..=14u16 {
        let kind = MessageType::from_raw(raw).expect("known message type");
        assert_eq!(kind.raw(), raw, "message type {raw} round-trips");
    }

    assert_eq!(Role::from_raw(0), None);
    assert_eq!(Role::from_raw(1), Some(Role::Supervisor));
    assert_eq!(Role::from_raw(2), Some(Role::GuestAgent));
    assert_eq!(Role::from_raw(3), None);
    assert_eq!(Role::Supervisor.raw(), 1);
    assert_eq!(Role::GuestAgent.raw(), 2);
}

#[test]
fn feature_dependencies_form_a_closed_matrix() {
    assert_eq!(validate_feature_dependencies(0), Ok(()));
    assert_eq!(
        validate_feature_dependencies(FEATURE_BIDIRECTIONAL_REQUESTS),
        Ok(())
    );
    assert_eq!(
        validate_feature_dependencies(FEATURE_SERVICE_REGISTRY),
        Err(PayloadError::UnsupportedFeatures),
        "service registry requires bidirectional requests"
    );
    assert_eq!(
        validate_feature_dependencies(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_COMPONENT_LIFECYCLE),
        Ok(())
    );
    assert_eq!(
        validate_feature_dependencies(FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_RESOURCE_REVOCATION),
        Err(PayloadError::UnsupportedFeatures),
        "revocation requires resource grants"
    );
    assert_eq!(
        validate_feature_dependencies(
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_RESOURCE_GRANTS | FEATURE_RESOURCE_REVOCATION
        ),
        Ok(())
    );
    assert_eq!(
        validate_feature_dependencies(1 << 5),
        Err(PayloadError::UnsupportedFeatures),
        "unknown feature bit 5 is outside SUPPORTED_FEATURES"
    );
}

#[test]
fn feature_set_validation_gates_version_then_dependencies() {
    assert_eq!(validate_feature_set(version(1, 1), 0), Ok(()));
    assert_eq!(
        validate_feature_set(version(1, 0), FEATURE_BIDIRECTIONAL_REQUESTS),
        Err(PayloadError::UnsupportedFeatures),
        "minor 0 negotiates no features"
    );
    assert_eq!(
        validate_feature_set(version(1, 0), 0),
        Ok(()),
        "minor 0 with an empty feature set is valid"
    );
    assert_eq!(
        validate_feature_set(version(2, 0), 0),
        Err(PayloadError::InvalidVersion),
        "major other than SUPPORTED_MAJOR is invalid"
    );
    assert_eq!(
        validate_feature_set(version(1, 2), 0),
        Err(PayloadError::InvalidVersion),
        "minor above MAX_SUPPORTED_MINOR is invalid"
    );
}

#[test]
fn version_range_requires_one_nonzero_major_in_order() {
    assert_eq!(
        VersionRange::new(version(1, 0), version(1, 1)).validate(),
        Ok(())
    );
    assert_eq!(
        VersionRange::new(version(1, 1), version(1, 0)).validate(),
        Err(PayloadError::InvalidVersionRange),
        "min after max is malformed"
    );
    assert_eq!(
        VersionRange::new(version(1, 0), version(2, 1)).validate(),
        Err(PayloadError::InvalidVersionRange),
        "one range spans one major only"
    );
    assert_eq!(
        VersionRange::new(version(0, 0), version(0, 1)).validate(),
        Err(PayloadError::InvalidVersionRange),
        "major zero is reserved"
    );

    let range = VersionRange::new(version(1, 0), version(1, 1));
    assert!(range.contains(version(1, 0)), "lower bound is inclusive");
    assert!(range.contains(version(1, 1)), "upper bound is inclusive");
    assert!(!range.contains(version(1, 2)));
    assert!(!range.contains(version(2, 0)));
}

#[test]
fn hello_validation_rejects_each_bad_field() {
    assert_eq!(good_hello().validate(), Ok(()));

    let mut bad = good_hello();
    bad.epoch = 0;
    assert_eq!(bad.validate(), Err(PayloadError::InvalidEpoch));

    let mut bad = good_hello();
    bad.epoch = MAX_ACTIVE_EPOCH + 1;
    assert_eq!(
        bad.validate(),
        Err(PayloadError::InvalidEpoch),
        "u64::MAX is the fail-closed epoch sentinel"
    );

    let mut bad = good_hello();
    bad.instance_id = 0;
    assert_eq!(bad.validate(), Err(PayloadError::InvalidInstance));

    let mut bad = good_hello();
    bad.session_nonce = 0;
    assert_eq!(bad.validate(), Err(PayloadError::InvalidInstance));

    let mut bad = good_hello();
    bad.minimum_acceptable = version(1, 2);
    assert_eq!(
        bad.validate(),
        Err(PayloadError::InvalidMinimumVersion),
        "minimum must lie inside the advertised range"
    );

    let mut bad = good_hello();
    bad.max_message_len = 63;
    assert_eq!(
        bad.validate(),
        Err(PayloadError::InvalidLimit),
        "below BASE_HEADER_LEN (64) is invalid"
    );

    let mut bad = good_hello();
    bad.max_pending_requests = 0;
    assert_eq!(bad.validate(), Err(PayloadError::InvalidLimit));
}
