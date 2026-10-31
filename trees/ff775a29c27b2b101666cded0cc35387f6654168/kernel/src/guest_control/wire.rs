#![allow(dead_code)]
#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::must_use_candidate)]

//! Canonical, allocation-free wire representation for the Guest Control Protocol.
//!
//! All integer fields are little-endian. The wire format is specified by
//! `docs/wire-format.md`; Rust layout is never used for encoding.

/// Four-byte frame marker.
pub const MAGIC: [u8; 4] = *b"VGCP";
/// Size of the base header in bytes.
pub const BASE_HEADER_LEN: u16 = 64;
/// Maximum accepted encoded frame size.
pub const MAX_MESSAGE_LEN: u32 = 64 * 1024;
/// Maximum payload size without header extensions.
pub const MAX_PAYLOAD_LEN: u32 = MAX_MESSAGE_LEN - BASE_HEADER_LEN as u32;
/// Protocol major supported by this implementation.
pub const SUPPORTED_MAJOR: u16 = 1;
/// Protocol minor supported by this implementation.
pub const SUPPORTED_MINOR: u16 = 1;
/// Oldest structurally understood protocol minor.
pub const MIN_SUPPORTED_MINOR: u16 = 0;
/// Newest protocol minor with implemented semantics.
pub const MAX_SUPPORTED_MINOR: u16 = 1;
/// The largest epoch that may be activated. `u64::MAX` is a fail-closed sentinel.
pub const MAX_ACTIVE_EPOCH: u64 = u64::MAX - 1;
/// Fixed HELLO payload size.
pub const HELLO_PAYLOAD_LEN: usize = 56;
/// Fixed version-selection payload size.
pub const NEGOTIATE_VERSION_PAYLOAD_LEN: usize = 32;
/// Fixed `RESET_EPOCH` payload size.
pub const RESET_EPOCH_PAYLOAD_LEN: usize = 32;
/// Requests may be initiated by either negotiated endpoint.
pub const FEATURE_BIDIRECTIONAL_REQUESTS: u64 = 1 << 0;
/// Service registration and unregistration are negotiated.
pub const FEATURE_SERVICE_REGISTRY: u64 = 1 << 1;
/// Component start and stop are negotiated.
pub const FEATURE_COMPONENT_LIFECYCLE: u64 = 1 << 2;
/// Resource grant operations are negotiated.
pub const FEATURE_RESOURCE_GRANTS: u64 = 1 << 3;
/// Resource revocation operations are negotiated.
pub const FEATURE_RESOURCE_REVOCATION: u64 = 1 << 4;
/// Feature bits implemented by this major/minor wire version.
pub const SUPPORTED_FEATURES: u64 = FEATURE_BIDIRECTIONAL_REQUESTS
    | FEATURE_SERVICE_REGISTRY
    | FEATURE_COMPONENT_LIFECYCLE
    | FEATURE_RESOURCE_GRANTS
    | FEATURE_RESOURCE_REVOCATION;
/// First bit of the extension feature space. The upper half of the `u64`
/// feature word (bits 32..=63) is reserved for unratified extension
/// features — the feature-bit analogue of the `0x8000..` extension
/// message space — so a draft bit can never alias a ratified registry
/// feature (bits 0..=4) or future registry growth (5..=31).
pub const EXTENSION_FEATURE_SHIFT: u32 = 32;
/// Draft extension feature `guest_exec` (GCP-EXEC): the advertising peer
/// accepts `EXEC_COMMAND`/`EXEC_OUTPUT` extension frames. It lives at the
/// head of the extension feature space and is only *known* — admitted by
/// validation and available to negotiation — when the `gcp-exec` cargo
/// feature is compiled in. With the feature off it is an unknown bit and
/// fails closed exactly like any other.
pub const FEATURE_GUEST_EXEC: u64 = 1 << EXTENSION_FEATURE_SHIFT;
/// Draft extension feature `guest_file_push` (lane-05 round-4): the
/// advertising peer accepts `FILE_PUSH` extension frames — the chunked
/// host→guest file transfer that lands on the mounted VRD1FS volume via
/// the exec agent + spawn-srv VFS path. Same compile gate as
/// `guest_exec` (`gcp-exec`); independent bit so a peer can negotiate
/// exec-only or push-only.
pub const FEATURE_GUEST_FILE_PUSH: u64 = 1 << (EXTENSION_FEATURE_SHIFT + 1);
<<<<<<< HEAD
/// Draft extension feature `guest_file_pull` (lane-05 round-5): the
/// advertising peer accepts `FILE_PULL` extension frames — the
/// guest→host symmetric of `FILE_PUSH` (host names a VRD1FS file, the
/// agent stages it through the D3 VFS client, and the bridge streams
/// ≤1 KiB checksummed chunks back). Same compile gate (`gcp-exec`),
/// independent bit so a peer can negotiate pull without push.
pub const FEATURE_GUEST_FILE_PULL: u64 = 1 << (EXTENSION_FEATURE_SHIFT + 2);
/// Feature bits contributed by compiled extension drafts, beyond the
/// ratified registry set.
#[cfg(feature = "gcp-exec")]
pub const EXTENSION_FEATURES: u64 =
    FEATURE_GUEST_EXEC | FEATURE_GUEST_FILE_PUSH | FEATURE_GUEST_FILE_PULL;
=======
/// Feature bits contributed by compiled extension drafts, beyond the
/// ratified registry set.
#[cfg(feature = "gcp-exec")]
pub const EXTENSION_FEATURES: u64 = FEATURE_GUEST_EXEC | FEATURE_GUEST_FILE_PUSH;
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
/// Feature bits contributed by compiled extension drafts — empty when no
/// extension feature is compiled in.
#[cfg(not(feature = "gcp-exec"))]
pub const EXTENSION_FEATURES: u64 = 0;
/// Every feature bit this build can recognize in a HELLO advertisement and
/// bound a negotiated intersection by: the ratified registry set plus the
/// compiled extension set. Bits outside this mask are rejected at HELLO
/// validation and can never reach a negotiated result.
pub const NEGOTIABLE_FEATURES: u64 = SUPPORTED_FEATURES | EXTENSION_FEATURES;

/// One negotiable capability row: a stable name bound to its bit in the
/// HELLO `features` word. Mirrors `wire-registry.toml` `[feature]` keys
/// for registry rows; extension rows use the draft name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeatureBit {
    /// Stable capability name.
    pub name: &'static str,
    /// The capability bit in the `features` word.
    pub bit: u64,
}

/// The negotiable feature table: every capability bit this build may
/// offer in HELLO or accept from a peer. These are the ratified registry
/// rows only; extension drafts contribute rows through
/// [`EXTENSION_FEATURE_TABLE`].
pub const NEGOTIABLE_FEATURE_TABLE: &[FeatureBit] = &[
    FeatureBit {
        name: "bidirectional_requests",
        bit: FEATURE_BIDIRECTIONAL_REQUESTS,
    },
    FeatureBit {
        name: "service_registry",
        bit: FEATURE_SERVICE_REGISTRY,
    },
    FeatureBit {
        name: "component_lifecycle",
        bit: FEATURE_COMPONENT_LIFECYCLE,
    },
    FeatureBit {
        name: "resource_grants",
        bit: FEATURE_RESOURCE_GRANTS,
    },
    FeatureBit {
        name: "resource_revocation",
        bit: FEATURE_RESOURCE_REVOCATION,
    },
];

/// Extension rows of the negotiable feature table — capabilities gated on
/// compiled draft features. Under `gcp-exec` the `guest_exec` row is
/// present and its bit joins [`NEGOTIABLE_FEATURES`]; with the feature off
/// the table is empty and the bit can never be offered, accepted, or
/// negotiated.
#[cfg(feature = "gcp-exec")]
pub const EXTENSION_FEATURE_TABLE: &[FeatureBit] = &[
    FeatureBit {
        name: "guest_exec",
        bit: FEATURE_GUEST_EXEC,
    },
    FeatureBit {
        name: "guest_file_push",
        bit: FEATURE_GUEST_FILE_PUSH,
    },
<<<<<<< HEAD
    FeatureBit {
        name: "guest_file_pull",
        bit: FEATURE_GUEST_FILE_PULL,
    },
=======
>>>>>>> b2f20195d (wip(lane05): preserve in-flight work — agent stopped)
];
/// Extension rows of the negotiable feature table — empty when no draft
/// extension feature is compiled in.
#[cfg(not(feature = "gcp-exec"))]
pub const EXTENSION_FEATURE_TABLE: &[FeatureBit] = &[];

/// Folds a [`FeatureBit`] table into its bit mask.
pub fn feature_table_mask(table: &[FeatureBit]) -> u64 {
    table.iter().fold(0, |mask, row| mask | row.bit)
}

/// Maximum telemetry sequence before wrap is treated as invalid.
pub const MAX_TELEMETRY_SEQUENCE: u64 = u64::MAX - 1;
/// Fixed HEARTBEAT payload size.
pub const HEARTBEAT_PAYLOAD_LEN: usize = 32;
/// Fixed `REPORT_HEALTH` payload size.
pub const HEALTH_PAYLOAD_LEN: usize = 32;
/// Fixed crash prefix size before borrowed detail bytes.
pub const CRASH_PREFIX_LEN: usize = 48;
/// Maximum borrowed crash detail size.
pub const MAX_CRASH_DETAIL_LEN: usize = 60 * 1024;
/// Fixed `CANCEL_REQUEST` payload size.
pub const CANCEL_REQUEST_PAYLOAD_LEN: usize = 24;
/// Fixed `CANCEL_REQUEST` response payload size.
pub const CANCEL_RESPONSE_PAYLOAD_LEN: usize = 16;
/// Fixed `SHUTDOWN_GUEST` request payload size.
pub const SHUTDOWN_REQUEST_PAYLOAD_LEN: usize = 16;
/// Fixed `SHUTDOWN_GUEST` response payload size.
pub const SHUTDOWN_RESPONSE_PAYLOAD_LEN: usize = 16;
/// Maximum fixed payload used by the GCP-5 schemas.
pub const MAX_GCP5_PAYLOAD_LEN: usize = 48;
/// Maximum fixed payload used by all currently implemented control schemas.
pub const MAX_GCP_PAYLOAD_LEN: usize = 80;
/// Fixed `REGISTER_SERVICE` request payload size.
pub const REGISTER_SERVICE_REQUEST_PAYLOAD_LEN: usize = 48;
/// Fixed `REGISTER_SERVICE` response payload size.
pub const REGISTER_SERVICE_RESPONSE_PAYLOAD_LEN: usize = 40;
/// Fixed `UNREGISTER_SERVICE` request/response payload size.
pub const UNREGISTER_SERVICE_PAYLOAD_LEN: usize = 24;
/// Fixed `START_COMPONENT` request payload size.
pub const START_COMPONENT_REQUEST_PAYLOAD_LEN: usize = 40;
/// Fixed `START_COMPONENT` response payload size.
pub const START_COMPONENT_RESPONSE_PAYLOAD_LEN: usize = 16;
/// Fixed `STOP_COMPONENT` request/response payload size.
pub const STOP_COMPONENT_PAYLOAD_LEN: usize = 24;
/// Fixed `GRANT_RESOURCE` request payload size.
pub const GRANT_RESOURCE_REQUEST_PAYLOAD_LEN: usize = 80;
/// Fixed `GRANT_RESOURCE` response payload size.
pub const GRANT_RESOURCE_RESPONSE_PAYLOAD_LEN: usize = 40;
/// Fixed `REVOKE_RESOURCE` request payload size.
pub const REVOKE_RESOURCE_REQUEST_PAYLOAD_LEN: usize = 32;
/// Fixed `REVOKE_RESOURCE` response payload size.
pub const REVOKE_RESOURCE_RESPONSE_PAYLOAD_LEN: usize = 40;
/// The largest request ID that can be allocated in an epoch.
pub const MAX_REQUEST_ID: u64 = u64::MAX - 1;

/// Message flags. Unknown bits are rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Flags(u16);

impl Flags {
    /// A response correlated with a request ID.
    pub const RESPONSE: u16 = 1 << 0;
    /// An unsolicited event; event request IDs must be zero.
    pub const EVENT: u16 = 1 << 1;
    /// A response acknowledging a prior operation.
    pub const ACK: u16 = 1 << 2;
    /// A cancellation request.
    pub const CANCEL: u16 = 1 << 3;
    /// The message or header carries an explicitly extensible form.
    pub const EXTENSION: u16 = 1 << 4;
    const KNOWN: u16 = Self::RESPONSE | Self::EVENT | Self::ACK | Self::CANCEL | Self::EXTENSION;

    /// Creates flags after checking for unknown bits.
    pub const fn from_bits(bits: u16) -> Result<Self, DecodeError> {
        if bits & !Self::KNOWN != 0 {
            return Err(DecodeError::UnknownFlags);
        }
        if bits & Self::RESPONSE != 0 && bits & Self::EVENT != 0 {
            return Err(DecodeError::IncompatibleFlags);
        }
        Ok(Self(bits))
    }

    /// Creates an empty flag set.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// Returns the raw wire value.
    pub const fn bits(self) -> u16 {
        self.0
    }

    /// Tests whether a flag is present.
    pub const fn contains(self, bit: u16) -> bool {
        self.0 & bit != 0
    }
}

/// Extensible message kind values. Known kinds are stable forever within major 1.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum MessageType {
    /// Initial capability and version greeting.
    Hello = 1,
    /// Select one mutually supported protocol version and feature set.
    NegotiateVersion = 2,
    /// Liveness message.
    Heartbeat = 3,
    /// Guest health state report.
    ReportHealth = 4,
    /// Guest crash report.
    ReportCrash = 5,
    /// Service registration.
    RegisterService = 6,
    /// Service unregistration.
    UnregisterService = 7,
    /// Resource grant.
    GrantResource = 8,
    /// Resource revocation.
    RevokeResource = 9,
    /// Component start.
    StartComponent = 10,
    /// Component stop.
    StopComponent = 11,
    /// Request cancellation.
    CancelRequest = 12,
    /// Epoch reset.
    ResetEpoch = 13,
    /// Clean guest shutdown.
    ShutdownGuest = 14,
}

impl MessageType {
    /// Converts a wire value to a known kind.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Hello),
            2 => Some(Self::NegotiateVersion),
            3 => Some(Self::Heartbeat),
            4 => Some(Self::ReportHealth),
            5 => Some(Self::ReportCrash),
            6 => Some(Self::RegisterService),
            7 => Some(Self::UnregisterService),
            8 => Some(Self::GrantResource),
            9 => Some(Self::RevokeResource),
            10 => Some(Self::StartComponent),
            11 => Some(Self::StopComponent),
            12 => Some(Self::CancelRequest),
            13 => Some(Self::ResetEpoch),
            14 => Some(Self::ShutdownGuest),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Validates flags that are intrinsic to a known message kind.
pub const fn validate_message_flags(
    message_type: MessageType,
    flags: Flags,
) -> Result<(), DecodeError> {
    if flags.contains(Flags::EXTENSION) {
        return Err(DecodeError::InvalidMessageFlags);
    }
    let base = flags.bits() & !Flags::EXTENSION;
    let valid = match message_type {
        MessageType::Hello => base == Flags::EVENT,
        MessageType::NegotiateVersion | MessageType::ResetEpoch => {
            base == 0 || base == (Flags::RESPONSE | Flags::ACK)
        }
        MessageType::Heartbeat | MessageType::ReportHealth | MessageType::ReportCrash => {
            flags.bits() == Flags::EVENT
        }
        MessageType::CancelRequest => {
            flags.bits() == Flags::CANCEL || flags.bits() == (Flags::RESPONSE | Flags::ACK)
        }
        MessageType::RegisterService
        | MessageType::UnregisterService
        | MessageType::GrantResource
        | MessageType::RevokeResource
        | MessageType::StartComponent
        | MessageType::StopComponent
        | MessageType::ShutdownGuest => base == 0 || base == (Flags::RESPONSE | Flags::ACK),
    };
    if !valid {
        return Err(DecodeError::InvalidMessageFlags);
    }
    Ok(())
}

/// Status or error value carried by a response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusCode(pub u32);

impl StatusCode {
    /// Successful operation.
    pub const OK: Self = Self(0);
    /// Malformed or semantically invalid frame.
    pub const INVALID_MESSAGE: Self = Self(1);
    /// Current protocol state disallows the operation.
    pub const INVALID_STATE: Self = Self(2);
    /// Request refers to an old epoch.
    pub const STALE_EPOCH: Self = Self(3);
    /// Request ID is already in use or was already completed.
    pub const DUPLICATE_REQUEST: Self = Self(4);
    /// Requested operation was cancelled.
    pub const CANCELLED: Self = Self(5);
    /// Deadline elapsed before completion.
    pub const TIMED_OUT: Self = Self(6);
    /// Opaque handle is unknown or invalid.
    pub const UNKNOWN_HANDLE: Self = Self(7);
    /// Resource or bounded table is exhausted.
    pub const RESOURCE_EXHAUSTED: Self = Self(8);
    /// Guest cannot complete the operation safely.
    pub const TERMINAL_FAILURE: Self = Self(9);
    /// The operation was already beyond its cancellation point.
    pub const TOO_LATE: Self = Self(10);
    /// The operation does not permit cancellation.
    pub const NOT_CANCELLABLE: Self = Self(11);
    /// The request ID was reused with different content.
    pub const REQUEST_CONFLICT: Self = Self(12);
    /// Local timeout cannot establish whether execution occurred.
    pub const OUTCOME_UNKNOWN: Self = Self(13);
}

/// A protocol version pair.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Version {
    /// Major version.
    pub major: u16,
    /// Minor version.
    pub minor: u16,
}

impl Version {
    /// The version implemented by this crate.
    pub const CURRENT: Self = Self {
        major: SUPPORTED_MAJOR,
        minor: SUPPORTED_MINOR,
    };
}

/// Validates the feature dependency matrix independent of version selection.
///
/// The admitted space is [`NEGOTIABLE_FEATURES`]: the ratified registry set
/// plus any compiled extension features (`FEATURE_GUEST_EXEC` under
/// `gcp-exec`). Extension bits carry no registry dependencies. With no
/// extension feature compiled this is exactly `SUPPORTED_FEATURES`.
pub const fn validate_feature_dependencies(features: u64) -> Result<(), PayloadError> {
    if features & !NEGOTIABLE_FEATURES != 0 {
        return Err(PayloadError::UnsupportedFeatures);
    }
    if features & (FEATURE_SERVICE_REGISTRY | FEATURE_COMPONENT_LIFECYCLE | FEATURE_RESOURCE_GRANTS)
        != 0
        && features & FEATURE_BIDIRECTIONAL_REQUESTS == 0
    {
        return Err(PayloadError::UnsupportedFeatures);
    }
    if features & FEATURE_RESOURCE_REVOCATION != 0 && features & FEATURE_RESOURCE_GRANTS == 0 {
        return Err(PayloadError::UnsupportedFeatures);
    }
    Ok(())
}

/// Validates the feature dependency matrix for one negotiated version.
pub const fn validate_feature_set(version: Version, features: u64) -> Result<(), PayloadError> {
    if version.major != SUPPORTED_MAJOR || version.minor > MAX_SUPPORTED_MINOR {
        return Err(PayloadError::InvalidVersion);
    }
    if version.minor == MIN_SUPPORTED_MINOR && features != 0 {
        return Err(PayloadError::UnsupportedFeatures);
    }
    validate_feature_dependencies(features)
}

/// Protocol endpoint role advertised in HELLO.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Role {
    /// Policy and epoch authority.
    Supervisor = 1,
    /// Guest-side protocol agent.
    GuestAgent = 2,
}

impl Role {
    /// Converts a wire value to a role.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Supervisor),
            2 => Some(Self::GuestAgent),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u8 {
        self as u8
    }
}

/// One contiguous version interval. GCP-2 supports one major at a time.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct VersionRange {
    /// Lowest supported version, inclusive.
    pub min: Version,
    /// Highest supported version, inclusive.
    pub max: Version,
}

impl VersionRange {
    /// Creates an interval; call [`Self::validate`] before using peer input.
    pub const fn new(min: Version, max: Version) -> Self {
        Self { min, max }
    }

    /// Validates ordering and the single-major GCP-2 restriction.
    pub fn validate(self) -> Result<(), PayloadError> {
        if self.min.major == 0 || self.max.major == 0 || self.min.major != self.max.major {
            return Err(PayloadError::InvalidVersionRange);
        }
        if self.min > self.max {
            return Err(PayloadError::InvalidVersionRange);
        }
        Ok(())
    }

    /// Tests whether a version belongs to this inclusive interval.
    pub const fn contains(self, version: Version) -> bool {
        version.major == self.min.major
            && version.minor >= self.min.minor
            && version.minor <= self.max.minor
    }
}

/// Bounded HELLO payload. All fields are fixed-width and manually encoded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HelloPayload {
    /// Sender role.
    pub role: Role,
    /// Supported contiguous version interval.
    pub versions: VersionRange,
    /// Lowest version the sender will accept for this session.
    pub minimum_acceptable: Version,
    /// Epoch proposed/confirmed by the sender.
    pub epoch: u64,
    /// Opaque logical instance identity; not an authentication proof.
    pub instance_id: u64,
    /// Feature bitmap advertised for later negotiated use.
    pub features: u64,
    /// Sender's maximum accepted frame size.
    pub max_message_len: u32,
    /// Sender's maximum pending request capacity.
    pub max_pending_requests: u16,
    /// Opaque handshake instance tag; not a cryptographic token.
    pub session_nonce: u64,
}

impl HelloPayload {
    /// Validates all semantic and reserved fields of a HELLO payload.
    pub fn validate(self) -> Result<(), PayloadError> {
        self.versions.validate()?;
        if !self.versions.contains(self.minimum_acceptable) {
            return Err(PayloadError::InvalidMinimumVersion);
        }
        if self.epoch == 0 || self.epoch > MAX_ACTIVE_EPOCH {
            return Err(PayloadError::InvalidEpoch);
        }
        if self.instance_id == 0 || self.session_nonce == 0 {
            return Err(PayloadError::InvalidInstance);
        }
        if self.max_message_len < u32::from(BASE_HEADER_LEN)
            || self.max_message_len > MAX_MESSAGE_LEN
        {
            return Err(PayloadError::InvalidLimit);
        }
        if self.max_pending_requests == 0 {
            return Err(PayloadError::InvalidLimit);
        }
        if self.versions.max.minor == MIN_SUPPORTED_MINOR && self.features != 0 {
            return Err(PayloadError::UnsupportedFeatures);
        }
        validate_feature_dependencies(self.features)
    }

    /// Encodes the fixed 56-byte payload.
    pub fn encode(self) -> Result<[u8; HELLO_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; HELLO_PAYLOAD_LEN];
        out[0] = self.role.raw();
        put_u16(&mut out, 2, self.versions.min.major);
        put_u16(&mut out, 4, self.versions.min.minor);
        put_u16(&mut out, 6, self.versions.max.major);
        put_u16(&mut out, 8, self.versions.max.minor);
        put_u16(&mut out, 10, self.minimum_acceptable.major);
        put_u16(&mut out, 12, self.minimum_acceptable.minor);
        put_u64(&mut out, 16, self.epoch);
        put_u64(&mut out, 24, self.instance_id);
        put_u64(&mut out, 32, self.features);
        put_u32(&mut out, 40, self.max_message_len);
        put_u16(&mut out, 44, self.max_pending_requests);
        put_u64(&mut out, 48, self.session_nonce);
        Ok(out)
    }

    /// Decodes and validates exactly one fixed-size HELLO payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != HELLO_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if bytes[1] != 0
            || get_u16(bytes, 14).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u16(bytes, 46).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let role = Role::from_raw(bytes[0]).ok_or(PayloadError::InvalidRole)?;
        let value = Self {
            role,
            versions: VersionRange::new(
                Version {
                    major: get_u16(bytes, 2).map_err(|_| PayloadError::InvalidLength)?,
                    minor: get_u16(bytes, 4).map_err(|_| PayloadError::InvalidLength)?,
                },
                Version {
                    major: get_u16(bytes, 6).map_err(|_| PayloadError::InvalidLength)?,
                    minor: get_u16(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
                },
            ),
            minimum_acceptable: Version {
                major: get_u16(bytes, 10).map_err(|_| PayloadError::InvalidLength)?,
                minor: get_u16(bytes, 12).map_err(|_| PayloadError::InvalidLength)?,
            },
            epoch: get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
            instance_id: get_u64(bytes, 24).map_err(|_| PayloadError::InvalidLength)?,
            features: get_u64(bytes, 32).map_err(|_| PayloadError::InvalidLength)?,
            max_message_len: get_u32(bytes, 40).map_err(|_| PayloadError::InvalidLength)?,
            max_pending_requests: get_u16(bytes, 44).map_err(|_| PayloadError::InvalidLength)?,
            session_nonce: get_u64(bytes, 48).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Version and feature selection bound to a peer HELLO.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VersionSelectionPayload {
    /// Selected protocol version.
    pub version: Version,
    /// Selected feature bits.
    pub features: u64,
    /// Instance ID of the peer whose HELLO is being selected.
    pub peer_instance_id: u64,
    /// Session nonce of the peer whose HELLO is being selected.
    pub session_nonce: u64,
}

impl VersionSelectionPayload {
    /// Validates the fixed selection payload.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.version.major == 0 {
            return Err(PayloadError::InvalidVersion);
        }
        if self.peer_instance_id == 0 || self.session_nonce == 0 {
            return Err(PayloadError::InvalidInstance);
        }
        if self.features & !SUPPORTED_FEATURES != 0 {
            return Err(PayloadError::UnsupportedFeatures);
        }
        match validate_feature_set(self.version, self.features) {
            Ok(()) => {}
            Err(error) => return Err(error),
        }
        Ok(())
    }

    /// Encodes the fixed 32-byte payload.
    pub fn encode(self) -> Result<[u8; NEGOTIATE_VERSION_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; NEGOTIATE_VERSION_PAYLOAD_LEN];
        put_u16(&mut out, 0, self.version.major);
        put_u16(&mut out, 2, self.version.minor);
        put_u64(&mut out, 4, self.features);
        put_u64(&mut out, 12, self.peer_instance_id);
        put_u64(&mut out, 20, self.session_nonce);
        Ok(out)
    }

    /// Decodes and validates exactly one fixed-size selection payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != NEGOTIATE_VERSION_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u32(bytes, 28).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            version: Version {
                major: get_u16(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
                minor: get_u16(bytes, 2).map_err(|_| PayloadError::InvalidLength)?,
            },
            features: get_u64(bytes, 4).map_err(|_| PayloadError::InvalidLength)?,
            peer_instance_id: get_u64(bytes, 12).map_err(|_| PayloadError::InvalidLength)?,
            session_nonce: get_u64(bytes, 20).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Reset proposal bound to the current peer instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResetEpochPayload {
    /// Proposed next epoch.
    pub new_epoch: u64,
    /// Instance ID of the peer expected to commit the reset.
    pub peer_instance_id: u64,
    /// Session nonce of that peer instance.
    pub session_nonce: u64,
}

impl ResetEpochPayload {
    /// Validates the fixed reset payload.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.new_epoch == 0 || self.new_epoch > MAX_ACTIVE_EPOCH {
            return Err(PayloadError::InvalidEpoch);
        }
        if self.peer_instance_id == 0 || self.session_nonce == 0 {
            return Err(PayloadError::InvalidInstance);
        }
        Ok(())
    }

    /// Encodes the fixed 32-byte payload.
    pub fn encode(self) -> Result<[u8; RESET_EPOCH_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; RESET_EPOCH_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.new_epoch);
        put_u64(&mut out, 8, self.peer_instance_id);
        put_u64(&mut out, 16, self.session_nonce);
        Ok(out)
    }

    /// Decodes and validates exactly one fixed-size reset payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != RESET_EPOCH_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u64(bytes, 24).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            new_epoch: get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            peer_instance_id: get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            session_nonce: get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Fixed heartbeat payload with monotonic guest sequence and diagnostic tick.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeartbeatPayload {
    /// Monotonic heartbeat sequence within an epoch.
    pub sequence: u64,
    /// Guest logical tick; diagnostic only.
    pub guest_logical_tick: u64,
    /// Highest health sequence known by the guest, or zero if none.
    pub last_health_sequence: u64,
}

impl HeartbeatPayload {
    /// Validates sequence, tick and reserved fields represented by this value.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.sequence == 0 || self.sequence > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidSequence);
        }
        if self.guest_logical_tick > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidTick);
        }
        if self.last_health_sequence > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidSequence);
        }
        Ok(())
    }

    /// Encodes the fixed heartbeat payload.
    pub fn encode(self) -> Result<[u8; HEARTBEAT_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; HEARTBEAT_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.sequence);
        put_u64(&mut out, 8, self.guest_logical_tick);
        put_u64(&mut out, 16, self.last_health_sequence);
        Ok(out)
    }

    /// Decodes exactly one heartbeat payload and rejects non-zero reserved bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != HEARTBEAT_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u64(bytes, 24).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            sequence: get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            guest_logical_tick: get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            last_health_sequence: get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Guest-reported health state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum HealthState {
    /// Guest reports normal operation.
    Healthy = 1,
    /// Guest reports a degraded condition.
    Degraded = 2,
    /// Guest reports an unhealthy condition.
    Unhealthy = 3,
    /// Guest reports recovery in progress.
    Recovering = 4,
}

impl HealthState {
    /// Converts a wire value to a known health state.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Healthy),
            2 => Some(Self::Degraded),
            3 => Some(Self::Unhealthy),
            4 => Some(Self::Recovering),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u8 {
        self as u8
    }
}

/// Fixed health report payload. Reason codes are opaque diagnostics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HealthPayload {
    /// Monotonic health report sequence within an epoch.
    pub sequence: u64,
    /// Guest logical tick; diagnostic only.
    pub guest_logical_tick: u64,
    /// Declared, non-authoritative health state.
    pub state: HealthState,
    /// Opaque diagnostic reason code.
    pub reason_code: u32,
}

impl HealthPayload {
    /// Validates sequence and diagnostic tick.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.sequence == 0 || self.sequence > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidSequence);
        }
        if self.guest_logical_tick > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidTick);
        }
        Ok(())
    }

    /// Encodes the fixed health payload.
    pub fn encode(self) -> Result<[u8; HEALTH_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; HEALTH_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.sequence);
        put_u64(&mut out, 8, self.guest_logical_tick);
        out[16] = self.state.raw();
        put_u32(&mut out, 20, self.reason_code);
        Ok(out)
    }

    /// Decodes exactly one health payload and rejects unknown state/reserved bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != HEALTH_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if bytes[17] != 0
            || get_u16(bytes, 18).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u64(bytes, 24).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let state = HealthState::from_raw(bytes[16]).ok_or(PayloadError::InvalidHealthState)?;
        let value = Self {
            sequence: get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            guest_logical_tick: get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            state,
            reason_code: get_u32(bytes, 20).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Crash scope supported by GCP-3.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum CrashScope {
    /// Whole guest runtime.
    Guest = 1,
    /// Guest control agent only.
    Agent = 2,
}

impl CrashScope {
    /// Converts a wire value to a known scope.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::Guest),
            2 => Some(Self::Agent),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u8 {
        self as u8
    }
}

/// Crash kind supported by GCP-3.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum CrashKind {
    /// Guest runtime failure.
    GuestFailure = 1,
    /// Guest agent failure.
    AgentFailure = 2,
}

impl CrashKind {
    /// Converts a wire value to a known crash kind.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::GuestFailure),
            2 => Some(Self::AgentFailure),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u8 {
        self as u8
    }
}

/// Borrowed crash report. Detail is diagnostic bytes, never a command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CrashReport<'a> {
    /// Monotonic crash report sequence within an epoch.
    pub sequence: u64,
    /// Guest logical tick; diagnostic only.
    pub guest_logical_tick: u64,
    /// Crash scope.
    pub scope: CrashScope,
    /// Crash kind.
    pub kind: CrashKind,
    /// Opaque diagnostic reason code.
    pub reason_code: u32,
    /// Deterministic non-authenticating digest of detail.
    pub detail_digest: u64,
    /// Borrowed optional detail bytes.
    pub detail: &'a [u8],
}

impl<'a> CrashReport<'a> {
    /// Validates prefix fields, detail bound, and digest.
    pub fn validate(self) -> Result<(), PayloadError> {
        if self.sequence == 0 || self.sequence > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidSequence);
        }
        if self.guest_logical_tick > MAX_TELEMETRY_SEQUENCE {
            return Err(PayloadError::InvalidTick);
        }
        let compatible = matches!(
            (self.scope, self.kind),
            (CrashScope::Guest, CrashKind::GuestFailure)
                | (CrashScope::Agent, CrashKind::AgentFailure)
        );
        if !compatible {
            return Err(PayloadError::IncompatibleCrashScopeKind);
        }
        if self.detail.len() > MAX_CRASH_DETAIL_LEN {
            return Err(PayloadError::DetailTooLarge);
        }
        if self.detail_digest != diagnostic_digest(self.detail) {
            return Err(PayloadError::DigestMismatch);
        }
        Ok(())
    }

    /// Encodes prefix and borrowed detail into caller-owned storage.
    pub fn encode(self, out: &mut [u8]) -> Result<usize, PayloadError> {
        self.validate()?;
        let total = CRASH_PREFIX_LEN
            .checked_add(self.detail.len())
            .ok_or(PayloadError::DetailTooLarge)?;
        if out.len() < total {
            return Err(PayloadError::BufferTooSmall);
        }
        out[..total].fill(0);
        put_u64(&mut out[..total], 0, self.sequence);
        put_u64(&mut out[..total], 8, self.guest_logical_tick);
        out[16] = self.scope.raw();
        out[17] = self.kind.raw();
        put_u32(&mut out[..total], 20, self.reason_code);
        put_u32(
            &mut out[..total],
            24,
            u32::try_from(self.detail.len()).map_err(|_| PayloadError::DetailTooLarge)?,
        );
        put_u64(&mut out[..total], 28, self.detail_digest);
        out[CRASH_PREFIX_LEN..total].copy_from_slice(self.detail);
        Ok(total)
    }

    /// Decodes a borrowed crash report without allocating for detail.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, PayloadError> {
        if bytes.len() < CRASH_PREFIX_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if bytes[18] != 0
            || bytes[19] != 0
            || get_u32(bytes, 36).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u64(bytes, 40).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let detail_len =
            usize::try_from(get_u32(bytes, 24).map_err(|_| PayloadError::InvalidLength)?)
                .map_err(|_| PayloadError::DetailTooLarge)?;
        if detail_len > MAX_CRASH_DETAIL_LEN {
            return Err(PayloadError::DetailTooLarge);
        }
        let total = CRASH_PREFIX_LEN
            .checked_add(detail_len)
            .ok_or(PayloadError::DetailLengthMismatch)?;
        if total != bytes.len() {
            return Err(PayloadError::DetailLengthMismatch);
        }
        let value = Self {
            sequence: get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            guest_logical_tick: get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            scope: CrashScope::from_raw(bytes[16]).ok_or(PayloadError::InvalidCrashScope)?,
            kind: CrashKind::from_raw(bytes[17]).ok_or(PayloadError::InvalidCrashKind)?,
            reason_code: get_u32(bytes, 20).map_err(|_| PayloadError::InvalidLength)?,
            detail_digest: get_u64(bytes, 28).map_err(|_| PayloadError::InvalidLength)?,
            detail: &bytes[CRASH_PREFIX_LEN..total],
        };
        value.validate()?;
        Ok(value)
    }
}

/// Stable non-cryptographic digest used only to classify duplicate detail.
pub fn diagnostic_digest(bytes: &[u8]) -> u64 {
    let mut digest = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        digest ^= u64::from(*byte);
        digest = digest.wrapping_mul(0x1000_0000_01b3);
    }
    digest
}

/// Cancellation result values carried in the bounded response payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum CancelResult {
    /// Cancellation won before the target commit point.
    Accepted = 1,
    /// The target was already cancelled.
    AlreadyCancelled = 2,
    /// The target already completed.
    AlreadyCompleted = 3,
    /// The target crossed its commit point.
    TooLate = 4,
    /// No target record exists and no pre-cancel tombstone was retained.
    UnknownTarget = 5,
    /// The target kind cannot be cancelled.
    NotCancellable = 6,
    /// The cancellation disagreed with a retained target record.
    Conflict = 7,
}

impl CancelResult {
    /// Converts the stable wire value to a result.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Accepted),
            2 => Some(Self::AlreadyCancelled),
            3 => Some(Self::AlreadyCompleted),
            4 => Some(Self::TooLate),
            5 => Some(Self::UnknownTarget),
            6 => Some(Self::NotCancellable),
            7 => Some(Self::Conflict),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Fixed cancellation request payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CancelRequestPayload {
    /// Request ID of the target operation.
    pub target_request_id: u64,
    /// Message kind of the target operation.
    pub target_message_type: MessageType,
    /// Opaque cancellation reason.
    pub reason_code: u32,
    /// Fingerprint of the target request.
    pub target_fingerprint: u64,
}

impl CancelRequestPayload {
    /// Validates target identity, kind, and bounded fields.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.target_request_id == 0 || self.target_request_id == u64::MAX {
            return Err(PayloadError::InvalidTargetRequestId);
        }
        if !matches!(
            self.target_message_type,
            MessageType::RegisterService
                | MessageType::UnregisterService
                | MessageType::GrantResource
                | MessageType::StartComponent
                | MessageType::StopComponent
                | MessageType::ShutdownGuest
        ) {
            return Err(PayloadError::InvalidTargetKind);
        }
        if self.target_fingerprint == 0 {
            return Err(PayloadError::InvalidFingerprint);
        }
        Ok(())
    }

    /// Encodes the fixed 24-byte payload.
    pub fn encode(self) -> Result<[u8; CANCEL_REQUEST_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; CANCEL_REQUEST_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.target_request_id);
        put_u16(&mut out, 8, self.target_message_type.raw());
        put_u32(&mut out, 12, self.reason_code);
        put_u64(&mut out, 16, self.target_fingerprint);
        Ok(out)
    }

    /// Decodes the exact fixed cancellation request payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != CANCEL_REQUEST_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 10).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let target_message_type =
            MessageType::from_raw(get_u16(bytes, 8).map_err(|_| PayloadError::InvalidLength)?)
                .ok_or(PayloadError::InvalidTargetKind)?;
        let value = Self {
            target_request_id: get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            target_message_type,
            reason_code: get_u32(bytes, 12).map_err(|_| PayloadError::InvalidLength)?,
            target_fingerprint: get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Fixed cancellation response payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CancelResponsePayload {
    /// Request ID of the target operation.
    pub target_request_id: u64,
    /// Result of the cancellation race.
    pub result: CancelResult,
}

impl CancelResponsePayload {
    /// Validates the target ID and result value.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.target_request_id == 0 || self.target_request_id == u64::MAX {
            return Err(PayloadError::InvalidTargetRequestId);
        }
        Ok(())
    }

    /// Encodes the fixed 16-byte response payload.
    pub fn encode(self) -> Result<[u8; CANCEL_RESPONSE_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; CANCEL_RESPONSE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.target_request_id);
        put_u16(&mut out, 8, self.result.raw());
        Ok(out)
    }

    /// Decodes the exact fixed cancellation response payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != CANCEL_RESPONSE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 10).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u32(bytes, 12).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            target_request_id: get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            result: CancelResult::from_raw(
                get_u16(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidCancelResult)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Supported shutdown operation mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum ShutdownMode {
    /// Bounded graceful shutdown path.
    Graceful = 1,
}

impl ShutdownMode {
    /// Converts the stable wire value to a mode.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Graceful),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Fixed `SHUTDOWN_GUEST` request payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShutdownGuestPayload {
    /// Supported shutdown mode.
    pub mode: ShutdownMode,
    /// Opaque shutdown reason.
    pub reason_code: u32,
}

impl ShutdownGuestPayload {
    /// Validates the supported mode.
    pub const fn validate(self) -> Result<(), PayloadError> {
        let _ = self.mode;
        Ok(())
    }

    /// Encodes the fixed 16-byte request payload.
    pub fn encode(self) -> Result<[u8; SHUTDOWN_REQUEST_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; SHUTDOWN_REQUEST_PAYLOAD_LEN];
        put_u16(&mut out, 0, self.mode.raw());
        put_u32(&mut out, 4, self.reason_code);
        Ok(out)
    }

    /// Decodes the exact fixed shutdown request payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != SHUTDOWN_REQUEST_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 2).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            mode: ShutdownMode::from_raw(
                get_u16(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidShutdownMode)?,
            reason_code: get_u32(bytes, 4).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Fixed `SHUTDOWN_GUEST` response payload.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShutdownGuestResponsePayload {
    /// Mode accepted by the guest.
    pub mode: ShutdownMode,
    /// Opaque reason echoed by the operation.
    pub reason_code: u32,
}

impl ShutdownGuestResponsePayload {
    /// Validates the response mode.
    pub const fn validate(self) -> Result<(), PayloadError> {
        let _ = self.mode;
        Ok(())
    }

    /// Encodes the fixed 16-byte response payload.
    pub fn encode(self) -> Result<[u8; SHUTDOWN_RESPONSE_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; SHUTDOWN_RESPONSE_PAYLOAD_LEN];
        put_u16(&mut out, 0, self.mode.raw());
        put_u32(&mut out, 4, self.reason_code);
        Ok(out)
    }

    /// Decodes the exact fixed shutdown response payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        ShutdownGuestPayload::decode(bytes).map(|value| Self {
            mode: value.mode,
            reason_code: value.reason_code,
        })
    }
}

const fn validate_handle(raw: u64) -> Result<(), PayloadError> {
    if raw == 0 || raw == u64::MAX {
        Err(PayloadError::InvalidHandle)
    } else {
        Ok(())
    }
}

/// Guest-issued idempotence key for one service descriptor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceRegistrationKey(u64);

impl ServiceRegistrationKey {
    /// Constructs a non-zero, non-sentinel registration key.
    pub fn new(raw: u64) -> Result<Self, PayloadError> {
        if raw == 0 || raw == u64::MAX {
            Err(PayloadError::InvalidRegistrationKey)
        } else {
            Ok(Self(raw))
        }
    }

    /// Returns the fixed-width wire value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Supervisor-issued service identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceId(u64);

impl ServiceId {
    /// Constructs a valid service identity.
    pub fn new(raw: u64) -> Result<Self, PayloadError> {
        validate_handle(raw).map_err(|_| PayloadError::InvalidServiceId)?;
        Ok(Self(raw))
    }

    /// Returns the fixed-width wire value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Optional service identity used by registration failures before allocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OptionalServiceId(u64);

impl OptionalServiceId {
    /// Constructs zero or a valid non-sentinel service identity.
    pub const fn new(raw: u64) -> Result<Self, PayloadError> {
        if raw == u64::MAX {
            Err(PayloadError::InvalidServiceId)
        } else {
            Ok(Self(raw))
        }
    }

    /// Returns the fixed-width wire value; zero means not allocated.
    pub const fn raw(self) -> u64 {
        self.0
    }

    /// Converts a non-zero optional identity to an authoritative `ServiceId`.
    pub fn required(self) -> Result<ServiceId, PayloadError> {
        ServiceId::new(self.0)
    }
}

impl From<ServiceId> for OptionalServiceId {
    fn from(value: ServiceId) -> Self {
        Self(value.raw())
    }
}

/// Supervisor-issued component instance identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentInstanceId(u64);

impl ComponentInstanceId {
    /// Constructs a valid component instance identity.
    pub fn new(raw: u64) -> Result<Self, PayloadError> {
        validate_handle(raw).map_err(|_| PayloadError::InvalidComponentInstanceId)?;
        Ok(Self(raw))
    }

    /// Returns the fixed-width wire value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Opaque stable component type identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentTypeId([u8; 16]);

impl ComponentTypeId {
    /// Constructs a non-zero component type identity.
    pub const fn new(raw: [u8; 16]) -> Result<Self, PayloadError> {
        let mut index = 0;
        let mut nonzero = false;
        while index < raw.len() {
            if raw[index] != 0 {
                nonzero = true;
                break;
            }
            index += 1;
        }
        if !nonzero {
            return Err(PayloadError::InvalidComponentTypeId);
        }
        Ok(Self(raw))
    }

    /// Returns the exact fixed-width identity bytes.
    pub const fn raw(self) -> [u8; 16] {
        self.0
    }
}

/// Opaque launch profile identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LaunchProfileId(u64);

impl LaunchProfileId {
    /// Constructs a valid launch profile identity.
    pub fn new(raw: u64) -> Result<Self, PayloadError> {
        validate_handle(raw).map_err(|_| PayloadError::InvalidLaunchProfileId)?;
        Ok(Self(raw))
    }

    /// Returns the fixed-width wire value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Opaque stable service interface identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InterfaceId([u8; 16]);

impl InterfaceId {
    /// Constructs a non-zero interface identity.
    pub const fn new(raw: [u8; 16]) -> Result<Self, PayloadError> {
        let mut index = 0;
        let mut nonzero = false;
        while index < raw.len() {
            if raw[index] != 0 {
                nonzero = true;
                break;
            }
            index += 1;
        }
        if !nonzero {
            return Err(PayloadError::InvalidInterfaceId);
        }
        Ok(Self(raw))
    }

    /// Returns the exact fixed-width identity bytes.
    pub const fn raw(self) -> [u8; 16] {
        self.0
    }
}

/// State returned by service registry operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum RegistrationState {
    /// Registration is committed and discoverable when the session is valid.
    Registered = 1,
    /// Registration exists but requires explicit same-epoch revalidation.
    RevalidationRequired = 2,
    /// Registration is terminally removed.
    Unregistered = 3,
    /// Registration failed after a terminal policy decision.
    Failed = 4,
    /// Registration was cancelled before a service became registered.
    Cancelled = 5,
}

impl RegistrationState {
    /// Converts a stable wire value to a state.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Registered),
            2 => Some(Self::RevalidationRequired),
            3 => Some(Self::Unregistered),
            4 => Some(Self::Failed),
            5 => Some(Self::Cancelled),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Observed component lifecycle state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum ComponentState {
    /// Component is running.
    Running = 1,
    /// Start reached a terminal failure.
    StartFailed = 2,
    /// Component is stopped and its ID is terminal.
    Stopped = 3,
    /// Stop reached a terminal failure.
    StopFailed = 4,
    /// State must be explicitly reconciled after reconnect.
    ReconciliationRequired = 5,
    /// Start was cancelled before a component was created.
    NotStarted = 6,
}

impl ComponentState {
    /// Converts a stable wire value to a state.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Running),
            2 => Some(Self::StartFailed),
            3 => Some(Self::Stopped),
            4 => Some(Self::StopFailed),
            5 => Some(Self::ReconciliationRequired),
            6 => Some(Self::NotStarted),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Bounded guest proposal to register one service interface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegisterServicePayload {
    /// Guest-issued idempotence key.
    pub registration_key: ServiceRegistrationKey,
    /// Stable opaque interface identity.
    pub interface_id: InterfaceId,
    /// Interface major version.
    pub interface_major: u16,
    /// Interface minor version.
    pub interface_minor: u16,
    /// Opaque bounded service flags.
    pub service_flags: u32,
    /// Opaque advertised service feature bits.
    pub advertised_features: u64,
    /// Bounded service-side capacity declaration.
    pub bounded_capacity: u16,
}

impl RegisterServicePayload {
    /// Validates descriptor identity, version and bounded capacity.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.registration_key.raw() == 0 || self.registration_key.raw() == u64::MAX {
            return Err(PayloadError::InvalidRegistrationKey);
        }
        if self.interface_major == 0 || self.bounded_capacity == 0 {
            return Err(PayloadError::InvalidVersion);
        }
        Ok(())
    }

    /// Encodes the fixed registration request payload.
    pub fn encode(self) -> Result<[u8; REGISTER_SERVICE_REQUEST_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; REGISTER_SERVICE_REQUEST_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.registration_key.raw());
        out[8..24].copy_from_slice(&self.interface_id.raw());
        put_u16(&mut out, 24, self.interface_major);
        put_u16(&mut out, 26, self.interface_minor);
        put_u32(&mut out, 28, self.service_flags);
        put_u64(&mut out, 32, self.advertised_features);
        put_u16(&mut out, 40, self.bounded_capacity);
        Ok(out)
    }

    /// Decodes the exact registration request payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != REGISTER_SERVICE_REQUEST_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u32(bytes, 42).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u32(bytes, 44).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let mut interface = [0u8; 16];
        interface.copy_from_slice(&bytes[8..24]);
        let value = Self {
            registration_key: ServiceRegistrationKey::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            interface_id: InterfaceId::new(interface)?,
            interface_major: get_u16(bytes, 24).map_err(|_| PayloadError::InvalidLength)?,
            interface_minor: get_u16(bytes, 26).map_err(|_| PayloadError::InvalidLength)?,
            service_flags: get_u32(bytes, 28).map_err(|_| PayloadError::InvalidLength)?,
            advertised_features: get_u64(bytes, 32).map_err(|_| PayloadError::InvalidLength)?,
            bounded_capacity: get_u16(bytes, 40).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Terminal service registration response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegisterServiceResponsePayload {
    /// Registration key echoed from the request.
    pub registration_key: ServiceRegistrationKey,
    /// Supervisor-issued service ID.
    pub service_id: OptionalServiceId,
    /// Accepted interface major version.
    pub accepted_interface_major: u16,
    /// Accepted interface minor version.
    pub accepted_interface_minor: u16,
    /// Accepted bounded service feature bits.
    pub accepted_features: u64,
    /// Terminal registry state.
    pub registration_state: RegistrationState,
}

impl RegisterServiceResponsePayload {
    /// Validates the terminal registration response.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.registration_key.raw() == 0 || self.service_id.raw() == u64::MAX {
            return Err(PayloadError::InvalidHandle);
        }
        if matches!(
            self.registration_state,
            RegistrationState::Registered
                | RegistrationState::RevalidationRequired
                | RegistrationState::Unregistered
        ) && self.service_id.raw() == 0
        {
            return Err(PayloadError::InvalidHandle);
        }
        Ok(())
    }

    /// Encodes the fixed registration response payload.
    pub fn encode(self) -> Result<[u8; REGISTER_SERVICE_RESPONSE_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; REGISTER_SERVICE_RESPONSE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.registration_key.raw());
        put_u64(&mut out, 8, self.service_id.raw());
        put_u16(&mut out, 16, self.accepted_interface_major);
        put_u16(&mut out, 18, self.accepted_interface_minor);
        put_u64(&mut out, 20, self.accepted_features);
        put_u16(&mut out, 28, self.registration_state.raw());
        Ok(out)
    }

    /// Decodes the exact registration response payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != REGISTER_SERVICE_RESPONSE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 30).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u64(bytes, 32).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            registration_key: ServiceRegistrationKey::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            service_id: OptionalServiceId::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            accepted_interface_major: get_u16(bytes, 16)
                .map_err(|_| PayloadError::InvalidLength)?,
            accepted_interface_minor: get_u16(bytes, 18)
                .map_err(|_| PayloadError::InvalidLength)?,
            accepted_features: get_u64(bytes, 20).map_err(|_| PayloadError::InvalidLength)?,
            registration_state: RegistrationState::from_raw(
                get_u16(bytes, 28).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidRegistrationState)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Request to unregister a retained service identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnregisterServicePayload {
    /// Service identity to remove from discoverability.
    pub service_id: ServiceId,
    /// Registration key proving descriptor correlation, not authorization.
    pub registration_key: ServiceRegistrationKey,
    /// Opaque bounded reason code.
    pub reason_code: u32,
}

impl UnregisterServicePayload {
    /// Validates service and registration identities.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.service_id.raw() == 0 || self.registration_key.raw() == 0 {
            return Err(PayloadError::InvalidHandle);
        }
        Ok(())
    }

    /// Encodes the fixed unregister request payload.
    pub fn encode(self) -> Result<[u8; UNREGISTER_SERVICE_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; UNREGISTER_SERVICE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.service_id.raw());
        put_u64(&mut out, 8, self.registration_key.raw());
        put_u32(&mut out, 16, self.reason_code);
        Ok(out)
    }

    /// Decodes the exact unregister payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != UNREGISTER_SERVICE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u32(bytes, 20).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            service_id: ServiceId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            registration_key: ServiceRegistrationKey::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            reason_code: get_u32(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Terminal unregister response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnregisterServiceResponsePayload {
    /// Service identity echoed from the request.
    pub service_id: ServiceId,
    /// Registration key echoed from the request.
    pub registration_key: ServiceRegistrationKey,
    /// Resulting registry state.
    pub registration_state: RegistrationState,
}

impl UnregisterServiceResponsePayload {
    /// Encodes the fixed unregister response payload.
    pub fn encode(self) -> Result<[u8; UNREGISTER_SERVICE_PAYLOAD_LEN], PayloadError> {
        if self.service_id.raw() == 0 || self.registration_key.raw() == 0 {
            return Err(PayloadError::InvalidHandle);
        }
        let mut out = [0u8; UNREGISTER_SERVICE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.service_id.raw());
        put_u64(&mut out, 8, self.registration_key.raw());
        put_u16(&mut out, 16, self.registration_state.raw());
        Ok(out)
    }

    /// Decodes the exact unregister response payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != UNREGISTER_SERVICE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 18).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u32(bytes, 20).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        Ok(Self {
            service_id: ServiceId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            registration_key: ServiceRegistrationKey::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            registration_state: RegistrationState::from_raw(
                get_u16(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidRegistrationState)?,
        })
    }
}

/// Supervisor request to start a component instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StartComponentPayload {
    /// Supervisor-issued component instance ID.
    pub component_instance_id: ComponentInstanceId,
    /// Opaque component type ID.
    pub component_type_id: ComponentTypeId,
    /// Opaque launch profile ID.
    pub launch_profile_id: LaunchProfileId,
    /// Opaque bounded start flags.
    pub start_flags: u32,
}

impl StartComponentPayload {
    /// Validates all fixed component launch identities.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.component_instance_id.raw() == 0 || self.launch_profile_id.raw() == 0 {
            return Err(PayloadError::InvalidHandle);
        }
        Ok(())
    }

    /// Encodes the fixed start request payload.
    pub fn encode(self) -> Result<[u8; START_COMPONENT_REQUEST_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; START_COMPONENT_REQUEST_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.component_instance_id.raw());
        out[8..24].copy_from_slice(&self.component_type_id.raw());
        put_u64(&mut out, 24, self.launch_profile_id.raw());
        put_u32(&mut out, 32, self.start_flags);
        Ok(out)
    }

    /// Decodes the exact start request payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != START_COMPONENT_REQUEST_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u32(bytes, 36).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let mut component_type = [0u8; 16];
        component_type.copy_from_slice(&bytes[8..24]);
        let value = Self {
            component_instance_id: ComponentInstanceId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            component_type_id: ComponentTypeId::new(component_type)?,
            launch_profile_id: LaunchProfileId::new(
                get_u64(bytes, 24).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            start_flags: get_u32(bytes, 32).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Terminal start response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StartComponentResponsePayload {
    /// Component identity echoed from the request.
    pub component_instance_id: ComponentInstanceId,
    /// Observed component state.
    pub state: ComponentState,
    /// Opaque bounded reason code.
    pub reason_code: u32,
}

impl StartComponentResponsePayload {
    /// Encodes the fixed start response payload.
    pub fn encode(self) -> Result<[u8; START_COMPONENT_RESPONSE_PAYLOAD_LEN], PayloadError> {
        if self.component_instance_id.raw() == 0 {
            return Err(PayloadError::InvalidComponentInstanceId);
        }
        let mut out = [0u8; START_COMPONENT_RESPONSE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.component_instance_id.raw());
        put_u16(&mut out, 8, self.state.raw());
        put_u32(&mut out, 12, self.reason_code);
        Ok(out)
    }

    /// Decodes the exact start response payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != START_COMPONENT_RESPONSE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 10).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        Ok(Self {
            component_instance_id: ComponentInstanceId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            state: ComponentState::from_raw(
                get_u16(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidComponentState)?,
            reason_code: get_u32(bytes, 12).map_err(|_| PayloadError::InvalidLength)?,
        })
    }
}

/// Supervisor request to stop a component instance.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StopComponentPayload {
    /// Component identity to stop.
    pub component_instance_id: ComponentInstanceId,
    /// Supported stop mode.
    pub mode: ShutdownMode,
    /// Opaque bounded reason code.
    pub reason_code: u32,
}

impl StopComponentPayload {
    /// Encodes the fixed stop request payload.
    pub fn encode(self) -> Result<[u8; STOP_COMPONENT_PAYLOAD_LEN], PayloadError> {
        if self.component_instance_id.raw() == 0 {
            return Err(PayloadError::InvalidComponentInstanceId);
        }
        let mut out = [0u8; STOP_COMPONENT_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.component_instance_id.raw());
        put_u16(&mut out, 8, self.mode.raw());
        put_u32(&mut out, 12, self.reason_code);
        Ok(out)
    }

    /// Decodes the exact stop request payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != STOP_COMPONENT_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 10).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        Ok(Self {
            component_instance_id: ComponentInstanceId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            mode: ShutdownMode::from_raw(
                get_u16(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidStopMode)?,
            reason_code: get_u32(bytes, 12).map_err(|_| PayloadError::InvalidLength)?,
        })
    }
}

/// Terminal stop response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StopComponentResponsePayload {
    /// Component identity echoed from the request.
    pub component_instance_id: ComponentInstanceId,
    /// Observed component state.
    pub state: ComponentState,
    /// Opaque bounded reason code.
    pub reason_code: u32,
}

impl StopComponentResponsePayload {
    /// Encodes the fixed stop response payload.
    pub fn encode(self) -> Result<[u8; STOP_COMPONENT_PAYLOAD_LEN], PayloadError> {
        StartComponentResponsePayload {
            component_instance_id: self.component_instance_id,
            state: self.state,
            reason_code: self.reason_code,
        }
        .encode()
        .map(|value| {
            let mut out = [0u8; STOP_COMPONENT_PAYLOAD_LEN];
            out[..value.len()].copy_from_slice(&value);
            out
        })
    }

    /// Decodes the exact stop response payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != STOP_COMPONENT_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let start = StartComponentResponsePayload::decode(&bytes[..16])?;
        Ok(Self {
            component_instance_id: start.component_instance_id,
            state: start.state,
            reason_code: start.reason_code,
        })
    }
}

/// Supervisor-issued grant identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResourceGrantId(u64);

impl ResourceGrantId {
    /// Constructs a valid non-zero, non-sentinel grant identity.
    pub fn new(raw: u64) -> Result<Self, PayloadError> {
        validate_handle(raw).map_err(|_| PayloadError::InvalidGrantId)?;
        Ok(Self(raw))
    }

    /// Returns the fixed-width identity.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Supervisor-issued opaque resource handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResourceHandle(u64);

impl ResourceHandle {
    /// Constructs a valid non-zero, non-sentinel handle.
    pub fn new(raw: u64) -> Result<Self, PayloadError> {
        validate_handle(raw).map_err(|_| PayloadError::InvalidResourceHandle)?;
        Ok(Self(raw))
    }

    /// Returns the fixed-width handle.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Opaque resource object identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResourceObjectId([u8; 16]);

impl ResourceObjectId {
    /// Constructs a non-zero object identity.
    pub const fn new(raw: [u8; 16]) -> Result<Self, PayloadError> {
        if all_zero(&raw) {
            Err(PayloadError::InvalidResourceObjectId)
        } else {
            Ok(Self(raw))
        }
    }

    /// Returns the exact fixed-width identity.
    pub const fn raw(self) -> [u8; 16] {
        self.0
    }
}

/// Opaque resource class identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResourceClassId([u8; 16]);

impl ResourceClassId {
    /// Constructs a non-zero class identity.
    pub const fn new(raw: [u8; 16]) -> Result<Self, PayloadError> {
        if all_zero(&raw) {
            Err(PayloadError::InvalidResourceClassId)
        } else {
            Ok(Self(raw))
        }
    }

    /// Returns the exact fixed-width identity.
    pub const fn raw(self) -> [u8; 16] {
        self.0
    }
}

const fn all_zero(bytes: &[u8; 16]) -> bool {
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] != 0 {
            return false;
        }
        index += 1;
    }
    true
}

/// Resource rights requested by a grant.
pub struct ResourceRights;

impl ResourceRights {
    /// Read/observe authority.
    pub const READ: u32 = 1 << 0;
    /// Mutate/write authority.
    pub const WRITE: u32 = 1 << 1;
    /// Execute/use authority.
    pub const USE: u32 = 1 << 2;
    /// All rights implemented by this protocol version.
    pub const SUPPORTED: u32 = Self::READ | Self::WRITE | Self::USE;
}

/// Kind of grantee identified by a grant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum ResourceGranteeKind {
    /// A registered service.
    Service = 1,
    /// A supervisor-issued component instance.
    Component = 2,
    /// The current guest session itself.
    GuestSession = 3,
}

impl ResourceGranteeKind {
    /// Converts a wire value to a grantee kind.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Service),
            2 => Some(Self::Component),
            3 => Some(Self::GuestSession),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Grant lifecycle state carried by the response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum GrantState {
    /// Guest accepted and installed the bounded authority reference.
    Installed = 1,
    /// Exact duplicate of an already installed grant.
    AlreadyInstalled = 2,
    /// Grant was cancelled before installation.
    Cancelled = 3,
    /// Request was rejected without installation.
    Rejected = 4,
    /// Grant reached terminal failure.
    Failed = 5,
}

impl GrantState {
    /// Converts a wire value to a grant state.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Installed),
            2 => Some(Self::AlreadyInstalled),
            3 => Some(Self::Cancelled),
            4 => Some(Self::Rejected),
            5 => Some(Self::Failed),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Revoke result carried by a `REVOKE_RESOURCE` response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum RevokeResult {
    /// Authority was removed and the peer reconciled the record.
    Revoked = 1,
    /// Exact duplicate of a completed revoke.
    AlreadyRevoked = 2,
    /// Grant identity is not retained.
    UnknownGrant = 3,
    /// Identity or generation conflicts with the retained grant.
    Conflict = 4,
    /// Authority was removed but cleanup remains indeterminate.
    TerminalFailure = 5,
}

impl RevokeResult {
    /// Converts a wire value to a revoke result.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::Revoked),
            2 => Some(Self::AlreadyRevoked),
            3 => Some(Self::UnknownGrant),
            4 => Some(Self::Conflict),
            5 => Some(Self::TerminalFailure),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Revoke mode implemented by this phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
pub enum RevokeMode {
    /// Remove protocol authority immediately; physical cleanup is adapter work.
    ImmediateAuthorityRemoval = 1,
}

impl RevokeMode {
    /// Converts a wire value to a supported mode.
    pub const fn from_raw(raw: u16) -> Option<Self> {
        match raw {
            1 => Some(Self::ImmediateAuthorityRemoval),
            _ => None,
        }
    }

    /// Returns the stable wire value.
    pub const fn raw(self) -> u16 {
        self as u16
    }
}

/// Fixed supervisor-to-guest resource grant request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantResourcePayload {
    /// Supervisor-issued grant identity.
    pub grant_id: ResourceGrantId,
    /// Opaque resource handle.
    pub resource_handle: ResourceHandle,
    /// Resource object identity.
    pub resource_object_id: ResourceObjectId,
    /// Resource class identity.
    pub resource_class_id: ResourceClassId,
    /// Grantee kind.
    pub grantee_kind: ResourceGranteeKind,
    /// `ServiceId` or `ComponentInstanceId` raw value according to kind.
    pub grantee_id: u64,
    /// Rights requested by the supervisor policy.
    pub requested_rights: u32,
    /// Bounded grant policy flags; currently zero.
    pub grant_flags: u32,
    /// Monotonic grant generation.
    pub generation: u64,
}

impl GrantResourcePayload {
    /// Validates identities, grantee and rights.
    pub const fn validate(self) -> Result<(), PayloadError> {
        match self.grantee_kind {
            ResourceGranteeKind::GuestSession => {
                if self.grantee_id != 0 {
                    return Err(PayloadError::InvalidGranteeId);
                }
            }
            ResourceGranteeKind::Service | ResourceGranteeKind::Component => {
                if self.grantee_id == 0 || self.grantee_id == u64::MAX {
                    return Err(PayloadError::InvalidGranteeId);
                }
            }
        }
        if self.requested_rights == 0 || self.requested_rights & !ResourceRights::SUPPORTED != 0 {
            return Err(PayloadError::InvalidRights);
        }
        if self.grant_flags != 0 || self.generation == 0 || self.generation == u64::MAX {
            return Err(PayloadError::InvalidGrantFlags);
        }
        Ok(())
    }

    /// Encodes the fixed grant request.
    pub fn encode(self) -> Result<[u8; GRANT_RESOURCE_REQUEST_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; GRANT_RESOURCE_REQUEST_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.grant_id.raw());
        put_u64(&mut out, 8, self.resource_handle.raw());
        out[16..32].copy_from_slice(&self.resource_object_id.raw());
        out[32..48].copy_from_slice(&self.resource_class_id.raw());
        put_u16(&mut out, 48, self.grantee_kind.raw());
        put_u64(&mut out, 52, self.grantee_id);
        put_u32(&mut out, 60, self.requested_rights);
        put_u32(&mut out, 64, self.grant_flags);
        put_u64(&mut out, 68, self.generation);
        Ok(out)
    }

    /// Decodes the exact grant request.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != GRANT_RESOURCE_REQUEST_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 50).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u32(bytes, 76).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let mut object = [0u8; 16];
        object.copy_from_slice(&bytes[16..32]);
        let mut class = [0u8; 16];
        class.copy_from_slice(&bytes[32..48]);
        let value = Self {
            grant_id: ResourceGrantId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            resource_handle: ResourceHandle::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            resource_object_id: ResourceObjectId::new(object)?,
            resource_class_id: ResourceClassId::new(class)?,
            grantee_kind: ResourceGranteeKind::from_raw(
                get_u16(bytes, 48).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidGranteeKind)?,
            grantee_id: get_u64(bytes, 52).map_err(|_| PayloadError::InvalidLength)?,
            requested_rights: get_u32(bytes, 60).map_err(|_| PayloadError::InvalidLength)?,
            grant_flags: get_u32(bytes, 64).map_err(|_| PayloadError::InvalidLength)?,
            generation: get_u64(bytes, 68).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Fixed terminal response for a resource grant.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantResourceResponsePayload {
    /// Grant identity echoed from the request.
    pub grant_id: ResourceGrantId,
    /// Resource handle echoed from the request.
    pub resource_handle: ResourceHandle,
    /// Rights actually installed; zero means no installation.
    pub accepted_rights: u32,
    /// Terminal grant state.
    pub grant_state: GrantState,
    /// Bounded reason code.
    pub reason_code: u32,
    /// Grant generation echoed from the request.
    pub generation: u64,
}

impl GrantResourceResponsePayload {
    /// Validates response identity and bounded rights.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.accepted_rights & !ResourceRights::SUPPORTED != 0 {
            return Err(PayloadError::InvalidRights);
        }
        Ok(())
    }

    /// Encodes the fixed grant response.
    pub fn encode(self) -> Result<[u8; GRANT_RESOURCE_RESPONSE_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; GRANT_RESOURCE_RESPONSE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.grant_id.raw());
        put_u64(&mut out, 8, self.resource_handle.raw());
        put_u32(&mut out, 16, self.accepted_rights);
        put_u16(&mut out, 20, self.grant_state.raw());
        put_u32(&mut out, 24, self.reason_code);
        put_u64(&mut out, 28, self.generation);
        Ok(out)
    }

    /// Decodes the exact grant response.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != GRANT_RESOURCE_RESPONSE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 22).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u32(bytes, 36).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            grant_id: ResourceGrantId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            resource_handle: ResourceHandle::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            accepted_rights: get_u32(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
            grant_state: GrantState::from_raw(
                get_u16(bytes, 20).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidGrantState)?,
            reason_code: get_u32(bytes, 24).map_err(|_| PayloadError::InvalidLength)?,
            generation: get_u64(bytes, 28).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Fixed supervisor-to-guest revocation request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevokeResourcePayload {
    /// Grant identity to revoke.
    pub grant_id: ResourceGrantId,
    /// Resource handle to revoke.
    pub resource_handle: ResourceHandle,
    /// Expected grant generation.
    pub generation: u64,
    /// Supported revoke mode.
    pub mode: RevokeMode,
    /// Bounded reason code.
    pub reason_code: u32,
}

impl RevokeResourcePayload {
    /// Validates revoke identity and generation.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.generation == 0 || self.generation == u64::MAX {
            return Err(PayloadError::InvalidGeneration);
        }
        Ok(())
    }

    /// Encodes the fixed revoke request.
    pub fn encode(self) -> Result<[u8; REVOKE_RESOURCE_REQUEST_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; REVOKE_RESOURCE_REQUEST_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.grant_id.raw());
        put_u64(&mut out, 8, self.resource_handle.raw());
        put_u64(&mut out, 16, self.generation);
        put_u16(&mut out, 24, self.mode.raw());
        put_u32(&mut out, 28, self.reason_code);
        Ok(out)
    }

    /// Decodes the exact revoke request.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != REVOKE_RESOURCE_REQUEST_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 26).map_err(|_| PayloadError::InvalidLength)? != 0 {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            grant_id: ResourceGrantId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            resource_handle: ResourceHandle::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            generation: get_u64(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
            mode: RevokeMode::from_raw(
                get_u16(bytes, 24).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidRevokeMode)?,
            reason_code: get_u32(bytes, 28).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Fixed terminal response for a resource revocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RevokeResourceResponsePayload {
    /// Grant identity echoed from the request.
    pub grant_id: ResourceGrantId,
    /// Resource handle echoed from the request.
    pub resource_handle: ResourceHandle,
    /// Revoke result.
    pub result: RevokeResult,
    /// Bounded reason code.
    pub reason_code: u32,
    /// Generation echoed from the request.
    pub generation: u64,
}

impl RevokeResourceResponsePayload {
    /// Validates the echoed generation and bounded response fields.
    pub const fn validate(self) -> Result<(), PayloadError> {
        if self.generation == 0 || self.generation == u64::MAX {
            return Err(PayloadError::InvalidGeneration);
        }
        Ok(())
    }

    /// Encodes the fixed revoke response.
    pub fn encode(self) -> Result<[u8; REVOKE_RESOURCE_RESPONSE_PAYLOAD_LEN], PayloadError> {
        self.validate()?;
        let mut out = [0u8; REVOKE_RESOURCE_RESPONSE_PAYLOAD_LEN];
        put_u64(&mut out, 0, self.grant_id.raw());
        put_u64(&mut out, 8, self.resource_handle.raw());
        put_u16(&mut out, 16, self.result.raw());
        put_u32(&mut out, 20, self.reason_code);
        put_u64(&mut out, 24, self.generation);
        Ok(out)
    }

    /// Decodes the exact revoke response.
    pub fn decode(bytes: &[u8]) -> Result<Self, PayloadError> {
        if bytes.len() != REVOKE_RESOURCE_RESPONSE_PAYLOAD_LEN {
            return Err(PayloadError::InvalidLength);
        }
        if get_u16(bytes, 18).map_err(|_| PayloadError::InvalidLength)? != 0
            || get_u64(bytes, 32).map_err(|_| PayloadError::InvalidLength)? != 0
        {
            return Err(PayloadError::ReservedNotZero);
        }
        let value = Self {
            grant_id: ResourceGrantId::new(
                get_u64(bytes, 0).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            resource_handle: ResourceHandle::new(
                get_u64(bytes, 8).map_err(|_| PayloadError::InvalidLength)?,
            )?,
            result: RevokeResult::from_raw(
                get_u16(bytes, 16).map_err(|_| PayloadError::InvalidLength)?,
            )
            .ok_or(PayloadError::InvalidRevokeResult)?,
            reason_code: get_u32(bytes, 20).map_err(|_| PayloadError::InvalidLength)?,
            generation: get_u64(bytes, 24).map_err(|_| PayloadError::InvalidLength)?,
        };
        value.validate()?;
        Ok(value)
    }
}

/// Computes a stable non-authenticating request fingerprint.
pub fn request_fingerprint(message_type: MessageType, payload: &[u8]) -> u64 {
    let mut digest = 0xcbf2_9ce4_8422_2325;
    for byte in message_type.raw().to_le_bytes() {
        digest ^= u64::from(byte);
        digest = digest.wrapping_mul(0x1000_0000_01b3);
    }
    let payload_len = u64::try_from(payload.len()).unwrap_or(u64::MAX);
    for byte in payload_len.to_le_bytes() {
        digest ^= u64::from(byte);
        digest = digest.wrapping_mul(0x1000_0000_01b3);
    }
    for byte in payload {
        digest ^= u64::from(*byte);
        digest = digest.wrapping_mul(0x1000_0000_01b3);
    }
    digest
}

/// Computes a stable non-authenticating terminal response fingerprint.
pub fn response_fingerprint(message_type: MessageType, status: StatusCode, payload: &[u8]) -> u64 {
    let mut digest = request_fingerprint(message_type, payload);
    for byte in status.0.to_le_bytes() {
        digest ^= u64::from(byte);
        digest = digest.wrapping_mul(0x1000_0000_01b3);
    }
    digest
}

/// Payload validation failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PayloadError {
    /// Payload length is not the exact schema length.
    InvalidLength,
    /// A payload reserved field is non-zero.
    ReservedNotZero,
    /// Role value is unknown.
    InvalidRole,
    /// Version value is invalid.
    InvalidVersion,
    /// Version interval is malformed.
    InvalidVersionRange,
    /// Minimum acceptable version is outside the advertised interval.
    InvalidMinimumVersion,
    /// A feature bit is not implemented by this wire version.
    UnsupportedFeatures,
    /// A fixed-width handle is zero or reserved.
    InvalidHandle,
    /// A registration key is zero or reserved.
    InvalidRegistrationKey,
    /// A supervisor-issued service ID is invalid.
    InvalidServiceId,
    /// A supervisor-issued component instance ID is invalid.
    InvalidComponentInstanceId,
    /// A component type identity is all zero.
    InvalidComponentTypeId,
    /// A launch profile identity is invalid.
    InvalidLaunchProfileId,
    /// An interface identity is all zero.
    InvalidInterfaceId,
    /// A registration state value is unknown.
    InvalidRegistrationState,
    /// A component state value is unknown.
    InvalidComponentState,
    /// A stop mode is unsupported.
    InvalidStopMode,
    /// A grant identity is zero or reserved.
    InvalidGrantId,
    /// A resource handle is zero or reserved.
    InvalidResourceHandle,
    /// A resource object identity is all zero.
    InvalidResourceObjectId,
    /// A resource class identity is all zero.
    InvalidResourceClassId,
    /// A grantee kind is unknown.
    InvalidGranteeKind,
    /// A grantee identity is zero or reserved.
    InvalidGranteeId,
    /// Requested or accepted rights are invalid.
    InvalidRights,
    /// Grant flags are unknown or generation is invalid.
    InvalidGrantFlags,
    /// A grant state is unknown.
    InvalidGrantState,
    /// A generation is zero or reserved.
    InvalidGeneration,
    /// A revoke mode is unsupported.
    InvalidRevokeMode,
    /// A revoke result is unknown.
    InvalidRevokeResult,
    /// Epoch is zero or the fail-closed sentinel.
    InvalidEpoch,
    /// Instance or session tag is zero.
    InvalidInstance,
    /// Peer limit is outside the protocol bound.
    InvalidLimit,
    /// Sequence is zero or reserved for wraparound.
    InvalidSequence,
    /// Logical tick is reserved for wraparound.
    InvalidTick,
    /// Health state value is unknown.
    InvalidHealthState,
    /// Crash scope value is unknown.
    InvalidCrashScope,
    /// Crash kind value is unknown.
    InvalidCrashKind,
    /// Crash scope and kind describe different runtime boundaries.
    IncompatibleCrashScopeKind,
    /// Cancellation target ID is zero or reserved.
    InvalidTargetRequestId,
    /// Cancellation target kind is not a supported operation.
    InvalidTargetKind,
    /// Request fingerprint is zero.
    InvalidFingerprint,
    /// Cancellation result value is unknown.
    InvalidCancelResult,
    /// Shutdown mode value is unknown.
    InvalidShutdownMode,
    /// Crash detail exceeds the bounded maximum.
    DetailTooLarge,
    /// Crash detail length does not match the payload.
    DetailLengthMismatch,
    /// Crash detail digest does not match its bytes.
    DigestMismatch,
    /// Caller output storage is too small.
    BufferTooSmall,
}

/// Canonical base header. It is encoded manually as exactly 64 bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Header {
    /// Protocol major version.
    pub major: u16,
    /// Protocol minor version.
    pub minor: u16,
    /// Full header length including extension bytes.
    pub header_len: u16,
    /// Total frame length.
    pub total_len: u32,
    /// Raw message kind.
    pub message_type: u16,
    /// Validated flags.
    pub flags: Flags,
    /// Correlation ID; zero only for events.
    pub request_id: u64,
    /// Guest epoch, never zero for an operational frame.
    pub epoch: u64,
    /// Opaque service ID, zero when not applicable.
    pub service_id: u64,
    /// Response status; requests use `StatusCode::OK`.
    pub status: StatusCode,
    /// Payload start, equal to `header_len`.
    pub payload_offset: u32,
    /// Payload length.
    pub payload_len: u32,
}

impl Header {
    /// Creates a base-header frame descriptor.
    pub const fn new(
        message_type: MessageType,
        flags: Flags,
        request_id: u64,
        epoch: u64,
        service_id: u64,
        status: StatusCode,
        payload_len: u32,
    ) -> Result<Self, DecodeError> {
        Self::new_for_version(
            Version::CURRENT,
            message_type,
            flags,
            request_id,
            epoch,
            service_id,
            status,
            payload_len,
        )
    }

    /// Creates a base-header frame using the caller's negotiated version.
    #[allow(clippy::too_many_arguments)]
    pub const fn new_for_version(
        version: Version,
        message_type: MessageType,
        flags: Flags,
        request_id: u64,
        epoch: u64,
        service_id: u64,
        status: StatusCode,
        payload_len: u32,
    ) -> Result<Self, DecodeError> {
        Self::new_with_extension_for_version(
            version,
            message_type.raw(),
            flags,
            request_id,
            epoch,
            service_id,
            status,
            0,
            payload_len,
        )
    }

    /// Creates a frame descriptor with an extension area.
    #[allow(clippy::cast_lossless, clippy::too_many_arguments)]
    pub const fn new_with_extension(
        message_type: u16,
        flags: Flags,
        request_id: u64,
        epoch: u64,
        service_id: u64,
        status: StatusCode,
        extension_len: u16,
        payload_len: u32,
    ) -> Result<Self, DecodeError> {
        Self::new_with_extension_for_version(
            Version::CURRENT,
            message_type,
            flags,
            request_id,
            epoch,
            service_id,
            status,
            extension_len,
            payload_len,
        )
    }

    /// Creates a header with extensions using the caller's negotiated version.
    #[allow(clippy::cast_lossless, clippy::too_many_arguments)]
    pub const fn new_with_extension_for_version(
        version: Version,
        message_type: u16,
        flags: Flags,
        request_id: u64,
        epoch: u64,
        service_id: u64,
        status: StatusCode,
        extension_len: u16,
        payload_len: u32,
    ) -> Result<Self, DecodeError> {
        if version.major != SUPPORTED_MAJOR || version.minor > MAX_SUPPORTED_MINOR {
            return Err(DecodeError::UnsupportedVersion);
        }
        if !extension_len.is_multiple_of(8) || extension_len > u16::MAX - BASE_HEADER_LEN {
            return Err(DecodeError::InvalidHeaderLength);
        }
        let header_len = BASE_HEADER_LEN + extension_len;
        let Some(total_len) = (header_len as u32).checked_add(payload_len) else {
            return Err(DecodeError::LengthOverflow);
        };
        let header = Self {
            major: version.major,
            minor: version.minor,
            header_len,
            total_len,
            message_type,
            flags,
            request_id,
            epoch,
            service_id,
            status,
            payload_offset: header_len as u32,
            payload_len,
        };
        match header.validate() {
            Ok(()) => Ok(header),
            Err(error) => Err(error),
        }
    }

    /// Validates internal lengths, flags, IDs, version, and message kind rules.
    pub const fn validate(self) -> Result<(), DecodeError> {
        if self.major != SUPPORTED_MAJOR || self.minor > MAX_SUPPORTED_MINOR {
            return Err(DecodeError::UnsupportedVersion);
        }
        if let Some(kind) = MessageType::from_raw(self.message_type) {
            let minimum_minor = match kind {
                MessageType::RegisterService
                | MessageType::UnregisterService
                | MessageType::GrantResource
                | MessageType::RevokeResource
                | MessageType::StartComponent
                | MessageType::StopComponent => 1,
                _ => 0,
            };
            if self.minor < minimum_minor {
                return Err(DecodeError::UnsupportedVersion);
            }
        }
        if self.header_len < BASE_HEADER_LEN || !self.header_len.is_multiple_of(8) {
            return Err(DecodeError::InvalidHeaderLength);
        }
        if self.header_len > BASE_HEADER_LEN && !self.flags.contains(Flags::EXTENSION) {
            return Err(DecodeError::MissingExtensionFlag);
        }
        if self.payload_offset != self.header_len as u32 {
            return Err(DecodeError::InvalidPayloadOffset);
        }
        if self.total_len < self.payload_offset {
            return Err(DecodeError::InvalidTotalLength);
        }
        let Some(end) = self.payload_offset.checked_add(self.payload_len) else {
            return Err(DecodeError::LengthOverflow);
        };
        if end != self.total_len {
            return Err(DecodeError::InvalidTotalLength);
        }
        if self.total_len > MAX_MESSAGE_LEN || self.payload_len > MAX_PAYLOAD_LEN {
            return Err(DecodeError::MessageTooLarge);
        }
        if self.flags.contains(Flags::RESPONSE) && self.request_id == 0 {
            return Err(DecodeError::InvalidRequestId);
        }
        if self.flags.contains(Flags::EVENT) && self.request_id != 0 {
            return Err(DecodeError::InvalidRequestId);
        }
        if !self.flags.contains(Flags::EVENT)
            && !matches!(
                MessageType::from_raw(self.message_type),
                Some(MessageType::Hello)
            )
            && self.request_id == 0
        {
            return Err(DecodeError::InvalidRequestId);
        }
        if self.epoch == 0 {
            return Err(DecodeError::InvalidEpoch);
        }
        if MessageType::from_raw(self.message_type).is_none()
            && !self.flags.contains(Flags::EXTENSION)
        {
            return Err(DecodeError::UnknownMessageType);
        }
        Ok(())
    }

    /// Encodes the base header into its canonical byte representation.
    pub fn encode(self) -> Result<[u8; BASE_HEADER_LEN as usize], DecodeError> {
        self.validate()?;
        if let Some(kind) = MessageType::from_raw(self.message_type) {
            validate_message_flags(kind, self.flags)?;
        }
        let mut out = [0u8; BASE_HEADER_LEN as usize];
        out[0..4].copy_from_slice(&MAGIC);
        put_u16(&mut out, 4, self.major);
        put_u16(&mut out, 6, self.minor);
        put_u16(&mut out, 8, self.header_len);
        put_u16(&mut out, 10, self.flags.bits());
        put_u32(&mut out, 12, self.total_len);
        put_u16(&mut out, 16, self.message_type);
        put_u16(&mut out, 18, 0);
        put_u64(&mut out, 20, self.request_id);
        put_u64(&mut out, 28, self.epoch);
        put_u64(&mut out, 36, self.service_id);
        put_u32(&mut out, 44, self.status.0);
        put_u32(&mut out, 48, self.payload_offset);
        put_u32(&mut out, 52, self.payload_len);
        put_u32(&mut out, 56, 0);
        put_u32(&mut out, 60, 0);
        Ok(out)
    }
}

/// A validated borrowed frame. No allocation is performed by decoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Frame<'a> {
    /// Parsed header.
    pub header: Header,
    /// Header extension bytes.
    pub extensions: &'a [u8],
    /// Payload bytes.
    pub payload: &'a [u8],
}

impl<'a> Frame<'a> {
    /// Parses exactly one complete frame from a byte slice.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, DecodeError> {
        if bytes.len() < BASE_HEADER_LEN as usize {
            return Err(DecodeError::Truncated);
        }
        if bytes[0..4] != MAGIC {
            return Err(DecodeError::InvalidMagic);
        }
        let flags = Flags::from_bits(get_u16(bytes, 10)?)?;
        let header = Header {
            major: get_u16(bytes, 4)?,
            minor: get_u16(bytes, 6)?,
            header_len: get_u16(bytes, 8)?,
            total_len: get_u32(bytes, 12)?,
            message_type: get_u16(bytes, 16)?,
            flags,
            request_id: get_u64(bytes, 20)?,
            epoch: get_u64(bytes, 28)?,
            service_id: get_u64(bytes, 36)?,
            status: StatusCode(get_u32(bytes, 44)?),
            payload_offset: get_u32(bytes, 48)?,
            payload_len: get_u32(bytes, 52)?,
        };
        if get_u16(bytes, 18)? != 0 || get_u32(bytes, 56)? != 0 || get_u32(bytes, 60)? != 0 {
            return Err(DecodeError::ReservedNotZero);
        }
        header.validate()?;
        if let Some(kind) = MessageType::from_raw(header.message_type) {
            validate_message_flags(kind, header.flags)?;
        }
        let total = usize_from_u32(header.total_len)?;
        let offset = usize_from_u32(header.payload_offset)?;
        let payload_len = usize_from_u32(header.payload_len)?;
        if bytes.len() < total {
            return Err(DecodeError::Truncated);
        }
        if bytes.len() != total {
            return Err(DecodeError::TrailingBytes);
        }
        if offset > total || payload_len > total - offset || offset < BASE_HEADER_LEN as usize {
            return Err(DecodeError::InvalidPayloadOffset);
        }
        if offset != header.header_len as usize {
            return Err(DecodeError::InvalidPayloadOffset);
        }
        Ok(Self {
            header,
            extensions: &bytes[BASE_HEADER_LEN as usize..offset],
            payload: &bytes[offset..offset + payload_len],
        })
    }
}

/// Encodes a complete frame into caller-owned storage.
pub fn encode_frame(
    header: Header,
    extensions: &[u8],
    payload: &[u8],
    out: &mut [u8],
) -> Result<usize, DecodeError> {
    let extension_len =
        u16::try_from(extensions.len()).map_err(|_| DecodeError::InvalidHeaderLength)?;
    let payload_len = u32::try_from(payload.len()).map_err(|_| DecodeError::MessageTooLarge)?;
    let expected = Header::new_with_extension_for_version(
        Version {
            major: header.major,
            minor: header.minor,
        },
        header.message_type,
        header.flags,
        header.request_id,
        header.epoch,
        header.service_id,
        header.status,
        extension_len,
        payload_len,
    )?;
    let encoded = expected.encode()?;
    let total = expected.total_len as usize;
    if out.len() < total {
        return Err(DecodeError::OutputTooSmall);
    }
    out[..BASE_HEADER_LEN as usize].copy_from_slice(&encoded);
    out[BASE_HEADER_LEN as usize..BASE_HEADER_LEN as usize + extensions.len()]
        .copy_from_slice(extensions);
    out[expected.payload_offset as usize..total].copy_from_slice(payload);
    Ok(total)
}

/// Decode failures are stable and allocation-free.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DecodeError {
    /// Input ended before the required bytes were available.
    Truncated,
    /// Bytes followed a complete frame.
    TrailingBytes,
    /// Magic did not match `VGCP`.
    InvalidMagic,
    /// Protocol version is not supported.
    UnsupportedVersion,
    /// Header length is invalid or not aligned.
    InvalidHeaderLength,
    /// Total length is inconsistent.
    InvalidTotalLength,
    /// Payload offset is invalid.
    InvalidPayloadOffset,
    /// Addition overflowed while checking lengths.
    LengthOverflow,
    /// Frame exceeds a protocol bound.
    MessageTooLarge,
    /// Reserved bytes were not zero.
    ReservedNotZero,
    /// Unknown flag bits or incompatible flags.
    UnknownFlags,
    /// Mutually exclusive flags were combined.
    IncompatibleFlags,
    /// Request ID violates request/event rules.
    InvalidRequestId,
    /// Epoch zero is reserved and invalid.
    InvalidEpoch,
    /// Unknown message type without extension permission.
    UnknownMessageType,
    /// Header extension bytes were present without `EXTENSION`.
    MissingExtensionFlag,
    /// Flags are invalid for the known message kind.
    InvalidMessageFlags,
    /// Caller-provided output storage is too small.
    OutputTooSmall,
    /// A numeric field cannot be represented by the host slice index type.
    HostIndexOverflow,
}

fn usize_from_u32(value: u32) -> Result<usize, DecodeError> {
    usize::try_from(value).map_err(|_| DecodeError::HostIndexOverflow)
}

fn get_u16(bytes: &[u8], offset: usize) -> Result<u16, DecodeError> {
    let end = offset.checked_add(2).ok_or(DecodeError::LengthOverflow)?;
    let part = bytes.get(offset..end).ok_or(DecodeError::Truncated)?;
    Ok(u16::from_le_bytes([part[0], part[1]]))
}

fn get_u32(bytes: &[u8], offset: usize) -> Result<u32, DecodeError> {
    let end = offset.checked_add(4).ok_or(DecodeError::LengthOverflow)?;
    let part = bytes.get(offset..end).ok_or(DecodeError::Truncated)?;
    Ok(u32::from_le_bytes([part[0], part[1], part[2], part[3]]))
}

fn get_u64(bytes: &[u8], offset: usize) -> Result<u64, DecodeError> {
    let end = offset.checked_add(8).ok_or(DecodeError::LengthOverflow)?;
    let part = bytes.get(offset..end).ok_or(DecodeError::Truncated)?;
    Ok(u64::from_le_bytes([
        part[0], part[1], part[2], part[3], part[4], part[5], part[6], part[7],
    ]))
}

fn put_u16(bytes: &mut [u8], offset: usize, value: u16) {
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(bytes: &mut [u8], offset: usize, value: u64) {
    bytes[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::too_many_lines)]
    fn canonical_registry_matches_wire_constants_and_message_numbers() {
        let registry = include_str!("wire-registry.toml");
        assert!(registry.contains("magic = \"VGCP\""));
        assert!(registry.contains("base_header_len = 64"));
        assert!(registry.contains("max_message_len = 65536"));
        assert!(registry.contains("min_supported_minor = 0"));
        assert!(registry.contains("max_supported_minor = 1"));
        for (section, number_line) in [
            ("[message.hello]", "number = 1"),
            ("[message.negotiate_version]", "number = 2"),
            ("[message.heartbeat]", "number = 3"),
            ("[message.report_health]", "number = 4"),
            ("[message.report_crash]", "number = 5"),
            ("[message.register_service]", "number = 6"),
            ("[message.unregister_service]", "number = 7"),
            ("[message.grant_resource]", "number = 8"),
            ("[message.revoke_resource]", "number = 9"),
            ("[message.start_component]", "number = 10"),
            ("[message.stop_component]", "number = 11"),
            ("[message.cancel_request]", "number = 12"),
            ("[message.reset_epoch]", "number = 13"),
            ("[message.shutdown_guest]", "number = 14"),
        ] {
            let start = registry.find(section).expect("message is registered");
            let section_tail = &registry[start..];
            assert!(section_tail.contains(number_line));
        }
        assert_eq!(MAGIC, *b"VGCP");
        assert_eq!(BASE_HEADER_LEN, 64);
        assert_eq!(MAX_MESSAGE_LEN, 64 * 1024);
        assert_eq!(SUPPORTED_MAJOR, 1);
        assert_eq!(MIN_SUPPORTED_MINOR, 0);
        assert_eq!(MAX_SUPPORTED_MINOR, 1);

        for (section, request, response, event, request_payload, response_payload) in [
            (
                "[message.hello]",
                "request_direction = \"none\"",
                "response_direction = \"none\"",
                "event_direction = \"bilateral\"",
                "payload_event = \"exact:56\"",
                "",
            ),
            (
                "[message.negotiate_version]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:32\"",
                "payload_response = \"exact:32\"",
            ),
            (
                "[message.heartbeat]",
                "request_direction = \"none\"",
                "response_direction = \"none\"",
                "event_direction = \"guest-to-supervisor\"",
                "payload_event = \"exact:32\"",
                "",
            ),
            (
                "[message.report_health]",
                "request_direction = \"none\"",
                "response_direction = \"none\"",
                "event_direction = \"guest-to-supervisor\"",
                "payload_event = \"exact:32\"",
                "",
            ),
            (
                "[message.report_crash]",
                "request_direction = \"none\"",
                "response_direction = \"none\"",
                "event_direction = \"guest-to-supervisor\"",
                "payload_event = \"range:48..65535\"",
                "",
            ),
            (
                "[message.register_service]",
                "request_direction = \"guest-to-supervisor\"",
                "response_direction = \"supervisor-to-guest\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:48\"",
                "payload_response = \"exact:40\"",
            ),
            (
                "[message.unregister_service]",
                "request_direction = \"guest-to-supervisor\"",
                "response_direction = \"supervisor-to-guest\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:24\"",
                "payload_response = \"exact:24\"",
            ),
            (
                "[message.grant_resource]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:80\"",
                "payload_response = \"exact:40\"",
            ),
            (
                "[message.revoke_resource]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:32\"",
                "payload_response = \"exact:40\"",
            ),
            (
                "[message.start_component]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:40\"",
                "payload_response = \"exact:16\"",
            ),
            (
                "[message.stop_component]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:24\"",
                "payload_response = \"exact:24\"",
            ),
            (
                "[message.cancel_request]",
                "request_direction = \"target-inherited\"",
                "response_direction = \"target-inherited\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:24\"",
                "payload_response = \"exact:16\"",
            ),
            (
                "[message.reset_epoch]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:32\"",
                "payload_response = \"exact:32\"",
            ),
            (
                "[message.shutdown_guest]",
                "request_direction = \"supervisor-to-guest\"",
                "response_direction = \"guest-to-supervisor\"",
                "event_direction = \"none\"",
                "payload_request = \"exact:16\"",
                "payload_response = \"exact:16\"",
            ),
        ] {
            let start = registry.find(section).expect("message is registered");
            let section_tail = &registry[start..];
            assert!(section_tail.contains(request), "{section} request drift");
            assert!(section_tail.contains(response), "{section} response drift");
            assert!(section_tail.contains(event), "{section} event drift");
            assert!(
                section_tail.contains(request_payload),
                "{section} payload drift"
            );
            assert!(response_payload.is_empty() || section_tail.contains(response_payload));
        }
    }

    const EPOCH: u64 = 7;

    #[test]
    fn header_and_frame_roundtrip() {
        let header = Header::new(
            MessageType::Heartbeat,
            Flags::from_bits(Flags::EVENT).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            3,
        )
        .unwrap();
        let mut bytes = [0u8; 128];
        let len = encode_frame(header, &[], b"abc", &mut bytes).unwrap();
        let frame = Frame::decode(&bytes[..len]).unwrap();
        assert_eq!(frame.header.message_type, MessageType::Heartbeat.raw());
        assert_eq!(frame.payload, b"abc");
    }

    #[test]
    fn encode_frame_checks_extension_and_output_boundaries() {
        let header = Header::new(
            MessageType::Heartbeat,
            Flags::from_bits(Flags::EVENT).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            0,
        )
        .unwrap();
        assert_eq!(
            encode_frame(header, &[0; 1], &[], &mut [0; 128]),
            Err(DecodeError::InvalidHeaderLength)
        );

        assert_eq!(
            encode_frame(header, &[], &[], &mut [0u8; BASE_HEADER_LEN as usize - 1]),
            Err(DecodeError::OutputTooSmall)
        );
        assert_eq!(
            encode_frame(header, &[], &[], &mut [0u8; BASE_HEADER_LEN as usize]),
            Ok(BASE_HEADER_LEN as usize)
        );
    }

    #[test]
    fn golden_header_is_little_endian() {
        let header = Header::new(
            MessageType::ShutdownGuest,
            Flags::empty(),
            0x0102_0304_0506_0708,
            9,
            0,
            StatusCode::OK,
            0,
        )
        .unwrap();
        let bytes = header.encode().unwrap();
        assert_eq!(&bytes[0..4], b"VGCP");
        assert_eq!(&bytes[4..12], &[1, 0, 1, 0, 64, 0, 0, 0]);
        assert_eq!(&bytes[20..28], &[8, 7, 6, 5, 4, 3, 2, 1]);
    }

    #[test]
    fn malformed_lengths_are_rejected_without_panicking() {
        let header = Header::new(
            MessageType::Heartbeat,
            Flags::from_bits(Flags::EVENT).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            0,
        )
        .unwrap();
        let mut bytes = header.encode().unwrap();
        bytes[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Frame::decode(&bytes), Err(DecodeError::InvalidTotalLength));
    }

    #[test]
    fn unknown_type_requires_extension_flag() {
        let flags = Flags::from_bits(Flags::EXTENSION).unwrap();
        let header =
            Header::new_with_extension(0x8000, flags, 1, EPOCH, 0, StatusCode::OK, 8, 0).unwrap();
        let mut bytes = [0u8; 80];
        let len = encode_frame(header, &[0; 8], &[], &mut bytes).unwrap();
        assert_eq!(
            Frame::decode(&bytes[..len]).unwrap().header.message_type,
            0x8000
        );
    }

    #[test]
    fn reserved_bytes_are_rejected() {
        let header = Header::new(
            MessageType::Heartbeat,
            Flags::from_bits(Flags::EVENT).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            0,
        )
        .unwrap();
        let mut bytes = header.encode().unwrap();
        bytes[18] = 1;
        assert_eq!(Frame::decode(&bytes), Err(DecodeError::ReservedNotZero));
    }

    fn hello(role: Role) -> HelloPayload {
        HelloPayload {
            role,
            versions: VersionRange::new(
                Version { major: 1, minor: 0 },
                Version { major: 1, minor: 2 },
            ),
            minimum_acceptable: Version { major: 1, minor: 0 },
            epoch: EPOCH,
            instance_id: 0x1122_3344_5566_7788,
            features: 1,
            max_message_len: MAX_MESSAGE_LEN,
            max_pending_requests: 64,
            session_nonce: 0x0102_0304_0506_0708,
        }
    }

    #[test]
    fn hello_roundtrip_and_golden_fields_are_stable() {
        let encoded = hello(Role::GuestAgent).encode().unwrap();
        assert_eq!(encoded.len(), HELLO_PAYLOAD_LEN);
        let expected = [
            2, 0, 1, 0, 0, 0, 1, 0, 2, 0, 1, 0, 0, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0x88, 0x77,
            0x66, 0x55, 0x44, 0x33, 0x22, 0x11, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 64, 0, 0, 0, 8,
            7, 6, 5, 4, 3, 2, 1,
        ];
        assert_eq!(encoded, expected);
        assert_eq!(
            &encoded[0..16],
            &[2, 0, 1, 0, 0, 0, 1, 0, 2, 0, 1, 0, 0, 0, 0, 0]
        );
        assert_eq!(&encoded[16..24], &[7, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(
            &encoded[24..32],
            &[0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11]
        );
        assert_eq!(&encoded[48..56], &[8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(HelloPayload::decode(&encoded), Ok(hello(Role::GuestAgent)));
    }

    #[test]
    fn payload_truncation_and_reserved_fields_are_rejected() {
        let encoded = hello(Role::GuestAgent).encode().unwrap();
        for length in 0..HELLO_PAYLOAD_LEN {
            assert_eq!(
                HelloPayload::decode(&encoded[..length]),
                Err(PayloadError::InvalidLength)
            );
        }
        let mut reserved = encoded;
        reserved[1] = 1;
        assert_eq!(
            HelloPayload::decode(&reserved),
            Err(PayloadError::ReservedNotZero)
        );

        let selection = VersionSelectionPayload {
            version: Version { major: 1, minor: 0 },
            features: 0,
            peer_instance_id: 9,
            session_nonce: 10,
        }
        .encode()
        .unwrap();
        for length in 0..NEGOTIATE_VERSION_PAYLOAD_LEN {
            assert_eq!(
                VersionSelectionPayload::decode(&selection[..length]),
                Err(PayloadError::InvalidLength)
            );
        }
        let reset = ResetEpochPayload {
            new_epoch: 8,
            peer_instance_id: 9,
            session_nonce: 10,
        }
        .encode()
        .unwrap();
        for length in 0..RESET_EPOCH_PAYLOAD_LEN {
            assert_eq!(
                ResetEpochPayload::decode(&reset[..length]),
                Err(PayloadError::InvalidLength)
            );
        }
        reserved = encoded;
        reserved[14] = 1;
        assert_eq!(
            HelloPayload::decode(&reserved),
            Err(PayloadError::ReservedNotZero)
        );
    }

    #[test]
    fn invalid_hello_values_fail_closed() {
        let mut value = hello(Role::GuestAgent);
        value.epoch = 0;
        assert_eq!(value.validate(), Err(PayloadError::InvalidEpoch));
        value = hello(Role::GuestAgent);
        value.versions = VersionRange::new(
            Version { major: 1, minor: 2 },
            Version { major: 1, minor: 1 },
        );
        assert_eq!(value.validate(), Err(PayloadError::InvalidVersionRange));
        value = hello(Role::GuestAgent);
        value.role = Role::GuestAgent;
        let mut bytes = value.encode().unwrap();
        bytes[0] = 0xff;
        assert_eq!(HelloPayload::decode(&bytes), Err(PayloadError::InvalidRole));
        value = hello(Role::GuestAgent);
        value.epoch = u64::MAX;
        assert_eq!(value.validate(), Err(PayloadError::InvalidEpoch));
        value = hello(Role::GuestAgent);
        value.versions = VersionRange::new(
            Version { major: 1, minor: 0 },
            Version { major: 1, minor: 0 },
        );
        assert_eq!(value.validate(), Err(PayloadError::UnsupportedFeatures));
        assert_eq!(
            validate_feature_set(Version { major: 1, minor: 0 }, 0),
            Ok(())
        );
        assert_eq!(
            validate_feature_set(
                Version { major: 1, minor: 0 },
                FEATURE_BIDIRECTIONAL_REQUESTS
            ),
            Err(PayloadError::UnsupportedFeatures)
        );
        assert_eq!(
            validate_feature_set(
                Version {
                    major: 1,
                    minor: 99
                },
                0
            ),
            Err(PayloadError::InvalidVersion)
        );
    }

    #[test]
    fn negotiation_and_reset_payloads_roundtrip() {
        let selection = VersionSelectionPayload {
            version: Version { major: 1, minor: 0 },
            features: 0,
            peer_instance_id: 9,
            session_nonce: 10,
        };
        let selection_bytes = selection.encode().unwrap();
        assert_eq!(
            selection_bytes,
            [
                1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0,
            ]
        );
        assert_eq!(
            VersionSelectionPayload::decode(&selection_bytes),
            Ok(selection)
        );
        assert_eq!(
            VersionSelectionPayload {
                version: Version { major: 1, minor: 0 },
                features: FEATURE_RESOURCE_GRANTS,
                peer_instance_id: 9,
                session_nonce: 10,
            }
            .validate(),
            Err(PayloadError::UnsupportedFeatures)
        );
        let reset = ResetEpochPayload {
            new_epoch: 8,
            peer_instance_id: 9,
            session_nonce: 10,
        };
        let reset_bytes = reset.encode().unwrap();
        assert_eq!(
            reset_bytes,
            [
                8, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0, 0,
            ]
        );
        assert_eq!(ResetEpochPayload::decode(&reset_bytes), Ok(reset));
        let mut bytes = reset_bytes;
        bytes[24] = 1;
        assert_eq!(
            ResetEpochPayload::decode(&bytes),
            Err(PayloadError::ReservedNotZero)
        );
    }

    #[test]
    fn message_kind_flags_are_checked() {
        let header = Header::new(
            MessageType::Hello,
            Flags::empty(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(HELLO_PAYLOAD_LEN).unwrap(),
        )
        .unwrap();
        assert_eq!(header.encode(), Err(DecodeError::InvalidMessageFlags));
        let flags = Flags::from_bits(Flags::EVENT).unwrap();
        let header = Header::new(
            MessageType::Hello,
            flags,
            0,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(HELLO_PAYLOAD_LEN).unwrap(),
        )
        .unwrap();
        assert!(header.encode().is_ok());
        assert_eq!(Flags::from_bits(1 << 15), Err(DecodeError::UnknownFlags));
        let telemetry_with_extension = Header::new(
            MessageType::Heartbeat,
            Flags::from_bits(Flags::EVENT | Flags::EXTENSION).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(HEARTBEAT_PAYLOAD_LEN).unwrap(),
        )
        .unwrap();
        assert_eq!(
            telemetry_with_extension.encode(),
            Err(DecodeError::InvalidMessageFlags)
        );
        let cancel_with_event = Header::new(
            MessageType::CancelRequest,
            Flags::from_bits(Flags::EVENT).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(CANCEL_REQUEST_PAYLOAD_LEN).unwrap(),
        )
        .unwrap();
        assert_eq!(
            cancel_with_event.encode(),
            Err(DecodeError::InvalidMessageFlags)
        );
        let shutdown_response = Header::new(
            MessageType::ShutdownGuest,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            1,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(SHUTDOWN_RESPONSE_PAYLOAD_LEN).unwrap(),
        )
        .unwrap();
        assert!(shutdown_response.encode().is_ok());
    }

    #[test]
    fn telemetry_payloads_are_bounded_and_golden() {
        let heartbeat = HeartbeatPayload {
            sequence: 1,
            guest_logical_tick: 2,
            last_health_sequence: 3,
        };
        let heartbeat_bytes = heartbeat.encode().unwrap();
        assert_eq!(
            heartbeat_bytes,
            [
                1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                0, 0, 0, 0,
            ]
        );
        assert_eq!(HeartbeatPayload::decode(&heartbeat_bytes), Ok(heartbeat));
        for length in 0..HEARTBEAT_PAYLOAD_LEN {
            assert_eq!(
                HeartbeatPayload::decode(&heartbeat_bytes[..length]),
                Err(PayloadError::InvalidLength)
            );
        }
        let mut malformed = heartbeat_bytes;
        malformed[24] = 1;
        assert_eq!(
            HeartbeatPayload::decode(&malformed),
            Err(PayloadError::ReservedNotZero)
        );
        assert_eq!(
            HeartbeatPayload {
                sequence: 0,
                ..heartbeat
            }
            .validate(),
            Err(PayloadError::InvalidSequence)
        );

        let health = HealthPayload {
            sequence: 4,
            guest_logical_tick: 5,
            state: HealthState::Degraded,
            reason_code: 0x1122_3344,
        };
        let health_bytes = health.encode().unwrap();
        assert_eq!(&health_bytes[16..24], &[2, 0, 0, 0, 0x44, 0x33, 0x22, 0x11]);
        assert_eq!(HealthPayload::decode(&health_bytes), Ok(health));
        let mut invalid_health = health_bytes;
        invalid_health[16] = 0xff;
        assert_eq!(
            HealthPayload::decode(&invalid_health),
            Err(PayloadError::InvalidHealthState)
        );
    }

    #[test]
    fn crash_report_is_borrowed_bounded_and_digest_checked() {
        let detail = b"guest fault";
        let report = CrashReport {
            sequence: 1,
            guest_logical_tick: 9,
            scope: CrashScope::Agent,
            kind: CrashKind::AgentFailure,
            reason_code: 7,
            detail_digest: diagnostic_digest(detail),
            detail,
        };
        let mut bytes = [0u8; CRASH_PREFIX_LEN + 11];
        let length = report.encode(&mut bytes).unwrap();
        assert_eq!(length, CRASH_PREFIX_LEN + detail.len());
        assert_eq!(&bytes[16..24], &[2, 2, 0, 0, 7, 0, 0, 0]);
        assert_eq!(
            CrashReport::decode(&bytes[..length]).unwrap().detail,
            detail
        );
        let mut bad_digest = bytes;
        bad_digest[28] ^= 1;
        assert_eq!(
            CrashReport::decode(&bad_digest[..length]),
            Err(PayloadError::DigestMismatch)
        );
        let mut bad_length = bytes;
        bad_length[24] = 0xff;
        assert_eq!(
            CrashReport::decode(&bad_length[..length]),
            Err(PayloadError::DetailLengthMismatch)
        );
        assert_eq!(
            CrashReport::decode(&bytes[..CRASH_PREFIX_LEN - 1]),
            Err(PayloadError::InvalidLength)
        );
    }

    #[test]
    fn crash_scope_and_kind_must_describe_the_same_boundary() {
        let detail = b"agent failure";
        let report = CrashReport {
            sequence: 1,
            guest_logical_tick: 1,
            scope: CrashScope::Guest,
            kind: CrashKind::AgentFailure,
            reason_code: 1,
            detail_digest: diagnostic_digest(detail),
            detail,
        };
        assert_eq!(
            report.validate(),
            Err(PayloadError::IncompatibleCrashScopeKind)
        );
    }

    #[test]
    fn gcp4_payloads_have_stable_golden_vectors_and_exact_validation() {
        let shutdown = ShutdownGuestPayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0x1122_3344,
        };
        assert_eq!(
            shutdown.encode().unwrap(),
            [1, 0, 0, 0, 0x44, 0x33, 0x22, 0x11, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            ShutdownGuestPayload::decode(&shutdown.encode().unwrap()),
            Ok(shutdown)
        );
        let fingerprint =
            request_fingerprint(MessageType::ShutdownGuest, &shutdown.encode().unwrap());
        let cancel = CancelRequestPayload {
            target_request_id: 9,
            target_message_type: MessageType::ShutdownGuest,
            reason_code: 7,
            target_fingerprint: fingerprint,
        };
        assert_eq!(
            CancelRequestPayload::decode(&cancel.encode().unwrap()),
            Ok(cancel)
        );
        let cancel_response = CancelResponsePayload {
            target_request_id: 9,
            result: CancelResult::Accepted,
        };
        assert_eq!(
            CancelResponsePayload::decode(&cancel_response.encode().unwrap()),
            Ok(cancel_response)
        );
        let response = ShutdownGuestResponsePayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0x1122_3344,
        };
        assert_eq!(
            ShutdownGuestResponsePayload::decode(&response.encode().unwrap()),
            Ok(response)
        );
    }

    #[test]
    fn gcp4_payloads_reject_targets_reserved_values_and_truncation() {
        let mut cancel = [0u8; CANCEL_REQUEST_PAYLOAD_LEN];
        cancel[8..10].copy_from_slice(&MessageType::ShutdownGuest.raw().to_le_bytes());
        assert_eq!(
            CancelRequestPayload::decode(&cancel),
            Err(PayloadError::InvalidTargetRequestId)
        );
        let shutdown = ShutdownGuestPayload {
            mode: ShutdownMode::Graceful,
            reason_code: 1,
        }
        .encode()
        .unwrap();
        let mut reserved = shutdown;
        reserved[2] = 1;
        assert_eq!(
            ShutdownGuestPayload::decode(&reserved),
            Err(PayloadError::ReservedNotZero)
        );
        assert_eq!(
            ShutdownGuestPayload::decode(&shutdown[..15]),
            Err(PayloadError::InvalidLength)
        );
        let invalid_target = CancelRequestPayload {
            target_request_id: 1,
            target_message_type: MessageType::Heartbeat,
            reason_code: 0,
            target_fingerprint: 1,
        }
        .encode();
        assert_eq!(invalid_target, Err(PayloadError::InvalidTargetKind));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn cancel_request_and_response_roundtrip_as_complete_frames() {
        let shutdown = ShutdownGuestPayload {
            mode: ShutdownMode::Graceful,
            reason_code: 0x1122_3344,
        };
        let target_fingerprint =
            request_fingerprint(MessageType::ShutdownGuest, &shutdown.encode().unwrap());
        let cancel_payload = CancelRequestPayload {
            target_request_id: 9,
            target_message_type: MessageType::ShutdownGuest,
            reason_code: 7,
            target_fingerprint,
        }
        .encode()
        .unwrap();
        let request_header = Header::new(
            MessageType::CancelRequest,
            Flags::from_bits(Flags::CANCEL).unwrap(),
            10,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(cancel_payload.len()).unwrap(),
        )
        .unwrap();
        let mut request_bytes = [0u8; 128];
        let request_len =
            encode_frame(request_header, &[], &cancel_payload, &mut request_bytes).unwrap();
        let request_frame = Frame::decode(&request_bytes[..request_len]).unwrap();
        assert_eq!(request_frame.header.request_id, 10);
        assert_eq!(request_frame.header.payload_len, 24);
        assert_eq!(request_frame.payload, &cancel_payload);

        let response_payload = CancelResponsePayload {
            target_request_id: 9,
            result: CancelResult::Accepted,
        }
        .encode()
        .unwrap();
        let response_header = Header::new(
            MessageType::CancelRequest,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            10,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(response_payload.len()).unwrap(),
        )
        .unwrap();
        let encoded_response_header = response_header.encode().unwrap();
        let mut expected_response_header = [0u8; BASE_HEADER_LEN as usize];
        expected_response_header[0..4].copy_from_slice(b"VGCP");
        expected_response_header[4..6].copy_from_slice(&1u16.to_le_bytes());
        expected_response_header[6..8].copy_from_slice(&1u16.to_le_bytes());
        expected_response_header[8..10].copy_from_slice(&64u16.to_le_bytes());
        expected_response_header[10..12].copy_from_slice(&5u16.to_le_bytes());
        expected_response_header[12..16].copy_from_slice(&80u32.to_le_bytes());
        expected_response_header[16..18].copy_from_slice(&12u16.to_le_bytes());
        expected_response_header[20..28].copy_from_slice(&10u64.to_le_bytes());
        expected_response_header[28..36].copy_from_slice(&EPOCH.to_le_bytes());
        expected_response_header[48..52].copy_from_slice(&64u32.to_le_bytes());
        expected_response_header[52..56].copy_from_slice(&16u32.to_le_bytes());
        assert_eq!(encoded_response_header, expected_response_header);
        let mut response_bytes = [0u8; 128];
        let response_len =
            encode_frame(response_header, &[], &response_payload, &mut response_bytes).unwrap();
        let response_frame = Frame::decode(&response_bytes[..response_len]).unwrap();
        assert_eq!(response_frame.header.request_id, 10);
        assert_eq!(response_frame.header.status, StatusCode::OK);
        assert_eq!(response_frame.header.payload_len, 16);
        assert_eq!(
            CancelResponsePayload::decode(response_frame.payload).unwrap(),
            CancelResponsePayload {
                target_request_id: 9,
                result: CancelResult::Accepted,
            }
        );

        for bits in [
            0,
            Flags::EVENT,
            Flags::CANCEL | Flags::RESPONSE,
            Flags::CANCEL | Flags::ACK,
            Flags::RESPONSE,
            Flags::ACK,
            Flags::CANCEL | Flags::EXTENSION,
        ] {
            let flags = Flags::from_bits(bits).unwrap();
            let result = Header::new(
                MessageType::CancelRequest,
                flags,
                10,
                EPOCH,
                0,
                StatusCode::OK,
                u32::try_from(cancel_payload.len()).unwrap(),
            )
            .and_then(|header| encode_frame(header, &[], &cancel_payload, &mut request_bytes));
            assert!(matches!(
                result,
                Err(DecodeError::InvalidMessageFlags | DecodeError::InvalidRequestId)
            ));
        }
        let zero_id = Header::new(
            MessageType::CancelRequest,
            Flags::from_bits(Flags::CANCEL).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(cancel_payload.len()).unwrap(),
        );
        assert_eq!(zero_id, Err(DecodeError::InvalidRequestId));
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn gcp5_payloads_roundtrip_and_service_frames_are_golden() {
        let registration_key = ServiceRegistrationKey::new(11).unwrap();
        let interface_id =
            InterfaceId::new([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]).unwrap();
        let register = RegisterServicePayload {
            registration_key,
            interface_id,
            interface_major: 1,
            interface_minor: 2,
            service_flags: 3,
            advertised_features: 4,
            bounded_capacity: 8,
        };
        assert_eq!(
            RegisterServicePayload::decode(&register.encode().unwrap()),
            Ok(register)
        );
        let service_id = ServiceId::new(21).unwrap();
        let register_response = RegisterServiceResponsePayload {
            registration_key,
            service_id: service_id.into(),
            accepted_interface_major: 1,
            accepted_interface_minor: 2,
            accepted_features: 4,
            registration_state: RegistrationState::Registered,
        };
        assert_eq!(
            RegisterServiceResponsePayload::decode(&register_response.encode().unwrap()),
            Ok(register_response)
        );
        let unregister = UnregisterServicePayload {
            service_id,
            registration_key,
            reason_code: 9,
        };
        assert_eq!(
            UnregisterServicePayload::decode(&unregister.encode().unwrap()),
            Ok(unregister)
        );
        let component_id = ComponentInstanceId::new(31).unwrap();
        let component_type_id = ComponentTypeId::new([7; 16]).unwrap();
        let launch_profile_id = LaunchProfileId::new(41).unwrap();
        let start = StartComponentPayload {
            component_instance_id: component_id,
            component_type_id,
            launch_profile_id,
            start_flags: 1,
        };
        assert_eq!(
            StartComponentPayload::decode(&start.encode().unwrap()),
            Ok(start)
        );
        let stop = StopComponentPayload {
            component_instance_id: component_id,
            mode: ShutdownMode::Graceful,
            reason_code: 2,
        };
        assert_eq!(
            StopComponentPayload::decode(&stop.encode().unwrap()),
            Ok(stop)
        );
        assert_eq!(ServiceId::new(0), Err(PayloadError::InvalidServiceId));
        assert_eq!(
            ComponentTypeId::new([0; 16]),
            Err(PayloadError::InvalidComponentTypeId)
        );

        let register_bytes = register.encode().unwrap();
        let request_header = Header::new(
            MessageType::RegisterService,
            Flags::empty(),
            1,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(register_bytes.len()).unwrap(),
        )
        .unwrap();
        let mut frame_bytes = [0u8; 192];
        let frame_len =
            encode_frame(request_header, &[], &register_bytes, &mut frame_bytes).unwrap();
        let frame = Frame::decode(&frame_bytes[..frame_len]).unwrap();
        assert_eq!(
            frame.header.message_type,
            MessageType::RegisterService.raw()
        );
        assert_eq!(RegisterServicePayload::decode(frame.payload), Ok(register));

        let response_bytes = register_response.encode().unwrap();
        let response_header = Header::new(
            MessageType::RegisterService,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            1,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(response_bytes.len()).unwrap(),
        )
        .unwrap();
        let response_len =
            encode_frame(response_header, &[], &response_bytes, &mut frame_bytes).unwrap();
        let response_frame = Frame::decode(&frame_bytes[..response_len]).unwrap();
        assert_eq!(response_frame.header.payload_len, 40);
        assert_eq!(
            RegisterServiceResponsePayload::decode(response_frame.payload),
            Ok(register_response)
        );

        let unregister_bytes = unregister.encode().unwrap();
        let unregister_header = Header::new(
            MessageType::UnregisterService,
            Flags::empty(),
            2,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(unregister_bytes.len()).unwrap(),
        )
        .unwrap();
        let unregister_len =
            encode_frame(unregister_header, &[], &unregister_bytes, &mut frame_bytes).unwrap();
        let unregister_frame = Frame::decode(&frame_bytes[..unregister_len]).unwrap();
        assert_eq!(unregister_frame.header.payload_len, 24);
        assert_eq!(
            UnregisterServicePayload::decode(unregister_frame.payload),
            Ok(unregister)
        );
        let unregister_response = UnregisterServiceResponsePayload {
            service_id,
            registration_key,
            registration_state: RegistrationState::Unregistered,
        };
        let unregister_response_bytes = unregister_response.encode().unwrap();
        let unregister_response_header = Header::new(
            MessageType::UnregisterService,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            2,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(unregister_response_bytes.len()).unwrap(),
        )
        .unwrap();
        let unregister_response_len = encode_frame(
            unregister_response_header,
            &[],
            &unregister_response_bytes,
            &mut frame_bytes,
        )
        .unwrap();
        let unregister_response_frame =
            Frame::decode(&frame_bytes[..unregister_response_len]).unwrap();
        assert_eq!(
            UnregisterServiceResponsePayload::decode(unregister_response_frame.payload),
            Ok(unregister_response)
        );

        let start_bytes = start.encode().unwrap();
        let start_header = Header::new(
            MessageType::StartComponent,
            Flags::empty(),
            3,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(start_bytes.len()).unwrap(),
        )
        .unwrap();
        let start_len = encode_frame(start_header, &[], &start_bytes, &mut frame_bytes).unwrap();
        assert_eq!(
            StartComponentPayload::decode(
                Frame::decode(&frame_bytes[..start_len]).unwrap().payload
            ),
            Ok(start)
        );
        let start_response = StartComponentResponsePayload {
            component_instance_id: component_id,
            state: ComponentState::Running,
            reason_code: 0,
        };
        let start_response_bytes = start_response.encode().unwrap();
        let start_response_header = Header::new(
            MessageType::StartComponent,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            3,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(start_response_bytes.len()).unwrap(),
        )
        .unwrap();
        let start_response_len = encode_frame(
            start_response_header,
            &[],
            &start_response_bytes,
            &mut frame_bytes,
        )
        .unwrap();
        assert_eq!(
            StartComponentResponsePayload::decode(
                Frame::decode(&frame_bytes[..start_response_len])
                    .unwrap()
                    .payload
            ),
            Ok(start_response)
        );

        let stop_bytes = stop.encode().unwrap();
        let stop_header = Header::new(
            MessageType::StopComponent,
            Flags::empty(),
            4,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(stop_bytes.len()).unwrap(),
        )
        .unwrap();
        let stop_len = encode_frame(stop_header, &[], &stop_bytes, &mut frame_bytes).unwrap();
        assert_eq!(
            StopComponentPayload::decode(Frame::decode(&frame_bytes[..stop_len]).unwrap().payload),
            Ok(stop)
        );
        let stop_response = StopComponentResponsePayload {
            component_instance_id: component_id,
            state: ComponentState::Stopped,
            reason_code: 0,
        };
        let stop_response_bytes = stop_response.encode().unwrap();
        let stop_response_header = Header::new(
            MessageType::StopComponent,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            4,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(stop_response_bytes.len()).unwrap(),
        )
        .unwrap();
        let stop_response_len = encode_frame(
            stop_response_header,
            &[],
            &stop_response_bytes,
            &mut frame_bytes,
        )
        .unwrap();
        assert_eq!(
            StopComponentResponsePayload::decode(
                Frame::decode(&frame_bytes[..stop_response_len])
                    .unwrap()
                    .payload
            ),
            Ok(stop_response)
        );

        let mut invalid_stop = stop_bytes;
        invalid_stop[8] = 0xff;
        assert_eq!(
            StopComponentPayload::decode(&invalid_stop),
            Err(PayloadError::InvalidStopMode)
        );
        let mut invalid_register = register_bytes;
        invalid_register[44] = 1;
        assert_eq!(
            RegisterServicePayload::decode(&invalid_register),
            Err(PayloadError::ReservedNotZero)
        );

        let mut unknown_features = hello(Role::GuestAgent).encode().unwrap();
        unknown_features[32..40].copy_from_slice(&(1u64 << 63).to_le_bytes());
        assert_eq!(
            HelloPayload::decode(&unknown_features),
            Err(PayloadError::UnsupportedFeatures)
        );
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn gcp6_resource_payloads_are_fixed_width_bounded_and_roundtrip() {
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(7).unwrap(),
            resource_handle: ResourceHandle::new(8).unwrap(),
            resource_object_id: ResourceObjectId::new([1; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([2; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::Component,
            grantee_id: 9,
            requested_rights: ResourceRights::READ | ResourceRights::USE,
            grant_flags: 0,
            generation: 3,
        };
        let grant_bytes = grant.encode().unwrap();
        assert_eq!(grant_bytes.len(), GRANT_RESOURCE_REQUEST_PAYLOAD_LEN);
        assert_eq!(
            &grant_bytes[..16],
            &[7, 0, 0, 0, 0, 0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(GrantResourcePayload::decode(&grant_bytes), Ok(grant));
        let hello_bytes = hello(Role::GuestAgent).encode().unwrap();
        let mut frame_bytes = [0u8; 192];
        let hello_header = Header::new_for_version(
            Version { major: 1, minor: 0 },
            MessageType::Hello,
            Flags::from_bits(Flags::EVENT).unwrap(),
            0,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(hello_bytes.len()).unwrap(),
        )
        .unwrap();
        let hello_len = encode_frame(hello_header, &[], &hello_bytes, &mut frame_bytes).unwrap();
        assert_eq!(
            HelloPayload::decode(Frame::decode(&frame_bytes[..hello_len]).unwrap().payload),
            Ok(hello(Role::GuestAgent))
        );
        let cancel = CancelRequestPayload {
            target_request_id: 2,
            target_message_type: MessageType::RegisterService,
            reason_code: 4,
            target_fingerprint: 0x1234,
        };
        let cancel_bytes = cancel.encode().unwrap();
        let cancel_header = Header::new_for_version(
            Version { major: 1, minor: 0 },
            MessageType::CancelRequest,
            Flags::from_bits(Flags::CANCEL).unwrap(),
            2,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(cancel_bytes.len()).unwrap(),
        )
        .unwrap();
        let cancel_len = encode_frame(cancel_header, &[], &cancel_bytes, &mut frame_bytes).unwrap();
        assert_eq!(
            CancelRequestPayload::decode(
                Frame::decode(&frame_bytes[..cancel_len]).unwrap().payload
            ),
            Ok(cancel)
        );
        let register = RegisterServicePayload {
            registration_key: ServiceRegistrationKey::new(3).unwrap(),
            interface_id: InterfaceId::new([3; 16]).unwrap(),
            interface_major: 1,
            interface_minor: 0,
            service_flags: 0,
            advertised_features: 0,
            bounded_capacity: 1,
        };
        let register_bytes = register.encode().unwrap();
        let register_header = Header::new_for_version(
            Version { major: 1, minor: 1 },
            MessageType::RegisterService,
            Flags::empty(),
            3,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(register_bytes.len()).unwrap(),
        )
        .unwrap();
        let register_len =
            encode_frame(register_header, &[], &register_bytes, &mut frame_bytes).unwrap();
        assert_eq!(
            RegisterServicePayload::decode(
                Frame::decode(&frame_bytes[..register_len]).unwrap().payload
            ),
            Ok(register)
        );
        let mut reserved = grant_bytes;
        reserved[50] = 1;
        assert_eq!(
            GrantResourcePayload::decode(&reserved),
            Err(PayloadError::ReservedNotZero)
        );
        assert_eq!(
            ResourceObjectId::new([0; 16]),
            Err(PayloadError::InvalidResourceObjectId)
        );
        assert_eq!(
            GrantResourcePayload::decode(&grant_bytes[..79]),
            Err(PayloadError::InvalidLength)
        );

        let grant_response = GrantResourceResponsePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            accepted_rights: ResourceRights::READ,
            grant_state: GrantState::Installed,
            reason_code: 0,
            generation: grant.generation,
        };
        let grant_response_bytes = grant_response.encode().unwrap();
        assert_eq!(
            GrantResourceResponsePayload::decode(&grant_response_bytes),
            Ok(grant_response)
        );

        let revoke = RevokeResourcePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            generation: grant.generation,
            mode: RevokeMode::ImmediateAuthorityRemoval,
            reason_code: 11,
        };
        let revoke_bytes = revoke.encode().unwrap();
        assert_eq!(RevokeResourcePayload::decode(&revoke_bytes), Ok(revoke));
        let mut revoke_reserved = revoke_bytes;
        revoke_reserved[26] = 1;
        assert_eq!(
            RevokeResourcePayload::decode(&revoke_reserved),
            Err(PayloadError::ReservedNotZero)
        );
        let revoke_response = RevokeResourceResponsePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            result: RevokeResult::Revoked,
            reason_code: 0,
            generation: grant.generation,
        };
        let revoke_response_bytes = revoke_response.encode().unwrap();
        assert_eq!(
            RevokeResourceResponsePayload::decode(&revoke_response_bytes),
            Ok(revoke_response)
        );

        let grant_header = Header::new_for_version(
            Version::CURRENT,
            MessageType::GrantResource,
            Flags::empty(),
            17,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(grant_bytes.len()).unwrap(),
        )
        .unwrap();
        let frame_len = encode_frame(grant_header, &[], &grant_bytes, &mut frame_bytes).unwrap();
        let frame = Frame::decode(&frame_bytes[..frame_len]).unwrap();
        assert_eq!(frame.header.minor, 1);
        assert_eq!(GrantResourcePayload::decode(frame.payload), Ok(grant));

        let grant_response_header = Header::new_for_version(
            Version::CURRENT,
            MessageType::GrantResource,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            17,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(grant_response_bytes.len()).unwrap(),
        )
        .unwrap();
        let frame_len = encode_frame(
            grant_response_header,
            &[],
            &grant_response_bytes,
            &mut frame_bytes,
        )
        .unwrap();
        let frame = Frame::decode(&frame_bytes[..frame_len]).unwrap();
        assert_eq!(
            GrantResourceResponsePayload::decode(frame.payload),
            Ok(grant_response)
        );

        let revoke_header = Header::new_for_version(
            Version::CURRENT,
            MessageType::RevokeResource,
            Flags::empty(),
            18,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(revoke_bytes.len()).unwrap(),
        )
        .unwrap();
        let frame_len = encode_frame(revoke_header, &[], &revoke_bytes, &mut frame_bytes).unwrap();
        let frame = Frame::decode(&frame_bytes[..frame_len]).unwrap();
        assert_eq!(RevokeResourcePayload::decode(frame.payload), Ok(revoke));

        let revoke_response_header = Header::new_for_version(
            Version::CURRENT,
            MessageType::RevokeResource,
            Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            18,
            EPOCH,
            0,
            StatusCode::OK,
            u32::try_from(revoke_response_bytes.len()).unwrap(),
        )
        .unwrap();
        let frame_len = encode_frame(
            revoke_response_header,
            &[],
            &revoke_response_bytes,
            &mut frame_bytes,
        )
        .unwrap();
        let frame = Frame::decode(&frame_bytes[..frame_len]).unwrap();
        assert_eq!(
            RevokeResourceResponsePayload::decode(frame.payload),
            Ok(revoke_response)
        );

        assert_eq!(
            Header::new_for_version(
                Version { major: 1, minor: 0 },
                MessageType::GrantResource,
                Flags::empty(),
                19,
                EPOCH,
                0,
                StatusCode::OK,
                u32::try_from(grant_bytes.len()).unwrap(),
            ),
            Err(DecodeError::UnsupportedVersion)
        );
        assert_eq!(
            Header::new_for_version(
                Version {
                    major: 1,
                    minor: MAX_SUPPORTED_MINOR + 1,
                },
                MessageType::Heartbeat,
                Flags::empty(),
                20,
                EPOCH,
                0,
                StatusCode::OK,
                0,
            ),
            Err(DecodeError::UnsupportedVersion)
        );

        let guest_session_grant = GrantResourcePayload {
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            ..grant
        };
        assert!(guest_session_grant.encode().is_ok());
        let mut invalid_guest_session = guest_session_grant;
        invalid_guest_session.grantee_id = 9;
        assert_eq!(
            invalid_guest_session.encode(),
            Err(PayloadError::InvalidGranteeId)
        );
    }
}
