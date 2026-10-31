#![allow(dead_code)]
#![forbid(unsafe_code)]
#![allow(clippy::missing_errors_doc)]
#![allow(clippy::must_use_candidate)]

//! Deterministic protocol state machines. No transport or operating-system types appear here.

use crate::guest_control::wire::{
    request_fingerprint, response_fingerprint, validate_feature_set, CancelRequestPayload,
    CancelResponsePayload, CancelResult, ComponentInstanceId, ComponentState, CrashKind,
    CrashReport, CrashScope, Flags, GrantResourcePayload, GrantResourceResponsePayload, GrantState,
    HealthPayload, HealthState, HeartbeatPayload, HelloPayload, MessageType, OptionalServiceId,
    PayloadError, RegisterServicePayload, RegisterServiceResponsePayload, RegistrationState,
    ResetEpochPayload, ResourceClassId, ResourceGrantId, ResourceGranteeKind, ResourceHandle,
    ResourceObjectId, ResourceRights, RevokeResourcePayload, RevokeResourceResponsePayload,
    RevokeResult, Role, ServiceId, ServiceRegistrationKey, ShutdownGuestPayload,
    ShutdownGuestResponsePayload, StartComponentPayload, StartComponentResponsePayload, StatusCode,
    StopComponentPayload, StopComponentResponsePayload, UnregisterServicePayload,
    UnregisterServiceResponsePayload, Version, VersionRange, VersionSelectionPayload,
    FEATURE_BIDIRECTIONAL_REQUESTS, FEATURE_COMPONENT_LIFECYCLE, FEATURE_RESOURCE_GRANTS,
    FEATURE_RESOURCE_REVOCATION, FEATURE_SERVICE_REGISTRY, MAX_ACTIVE_EPOCH, MAX_GCP_PAYLOAD_LEN,
    MAX_REQUEST_ID, MAX_SUPPORTED_MINOR, MAX_TELEMETRY_SEQUENCE, MIN_SUPPORTED_MINOR,
    NEGOTIABLE_FEATURES, SUPPORTED_FEATURES, SUPPORTED_MAJOR,
};

/// Maximum number of retained outbound records in one epoch.
pub const MAX_OUTBOUND_RECORDS: usize = 64;
/// Maximum number of retained inbound records in one epoch.
pub const MAX_INBOUND_RECORDS: usize = 64;
/// Maximum number of pre-cancel tombstones in one epoch.
pub const MAX_PRE_CANCEL_TOMBSTONES: usize = 64;

/// Metadata common to request and response header admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestMeta {
    /// Message kind in the frame header.
    pub message_type: MessageType,
    /// Header flags.
    pub flags: Flags,
    /// Correlation ID.
    pub request_id: u64,
    /// Frame epoch.
    pub epoch: u64,
    /// Service ID, zero for GCP-4 reference operations.
    pub service_id: u64,
    /// Header status.
    pub status: StatusCode,
    /// Negotiated version.
    pub version: Version,
}

/// Complete internal identity of a request in one direction and epoch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestKey {
    /// Epoch that scopes the numeric ID.
    epoch: u64,
    /// Endpoint that originated the request.
    origin_role: Role,
    /// Monotonic ID within the origin namespace.
    request_id: u64,
}

impl RequestKey {
    fn new(epoch: u64, origin_role: Role, request_id: u64) -> Result<Self, RequestError> {
        if epoch == 0 {
            return Err(RequestError::InvalidEpoch);
        }
        if request_id == 0 || request_id == u64::MAX {
            return Err(RequestError::InvalidRequestId);
        }
        Ok(Self {
            epoch,
            origin_role,
            request_id,
        })
    }

    /// Returns the epoch namespace.
    pub const fn epoch(self) -> u64 {
        self.epoch
    }

    /// Returns the originating endpoint role.
    pub const fn origin_role(self) -> Role {
        self.origin_role
    }

    /// Returns the originating request ID.
    pub const fn request_id(self) -> u64 {
        self.request_id
    }
}

/// Opaque proof that a request passed session, direction and payload admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdmittedRequestToken {
    key: RequestKey,
    message_type: MessageType,
    binding: OperationalSessionBinding,
    payload_len: u8,
    payload: [u8; MAX_GCP_PAYLOAD_LEN],
}

impl AdmittedRequestToken {
    /// Returns the admitted request identity.
    pub const fn key(&self) -> RequestKey {
        self.key
    }

    /// Returns the admitted message kind.
    pub const fn message_type(&self) -> MessageType {
        self.message_type
    }

    /// Returns the exact canonical payload admitted by the ledger.
    pub fn payload_bytes(&self) -> &[u8] {
        &self.payload[..usize::from(self.payload_len)]
    }

    /// Returns the binding under which admission occurred.
    pub const fn binding(&self) -> OperationalSessionBinding {
        self.binding
    }
}

/// Result of request admission with an optional mutation token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestAdmission {
    /// Semantic admission classification.
    pub disposition: RequestDisposition,
    /// Retained response, when admission itself produced one.
    pub response: Option<InboundResponse>,
    token: Option<AdmittedRequestToken>,
}

impl RequestAdmission {
    /// Returns the token when the request is available for coordinated mutation.
    pub const fn token(&self) -> Option<AdmittedRequestToken> {
        self.token
    }
}

/// Errors from request IDs, request ledgers, cancellation, and response admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestError {
    /// Current lifecycle state does not permit the operation.
    InvalidState,
    /// Epoch is zero, stale, future, or not strictly newer where required.
    InvalidEpoch,
    /// Request ID is zero or reserved.
    InvalidRequestId,
    /// No request ID remains in this epoch.
    RequestIdExhausted,
    /// The bounded ledger has no free record.
    ResourceExhausted,
    /// The request ID is already retained.
    DuplicateRequest,
    /// Same ID was presented with a different fingerprint.
    RequestConflict,
    /// No record exists for the ID.
    UnknownRequest,
    /// The operation is not legal in the record's current state.
    InvalidTransition,
    /// The request kind is not supported by the GCP-4 reference operation.
    InvalidRequestKind,
    /// Header fields do not match the request/response contract.
    InvalidHeader,
    /// Header kind does not match the retained record.
    WrongMessageKind,
    /// Endpoint role is not allowed for the operation.
    WrongEndpoint,
    /// Same-epoch reconnect does not match the retained session identity.
    BindingMismatch,
    /// The operation's negotiated feature was not selected.
    FeatureNotNegotiated,
    /// A request arrived from the wrong direction for its message kind.
    WrongDirection,
    /// A registry operation is already beyond its local commit point.
    TooLateForRegistry,
    /// Payload validation failed.
    InvalidPayload(PayloadError),
    /// Status is unknown or contradicts a cancel result.
    InvalidStatus,
    /// Deadline is zero, already elapsed, or cannot be represented.
    InvalidDeadline,
    /// Logical time moved backwards.
    TickWentBackwards,
    /// A terminal record cannot be cancelled or changed.
    AlreadyTerminal,
    /// The target operation cannot be cancelled.
    NotCancellable,
    /// A response arrived after a local unknown outcome.
    OutcomeUnknown,
    /// A response has no retained request record.
    OrphanResponse,
    /// A terminal response repeated byte-identically.
    DuplicateResponse,
    /// A terminal response disagreed with its retained fingerprint.
    ConflictingResponse,
    /// An old-epoch response is stale.
    StaleResponse,
    /// A frame was accepted by the adapter but delivery is not known.
    TransportLost,
}

/// Allocator for monotonic non-zero request IDs within one epoch.
#[derive(Clone, Copy)]
pub struct RequestIdAllocator {
    epoch: u64,
    next_id: u64,
}

impl RequestIdAllocator {
    /// Creates an inactive allocator.
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            next_id: 1,
        }
    }

    /// Returns the allocator epoch.
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Starts the first epoch.
    pub fn start_initial_epoch(&mut self, epoch: u64) -> Result<(), RequestError> {
        if epoch == 0 || epoch > MAX_ACTIVE_EPOCH || self.epoch != 0 {
            return Err(if self.epoch != 0 {
                RequestError::InvalidState
            } else {
                RequestError::InvalidEpoch
            });
        }
        self.epoch = epoch;
        self.next_id = 1;
        Ok(())
    }

    /// Starts a strictly newer epoch and clears the allocator namespace.
    pub fn start_new_epoch(&mut self, epoch: u64) -> Result<(), RequestError> {
        if self.epoch == 0 || epoch <= self.epoch || epoch > MAX_ACTIVE_EPOCH {
            return Err(RequestError::InvalidEpoch);
        }
        self.epoch = epoch;
        self.next_id = 1;
        Ok(())
    }

    /// Allocates the next ID; `u64::MAX` and wraparound are never emitted.
    pub fn allocate(&mut self) -> Result<u64, RequestError> {
        if self.epoch == 0 {
            return Err(RequestError::InvalidState);
        }
        if self.next_id == 0 || self.next_id > MAX_REQUEST_ID {
            return Err(RequestError::RequestIdExhausted);
        }
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .ok_or(RequestError::RequestIdExhausted)?;
        Ok(id)
    }
}

impl Default for RequestIdAllocator {
    fn default() -> Self {
        Self::new()
    }
}

/// Explicit outbound request lifecycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutboundRequestState {
    /// Record exists before a send attempt.
    Prepared,
    /// Adapter send has been attempted but not accepted.
    SendAttempted,
    /// Adapter `send()` returned success; delivery is not implied.
    SendAccepted,
    /// Request is awaiting a terminal response.
    Pending,
    /// Cancellation request is in flight for this target, retaining the
    /// target state that existed before cancellation was prepared.
    CancelPending {
        /// State of the target before cancellation was prepared.
        previous: CancelPreviousState,
    },
    /// Cancel was acknowledged; the independent target response is pending.
    CancelAcknowledgedAwaitingTarget {
        /// State of the target before cancellation was prepared.
        previous: CancelPreviousState,
    },
    /// Terminal response was accepted.
    Completed(StatusCode),
    /// Target was terminally cancelled.
    Cancelled,
    /// Deadline elapsed before any send attempt.
    NotSent,
    /// Send was attempted but adapter acceptance was not known.
    TimedOutBeforeKnownDelivery,
    /// Send was accepted or execution may have happened, but no outcome is known.
    OutcomeUnknown,
    /// Transport disconnected while the request was non-terminal.
    TransportLost,
}

/// Non-terminal target state retained while a cancellation is in flight.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CancelPreviousState {
    /// The target was prepared but had not been sent.
    Prepared,
    /// The target send was attempted without known adapter acceptance.
    SendAttempted,
    /// The adapter accepted the target send.
    SendAccepted,
    /// The target was awaiting its response.
    Pending,
}

impl CancelPreviousState {
    const fn into_state(self) -> OutboundRequestState {
        match self {
            Self::Prepared => OutboundRequestState::Prepared,
            Self::SendAttempted => OutboundRequestState::SendAttempted,
            Self::SendAccepted => OutboundRequestState::SendAccepted,
            Self::Pending => OutboundRequestState::Pending,
        }
    }
}

/// Retained outbound request record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutboundRequest {
    /// Request ID.
    pub id: u64,
    /// Epoch of the request.
    pub epoch: u64,
    /// Role that owns the outbound request namespace.
    pub origin_role: Role,
    /// Request kind.
    pub kind: MessageType,
    request_payload_len: u8,
    request_payload: [u8; MAX_GCP_PAYLOAD_LEN],
    /// Canonical request fingerprint.
    pub fingerprint: u64,
    /// Logical deadline.
    pub deadline: u64,
    /// Lifecycle state.
    pub state: OutboundRequestState,
    /// Terminal response status, if any response was observed.
    pub response_status: Option<StatusCode>,
    /// Terminal response fingerprint, if any response was observed.
    pub response_fingerprint: Option<u64>,
    response_payload_len: u8,
    response_payload: [u8; MAX_GCP_PAYLOAD_LEN],
    /// Target ID when this is a cancellation request.
    pub cancel_target_id: Option<u64>,
}

impl OutboundRequest {
    /// Returns the complete epoch-scoped request identity.
    pub const fn key(&self) -> RequestKey {
        RequestKey {
            epoch: self.epoch,
            origin_role: self.origin_role,
            request_id: self.id,
        }
    }

    /// Returns the exact canonical request payload retained for equality checks.
    pub fn request_payload_bytes(&self) -> &[u8] {
        &self.request_payload[..usize::from(self.request_payload_len)]
    }

    /// Returns the exact canonical response payload retained for equality checks.
    pub fn response_payload_bytes(&self) -> &[u8] {
        &self.response_payload[..usize::from(self.response_payload_len)]
    }
}

/// Result classification for an admitted response.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseDisposition {
    /// First valid response for a non-terminal request.
    Accepted,
    /// Identical response repeated after terminal classification.
    DuplicateIdentical,
    /// First response observed after a local terminal unknown outcome.
    LateResponse,
}

/// Result classification for a request admission or cancellation preparation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestDisposition {
    /// New record admitted.
    Accepted,
    /// Identical request repeated.
    DuplicateIdentical,
    /// Target was cancelled by a retained pre-cancel tombstone.
    CancelledBeforeArrival,
}

fn is_shutdown_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::CANCELLED
            | StatusCode::INVALID_STATE
            | StatusCode::TERMINAL_FAILURE
    )
}

fn is_cancel_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::CANCELLED
            | StatusCode::TOO_LATE
            | StatusCode::UNKNOWN_HANDLE
            | StatusCode::NOT_CANCELLABLE
            | StatusCode::REQUEST_CONFLICT
    )
}

fn is_register_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::CANCELLED
            | StatusCode::INVALID_STATE
            | StatusCode::RESOURCE_EXHAUSTED
            | StatusCode::TERMINAL_FAILURE
            | StatusCode::REQUEST_CONFLICT
    )
}

fn is_unregister_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::CANCELLED
            | StatusCode::INVALID_STATE
            | StatusCode::UNKNOWN_HANDLE
            | StatusCode::TERMINAL_FAILURE
            | StatusCode::REQUEST_CONFLICT
    )
}

fn is_component_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::CANCELLED
            | StatusCode::INVALID_STATE
            | StatusCode::UNKNOWN_HANDLE
            | StatusCode::TERMINAL_FAILURE
            | StatusCode::REQUEST_CONFLICT
    )
}

fn is_grant_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::CANCELLED
            | StatusCode::INVALID_STATE
            | StatusCode::UNKNOWN_HANDLE
            | StatusCode::RESOURCE_EXHAUSTED
            | StatusCode::REQUEST_CONFLICT
            | StatusCode::TERMINAL_FAILURE
    )
}

fn is_revoke_response_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::OK
            | StatusCode::UNKNOWN_HANDLE
            | StatusCode::REQUEST_CONFLICT
            | StatusCode::TERMINAL_FAILURE
    )
}

fn precommit_rejection_status(kind: MessageType, error: RequestError) -> Option<StatusCode> {
    let status = match kind {
        MessageType::RegisterService => match error {
            RequestError::ResourceExhausted => StatusCode::RESOURCE_EXHAUSTED,
            RequestError::RequestConflict => StatusCode::REQUEST_CONFLICT,
            RequestError::InvalidState
            | RequestError::InvalidTransition
            | RequestError::BindingMismatch
            | RequestError::FeatureNotNegotiated => StatusCode::INVALID_STATE,
            _ => StatusCode::TERMINAL_FAILURE,
        },
        MessageType::UnregisterService => match error {
            RequestError::UnknownRequest => StatusCode::UNKNOWN_HANDLE,
            RequestError::RequestConflict => StatusCode::REQUEST_CONFLICT,
            RequestError::InvalidState
            | RequestError::InvalidTransition
            | RequestError::BindingMismatch
            | RequestError::FeatureNotNegotiated => StatusCode::INVALID_STATE,
            _ => StatusCode::TERMINAL_FAILURE,
        },
        MessageType::StartComponent | MessageType::StopComponent => match error {
            RequestError::UnknownRequest => StatusCode::UNKNOWN_HANDLE,
            RequestError::RequestConflict => StatusCode::REQUEST_CONFLICT,
            RequestError::InvalidState
            | RequestError::InvalidTransition
            | RequestError::BindingMismatch
            | RequestError::FeatureNotNegotiated => StatusCode::INVALID_STATE,
            _ => StatusCode::TERMINAL_FAILURE,
        },
        MessageType::GrantResource => match error {
            RequestError::ResourceExhausted => StatusCode::RESOURCE_EXHAUSTED,
            RequestError::UnknownRequest => StatusCode::UNKNOWN_HANDLE,
            RequestError::RequestConflict => StatusCode::REQUEST_CONFLICT,
            RequestError::InvalidState
            | RequestError::InvalidTransition
            | RequestError::InvalidStatus
            | RequestError::BindingMismatch
            | RequestError::FeatureNotNegotiated => StatusCode::INVALID_STATE,
            _ => StatusCode::TERMINAL_FAILURE,
        },
        MessageType::RevokeResource => match error {
            RequestError::UnknownRequest
            | RequestError::InvalidState
            | RequestError::InvalidTransition => StatusCode::UNKNOWN_HANDLE,
            RequestError::RequestConflict => StatusCode::REQUEST_CONFLICT,
            _ => StatusCode::TERMINAL_FAILURE,
        },
        _ => return None,
    };
    Some(status)
}

fn is_operational_endpoint(session: &Handshake, expected_epoch: u64) -> Result<(), RequestError> {
    if session.state() != HandshakeState::Operational {
        return Err(RequestError::InvalidState);
    }
    if session.epoch() != expected_epoch {
        return Err(RequestError::InvalidEpoch);
    }
    let local = session.local_hello();
    let peer = session.peer_hello().ok_or(RequestError::WrongEndpoint)?;
    if local.role == peer.role {
        return Err(RequestError::WrongEndpoint);
    }
    Ok(())
}

fn is_response_endpoint(session: &Handshake, expected_epoch: u64) -> Result<(), RequestError> {
    if !matches!(
        session.state(),
        HandshakeState::Operational | HandshakeState::ShuttingDown
    ) {
        return Err(RequestError::InvalidState);
    }
    if session.epoch() != expected_epoch {
        return Err(RequestError::InvalidEpoch);
    }
    let local = session.local_hello();
    let peer = session.peer_hello().ok_or(RequestError::WrongEndpoint)?;
    if local.role == peer.role {
        return Err(RequestError::WrongEndpoint);
    }
    Ok(())
}

fn feature_for_message(message_type: MessageType) -> Option<u64> {
    match message_type {
        MessageType::RegisterService | MessageType::UnregisterService => {
            Some(FEATURE_SERVICE_REGISTRY | FEATURE_BIDIRECTIONAL_REQUESTS)
        }
        MessageType::StartComponent | MessageType::StopComponent => {
            Some(FEATURE_COMPONENT_LIFECYCLE | FEATURE_BIDIRECTIONAL_REQUESTS)
        }
        MessageType::GrantResource => {
            Some(FEATURE_RESOURCE_GRANTS | FEATURE_BIDIRECTIONAL_REQUESTS)
        }
        MessageType::RevokeResource => Some(
            FEATURE_RESOURCE_GRANTS | FEATURE_RESOURCE_REVOCATION | FEATURE_BIDIRECTIONAL_REQUESTS,
        ),
        _ => None,
    }
}

fn request_allowed_for_role(message_type: MessageType, role: Role) -> bool {
    match message_type {
        MessageType::RegisterService | MessageType::UnregisterService => role == Role::GuestAgent,
        MessageType::StartComponent | MessageType::StopComponent | MessageType::ShutdownGuest => {
            role == Role::Supervisor
        }
        MessageType::GrantResource | MessageType::RevokeResource => role == Role::Supervisor,
        MessageType::CancelRequest => true,
        _ => false,
    }
}

fn inbound_request_allowed_for_role(message_type: MessageType, local_role: Role) -> bool {
    match message_type {
        MessageType::RegisterService | MessageType::UnregisterService => {
            local_role == Role::Supervisor
        }
        MessageType::StartComponent | MessageType::StopComponent | MessageType::ShutdownGuest => {
            local_role == Role::GuestAgent
        }
        MessageType::GrantResource | MessageType::RevokeResource => local_role == Role::GuestAgent,
        MessageType::CancelRequest => true,
        _ => false,
    }
}

#[allow(clippy::too_many_lines)]
fn response_payload_matches_request(
    message_type: MessageType,
    status: StatusCode,
    request_payload: &[u8],
    response_payload: &[u8],
) -> Result<(), RequestError> {
    match message_type {
        MessageType::CancelRequest => {
            let request = CancelRequestPayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = CancelResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.target_request_id != request.target_request_id {
                return Err(RequestError::RequestConflict);
            }
        }
        MessageType::ShutdownGuest => {
            let request = ShutdownGuestPayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = ShutdownGuestResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.mode != request.mode || response.reason_code != request.reason_code {
                return Err(RequestError::RequestConflict);
            }
        }
        MessageType::RegisterService => {
            let request = RegisterServicePayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = RegisterServiceResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.registration_key != request.registration_key
                || response.accepted_interface_major != request.interface_major
                || response.accepted_interface_minor != request.interface_minor
            {
                return Err(RequestError::RequestConflict);
            }
            if response.accepted_features & !request.advertised_features != 0 {
                return Err(RequestError::InvalidStatus);
            }
            let valid = match status {
                StatusCode::OK => {
                    response.registration_state == RegistrationState::Registered
                        && response.service_id.raw() != 0
                }
                StatusCode::CANCELLED => {
                    matches!(
                        response.registration_state,
                        RegistrationState::Cancelled | RegistrationState::RevalidationRequired
                    )
                }
                StatusCode::RESOURCE_EXHAUSTED
                | StatusCode::INVALID_STATE
                | StatusCode::REQUEST_CONFLICT
                | StatusCode::TERMINAL_FAILURE => {
                    response.registration_state == RegistrationState::Failed
                        || response.registration_state == RegistrationState::Cancelled
                }
                _ => false,
            };
            if !valid {
                return Err(RequestError::InvalidStatus);
            }
        }
        MessageType::UnregisterService => {
            let request = UnregisterServicePayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = UnregisterServiceResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.service_id != request.service_id
                || response.registration_key != request.registration_key
            {
                return Err(RequestError::RequestConflict);
            }
            let valid = match status {
                StatusCode::OK => response.registration_state == RegistrationState::Unregistered,
                StatusCode::CANCELLED => matches!(
                    response.registration_state,
                    RegistrationState::Registered | RegistrationState::RevalidationRequired
                ),
                StatusCode::UNKNOWN_HANDLE
                | StatusCode::INVALID_STATE
                | StatusCode::REQUEST_CONFLICT
                | StatusCode::TERMINAL_FAILURE => {
                    response.registration_state != RegistrationState::Unregistered
                }
                _ => false,
            };
            if !valid {
                return Err(RequestError::InvalidStatus);
            }
        }
        MessageType::StartComponent => {
            let request = StartComponentPayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = StartComponentResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.component_instance_id != request.component_instance_id {
                return Err(RequestError::RequestConflict);
            }
            let valid = match status {
                StatusCode::OK => response.state == ComponentState::Running,
                StatusCode::CANCELLED => matches!(
                    response.state,
                    ComponentState::NotStarted | ComponentState::ReconciliationRequired
                ),
                StatusCode::INVALID_STATE
                | StatusCode::REQUEST_CONFLICT
                | StatusCode::TERMINAL_FAILURE => response.state == ComponentState::StartFailed,
                _ => false,
            };
            if !valid {
                return Err(RequestError::InvalidStatus);
            }
        }
        MessageType::StopComponent => {
            let request = StopComponentPayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = StopComponentResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.component_instance_id != request.component_instance_id {
                return Err(RequestError::RequestConflict);
            }
            let valid = match status {
                StatusCode::OK => response.state == ComponentState::Stopped,
                StatusCode::CANCELLED => matches!(
                    response.state,
                    ComponentState::Running | ComponentState::ReconciliationRequired
                ),
                StatusCode::INVALID_STATE
                | StatusCode::UNKNOWN_HANDLE
                | StatusCode::REQUEST_CONFLICT
                | StatusCode::TERMINAL_FAILURE => response.state == ComponentState::StopFailed,
                _ => false,
            };
            if !valid {
                return Err(RequestError::InvalidStatus);
            }
        }
        MessageType::GrantResource => {
            let request = GrantResourcePayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = GrantResourceResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.grant_id != request.grant_id
                || response.resource_handle != request.resource_handle
                || response.generation != request.generation
            {
                return Err(RequestError::RequestConflict);
            }
            if response.accepted_rights & !request.requested_rights != 0 {
                return Err(RequestError::InvalidStatus);
            }
            let valid = match status {
                StatusCode::OK => {
                    matches!(
                        response.grant_state,
                        GrantState::Installed | GrantState::AlreadyInstalled
                    ) && response.accepted_rights != 0
                }
                StatusCode::CANCELLED => {
                    response.grant_state == GrantState::Cancelled && response.accepted_rights == 0
                }
                StatusCode::INVALID_STATE
                | StatusCode::UNKNOWN_HANDLE
                | StatusCode::RESOURCE_EXHAUSTED
                | StatusCode::REQUEST_CONFLICT
                | StatusCode::TERMINAL_FAILURE => {
                    matches!(
                        response.grant_state,
                        GrantState::Rejected | GrantState::Failed
                    ) && response.accepted_rights == 0
                }
                _ => false,
            };
            if !valid {
                return Err(RequestError::InvalidStatus);
            }
        }
        MessageType::RevokeResource => {
            let request = RevokeResourcePayload::decode(request_payload)
                .map_err(RequestError::InvalidPayload)?;
            let response = RevokeResourceResponsePayload::decode(response_payload)
                .map_err(RequestError::InvalidPayload)?;
            if response.grant_id != request.grant_id
                || response.resource_handle != request.resource_handle
                || response.generation != request.generation
            {
                return Err(RequestError::RequestConflict);
            }
            let expected = match status {
                StatusCode::OK => matches!(
                    response.result,
                    RevokeResult::Revoked | RevokeResult::AlreadyRevoked
                ),
                StatusCode::UNKNOWN_HANDLE => response.result == RevokeResult::UnknownGrant,
                StatusCode::REQUEST_CONFLICT => response.result == RevokeResult::Conflict,
                StatusCode::TERMINAL_FAILURE => response.result == RevokeResult::TerminalFailure,
                _ => false,
            };
            if !expected {
                return Err(RequestError::InvalidStatus);
            }
        }
        _ => return Err(RequestError::InvalidRequestKind),
    }
    Ok(())
}

fn checked_deadline(now: u64, timeout: u64) -> Result<u64, RequestError> {
    if timeout == 0 {
        return Err(RequestError::InvalidDeadline);
    }
    now.checked_add(timeout)
        .ok_or(RequestError::InvalidDeadline)
}

/// Computes a logical deadline without using wall-clock APIs.
pub fn compute_deadline(now: u64, timeout: u64) -> Result<u64, RequestError> {
    checked_deadline(now, timeout)
}

/// Bounded outbound request tracker. Terminal records are never evicted in an epoch.
#[derive(Clone, Copy)]
pub struct OutboundRequestTracker {
    epoch: u64,
    connected: bool,
    last_tick: u64,
    allocator: RequestIdAllocator,
    entries: [Option<OutboundRequest>; MAX_OUTBOUND_RECORDS],
    binding: Option<OperationalSessionBinding>,
}

impl OutboundRequestTracker {
    /// Creates an inactive tracker.
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            connected: false,
            last_tick: 0,
            allocator: RequestIdAllocator::new(),
            entries: [None; MAX_OUTBOUND_RECORDS],
            binding: None,
        }
    }

    /// Returns the active epoch.
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Returns whether the tracker may prepare new requests.
    pub const fn is_connected(&self) -> bool {
        self.connected
    }

    /// Starts the first epoch from an operational supervisor handshake.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch != 0 {
            return Err(RequestError::InvalidState);
        }
        let epoch = session.epoch();
        is_operational_endpoint(session, epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        self.allocator.start_initial_epoch(epoch)?;
        self.epoch = epoch;
        self.last_tick = 0;
        self.binding = Some(binding);
        self.connected = true;
        Ok(())
    }

    /// Resumes the same epoch after disconnect without clearing retained records.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected {
            return Err(RequestError::InvalidState);
        }
        if self.epoch == 0 {
            return Err(RequestError::InvalidEpoch);
        }
        is_operational_endpoint(session, self.epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        validate_feature_set(binding.selected_version(), binding.selected_features())
            .map_err(RequestError::InvalidPayload)?;
        if self.binding != Some(binding) {
            return Err(RequestError::BindingMismatch);
        }
        self.connected = true;
        Ok(())
    }

    /// Starts a strictly newer epoch and clears all outbound records.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected {
            return Err(RequestError::InvalidState);
        }
        let epoch = session.epoch();
        if epoch == 0 || epoch <= self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        is_operational_endpoint(session, epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        self.allocator.start_new_epoch(epoch)?;
        self.epoch = epoch;
        self.last_tick = 0;
        self.entries = [None; MAX_OUTBOUND_RECORDS];
        self.binding = Some(binding);
        self.connected = true;
        Ok(())
    }

    fn first_free(&self) -> Option<usize> {
        self.entries.iter().position(Option::is_none)
    }

    fn find_index(&self, id: u64) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|value| value.id == id))
    }

    fn prepare_record(
        &mut self,
        session: &Handshake,
        kind: MessageType,
        payload: &[u8],
        deadline: u64,
        cancel_target_id: Option<u64>,
    ) -> Result<OutboundRequest, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        if payload.len() > MAX_GCP_PAYLOAD_LEN {
            return Err(RequestError::InvalidPayload(PayloadError::InvalidLength));
        }
        is_operational_endpoint(session, self.epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        if self.binding != Some(binding) {
            return Err(RequestError::BindingMismatch);
        }
        validate_feature_set(binding.selected_version(), binding.selected_features())
            .map_err(RequestError::InvalidPayload)?;
        if deadline <= self.last_tick {
            return Err(RequestError::InvalidDeadline);
        }
        if !request_allowed_for_role(kind, binding.local_role) {
            return Err(RequestError::WrongDirection);
        }
        if let Some(feature) = feature_for_message(kind) {
            if binding.selected_features & feature != feature {
                return Err(RequestError::FeatureNotNegotiated);
            }
        }
        if !matches!(
            kind,
            MessageType::ShutdownGuest
                | MessageType::CancelRequest
                | MessageType::RegisterService
                | MessageType::UnregisterService
                | MessageType::GrantResource
                | MessageType::RevokeResource
                | MessageType::StartComponent
                | MessageType::StopComponent
        ) {
            return Err(RequestError::InvalidRequestKind);
        }
        if kind == MessageType::ShutdownGuest {
            ShutdownGuestPayload::decode(payload).map_err(RequestError::InvalidPayload)?;
        } else if kind == MessageType::CancelRequest {
            CancelRequestPayload::decode(payload).map_err(RequestError::InvalidPayload)?;
        } else {
            match kind {
                MessageType::RegisterService => {
                    RegisterServicePayload::decode(payload)
                        .map_err(RequestError::InvalidPayload)?;
                }
                MessageType::UnregisterService => {
                    UnregisterServicePayload::decode(payload)
                        .map_err(RequestError::InvalidPayload)?;
                }
                MessageType::StartComponent => {
                    StartComponentPayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                }
                MessageType::StopComponent => {
                    StopComponentPayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                }
                MessageType::GrantResource => {
                    GrantResourcePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                }
                MessageType::RevokeResource => {
                    RevokeResourcePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                }
                _ => return Err(RequestError::InvalidRequestKind),
            }
        }
        let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
        let request_payload_len = u8::try_from(payload.len())
            .map_err(|_| RequestError::InvalidPayload(PayloadError::InvalidLength))?;
        let mut request_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
        request_payload[..payload.len()].copy_from_slice(payload);
        let id = self.allocator.allocate()?;
        let record = OutboundRequest {
            id,
            epoch: self.epoch,
            origin_role: binding.local_role,
            kind,
            request_payload_len,
            request_payload,
            fingerprint: request_fingerprint(kind, payload),
            deadline,
            state: OutboundRequestState::Prepared,
            response_status: None,
            response_fingerprint: None,
            response_payload_len: 0,
            response_payload: [0u8; MAX_GCP_PAYLOAD_LEN],
            cancel_target_id,
        };
        self.entries[index] = Some(record);
        Ok(record)
    }

    /// Prepares an outbound request from its kind and schema-encoded
    /// payload — the generic form of the typed `prepare_*` entry
    /// points, for a caller (e.g. a transport-bound channel) that holds
    /// wire payload bytes rather than a typed payload value. The same
    /// direction, feature, kind, and payload-schema checks run: the
    /// payload is decoded exactly as the typed paths' encoded bodies
    /// are. A `CancelRequest` prepared here carries no target linkage —
    /// a host-initiated cancel that must move its target goes through
    /// [`prepare_cancel`](Self::prepare_cancel), which builds the
    /// linkage itself.
    pub fn prepare_request(
        &mut self,
        session: &Handshake,
        kind: MessageType,
        payload: &[u8],
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        self.prepare_record(session, kind, payload, deadline, None)
    }

    /// Prepares a bounded `SHUTDOWN_GUEST` request and allocates its ID.
    pub fn prepare_shutdown(
        &mut self,
        session: &Handshake,
        payload: ShutdownGuestPayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::ShutdownGuest,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a guest-originated service registration request.
    pub fn prepare_register_service(
        &mut self,
        session: &Handshake,
        payload: RegisterServicePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::RegisterService,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a guest-originated service unregistration request.
    pub fn prepare_unregister_service(
        &mut self,
        session: &Handshake,
        payload: UnregisterServicePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::UnregisterService,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a supervisor-originated component start request.
    pub fn prepare_start_component(
        &mut self,
        session: &Handshake,
        payload: StartComponentPayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::StartComponent,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a supervisor-originated component stop request.
    pub fn prepare_stop_component(
        &mut self,
        session: &Handshake,
        payload: StopComponentPayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::StopComponent,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a supervisor-originated resource grant request.
    pub fn prepare_grant_resource(
        &mut self,
        session: &Handshake,
        payload: GrantResourcePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::GrantResource,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a supervisor-authoritative, non-cancellable revoke request.
    pub fn prepare_revoke_resource(
        &mut self,
        session: &Handshake,
        payload: RevokeResourcePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        self.prepare_record(
            session,
            MessageType::RevokeResource,
            &encoded,
            deadline,
            None,
        )
    }

    /// Prepares a cancellation request and moves the target into `CancelPending`.
    pub fn prepare_cancel(
        &mut self,
        session: &Handshake,
        target_id: u64,
        reason_code: u32,
        deadline: u64,
    ) -> Result<(OutboundRequest, CancelRequestPayload), RequestError> {
        let target_index = self
            .find_index(target_id)
            .ok_or(RequestError::UnknownRequest)?;
        let target = self.entries[target_index].ok_or(RequestError::UnknownRequest)?;
        if !matches!(
            target.kind,
            MessageType::ShutdownGuest
                | MessageType::RegisterService
                | MessageType::UnregisterService
                | MessageType::GrantResource
                | MessageType::StartComponent
                | MessageType::StopComponent
        ) {
            return Err(RequestError::NotCancellable);
        }
        if let Some(feature) = feature_for_message(target.kind) {
            let binding = self.binding.ok_or(RequestError::BindingMismatch)?;
            if binding.selected_features & feature != feature {
                return Err(RequestError::FeatureNotNegotiated);
            }
        }
        if !matches!(
            target.state,
            OutboundRequestState::Prepared
                | OutboundRequestState::SendAttempted
                | OutboundRequestState::SendAccepted
                | OutboundRequestState::Pending
        ) {
            return Err(RequestError::AlreadyTerminal);
        }
        let payload = CancelRequestPayload {
            target_request_id: target.id,
            target_message_type: target.kind,
            reason_code,
            target_fingerprint: target.fingerprint,
        };
        let encoded = payload.encode().map_err(RequestError::InvalidPayload)?;
        let cancel = self.prepare_record(
            session,
            MessageType::CancelRequest,
            &encoded,
            deadline,
            Some(target.id),
        )?;
        let previous = match target.state {
            OutboundRequestState::Prepared => CancelPreviousState::Prepared,
            OutboundRequestState::SendAttempted => CancelPreviousState::SendAttempted,
            OutboundRequestState::SendAccepted => CancelPreviousState::SendAccepted,
            OutboundRequestState::Pending => CancelPreviousState::Pending,
            _ => return Err(RequestError::AlreadyTerminal),
        };
        self.entries[target_index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?
            .state = OutboundRequestState::CancelPending { previous };
        Ok((cancel, payload))
    }

    /// Marks that the adapter send was attempted.
    pub fn mark_send_attempted(&mut self, id: u64) -> Result<(), RequestError> {
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != OutboundRequestState::Prepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = OutboundRequestState::SendAttempted;
        Ok(())
    }

    /// Records adapter `send() == Ok`; it does not imply delivery or execution.
    pub fn mark_send_accepted(&mut self, id: u64) -> Result<(), RequestError> {
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if !matches!(
            record.state,
            OutboundRequestState::Prepared | OutboundRequestState::SendAttempted
        ) {
            return Err(RequestError::InvalidTransition);
        }
        record.state = OutboundRequestState::SendAccepted;
        Ok(())
    }

    /// Enters the ordinary pending state after local send bookkeeping.
    pub fn mark_pending(&mut self, id: u64) -> Result<(), RequestError> {
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != OutboundRequestState::SendAccepted {
            return Err(RequestError::InvalidTransition);
        }
        record.state = OutboundRequestState::Pending;
        Ok(())
    }

    fn revert_cancel_target(&mut self, cancel_index: usize) {
        let Some(cancel) = self.entries[cancel_index] else {
            return;
        };
        let Some(target_id) = cancel.cancel_target_id else {
            return;
        };
        let Some(target_index) = self.find_index(target_id) else {
            return;
        };
        if let Some(target) = self.entries[target_index].as_mut() {
            if let OutboundRequestState::CancelPending { previous } = target.state {
                target.state = previous.into_state();
            }
        }
    }

    fn settle_cancel_target(&mut self, cancel_index: usize, cancel_outcome: OutboundRequestState) {
        let Some(cancel) = self.entries[cancel_index] else {
            return;
        };
        let Some(target_id) = cancel.cancel_target_id else {
            return;
        };
        let Some(target_index) = self.find_index(target_id) else {
            return;
        };
        let Some(target) = self.entries[target_index].as_mut() else {
            return;
        };
        let OutboundRequestState::CancelPending { previous } = target.state else {
            return;
        };
        target.state = match cancel_outcome {
            OutboundRequestState::TimedOutBeforeKnownDelivery
            | OutboundRequestState::OutcomeUnknown => match previous {
                CancelPreviousState::Prepared => OutboundRequestState::NotSent,
                CancelPreviousState::SendAttempted => {
                    OutboundRequestState::TimedOutBeforeKnownDelivery
                }
                CancelPreviousState::SendAccepted | CancelPreviousState::Pending => {
                    OutboundRequestState::OutcomeUnknown
                }
            },
            OutboundRequestState::TransportLost => match previous {
                CancelPreviousState::Prepared => OutboundRequestState::NotSent,
                CancelPreviousState::SendAttempted => {
                    OutboundRequestState::TimedOutBeforeKnownDelivery
                }
                CancelPreviousState::SendAccepted | CancelPreviousState::Pending => {
                    OutboundRequestState::TransportLost
                }
            },
            _ => previous.into_state(),
        };
    }

    /// Marks a prepared or attempted request as not sent and never replayable.
    pub fn mark_not_sent(&mut self, id: u64) -> Result<(), RequestError> {
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let state = self.entries[index]
            .ok_or(RequestError::UnknownRequest)?
            .state;
        if !matches!(
            state,
            OutboundRequestState::Prepared | OutboundRequestState::SendAttempted
        ) {
            return Err(RequestError::InvalidTransition);
        }
        if self.entries[index].is_some_and(|value| value.cancel_target_id.is_some()) {
            self.revert_cancel_target(index);
        }
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = OutboundRequestState::NotSent;
        Ok(())
    }

    /// Returns a retained outbound record.
    pub fn get(&self, id: u64) -> Option<OutboundRequest> {
        self.find_index(id).and_then(|index| self.entries[index])
    }

    fn classify_terminal_response(
        record: &mut OutboundRequest,
        status: StatusCode,
        payload: &[u8],
    ) -> Result<ResponseDisposition, RequestError> {
        if let Some(previous_status) = record.response_status {
            if previous_status == status && record.response_payload_bytes() == payload {
                return Ok(ResponseDisposition::DuplicateIdentical);
            }
            return Err(RequestError::ConflictingResponse);
        }
        let payload_len = u8::try_from(payload.len())
            .map_err(|_| RequestError::InvalidPayload(PayloadError::InvalidLength))?;
        let mut response_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
        response_payload[..payload.len()].copy_from_slice(payload);
        record.response_status = Some(status);
        record.response_payload_len = payload_len;
        record.response_payload = response_payload;
        record.response_fingerprint = Some(response_fingerprint(record.kind, status, payload));
        Ok(ResponseDisposition::LateResponse)
    }

    fn validate_response_meta(
        &self,
        session: &Handshake,
        meta: RequestMeta,
    ) -> Result<(), RequestError> {
        is_response_endpoint(session, self.epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        if self.binding != Some(binding) {
            return Err(RequestError::BindingMismatch);
        }
        validate_feature_set(binding.selected_version(), binding.selected_features())
            .map_err(RequestError::InvalidPayload)?;
        if meta.request_id == 0 || meta.flags.bits() != (Flags::RESPONSE | Flags::ACK) {
            return Err(RequestError::InvalidHeader);
        }
        if meta.epoch != session.epoch() || meta.epoch != self.epoch {
            return Err(if meta.epoch < self.epoch {
                RequestError::StaleResponse
            } else {
                RequestError::InvalidEpoch
            });
        }
        if meta.service_id != 0 {
            return Err(RequestError::InvalidHeader);
        }
        let selected = session
            .selected_version()
            .ok_or(RequestError::InvalidState)?;
        if meta.version != selected {
            return Err(RequestError::InvalidHeader);
        }
        Ok(())
    }

    fn validate_response_payload(
        message_type: MessageType,
        status: StatusCode,
        payload: &[u8],
    ) -> Result<(), RequestError> {
        match message_type {
            MessageType::CancelRequest => {
                if !is_cancel_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                let cancel =
                    CancelResponsePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                let expected_status = match cancel.result {
                    CancelResult::Accepted | CancelResult::AlreadyCompleted => StatusCode::OK,
                    CancelResult::AlreadyCancelled => StatusCode::CANCELLED,
                    CancelResult::TooLate => StatusCode::TOO_LATE,
                    CancelResult::UnknownTarget => StatusCode::UNKNOWN_HANDLE,
                    CancelResult::NotCancellable => StatusCode::NOT_CANCELLABLE,
                    CancelResult::Conflict => StatusCode::REQUEST_CONFLICT,
                };
                if status != expected_status {
                    return Err(RequestError::InvalidStatus);
                }
            }
            MessageType::ShutdownGuest => {
                if !is_shutdown_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                ShutdownGuestResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            MessageType::RegisterService => {
                if !is_register_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                RegisterServiceResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            MessageType::UnregisterService => {
                if !is_unregister_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                UnregisterServiceResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            MessageType::StartComponent => {
                if !is_component_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                StartComponentResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            MessageType::StopComponent => {
                if !is_component_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                StopComponentResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            MessageType::GrantResource => {
                if !is_grant_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                GrantResourceResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            MessageType::RevokeResource => {
                if !is_revoke_response_status(status) {
                    return Err(RequestError::InvalidStatus);
                }
                RevokeResourceResponsePayload::decode(payload)
                    .map_err(RequestError::InvalidPayload)?;
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        Ok(())
    }

    fn apply_cancel_result_to_target(
        &mut self,
        target_id: u64,
        result: CancelResult,
    ) -> Result<(), RequestError> {
        let index = self
            .find_index(target_id)
            .ok_or(RequestError::UnknownRequest)?;
        let target = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        match result {
            CancelResult::Accepted => {
                if target.state == OutboundRequestState::Cancelled {
                    return Ok(());
                }
                let (OutboundRequestState::CancelPending { previous }
                | OutboundRequestState::CancelAcknowledgedAwaitingTarget { previous }) =
                    target.state
                else {
                    return Err(RequestError::InvalidTransition);
                };
                if let Some(record) = self.entries[index].as_mut() {
                    record.state =
                        OutboundRequestState::CancelAcknowledgedAwaitingTarget { previous };
                }
            }
            CancelResult::AlreadyCancelled => match target.state {
                OutboundRequestState::Cancelled => {}
                OutboundRequestState::CancelPending { previous }
                | OutboundRequestState::CancelAcknowledgedAwaitingTarget { previous } => {
                    if let Some(record) = self.entries[index].as_mut() {
                        record.state =
                            OutboundRequestState::CancelAcknowledgedAwaitingTarget { previous };
                    }
                }
                _ => return Err(RequestError::InvalidTransition),
            },
            CancelResult::AlreadyCompleted => {
                if !matches!(
                    target.state,
                    OutboundRequestState::Completed(_) | OutboundRequestState::Cancelled
                ) {
                    if let Some(record) = self.entries[index].as_mut() {
                        record.state = OutboundRequestState::OutcomeUnknown;
                    }
                }
            }
            CancelResult::TooLate
            | CancelResult::UnknownTarget
            | CancelResult::NotCancellable
            | CancelResult::Conflict => {
                if !matches!(
                    target.state,
                    OutboundRequestState::Completed(_) | OutboundRequestState::Cancelled
                ) {
                    if let Some(record) = self.entries[index].as_mut() {
                        record.state = OutboundRequestState::OutcomeUnknown;
                    }
                }
            }
        }
        Ok(())
    }

    /// Applies a validated response without reopening any terminal record.
    pub fn apply_response(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<ResponseDisposition, RequestError> {
        self.validate_response_meta(session, meta)?;
        Self::validate_response_payload(meta.message_type, meta.status, payload)?;
        let index = self
            .find_index(meta.request_id)
            .ok_or(RequestError::OrphanResponse)?;
        let record = self.entries[index].ok_or(RequestError::OrphanResponse)?;
        if record.kind != meta.message_type {
            return Err(RequestError::WrongMessageKind);
        }
        response_payload_matches_request(
            record.kind,
            meta.status,
            record.request_payload_bytes(),
            payload,
        )?;
        if record.kind == MessageType::CancelRequest {
            let cancel =
                CancelResponsePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
            if record.cancel_target_id != Some(cancel.target_request_id) {
                return Err(RequestError::RequestConflict);
            }
        }
        if matches!(
            record.state,
            OutboundRequestState::Prepared
                | OutboundRequestState::SendAttempted
                | OutboundRequestState::NotSent
        ) {
            return Err(RequestError::InvalidTransition);
        }
        if matches!(
            record.state,
            OutboundRequestState::Completed(_)
                | OutboundRequestState::Cancelled
                | OutboundRequestState::TimedOutBeforeKnownDelivery
                | OutboundRequestState::OutcomeUnknown
                | OutboundRequestState::TransportLost
        ) {
            let record = self.entries[index]
                .as_mut()
                .ok_or(RequestError::OrphanResponse)?;
            return Self::classify_terminal_response(record, meta.status, payload);
        }
        if record.kind == MessageType::CancelRequest {
            let cancel =
                CancelResponsePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
            self.apply_cancel_result_to_target(cancel.target_request_id, cancel.result)?;
        }
        let fingerprint = response_fingerprint(meta.message_type, meta.status, payload);
        let next_state = if meta.status == StatusCode::CANCELLED {
            OutboundRequestState::Cancelled
        } else {
            OutboundRequestState::Completed(meta.status)
        };
        let entry = self.entries[index]
            .as_mut()
            .ok_or(RequestError::OrphanResponse)?;
        entry.state = next_state;
        entry.response_status = Some(meta.status);
        entry.response_fingerprint = Some(fingerprint);
        entry.response_payload_len = u8::try_from(payload.len())
            .map_err(|_| RequestError::InvalidPayload(PayloadError::InvalidLength))?;
        entry.response_payload[..payload.len()].copy_from_slice(payload);
        Ok(ResponseDisposition::Accepted)
    }

    /// Expires requests at a logical tick without using wall-clock time.
    pub fn expire(&mut self, now: u64) -> Result<(), RequestError> {
        if now < self.last_tick {
            return Err(RequestError::TickWentBackwards);
        }
        self.last_tick = now;
        for index in 0..self.entries.len() {
            let Some(record) = self.entries[index] else {
                continue;
            };
            if now < record.deadline {
                continue;
            }
            let next = match record.state {
                OutboundRequestState::Prepared => OutboundRequestState::NotSent,
                OutboundRequestState::SendAttempted => {
                    OutboundRequestState::TimedOutBeforeKnownDelivery
                }
                OutboundRequestState::SendAccepted
                | OutboundRequestState::Pending
                | OutboundRequestState::CancelPending { .. }
                | OutboundRequestState::CancelAcknowledgedAwaitingTarget { .. } => {
                    OutboundRequestState::OutcomeUnknown
                }
                state => state,
            };
            if record.cancel_target_id.is_some() {
                self.settle_cancel_target(index, next);
            }
            if let Some(entry) = self.entries[index].as_mut() {
                entry.state = next;
            }
        }
        Ok(())
    }

    /// Makes all non-terminal requests terminally non-replayable on disconnect.
    pub fn on_disconnect(&mut self, epoch: u64) -> Result<(), RequestError> {
        if !self.connected || epoch != self.epoch {
            return Err(RequestError::InvalidState);
        }
        self.connected = false;
        for index in 0..self.entries.len() {
            let Some(record) = self.entries[index] else {
                continue;
            };
            let next = match record.state {
                OutboundRequestState::Prepared => OutboundRequestState::NotSent,
                OutboundRequestState::SendAttempted => {
                    OutboundRequestState::TimedOutBeforeKnownDelivery
                }
                OutboundRequestState::SendAccepted
                | OutboundRequestState::Pending
                | OutboundRequestState::CancelPending { .. }
                | OutboundRequestState::CancelAcknowledgedAwaitingTarget { .. } => {
                    OutboundRequestState::TransportLost
                }
                state => state,
            };
            if record.cancel_target_id.is_some() {
                self.settle_cancel_target(index, next);
            }
            if let Some(entry) = self.entries[index].as_mut() {
                entry.state = next;
            }
        }
        Ok(())
    }
}

impl Default for OutboundRequestTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Inbound request execution state with an explicit commit point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InboundRequestState {
    /// Frame has been admitted but not semantically validated.
    Received,
    /// Fixed payload and request fingerprint have been validated.
    Validated,
    /// Operation-specific preparation is complete and still cancellable.
    Prepared,
    /// Irreversible operation commit point has been crossed.
    Committed,
    /// Terminal response was constructed and retained.
    Completed(StatusCode),
    /// Target was cancelled before commit.
    Cancelled,
    /// Request was rejected terminally.
    Rejected(StatusCode),
}

/// Response retained by the inbound ledger for duplicate replay classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InboundResponse {
    /// Request ID being answered.
    pub request_id: u64,
    /// Response message kind.
    pub message_type: MessageType,
    /// Terminal status.
    pub status: StatusCode,
    /// Number of valid bytes in `payload`.
    pub payload_len: u8,
    /// Fixed bounded response payload storage.
    pub payload: [u8; MAX_GCP_PAYLOAD_LEN],
}

impl InboundResponse {
    /// Returns the borrowed encoded payload bytes.
    pub fn payload_bytes(&self) -> &[u8] {
        &self.payload[..usize::from(self.payload_len)]
    }
}

/// Retained inbound request record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InboundRequest {
    /// Request ID.
    pub id: u64,
    /// Request epoch.
    pub epoch: u64,
    /// Role that originated the inbound request.
    pub origin_role: Role,
    /// Request kind.
    pub kind: MessageType,
    /// Canonical request fingerprint.
    pub fingerprint: u64,
    /// Current inbound lifecycle state.
    pub state: InboundRequestState,
    request_payload_len: u8,
    request_payload: [u8; MAX_GCP_PAYLOAD_LEN],
    response: Option<InboundResponse>,
    response_fingerprint: Option<u64>,
}

impl InboundRequest {
    /// Returns the complete epoch-scoped request identity.
    pub const fn key(&self) -> RequestKey {
        RequestKey {
            epoch: self.epoch,
            origin_role: self.origin_role,
            request_id: self.id,
        }
    }

    /// Returns the retained request payload bytes.
    pub fn request_payload_bytes(&self) -> &[u8] {
        &self.request_payload[..usize::from(self.request_payload_len)]
    }

    /// Returns the retained terminal response, if one exists.
    pub const fn response(&self) -> Option<InboundResponse> {
        self.response
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PreCancelTombstone {
    epoch: u64,
    origin_role: Role,
    target_request_id: u64,
    target_message_type: MessageType,
    target_fingerprint: u64,
}

/// Bounded guest-side inbound ledger with pre-cancel tombstones.
#[derive(Clone, Copy)]
pub struct InboundRequestLedger {
    epoch: u64,
    connected: bool,
    entries: [Option<InboundRequest>; MAX_INBOUND_RECORDS],
    tombstones: [Option<PreCancelTombstone>; MAX_PRE_CANCEL_TOMBSTONES],
    binding: Option<OperationalSessionBinding>,
}

impl InboundRequestLedger {
    /// Creates an inactive inbound ledger.
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            connected: false,
            entries: [None; MAX_INBOUND_RECORDS],
            tombstones: [None; MAX_PRE_CANCEL_TOMBSTONES],
            binding: None,
        }
    }

    /// Returns the active epoch.
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Starts the first guest-side epoch from an operational handshake.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch != 0 {
            return Err(RequestError::InvalidState);
        }
        let epoch = session.epoch();
        Self::validate_inbound_session(session, epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        self.epoch = epoch;
        self.binding = Some(binding);
        self.connected = true;
        Ok(())
    }

    /// Resumes the same epoch, retaining records and tombstones.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch == 0 {
            return Err(RequestError::InvalidState);
        }
        Self::validate_inbound_session(session, self.epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        if self.binding != Some(binding) {
            return Err(RequestError::BindingMismatch);
        }
        self.connected = true;
        Ok(())
    }

    /// Starts a strictly newer epoch and clears the complete inbound ledger.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected {
            return Err(RequestError::InvalidState);
        }
        let epoch = session.epoch();
        if epoch == 0 || epoch <= self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        Self::validate_inbound_session(session, epoch)?;
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        self.epoch = epoch;
        self.binding = Some(binding);
        self.entries = [None; MAX_INBOUND_RECORDS];
        self.tombstones = [None; MAX_PRE_CANCEL_TOMBSTONES];
        self.connected = true;
        Ok(())
    }

    fn validate_inbound_session(session: &Handshake, epoch: u64) -> Result<(), RequestError> {
        if session.state() != HandshakeState::Operational || session.epoch() != epoch {
            return Err(if session.epoch() == epoch {
                RequestError::InvalidState
            } else {
                RequestError::InvalidEpoch
            });
        }
        let local = session.local_hello();
        let peer = session.peer_hello().ok_or(RequestError::WrongEndpoint)?;
        if local.role == peer.role {
            return Err(RequestError::WrongEndpoint);
        }
        Ok(())
    }

    fn first_free(&self) -> Option<usize> {
        self.entries.iter().position(Option::is_none)
    }

    fn first_free_tombstone(&self) -> Option<usize> {
        self.tombstones.iter().position(Option::is_none)
    }

    fn find_index(&self, id: u64) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|value| value.id == id))
    }

    fn find_tombstone(&self, id: u64) -> Option<usize> {
        self.tombstones
            .iter()
            .position(|entry| entry.is_some_and(|value| value.target_request_id == id))
    }

    fn validate_request_meta_basic(
        &self,
        session: &Handshake,
        meta: RequestMeta,
    ) -> Result<(), RequestError> {
        if session.epoch() != self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        let local = session.local_hello();
        let peer = session.peer_hello().ok_or(RequestError::WrongEndpoint)?;
        if local.role == peer.role {
            return Err(RequestError::WrongEndpoint);
        }
        let binding = session
            .operational_binding()
            .map_err(|_| RequestError::InvalidState)?;
        validate_feature_set(binding.selected_version(), binding.selected_features())
            .map_err(RequestError::InvalidPayload)?;
        if self.binding != Some(binding) {
            return Err(RequestError::BindingMismatch);
        }
        if meta.request_id == 0 || meta.request_id == u64::MAX || meta.epoch != self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        if meta.service_id != 0 || meta.status != StatusCode::OK {
            return Err(RequestError::InvalidHeader);
        }
        if !inbound_request_allowed_for_role(meta.message_type, local.role) {
            return Err(RequestError::WrongDirection);
        }
        if let Some(feature) = feature_for_message(meta.message_type) {
            let binding = self.binding.ok_or(RequestError::BindingMismatch)?;
            if binding.selected_features & feature != feature {
                return Err(RequestError::FeatureNotNegotiated);
            }
        }
        let expected_flags = if meta.message_type == MessageType::CancelRequest {
            Flags::CANCEL
        } else {
            0
        };
        if meta.flags.bits() != expected_flags {
            return Err(RequestError::InvalidHeader);
        }
        let selected = session
            .selected_version()
            .ok_or(RequestError::InvalidState)?;
        if meta.version != selected {
            return Err(RequestError::InvalidHeader);
        }
        Ok(())
    }

    fn validate_request_meta(
        &self,
        session: &Handshake,
        meta: RequestMeta,
    ) -> Result<(), RequestError> {
        self.validate_request_meta_basic(session, meta)?;
        if session.state() != HandshakeState::Operational
            && !(session.state() == HandshakeState::ShuttingDown
                && meta.message_type == MessageType::CancelRequest)
        {
            return Err(RequestError::InvalidState);
        }
        Ok(())
    }

    fn response_for_status(
        id: u64,
        kind: MessageType,
        status: StatusCode,
        payload: &[u8],
    ) -> Result<InboundResponse, RequestError> {
        if payload.len() > MAX_GCP_PAYLOAD_LEN {
            return Err(RequestError::InvalidPayload(PayloadError::InvalidLength));
        }
        let mut stored = [0u8; MAX_GCP_PAYLOAD_LEN];
        stored[..payload.len()].copy_from_slice(payload);
        Ok(InboundResponse {
            request_id: id,
            message_type: kind,
            status,
            payload_len: u8::try_from(payload.len())
                .map_err(|_| RequestError::InvalidPayload(PayloadError::BufferTooSmall))?,
            payload: stored,
        })
    }

    fn set_response(record: &mut InboundRequest, response: InboundResponse) {
        record.response_fingerprint = Some(response_fingerprint(
            response.message_type,
            response.status,
            response.payload_bytes(),
        ));
        record.response = Some(response);
    }

    fn shutdown_response_for(
        record: &InboundRequest,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let payload = ShutdownGuestPayload::decode(record.request_payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        let response_payload = ShutdownGuestResponsePayload {
            mode: payload.mode,
            reason_code: payload.reason_code,
        }
        .encode()
        .map_err(RequestError::InvalidPayload)?;
        Self::response_for_status(
            record.id,
            MessageType::ShutdownGuest,
            status,
            &response_payload,
        )
    }

    fn cancelled_response_for(
        record: &InboundRequest,
    ) -> Result<Option<InboundResponse>, RequestError> {
        let mut response_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
        let response_len = match record.kind {
            MessageType::ShutdownGuest => {
                let request = ShutdownGuestPayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = ShutdownGuestResponsePayload {
                    mode: request.mode,
                    reason_code: request.reason_code,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::RegisterService => {
                let request = RegisterServicePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = RegisterServiceResponsePayload {
                    registration_key: request.registration_key,
                    service_id: OptionalServiceId::new(0).map_err(RequestError::InvalidPayload)?,
                    accepted_interface_major: request.interface_major,
                    accepted_interface_minor: request.interface_minor,
                    accepted_features: 0,
                    registration_state: RegistrationState::Cancelled,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::UnregisterService => {
                let request = UnregisterServicePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = UnregisterServiceResponsePayload {
                    service_id: request.service_id,
                    registration_key: request.registration_key,
                    registration_state: RegistrationState::Registered,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::StartComponent => {
                let request = StartComponentPayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = StartComponentResponsePayload {
                    component_instance_id: request.component_instance_id,
                    state: ComponentState::NotStarted,
                    reason_code: 0,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::StopComponent => {
                let request = StopComponentPayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = StopComponentResponsePayload {
                    component_instance_id: request.component_instance_id,
                    state: ComponentState::Running,
                    reason_code: 0,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::GrantResource => {
                let request = GrantResourcePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = GrantResourceResponsePayload {
                    grant_id: request.grant_id,
                    resource_handle: request.resource_handle,
                    accepted_rights: 0,
                    grant_state: GrantState::Cancelled,
                    reason_code: 0,
                    generation: request.generation,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            _ => return Ok(None),
        };
        Ok(Some(Self::response_for_status(
            record.id,
            record.kind,
            StatusCode::CANCELLED,
            &response_payload[..response_len],
        )?))
    }

    #[allow(clippy::too_many_lines)]
    fn rejected_response_for(
        record: &InboundRequest,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        if status == StatusCode::OK || status == StatusCode::CANCELLED {
            return Err(RequestError::InvalidStatus);
        }
        let mut response_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
        let response_len = match record.kind {
            MessageType::RegisterService => {
                let request = RegisterServicePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = RegisterServiceResponsePayload {
                    registration_key: request.registration_key,
                    service_id: OptionalServiceId::new(0).map_err(RequestError::InvalidPayload)?,
                    accepted_interface_major: request.interface_major,
                    accepted_interface_minor: request.interface_minor,
                    accepted_features: 0,
                    registration_state: RegistrationState::Failed,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::UnregisterService => {
                let request = UnregisterServicePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = UnregisterServiceResponsePayload {
                    service_id: request.service_id,
                    registration_key: request.registration_key,
                    registration_state: RegistrationState::Registered,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::StartComponent => {
                let request = StartComponentPayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = StartComponentResponsePayload {
                    component_instance_id: request.component_instance_id,
                    state: ComponentState::StartFailed,
                    reason_code: 0,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::StopComponent => {
                let request = StopComponentPayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = StopComponentResponsePayload {
                    component_instance_id: request.component_instance_id,
                    state: ComponentState::StopFailed,
                    reason_code: 0,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::GrantResource => {
                let request = GrantResourcePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let encoded = GrantResourceResponsePayload {
                    grant_id: request.grant_id,
                    resource_handle: request.resource_handle,
                    accepted_rights: 0,
                    grant_state: GrantState::Rejected,
                    reason_code: 0,
                    generation: request.generation,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::RevokeResource => {
                let request = RevokeResourcePayload::decode(record.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let result = match status {
                    StatusCode::UNKNOWN_HANDLE => RevokeResult::UnknownGrant,
                    StatusCode::TERMINAL_FAILURE => RevokeResult::TerminalFailure,
                    _ => RevokeResult::Conflict,
                };
                let encoded = RevokeResourceResponsePayload {
                    grant_id: request.grant_id,
                    resource_handle: request.resource_handle,
                    result,
                    reason_code: 0,
                    generation: request.generation,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                response_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            _ => return Err(RequestError::InvalidRequestKind),
        };
        Self::validate_rejection_payload(
            record.kind,
            status,
            record.request_payload_bytes(),
            &response_payload[..response_len],
        )?;
        Self::response_for_status(
            record.id,
            record.kind,
            status,
            &response_payload[..response_len],
        )
    }

    fn validate_rejection_payload(
        kind: MessageType,
        status: StatusCode,
        request_payload: &[u8],
        response_payload: &[u8],
    ) -> Result<(), RequestError> {
        OutboundRequestTracker::validate_response_payload(kind, status, response_payload)?;
        response_payload_matches_request(kind, status, request_payload, response_payload)
    }

    fn cancel_status(result: CancelResult) -> StatusCode {
        match result {
            CancelResult::Accepted | CancelResult::AlreadyCompleted => StatusCode::OK,
            CancelResult::AlreadyCancelled => StatusCode::CANCELLED,
            CancelResult::TooLate => StatusCode::TOO_LATE,
            CancelResult::UnknownTarget => StatusCode::UNKNOWN_HANDLE,
            CancelResult::NotCancellable => StatusCode::NOT_CANCELLABLE,
            CancelResult::Conflict => StatusCode::REQUEST_CONFLICT,
        }
    }

    /// Admits a request, cancellation, or duplicate without executing an operation.
    #[allow(clippy::too_many_lines)]
    pub fn admit_request(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<(RequestDisposition, Option<InboundResponse>), RequestError> {
        self.validate_request_meta_basic(session, meta)?;
        if payload.len() > MAX_GCP_PAYLOAD_LEN {
            return Err(RequestError::InvalidPayload(PayloadError::InvalidLength));
        }
        let fingerprint = request_fingerprint(meta.message_type, payload);
        if let Some(index) = self.find_index(meta.request_id) {
            let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
            if record.kind != meta.message_type || record.request_payload_bytes() != payload {
                return Err(RequestError::RequestConflict);
            }
            return Ok((RequestDisposition::DuplicateIdentical, record.response));
        }
        self.validate_request_meta(session, meta)?;
        let origin_role = self.binding.ok_or(RequestError::BindingMismatch)?.peer_role;
        match meta.message_type {
            MessageType::ShutdownGuest => {
                let decoded =
                    ShutdownGuestPayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
                let mut request_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
                request_payload[..payload.len()].copy_from_slice(payload);
                let mut record = InboundRequest {
                    id: meta.request_id,
                    epoch: self.epoch,
                    origin_role,
                    kind: MessageType::ShutdownGuest,
                    fingerprint,
                    state: InboundRequestState::Validated,
                    request_payload_len: u8::try_from(payload.len())
                        .map_err(|_| RequestError::InvalidPayload(PayloadError::InvalidLength))?,
                    request_payload,
                    response: None,
                    response_fingerprint: None,
                };
                if let Some(tombstone_index) = self.find_tombstone(meta.request_id) {
                    let tombstone =
                        self.tombstones[tombstone_index].ok_or(RequestError::UnknownRequest)?;
                    if tombstone.epoch != self.epoch
                        || tombstone.origin_role != origin_role
                        || tombstone.target_message_type != MessageType::ShutdownGuest
                        || tombstone.target_fingerprint != fingerprint
                    {
                        return Err(RequestError::RequestConflict);
                    }
                    record.state = InboundRequestState::Cancelled;
                    let response = Self::cancelled_response_for(&record)?;
                    if let Some(response) = response {
                        Self::set_response(&mut record, response);
                    }
                    self.entries[index] = Some(record);
                    return Ok((RequestDisposition::CancelledBeforeArrival, response));
                }
                let _ = decoded;
                self.entries[index] = Some(record);
                Ok((RequestDisposition::Accepted, None))
            }
            MessageType::CancelRequest => {
                let cancel =
                    CancelRequestPayload::decode(payload).map_err(RequestError::InvalidPayload)?;
                if cancel.target_request_id == meta.request_id {
                    return Err(RequestError::InvalidRequestId);
                }
                let cancel_index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
                let target_index = self.find_index(cancel.target_request_id);
                let mut result = CancelResult::Accepted;
                if let Some(target_index) = target_index {
                    let target = self.entries[target_index].ok_or(RequestError::UnknownRequest)?;
                    if target.kind != cancel.target_message_type {
                        return Err(RequestError::RequestConflict);
                    }
                    if target.fingerprint != cancel.target_fingerprint {
                        return Err(RequestError::RequestConflict);
                    }
                    result = match target.state {
                        InboundRequestState::Validated | InboundRequestState::Prepared => {
                            CancelResult::Accepted
                        }
                        InboundRequestState::Cancelled => CancelResult::AlreadyCancelled,
                        InboundRequestState::Committed => CancelResult::TooLate,
                        InboundRequestState::Completed(_) => CancelResult::AlreadyCompleted,
                        InboundRequestState::Rejected(_) | InboundRequestState::Received => {
                            CancelResult::TooLate
                        }
                    };
                    if result == CancelResult::Accepted {
                        let target = self.entries[target_index]
                            .as_mut()
                            .ok_or(RequestError::UnknownRequest)?;
                        target.state = InboundRequestState::Cancelled;
                        if let Some(response) = Self::cancelled_response_for(target)? {
                            Self::set_response(target, response);
                        }
                    }
                } else {
                    let tombstone_index = self
                        .find_tombstone(cancel.target_request_id)
                        .unwrap_or_else(|| {
                            self.first_free_tombstone()
                                .unwrap_or(MAX_PRE_CANCEL_TOMBSTONES)
                        });
                    if tombstone_index == MAX_PRE_CANCEL_TOMBSTONES {
                        return Err(RequestError::ResourceExhausted);
                    }
                    if let Some(existing) = self.tombstones[tombstone_index] {
                        if existing.epoch != self.epoch
                            || existing.origin_role != origin_role
                            || existing.target_message_type != cancel.target_message_type
                            || existing.target_fingerprint != cancel.target_fingerprint
                        {
                            return Err(RequestError::RequestConflict);
                        }
                        result = CancelResult::AlreadyCancelled;
                    } else {
                        self.tombstones[tombstone_index] = Some(PreCancelTombstone {
                            epoch: self.epoch,
                            origin_role,
                            target_request_id: cancel.target_request_id,
                            target_message_type: cancel.target_message_type,
                            target_fingerprint: cancel.target_fingerprint,
                        });
                    }
                }
                let status = Self::cancel_status(result);
                let response_payload = CancelResponsePayload {
                    target_request_id: cancel.target_request_id,
                    result,
                }
                .encode()
                .map_err(RequestError::InvalidPayload)?;
                let response = Self::response_for_status(
                    meta.request_id,
                    MessageType::CancelRequest,
                    status,
                    &response_payload,
                )?;
                let mut request_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
                request_payload[..payload.len()].copy_from_slice(payload);
                let mut record = InboundRequest {
                    id: meta.request_id,
                    epoch: self.epoch,
                    origin_role,
                    kind: MessageType::CancelRequest,
                    fingerprint,
                    state: InboundRequestState::Completed(status),
                    request_payload_len: u8::try_from(payload.len())
                        .map_err(|_| RequestError::InvalidPayload(PayloadError::InvalidLength))?,
                    request_payload,
                    response: None,
                    response_fingerprint: None,
                };
                Self::set_response(&mut record, response);
                self.entries[cancel_index] = Some(record);
                Ok((RequestDisposition::Accepted, Some(response)))
            }
            MessageType::RegisterService
            | MessageType::UnregisterService
            | MessageType::GrantResource
            | MessageType::RevokeResource
            | MessageType::StartComponent
            | MessageType::StopComponent => {
                let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
                match meta.message_type {
                    MessageType::RegisterService => {
                        RegisterServicePayload::decode(payload)
                            .map_err(RequestError::InvalidPayload)?;
                    }
                    MessageType::UnregisterService => {
                        UnregisterServicePayload::decode(payload)
                            .map_err(RequestError::InvalidPayload)?;
                    }
                    MessageType::StartComponent => {
                        StartComponentPayload::decode(payload)
                            .map_err(RequestError::InvalidPayload)?;
                    }
                    MessageType::StopComponent => {
                        StopComponentPayload::decode(payload)
                            .map_err(RequestError::InvalidPayload)?;
                    }
                    MessageType::GrantResource => {
                        GrantResourcePayload::decode(payload)
                            .map_err(RequestError::InvalidPayload)?;
                    }
                    MessageType::RevokeResource => {
                        RevokeResourcePayload::decode(payload)
                            .map_err(RequestError::InvalidPayload)?;
                    }
                    _ => return Err(RequestError::InvalidRequestKind),
                }
                let mut request_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
                request_payload[..payload.len()].copy_from_slice(payload);
                let mut record = InboundRequest {
                    id: meta.request_id,
                    epoch: self.epoch,
                    origin_role,
                    kind: meta.message_type,
                    fingerprint,
                    state: InboundRequestState::Validated,
                    request_payload_len: u8::try_from(payload.len())
                        .map_err(|_| RequestError::InvalidPayload(PayloadError::InvalidLength))?,
                    request_payload,
                    response: None,
                    response_fingerprint: None,
                };
                if let Some(tombstone_index) = self.find_tombstone(meta.request_id) {
                    let tombstone =
                        self.tombstones[tombstone_index].ok_or(RequestError::UnknownRequest)?;
                    if tombstone.epoch != self.epoch
                        || tombstone.origin_role != origin_role
                        || tombstone.target_message_type != meta.message_type
                        || tombstone.target_fingerprint != fingerprint
                    {
                        return Err(RequestError::RequestConflict);
                    }
                    record.state = InboundRequestState::Cancelled;
                    if let Some(response) = Self::cancelled_response_for(&record)? {
                        Self::set_response(&mut record, response);
                    }
                    let retained_response = record.response;
                    self.entries[index] = Some(record);
                    return Ok((
                        RequestDisposition::CancelledBeforeArrival,
                        retained_response,
                    ));
                }
                self.entries[index] = Some(record);
                Ok((RequestDisposition::Accepted, None))
            }
            _ => Err(RequestError::InvalidRequestKind),
        }
    }

    /// Admits a request and returns an opaque token for coordinated mutation.
    pub fn admit_request_with_token(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<RequestAdmission, RequestError> {
        let (disposition, response) = self.admit_request(session, meta, payload)?;
        let token = if disposition == RequestDisposition::Accepted {
            self.find_index(meta.request_id)
                .and_then(|index| self.entries[index])
                .filter(|record| record.state == InboundRequestState::Validated)
                .and_then(|record| {
                    let binding = self.binding?;
                    Some(AdmittedRequestToken {
                        key: record.key(),
                        message_type: record.kind,
                        binding,
                        payload_len: record.request_payload_len,
                        payload: record.request_payload,
                    })
                })
        } else {
            None
        };
        Ok(RequestAdmission {
            disposition,
            response,
            token,
        })
    }

    fn token_index(&self, token: AdmittedRequestToken) -> Result<usize, RequestError> {
        let canonical_key =
            RequestKey::new(token.key.epoch, token.key.origin_role, token.key.request_id)?;
        if canonical_key != token.key
            || token.key.epoch != token.binding.epoch
            || token.key.origin_role != token.binding.peer_role
        {
            return Err(RequestError::BindingMismatch);
        }
        if self.binding != Some(token.binding) {
            return Err(RequestError::BindingMismatch);
        }
        let index = self
            .find_index(token.key.request_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.key() != token.key
            || record.kind != token.message_type
            || record.request_payload_bytes() != token.payload_bytes()
        {
            return Err(RequestError::RequestConflict);
        }
        Ok(index)
    }

    /// Prepares an admitted GCP-5 request as one coordinator transaction step.
    pub(crate) fn prepare_token(
        &mut self,
        token: AdmittedRequestToken,
    ) -> Result<(), RequestError> {
        let index = self.token_index(token)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != InboundRequestState::Validated {
            return Err(RequestError::InvalidTransition);
        }
        record.state = InboundRequestState::Prepared;
        Ok(())
    }

    /// Cancels an admitted target and retains its canonical target response.
    pub(crate) fn cancel_token(
        &mut self,
        token: AdmittedRequestToken,
    ) -> Result<InboundResponse, RequestError> {
        let index = self.token_index(token)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if !matches!(
            record.state,
            InboundRequestState::Validated | InboundRequestState::Prepared
        ) {
            return Err(RequestError::InvalidTransition);
        }
        let response =
            Self::cancelled_response_for(record)?.ok_or(RequestError::InvalidRequestKind)?;
        record.state = InboundRequestState::Cancelled;
        Self::set_response(record, response);
        Ok(response)
    }

    /// Rejects a validated or prepared request before its operation commit.
    pub(crate) fn reject_token(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let index = self.token_index(token)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if !matches!(
            record.state,
            InboundRequestState::Validated | InboundRequestState::Prepared
        ) {
            return Err(RequestError::InvalidTransition);
        }
        let response = Self::rejected_response_for(&record, status)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = InboundRequestState::Rejected(status);
        Self::set_response(record, response);
        Ok(response)
    }

    /// Commits an admitted GCP-5 request at its operation-specific commit point.
    pub(crate) fn commit_token(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let index = self.token_index(token)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != InboundRequestState::Prepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = InboundRequestState::Committed;
        Ok(())
    }

    /// Completes a committed request with a canonical retained response.
    pub(crate) fn complete_after_commit(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
        payload: &[u8],
    ) -> Result<InboundResponse, RequestError> {
        let index = self.token_index(token)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.state != InboundRequestState::Committed {
            return Err(RequestError::InvalidTransition);
        }
        OutboundRequestTracker::validate_response_payload(token.message_type, status, payload)?;
        response_payload_matches_request(
            token.message_type,
            status,
            token.payload_bytes(),
            payload,
        )?;
        let response = Self::response_for_status(record.id, record.kind, status, payload)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = InboundRequestState::Completed(status);
        Self::set_response(record, response);
        Ok(response)
    }

    /// Replaces a disconnect cancellation response with an explicit retained
    /// reconciliation state after the registry transition has been applied.
    pub(crate) fn replace_cancelled_response(
        &mut self,
        request_id: u64,
        status: StatusCode,
        payload: &[u8],
    ) -> Result<(), RequestError> {
        if status != StatusCode::CANCELLED {
            return Err(RequestError::InvalidStatus);
        }
        let index = self
            .find_index(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.state != InboundRequestState::Cancelled {
            return Err(RequestError::InvalidTransition);
        }
        OutboundRequestTracker::validate_response_payload(record.kind, status, payload)?;
        response_payload_matches_request(
            record.kind,
            status,
            record.request_payload_bytes(),
            payload,
        )?;
        let response = Self::response_for_status(record.id, record.kind, status, payload)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        Self::set_response(record, response);
        Ok(())
    }

    /// Returns a retained inbound record.
    pub fn get(&self, id: u64) -> Option<InboundRequest> {
        self.find_index(id).and_then(|index| self.entries[index])
    }

    /// Moves a validated shutdown request into its cancellable prepared state.
    pub fn prepare(&mut self, id: u64) -> Result<(), RequestError> {
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.kind != MessageType::ShutdownGuest
            || record.state != InboundRequestState::Validated
        {
            return Err(RequestError::InvalidTransition);
        }
        record.state = InboundRequestState::Prepared;
        Ok(())
    }

    /// Crosses the `SHUTDOWN_GUEST` commit point and enters handshake shutdown.
    pub fn commit_shutdown(
        &mut self,
        session: &mut Handshake,
        id: u64,
    ) -> Result<(), RequestError> {
        if session.state() != HandshakeState::Operational {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.kind != MessageType::ShutdownGuest
            || record.state != InboundRequestState::Prepared
        {
            return Err(RequestError::InvalidTransition);
        }
        session
            .begin_shutdown()
            .map_err(|_| RequestError::InvalidTransition)?;
        self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?
            .state = InboundRequestState::Committed;
        Ok(())
    }

    /// Completes a committed shutdown and retains its terminal response.
    pub fn complete_shutdown(
        &mut self,
        id: u64,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        if !is_shutdown_response_status(status) || status == StatusCode::CANCELLED {
            return Err(RequestError::InvalidStatus);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.state != InboundRequestState::Committed {
            return Err(RequestError::InvalidTransition);
        }
        let response = Self::shutdown_response_for(&record, status)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = InboundRequestState::Completed(status);
        Self::set_response(record, response);
        Ok(response)
    }

    /// Makes pre-commit inbound work terminally cancelled on disconnect.
    pub fn on_disconnect(&mut self, epoch: u64) -> Result<(), RequestError> {
        if !self.connected || epoch != self.epoch {
            return Err(RequestError::InvalidState);
        }
        self.connected = false;
        for entry in &mut self.entries {
            let Some(record) = entry.as_mut() else {
                continue;
            };
            if matches!(
                record.state,
                InboundRequestState::Received
                    | InboundRequestState::Validated
                    | InboundRequestState::Prepared
            ) {
                record.state = InboundRequestState::Cancelled;
                if let Ok(Some(response)) = Self::cancelled_response_for(record) {
                    Self::set_response(record, response);
                }
            }
        }
        Ok(())
    }
}

impl Default for InboundRequestLedger {
    fn default() -> Self {
        Self::new()
    }
}

/// Maximum retained service registry records in one epoch.
pub const MAX_SERVICE_RECORDS: usize = 64;
/// Maximum retained component registry records in one epoch.
pub const MAX_COMPONENT_RECORDS: usize = 64;
/// Maximum retained resource grant records in one epoch.
pub const MAX_GRANT_RECORDS: usize = 64;
/// Maximum retained revoke-before-grant tombstones in one epoch.
pub const MAX_PRE_REVOKE_TOMBSTONES: usize = 64;

/// Eligibility of an observed service or component grant target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GranteeEligibility {
    /// The lifecycle record is current and may receive a new grant.
    Eligible,
    /// The identity is known but currently cannot receive a grant.
    Ineligible,
    /// Same-epoch reconnect requires an explicit lifecycle observation.
    RevalidationRequired,
    /// The lifecycle state is uncertain and requires reconciliation.
    ReconciliationRequired,
    /// The identity was removed and must not be silently reused.
    Removed,
}

/// Bounded observed grantee entry used when the authority does not own the
/// corresponding lifecycle registry locally.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GrantGranteeEntry {
    id: u64,
    binding: OperationalSessionBinding,
    eligibility: GranteeEligibility,
    generation: u64,
}

/// Opaque service lifecycle evidence emitted by the owning registry.
///
/// The fields are intentionally private: callers cannot edit a copied
/// `ServiceRecord` and present it as fresh lifecycle evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceGranteeSnapshot {
    service_id: ServiceId,
    binding: OperationalSessionBinding,
    state: ServiceRegistryState,
    discoverable: bool,
    generation: u64,
}

/// Opaque component lifecycle evidence emitted by the owning registry.
///
/// The fields are intentionally private: callers cannot edit a copied
/// `ComponentRecord` and present it as fresh lifecycle evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentGranteeSnapshot {
    component_instance_id: ComponentInstanceId,
    binding: OperationalSessionBinding,
    state: ComponentRegistryState,
    observed_state: Option<ComponentState>,
    generation: u64,
}

impl ServiceGranteeSnapshot {
    fn from_record(record: ServiceRecord) -> Self {
        Self {
            service_id: record.service_id,
            binding: record.binding,
            state: record.state,
            discoverable: record.discoverable,
            generation: record.request_key.request_id,
        }
    }
}

impl ComponentGranteeSnapshot {
    fn from_record(record: ComponentRecord) -> Self {
        Self {
            component_instance_id: record.component_instance_id,
            binding: record.binding,
            state: record.state,
            observed_state: record.observed_state,
            generation: record.request_key.request_id,
        }
    }
}

/// Bounded resolver for grant targets observed from another lifecycle plane.
/// Service and component capacities are independent.
#[derive(Clone, Copy)]
pub struct GrantGranteeMirror {
    services: [Option<GrantGranteeEntry>; MAX_SERVICE_RECORDS],
    components: [Option<GrantGranteeEntry>; MAX_COMPONENT_RECORDS],
}

impl GrantGranteeMirror {
    /// Creates an empty bounded mirror.
    pub const fn new() -> Self {
        Self {
            services: [None; MAX_SERVICE_RECORDS],
            components: [None; MAX_COMPONENT_RECORDS],
        }
    }

    fn entries_mut(&mut self, kind: ResourceGranteeKind) -> &mut [Option<GrantGranteeEntry>] {
        match kind {
            ResourceGranteeKind::Service => &mut self.services,
            ResourceGranteeKind::Component | ResourceGranteeKind::GuestSession => {
                &mut self.components
            }
        }
    }

    fn entries(&self, kind: ResourceGranteeKind) -> &[Option<GrantGranteeEntry>] {
        match kind {
            ResourceGranteeKind::Service => &self.services,
            ResourceGranteeKind::Component | ResourceGranteeKind::GuestSession => &self.components,
        }
    }

    fn observe(
        &mut self,
        kind: ResourceGranteeKind,
        id: u64,
        binding: OperationalSessionBinding,
        eligibility: GranteeEligibility,
        generation: u64,
        explicit_revalidation: bool,
    ) -> Result<(), RequestError> {
        let entries = self.entries_mut(kind);
        if let Some(entry) = entries.iter_mut().flatten().find(|entry| entry.id == id) {
            if entry.binding != binding {
                return Err(RequestError::BindingMismatch);
            }
            if generation < entry.generation {
                return Err(RequestError::RequestConflict);
            }
            if entry.eligibility == GranteeEligibility::Removed {
                if eligibility != GranteeEligibility::Removed {
                    return Err(RequestError::RequestConflict);
                }
            } else if entry.eligibility == GranteeEligibility::Ineligible {
                if eligibility != GranteeEligibility::Ineligible
                    && eligibility != GranteeEligibility::Removed
                {
                    return Err(RequestError::RequestConflict);
                }
            } else if matches!(
                entry.eligibility,
                GranteeEligibility::RevalidationRequired
                    | GranteeEligibility::ReconciliationRequired
            ) && eligibility == GranteeEligibility::Eligible
                && !explicit_revalidation
            {
                return Err(RequestError::InvalidState);
            }
            entry.eligibility = eligibility;
            entry.generation = generation;
            return Ok(());
        }
        let slot = entries
            .iter_mut()
            .find(|entry| entry.is_none())
            .ok_or(RequestError::ResourceExhausted)?;
        *slot = Some(GrantGranteeEntry {
            id,
            binding,
            eligibility,
            generation,
        });
        Ok(())
    }

    fn same_session(a: OperationalSessionBinding, b: OperationalSessionBinding) -> bool {
        a.epoch == b.epoch
            && a.selected_version == b.selected_version
            && a.selected_features == b.selected_features
            && a.local_role == b.peer_role
            && a.peer_role == b.local_role
            && a.local_instance_id == b.peer_instance_id
            && a.local_session_nonce == b.peer_session_nonce
            && a.peer_instance_id == b.local_instance_id
            && a.peer_session_nonce == b.local_session_nonce
    }

    /// Observes an active, removed, or reconnecting service registration.
    pub fn observe_service(
        &mut self,
        snapshot: ServiceGranteeSnapshot,
        binding: OperationalSessionBinding,
    ) -> Result<(), RequestError> {
        if !Self::same_session(snapshot.binding, binding) {
            return Err(RequestError::BindingMismatch);
        }
        let eligibility = match snapshot.state {
            ServiceRegistryState::Registered if snapshot.discoverable => {
                GranteeEligibility::Eligible
            }
            ServiceRegistryState::RevalidationRequired => GranteeEligibility::RevalidationRequired,
            ServiceRegistryState::Unregistered => GranteeEligibility::Removed,
            _ => GranteeEligibility::Ineligible,
        };
        self.observe(
            ResourceGranteeKind::Service,
            snapshot.service_id.raw(),
            binding,
            eligibility,
            snapshot.generation,
            false,
        )
    }

    /// Observes a running, stopped, or reconciling component.
    pub fn observe_component(
        &mut self,
        snapshot: ComponentGranteeSnapshot,
    ) -> Result<(), RequestError> {
        let eligibility = match (snapshot.state, snapshot.observed_state) {
            (ComponentRegistryState::Running, Some(ComponentState::Running)) => {
                GranteeEligibility::Eligible
            }
            (ComponentRegistryState::ReconciliationRequired, _) => {
                GranteeEligibility::ReconciliationRequired
            }
            (ComponentRegistryState::Stopped, Some(ComponentState::Stopped))
            | (ComponentRegistryState::StartFailed | ComponentRegistryState::StopFailed, _) => {
                GranteeEligibility::Ineligible
            }
            _ => GranteeEligibility::Ineligible,
        };
        self.observe(
            ResourceGranteeKind::Component,
            snapshot.component_instance_id.raw(),
            snapshot.binding,
            eligibility,
            snapshot.generation,
            false,
        )
    }

    fn mark(
        &mut self,
        kind: ResourceGranteeKind,
        id: u64,
        eligibility: GranteeEligibility,
    ) -> Result<(), RequestError> {
        let entries = self.entries_mut(kind);
        let entry = entries
            .iter_mut()
            .flatten()
            .find(|entry| entry.id == id)
            .ok_or(RequestError::UnknownRequest)?;
        if entry.eligibility == GranteeEligibility::Removed
            && eligibility != GranteeEligibility::Removed
        {
            return Ok(());
        }
        if entry.eligibility == GranteeEligibility::Ineligible
            && eligibility != GranteeEligibility::Ineligible
            && eligibility != GranteeEligibility::Removed
        {
            return Ok(());
        }
        entry.eligibility = eligibility;
        Ok(())
    }

    /// Marks a service as permanently unregistered.
    pub fn mark_service_unregistered(&mut self, id: ServiceId) -> Result<(), RequestError> {
        self.mark(
            ResourceGranteeKind::Service,
            id.raw(),
            GranteeEligibility::Removed,
        )
    }

    /// Marks a service as requiring explicit same-epoch revalidation.
    pub fn mark_service_revalidation_required(
        &mut self,
        id: ServiceId,
    ) -> Result<(), RequestError> {
        self.mark(
            ResourceGranteeKind::Service,
            id.raw(),
            GranteeEligibility::RevalidationRequired,
        )
    }

    /// Marks a component as stopped and ineligible for new grants.
    pub fn mark_component_stopped(&mut self, id: ComponentInstanceId) -> Result<(), RequestError> {
        self.mark(
            ResourceGranteeKind::Component,
            id.raw(),
            GranteeEligibility::Ineligible,
        )
    }

    /// Marks a component as requiring explicit reconciliation.
    pub fn mark_component_reconciliation_required(
        &mut self,
        id: ComponentInstanceId,
    ) -> Result<(), RequestError> {
        self.mark(
            ResourceGranteeKind::Component,
            id.raw(),
            GranteeEligibility::ReconciliationRequired,
        )
    }

    /// Makes every observed identity ineligible until a fresh observation.
    pub fn mark_disconnected(&mut self) {
        for entry in self.services.iter_mut().flatten() {
            if entry.eligibility == GranteeEligibility::Eligible {
                entry.eligibility = GranteeEligibility::RevalidationRequired;
            }
        }
        for entry in self.components.iter_mut().flatten() {
            if entry.eligibility == GranteeEligibility::Eligible {
                entry.eligibility = GranteeEligibility::ReconciliationRequired;
            }
        }
    }

    /// Explicitly restores a service's eligibility from a current record.
    pub fn revalidate_service(
        &mut self,
        snapshot: ServiceGranteeSnapshot,
        binding: OperationalSessionBinding,
    ) -> Result<(), RequestError> {
        if !Self::same_session(snapshot.binding, binding) {
            return Err(RequestError::BindingMismatch);
        }
        let eligibility = match snapshot.state {
            ServiceRegistryState::Registered if snapshot.discoverable => {
                GranteeEligibility::Eligible
            }
            ServiceRegistryState::RevalidationRequired => GranteeEligibility::RevalidationRequired,
            ServiceRegistryState::Unregistered => GranteeEligibility::Removed,
            _ => GranteeEligibility::Ineligible,
        };
        self.observe(
            ResourceGranteeKind::Service,
            snapshot.service_id.raw(),
            binding,
            eligibility,
            snapshot.generation,
            true,
        )
    }

    /// Explicitly restores a component's eligibility from a current record.
    pub fn revalidate_component(
        &mut self,
        snapshot: ComponentGranteeSnapshot,
    ) -> Result<(), RequestError> {
        let eligibility = match (snapshot.state, snapshot.observed_state) {
            (ComponentRegistryState::Running, Some(ComponentState::Running)) => {
                GranteeEligibility::Eligible
            }
            (ComponentRegistryState::ReconciliationRequired, _) => {
                GranteeEligibility::ReconciliationRequired
            }
            (ComponentRegistryState::Stopped, Some(ComponentState::Stopped))
            | (ComponentRegistryState::StartFailed | ComponentRegistryState::StopFailed, _) => {
                GranteeEligibility::Ineligible
            }
            _ => GranteeEligibility::Ineligible,
        };
        self.observe(
            ResourceGranteeKind::Component,
            snapshot.component_instance_id.raw(),
            snapshot.binding,
            eligibility,
            snapshot.generation,
            true,
        )
    }

    fn contains(
        &self,
        kind: ResourceGranteeKind,
        id: u64,
        binding: OperationalSessionBinding,
    ) -> bool {
        self.entries(kind).iter().flatten().any(|entry| {
            entry.id == id
                && entry.binding == binding
                && entry.eligibility == GranteeEligibility::Eligible
        })
    }

    /// Returns the current lifecycle eligibility for an observed identity.
    pub fn eligibility(
        &self,
        kind: ResourceGranteeKind,
        id: u64,
        binding: OperationalSessionBinding,
    ) -> Option<GranteeEligibility> {
        self.entries(kind).iter().flatten().find_map(|entry| {
            (entry.id == id && entry.binding == binding).then_some(entry.eligibility)
        })
    }

    /// Clears all observed identities at a new epoch.
    pub const fn reset(&mut self) {
        self.services = [None; MAX_SERVICE_RECORDS];
        self.components = [None; MAX_COMPONENT_RECORDS];
    }
}

impl Default for GrantGranteeMirror {
    fn default() -> Self {
        Self::new()
    }
}

/// Supervisor-side monotonic allocator for grant IDs and resource handles.
#[derive(Clone, Copy)]
pub struct GrantIdentityAllocator {
    next_grant_id: u64,
    next_handle: u64,
}

impl GrantIdentityAllocator {
    /// Creates an allocator at the first valid identity.
    pub const fn new() -> Self {
        Self {
            next_grant_id: 1,
            next_handle: 1,
        }
    }

    /// Allocates a fresh grant ID and resource handle.
    pub fn allocate(&mut self) -> Result<(ResourceGrantId, ResourceHandle), RequestError> {
        let grant_id =
            ResourceGrantId::new(self.next_grant_id).map_err(RequestError::InvalidPayload)?;
        let handle = ResourceHandle::new(self.next_handle).map_err(RequestError::InvalidPayload)?;
        self.next_grant_id = self
            .next_grant_id
            .checked_add(1)
            .ok_or(RequestError::RequestIdExhausted)?;
        self.next_handle = self
            .next_handle
            .checked_add(1)
            .ok_or(RequestError::RequestIdExhausted)?;
        Ok((grant_id, handle))
    }

    /// Reserves externally assembled identities in issuer order.
    pub fn reserve(
        &mut self,
        grant_id: ResourceGrantId,
        handle: ResourceHandle,
    ) -> Result<(), RequestError> {
        if grant_id.raw() < self.next_grant_id || handle.raw() < self.next_handle {
            return Err(RequestError::RequestConflict);
        }
        self.next_grant_id = grant_id
            .raw()
            .checked_add(1)
            .ok_or(RequestError::RequestIdExhausted)?;
        self.next_handle = handle
            .raw()
            .checked_add(1)
            .ok_or(RequestError::RequestIdExhausted)?;
        Ok(())
    }

    /// Resets the allocator for a new epoch.
    pub const fn reset(&mut self) {
        self.next_grant_id = 1;
        self.next_handle = 1;
    }
}

impl Default for GrantIdentityAllocator {
    fn default() -> Self {
        Self::new()
    }
}

/// Resource-grant lifecycle state retained by the bounded grant registry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrantRegistryState {
    /// Grant request is admitted and still cancellable.
    GrantPrepared,
    /// Supervisor decided to send the grant, but no adapter attempt exists.
    GrantCommittedForSend,
    /// Supervisor attempted the adapter send without known acceptance.
    GrantSendAttempted,
    /// Adapter accepted the grant send; peer installation is still unknown.
    GrantSendAccepted,
    /// Grant send is awaiting a validated peer installation response.
    AwaitingInstallAck,
    /// Peer acknowledged installation and the supervisor may treat the grant
    /// as active.
    Active,
    /// A committed grant expired before the first send attempt.
    NotSent,
    /// An attempted grant send has no known delivery outcome.
    DeliveryUnknown,
    /// Authority reference is installed for the current epoch.
    Installed,
    /// Grant was cancelled before installation.
    Cancelled,
    /// Revocation has been prepared but not yet committed.
    RevokePrepared,
    /// Local authority was removed; peer cleanup is not confirmed yet.
    AuthorityRemovedAwaitingCleanup,
    /// Authority was removed and cleanup completed deterministically.
    Revoked,
    /// Authority was removed but physical cleanup is indeterminate.
    RevokeIndeterminate,
    /// Reconnect requires explicit grant reconciliation.
    ReconciliationRequired,
    /// Grant was rejected or failed before installation.
    Failed,
    /// Peer rejected the supervisor grant before it became active.
    Rejected,
    /// Cleanup failed terminally; authority must not be restored automatically.
    TerminalRevokeFailure,
}

/// Explicit same-epoch grant reconciliation result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrantReconciliationOutcome {
    /// Peer confirms the authority is still installed.
    StillInstalled,
    /// Peer confirms the grant is absent.
    Absent,
    /// Peer confirms cleanup/revocation.
    Revoked,
    /// Peer confirms the grant had already been cleaned up.
    AlreadyRevoked,
    /// Peer cannot prove either state.
    Unknown,
    /// Cleanup was confirmed after local authority removal.
    CleanupConfirmed,
    /// Cleanup failed terminally after local authority removal.
    CleanupFailed,
}

/// One bounded resource grant record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantRecord {
    /// Canonical grant descriptor.
    pub descriptor: GrantResourcePayload,
    /// Current grant/revoke state.
    pub state: GrantRegistryState,
    /// Rights actually installed.
    pub accepted_rights: u32,
    /// Request that last changed the record.
    pub request_key: RequestKey,
    /// Session binding under which the identity is valid.
    pub binding: OperationalSessionBinding,
}

impl GrantRecord {
    /// Builds the canonical grant response for this record.
    pub fn grant_response(
        &self,
        status: StatusCode,
    ) -> Result<GrantResourceResponsePayload, RequestError> {
        let grant_state = match status {
            StatusCode::OK => {
                if self.state == GrantRegistryState::Installed {
                    GrantState::Installed
                } else {
                    return Err(RequestError::InvalidTransition);
                }
            }
            StatusCode::CANCELLED => {
                if self.state == GrantRegistryState::Cancelled {
                    GrantState::Cancelled
                } else {
                    return Err(RequestError::InvalidTransition);
                }
            }
            _ if self.state == GrantRegistryState::Failed => GrantState::Rejected,
            _ => return Err(RequestError::InvalidTransition),
        };
        Ok(GrantResourceResponsePayload {
            grant_id: self.descriptor.grant_id,
            resource_handle: self.descriptor.resource_handle,
            accepted_rights: if status == StatusCode::OK {
                self.accepted_rights
            } else {
                0
            },
            grant_state,
            reason_code: 0,
            generation: self.descriptor.generation,
        })
    }

    /// Builds the canonical revoke response for this record.
    pub fn revoke_response(
        &self,
        status: StatusCode,
    ) -> Result<RevokeResourceResponsePayload, RequestError> {
        let result = match status {
            StatusCode::OK if self.state == GrantRegistryState::Revoked => RevokeResult::Revoked,
            StatusCode::TERMINAL_FAILURE
                if self.state == GrantRegistryState::TerminalRevokeFailure =>
            {
                RevokeResult::TerminalFailure
            }
            _ => return Err(RequestError::InvalidTransition),
        };
        Ok(RevokeResourceResponsePayload {
            grant_id: self.descriptor.grant_id,
            resource_handle: self.descriptor.resource_handle,
            result,
            reason_code: 0,
            generation: self.descriptor.generation,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PreRevokeTombstone {
    grant_id: ResourceGrantId,
    resource_handle: ResourceHandle,
    generation: u64,
    binding: OperationalSessionBinding,
}

/// Bounded guest-side resource grant and revocation registry.
#[derive(Clone, Copy)]
pub struct GrantRegistry {
    epoch: u64,
    connected: bool,
    local_role: Role,
    policy_allowed_rights: u32,
    binding: Option<OperationalSessionBinding>,
    entries: [Option<GrantRecord>; MAX_GRANT_RECORDS],
    tombstones: [Option<PreRevokeTombstone>; MAX_PRE_REVOKE_TOMBSTONES],
}

impl GrantRegistry {
    /// Creates an inactive resource registry.
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            connected: false,
            local_role: Role::GuestAgent,
            policy_allowed_rights: ResourceRights::SUPPORTED,
            binding: None,
            entries: [None; MAX_GRANT_RECORDS],
            tombstones: [None; MAX_PRE_REVOKE_TOMBSTONES],
        }
    }

    /// Starts the first resource epoch for a guest session.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        self.start_initial_epoch_for_role(session, Role::GuestAgent)
    }

    /// Starts the first resource epoch for an explicitly selected endpoint role.
    pub(crate) fn start_initial_epoch_for_role(
        &mut self,
        session: &Handshake,
        expected_local_role: Role,
    ) -> Result<(), RequestError> {
        if self.connected || self.epoch != 0 {
            return Err(RequestError::InvalidState);
        }
        let binding = validate_registry_session(
            session,
            expected_local_role,
            session.epoch(),
            None,
            FEATURE_RESOURCE_GRANTS | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.local_role = expected_local_role;
        self.connected = true;
        Ok(())
    }

    /// Resumes the same bound epoch without restoring authority automatically.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        self.resume_same_epoch_for_role(session, Role::GuestAgent)
    }

    /// Resumes the same resource epoch for an explicitly selected endpoint role.
    pub(crate) fn resume_same_epoch_for_role(
        &mut self,
        session: &Handshake,
        expected_local_role: Role,
    ) -> Result<(), RequestError> {
        if self.connected || self.epoch == 0 {
            return Err(RequestError::InvalidState);
        }
        validate_registry_session(
            session,
            expected_local_role,
            self.epoch,
            self.binding,
            FEATURE_RESOURCE_GRANTS | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        self.connected = true;
        Ok(())
    }

    /// Starts a newer epoch and invalidates all old grants and tombstones.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        self.start_new_epoch_for_role(session, Role::GuestAgent)
    }

    /// Starts a newer resource epoch for an explicitly selected endpoint role.
    pub(crate) fn start_new_epoch_for_role(
        &mut self,
        session: &Handshake,
        expected_local_role: Role,
    ) -> Result<(), RequestError> {
        if self.connected {
            return Err(RequestError::InvalidState);
        }
        let binding = validate_registry_session(
            session,
            expected_local_role,
            session.epoch(),
            None,
            FEATURE_RESOURCE_GRANTS | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        if binding.epoch <= self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.local_role = expected_local_role;
        self.entries = [None; MAX_GRANT_RECORDS];
        self.tombstones = [None; MAX_PRE_REVOKE_TOMBSTONES];
        self.connected = true;
        Ok(())
    }

    fn first_free(&self) -> Option<usize> {
        self.entries.iter().position(Option::is_none)
    }

    fn first_free_tombstone(&self) -> Option<usize> {
        self.tombstones.iter().position(Option::is_none)
    }

    /// Restricts the rights this policy may install for future grants.
    pub fn set_policy_allowed_rights(&mut self, rights: u32) -> Result<(), RequestError> {
        if rights == 0 || rights & !ResourceRights::SUPPORTED != 0 {
            return Err(RequestError::InvalidPayload(PayloadError::InvalidRights));
        }
        if self.entries.iter().flatten().any(|record| {
            matches!(
                record.state,
                GrantRegistryState::Installed
                    | GrantRegistryState::Active
                    | GrantRegistryState::ReconciliationRequired
                    | GrantRegistryState::AuthorityRemovedAwaitingCleanup
                    | GrantRegistryState::RevokeIndeterminate
            )
        }) {
            return Err(RequestError::InvalidState);
        }
        self.policy_allowed_rights = rights;
        Ok(())
    }

    /// Returns the configured grant policy rights.
    pub const fn policy_allowed_rights(&self) -> u32 {
        self.policy_allowed_rights
    }

    fn find(&self, grant_id: ResourceGrantId) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|record| record.descriptor.grant_id == grant_id))
    }

    fn tombstone_matches(&self, payload: GrantResourcePayload) -> bool {
        self.tombstones.iter().flatten().any(|tombstone| {
            tombstone.grant_id == payload.grant_id
                && tombstone.resource_handle == payload.resource_handle
                && tombstone.generation == payload.generation
                && Some(tombstone.binding) == self.binding
        })
    }

    pub(crate) fn has_pre_revoke_tombstone(&self, payload: GrantResourcePayload) -> bool {
        self.tombstone_matches(payload)
    }

    pub(crate) fn has_active_grant(&self, kind: ResourceGranteeKind, grantee_id: u64) -> bool {
        self.entries.iter().flatten().any(|record| {
            record.descriptor.grantee_kind == kind
                && record.descriptor.grantee_id == grantee_id
                && matches!(
                    record.state,
                    GrantRegistryState::Installed
                        | GrantRegistryState::Active
                        | GrantRegistryState::ReconciliationRequired
                        | GrantRegistryState::RevokePrepared
                        | GrantRegistryState::AuthorityRemovedAwaitingCleanup
                        | GrantRegistryState::RevokeIndeterminate
                        | GrantRegistryState::TerminalRevokeFailure
                )
        })
    }

    /// Prepares a grant without installing authority.
    pub(crate) fn prepare_grant(
        &mut self,
        request_key: RequestKey,
        payload: GrantResourcePayload,
    ) -> Result<(RegistryDisposition, GrantRecord), RequestError> {
        if !self.connected || request_key.epoch != self.epoch {
            return Err(RequestError::InvalidState);
        }
        payload.validate().map_err(RequestError::InvalidPayload)?;
        let binding = self.binding.ok_or(RequestError::BindingMismatch)?;
        if let Some(index) = self.find(payload.grant_id) {
            let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
            if record.descriptor != payload {
                return Err(RequestError::RequestConflict);
            }
            return Ok((RegistryDisposition::AlreadyPresent, record));
        }
        if self.tombstone_matches(payload) {
            let record = GrantRecord {
                descriptor: payload,
                state: GrantRegistryState::Cancelled,
                accepted_rights: 0,
                request_key,
                binding,
            };
            let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
            self.entries[index] = Some(record);
            return Ok((RegistryDisposition::AlreadyPresent, record));
        }
        if let Some(index) = self.entries.iter().position(|entry| {
            entry.is_some_and(|record| record.descriptor.resource_handle == payload.resource_handle)
        }) {
            let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
            return Err(if record.descriptor == payload {
                RequestError::InvalidTransition
            } else {
                RequestError::RequestConflict
            });
        }
        let record = GrantRecord {
            descriptor: payload,
            state: GrantRegistryState::GrantPrepared,
            accepted_rights: 0,
            request_key,
            binding,
        };
        let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
        self.entries[index] = Some(record);
        Ok((RegistryDisposition::Prepared, record))
    }

    /// Commits installation of a prepared grant.
    pub(crate) fn commit_grant(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantPrepared {
            return Err(RequestError::InvalidTransition);
        }
        if record.accepted_rights == 0 {
            return Err(RequestError::InvalidStatus);
        }
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = GrantRegistryState::Installed;
        Ok(*record)
    }

    /// Commits a supervisor grant for sending without claiming peer install.
    pub(crate) fn commit_grant_for_send(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected || self.local_role != Role::Supervisor {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantPrepared || record.accepted_rights == 0 {
            return Err(RequestError::InvalidTransition);
        }
        record.state = GrantRegistryState::GrantCommittedForSend;
        Ok(*record)
    }

    /// Records a supervisor adapter send attempt without implying acceptance.
    pub(crate) fn mark_supervisor_send_attempted(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected || self.local_role != Role::Supervisor {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantCommittedForSend {
            return Err(RequestError::InvalidTransition);
        }
        record.state = GrantRegistryState::GrantSendAttempted;
        Ok(*record)
    }

    /// Records adapter acceptance while peer installation remains unknown.
    pub(crate) fn mark_supervisor_send_accepted(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected || self.local_role != Role::Supervisor {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantSendAttempted {
            return Err(RequestError::InvalidTransition);
        }
        record.state = GrantRegistryState::GrantSendAccepted;
        Ok(*record)
    }

    /// Marks an accepted grant as awaiting its install acknowledgement.
    pub(crate) fn mark_supervisor_pending(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected || self.local_role != Role::Supervisor {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantSendAccepted {
            return Err(RequestError::InvalidTransition);
        }
        record.state = GrantRegistryState::AwaitingInstallAck;
        Ok(*record)
    }

    /// Completes a supervisor grant only from a send/acknowledgement state.
    pub(crate) fn complete_supervisor_grant(
        &mut self,
        grant_id: ResourceGrantId,
        status: StatusCode,
        accepted_rights: u32,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected || self.local_role != Role::Supervisor {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        match status {
            StatusCode::OK => {
                if !matches!(
                    record.state,
                    GrantRegistryState::GrantSendAccepted | GrantRegistryState::AwaitingInstallAck
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                if accepted_rights == 0
                    || accepted_rights & !record.descriptor.requested_rights != 0
                    || accepted_rights & !self.policy_allowed_rights != 0
                {
                    return Err(RequestError::InvalidStatus);
                }
                record.accepted_rights = accepted_rights;
                record.state = GrantRegistryState::Active;
            }
            StatusCode::CANCELLED => {
                if record.state != GrantRegistryState::GrantPrepared {
                    return Err(RequestError::TooLateForRegistry);
                }
                record.accepted_rights = 0;
                record.state = GrantRegistryState::Cancelled;
            }
            _ => {
                if !matches!(
                    record.state,
                    GrantRegistryState::GrantSendAccepted | GrantRegistryState::AwaitingInstallAck
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                record.accepted_rights = 0;
                record.state = GrantRegistryState::Rejected;
            }
        }
        Ok(*record)
    }

    /// Records a committed grant that expired before any adapter attempt.
    pub(crate) fn mark_grant_not_sent(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<(), RequestError> {
        let Some(index) = self.find(grant_id) else {
            return Ok(());
        };
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state == GrantRegistryState::GrantCommittedForSend {
            record.state = GrantRegistryState::NotSent;
            record.accepted_rights = 0;
        }
        Ok(())
    }

    /// Records whether an accepted grant has a remote reconciliation outcome.
    pub(crate) fn mark_supervisor_delivery_unknown(
        &mut self,
        grant_id: ResourceGrantId,
        accepted: bool,
    ) -> Result<(), RequestError> {
        let Some(index) = self.find(grant_id) else {
            return Ok(());
        };
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if accepted {
            if matches!(
                record.state,
                GrantRegistryState::GrantSendAccepted | GrantRegistryState::AwaitingInstallAck
            ) {
                record.state = GrantRegistryState::ReconciliationRequired;
                record.accepted_rights = 0;
            }
        } else if record.state == GrantRegistryState::GrantSendAttempted {
            record.state = GrantRegistryState::DeliveryUnknown;
            record.accepted_rights = 0;
        }
        Ok(())
    }

    /// Selects the actual rights before the install commit point.
    pub(crate) fn select_grant_rights(
        &mut self,
        grant_id: ResourceGrantId,
        accepted_rights: u32,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantPrepared {
            return Err(RequestError::InvalidTransition);
        }
        if accepted_rights == 0
            || accepted_rights & !record.descriptor.requested_rights != 0
            || accepted_rights & !self.policy_allowed_rights != 0
        {
            return Err(RequestError::InvalidStatus);
        }
        record.accepted_rights = accepted_rights;
        Ok(*record)
    }

    /// Cancels a prepared grant before installation.
    pub(crate) fn cancel_grant(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::GrantPrepared {
            return Err(RequestError::TooLateForRegistry);
        }
        record.state = GrantRegistryState::Cancelled;
        record.accepted_rights = 0;
        Ok(*record)
    }

    pub(crate) fn complete_grant(
        &mut self,
        grant_id: ResourceGrantId,
        status: StatusCode,
        accepted_rights: u32,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        match status {
            StatusCode::OK => {
                if record.state != GrantRegistryState::Installed {
                    return Err(RequestError::InvalidTransition);
                }
                if accepted_rights == 0
                    || accepted_rights & !record.descriptor.requested_rights != 0
                    || accepted_rights & !self.policy_allowed_rights != 0
                {
                    return Err(RequestError::InvalidStatus);
                }
                record.state = if self.local_role == Role::Supervisor {
                    GrantRegistryState::Active
                } else {
                    GrantRegistryState::Installed
                };
                record.accepted_rights = accepted_rights;
            }
            StatusCode::CANCELLED => {
                if record.state != GrantRegistryState::GrantPrepared {
                    return Err(RequestError::TooLateForRegistry);
                }
                record.state = GrantRegistryState::Cancelled;
                record.accepted_rights = 0;
            }
            _ => {
                if record.state != GrantRegistryState::Installed {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::Failed;
                record.accepted_rights = 0;
            }
        }
        Ok(*record)
    }

    /// Prepares a supervisor-authoritative revoke. Unknown grants retain a
    /// tombstone so a later grant with the same identity cannot be installed.
    pub(crate) fn prepare_revoke(
        &mut self,
        request_key: RequestKey,
        payload: RevokeResourcePayload,
    ) -> Result<Option<GrantRecord>, RequestError> {
        if !self.connected || request_key.epoch != self.epoch {
            return Err(RequestError::InvalidState);
        }
        payload.validate().map_err(RequestError::InvalidPayload)?;
        let binding = self.binding.ok_or(RequestError::BindingMismatch)?;
        let Some(index) = self.find(payload.grant_id) else {
            let index = self
                .tombstones
                .iter()
                .position(|entry| {
                    entry.is_some_and(|tombstone| tombstone.grant_id == payload.grant_id)
                })
                .or_else(|| self.first_free_tombstone())
                .ok_or(RequestError::ResourceExhausted)?;
            if let Some(existing) = self.tombstones[index] {
                if existing.resource_handle != payload.resource_handle
                    || existing.generation != payload.generation
                    || existing.binding != binding
                {
                    return Err(RequestError::RequestConflict);
                }
            } else {
                self.tombstones[index] = Some(PreRevokeTombstone {
                    grant_id: payload.grant_id,
                    resource_handle: payload.resource_handle,
                    generation: payload.generation,
                    binding,
                });
            }
            return Ok(None);
        };
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if record.descriptor.resource_handle != payload.resource_handle
            || record.descriptor.generation != payload.generation
            || record.binding != binding
        {
            return Err(RequestError::RequestConflict);
        }
        if matches!(
            record.state,
            GrantRegistryState::Revoked
                | GrantRegistryState::AuthorityRemovedAwaitingCleanup
                | GrantRegistryState::RevokeIndeterminate
                | GrantRegistryState::TerminalRevokeFailure
        ) {
            return Ok(Some(record));
        }
        if !matches!(
            record.state,
            GrantRegistryState::Installed | GrantRegistryState::Active
        ) {
            return Err(RequestError::InvalidTransition);
        }
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = GrantRegistryState::RevokePrepared;
        record.request_key = request_key;
        Ok(Some(*record))
    }

    /// Commits local authority removal. It cannot be cancelled or rolled back.
    pub(crate) fn commit_revoke(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<Option<GrantRecord>, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let Some(index) = self.find(grant_id) else {
            return Ok(None);
        };
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if matches!(
            record.state,
            GrantRegistryState::Revoked
                | GrantRegistryState::AuthorityRemovedAwaitingCleanup
                | GrantRegistryState::RevokeIndeterminate
                | GrantRegistryState::TerminalRevokeFailure
        ) {
            return Ok(Some(*record));
        }
        if record.state != GrantRegistryState::RevokePrepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = GrantRegistryState::Revoked;
        record.accepted_rights = 0;
        Ok(Some(*record))
    }

    /// Rolls back only a revoke preparation that has not crossed authority
    /// removal; no committed revoke may use this path.
    pub(crate) fn cancel_revoke_precommit(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<(), RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != GrantRegistryState::RevokePrepared {
            return Err(RequestError::TooLateForRegistry);
        }
        record.state = if self.local_role == Role::Supervisor {
            GrantRegistryState::Active
        } else {
            GrantRegistryState::Installed
        };
        Ok(())
    }

    /// Commits supervisor authority removal before the revoke request is sent.
    pub(crate) fn commit_authority_revoke(
        &mut self,
        grant_id: ResourceGrantId,
    ) -> Result<Option<GrantRecord>, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let Some(index) = self.find(grant_id) else {
            return Ok(None);
        };
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if matches!(
            record.state,
            GrantRegistryState::AuthorityRemovedAwaitingCleanup
                | GrantRegistryState::Revoked
                | GrantRegistryState::RevokeIndeterminate
                | GrantRegistryState::TerminalRevokeFailure
        ) {
            return Ok(Some(*record));
        }
        if record.state != GrantRegistryState::RevokePrepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = GrantRegistryState::AuthorityRemovedAwaitingCleanup;
        record.accepted_rights = 0;
        Ok(Some(*record))
    }

    /// Applies a peer cleanup result without ever restoring authority.
    pub(crate) fn complete_revoke(
        &mut self,
        grant_id: ResourceGrantId,
        result: RevokeResult,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find(grant_id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state == GrantRegistryState::TerminalRevokeFailure {
            return Ok(*record);
        }
        match result {
            RevokeResult::Revoked | RevokeResult::AlreadyRevoked => {
                if !matches!(
                    record.state,
                    GrantRegistryState::AuthorityRemovedAwaitingCleanup
                        | GrantRegistryState::RevokeIndeterminate
                        | GrantRegistryState::Revoked
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::Revoked;
                record.accepted_rights = 0;
            }
            RevokeResult::UnknownGrant | RevokeResult::Conflict => {
                if !matches!(
                    record.state,
                    GrantRegistryState::AuthorityRemovedAwaitingCleanup
                        | GrantRegistryState::RevokeIndeterminate
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::RevokeIndeterminate;
                record.accepted_rights = 0;
            }
            RevokeResult::TerminalFailure => {
                if !matches!(
                    record.state,
                    GrantRegistryState::AuthorityRemovedAwaitingCleanup
                        | GrantRegistryState::RevokeIndeterminate
                        | GrantRegistryState::TerminalRevokeFailure
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::TerminalRevokeFailure;
                record.accepted_rights = 0;
            }
        }
        Ok(*record)
    }

    fn mark_revoke_indeterminate(&mut self, grant_id: ResourceGrantId) -> Result<(), RequestError> {
        let Some(index) = self.find(grant_id) else {
            return Ok(());
        };
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if matches!(
            record.state,
            GrantRegistryState::AuthorityRemovedAwaitingCleanup
                | GrantRegistryState::RevokePrepared
        ) {
            record.state = GrantRegistryState::RevokeIndeterminate;
            record.accepted_rights = 0;
        }
        Ok(())
    }

    fn cancel_unsent_grant(&mut self, grant_id: ResourceGrantId) -> Result<(), RequestError> {
        let Some(index) = self.find(grant_id) else {
            return Ok(());
        };
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state == GrantRegistryState::GrantPrepared {
            record.state = GrantRegistryState::Cancelled;
            record.accepted_rights = 0;
        }
        Ok(())
    }

    /// Reconciles a retained grant only after exact descriptor and binding checks.
    pub fn reconcile(
        &mut self,
        payload: GrantResourcePayload,
        accepted_rights: u32,
        outcome: GrantReconciliationOutcome,
    ) -> Result<GrantRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        payload.validate().map_err(RequestError::InvalidPayload)?;
        let index = self
            .find(payload.grant_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.descriptor != payload || Some(record.binding) != self.binding {
            return Err(RequestError::RequestConflict);
        }
        match outcome {
            GrantReconciliationOutcome::StillInstalled => {
                if record.state != GrantRegistryState::ReconciliationRequired {
                    return Err(RequestError::InvalidTransition);
                }
                if accepted_rights == 0
                    || accepted_rights & !record.descriptor.requested_rights != 0
                    || accepted_rights & !self.policy_allowed_rights != 0
                {
                    return Err(RequestError::InvalidStatus);
                }
                record.state = GrantRegistryState::Installed;
                record.accepted_rights = accepted_rights;
            }
            GrantReconciliationOutcome::Absent => {
                if record.state != GrantRegistryState::ReconciliationRequired {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::Failed;
                record.accepted_rights = 0;
            }
            GrantReconciliationOutcome::Unknown => {
                if record.state != GrantRegistryState::ReconciliationRequired {
                    return Err(RequestError::InvalidTransition);
                }
            }
            GrantReconciliationOutcome::Revoked
            | GrantReconciliationOutcome::AlreadyRevoked
            | GrantReconciliationOutcome::CleanupConfirmed => {
                if !matches!(
                    record.state,
                    GrantRegistryState::ReconciliationRequired
                        | GrantRegistryState::RevokeIndeterminate
                        | GrantRegistryState::AuthorityRemovedAwaitingCleanup
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::Revoked;
                record.accepted_rights = 0;
            }
            GrantReconciliationOutcome::CleanupFailed => {
                if !matches!(
                    record.state,
                    GrantRegistryState::RevokeIndeterminate
                        | GrantRegistryState::AuthorityRemovedAwaitingCleanup
                ) {
                    return Err(RequestError::InvalidTransition);
                }
                record.state = GrantRegistryState::TerminalRevokeFailure;
                record.accepted_rights = 0;
            }
        }
        Ok(*record)
    }

    /// Records deterministic disconnect reconciliation without replaying grants.
    pub(crate) fn on_disconnect(&mut self) -> Result<(), RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        self.connected = false;
        for entry in &mut self.entries {
            let Some(record) = entry.as_mut() else {
                continue;
            };
            match record.state {
                GrantRegistryState::GrantPrepared => {
                    record.state = GrantRegistryState::Cancelled;
                    record.accepted_rights = 0;
                }
                GrantRegistryState::GrantCommittedForSend => {
                    record.state = GrantRegistryState::NotSent;
                    record.accepted_rights = 0;
                }
                GrantRegistryState::GrantSendAttempted => {
                    record.state = GrantRegistryState::DeliveryUnknown;
                    record.accepted_rights = 0;
                }
                GrantRegistryState::GrantSendAccepted
                | GrantRegistryState::AwaitingInstallAck
                | GrantRegistryState::Active => {
                    record.state = GrantRegistryState::ReconciliationRequired;
                    record.accepted_rights = 0;
                }
                GrantRegistryState::RevokePrepared => {
                    record.state = if self.local_role == Role::Supervisor {
                        GrantRegistryState::Active
                    } else {
                        GrantRegistryState::Installed
                    };
                }
                GrantRegistryState::AuthorityRemovedAwaitingCleanup => {
                    record.state = GrantRegistryState::RevokeIndeterminate;
                    record.accepted_rights = 0;
                }
                GrantRegistryState::Installed => {
                    record.state = GrantRegistryState::ReconciliationRequired;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Returns a retained grant record.
    pub fn get(&self, grant_id: ResourceGrantId) -> Option<GrantRecord> {
        self.find(grant_id).and_then(|index| self.entries[index])
    }
}

impl Default for GrantRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Service registry lifecycle, separate from request terminality.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceRegistryState {
    /// Descriptor has been accepted but is not discoverable.
    RegisterPrepared,
    /// Descriptor is committed and discoverable for the current binding.
    Registered,
    /// Same-epoch reconnect requires explicit revalidation.
    RevalidationRequired,
    /// Same-epoch revalidation is prepared but not yet committed.
    RevalidationPrepared,
    /// Removal is prepared but not committed.
    UnregisterPrepared,
    /// Service ID is terminally unregistered.
    Unregistered,
    /// Registration or removal reached terminal failure.
    Failed,
}

/// One bounded service registry record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ServiceRecord {
    /// Guest registration key.
    pub registration_key: ServiceRegistrationKey,
    /// Supervisor-issued service identity.
    pub service_id: ServiceId,
    /// Canonical service descriptor.
    pub descriptor: RegisterServicePayload,
    /// Registry state.
    pub state: ServiceRegistryState,
    /// Whether discovery may return this service.
    pub discoverable: bool,
    /// Request that last changed this record.
    pub request_key: RequestKey,
    /// Session binding under which the service identity is valid.
    pub binding: OperationalSessionBinding,
    previous_state: Option<ServiceRegistryState>,
}

impl ServiceRecord {
    /// Builds the canonical registration response from retained descriptor data.
    pub fn registration_response(
        &self,
        status: StatusCode,
    ) -> Result<RegisterServiceResponsePayload, RequestError> {
        let state = match status {
            StatusCode::OK if self.state == ServiceRegistryState::Registered => {
                RegistrationState::Registered
            }
            StatusCode::CANCELLED if self.state == ServiceRegistryState::Failed => {
                RegistrationState::Cancelled
            }
            _ if self.state == ServiceRegistryState::Failed => RegistrationState::Failed,
            _ => return Err(RequestError::InvalidTransition),
        };
        Ok(RegisterServiceResponsePayload {
            registration_key: self.registration_key,
            service_id: if matches!(
                self.state,
                ServiceRegistryState::RegisterPrepared | ServiceRegistryState::Failed
            ) && status == StatusCode::CANCELLED
            {
                OptionalServiceId::new(0).map_err(RequestError::InvalidPayload)?
            } else {
                self.service_id.into()
            },
            accepted_interface_major: self.descriptor.interface_major,
            accepted_interface_minor: self.descriptor.interface_minor,
            accepted_features: 0,
            registration_state: state,
        })
    }

    /// Builds the canonical unregister response from retained identity data.
    pub fn unregister_response(
        &self,
        status: StatusCode,
    ) -> Result<UnregisterServiceResponsePayload, RequestError> {
        let state = if status == StatusCode::OK && self.state == ServiceRegistryState::Unregistered
        {
            RegistrationState::Unregistered
        } else if status == StatusCode::CANCELLED {
            self.previous_state
                .map_or(RegistrationState::Registered, |value| match value {
                    ServiceRegistryState::RevalidationRequired => {
                        RegistrationState::RevalidationRequired
                    }
                    _ => RegistrationState::Registered,
                })
        } else if self.state == ServiceRegistryState::Failed {
            RegistrationState::Failed
        } else if self.state == ServiceRegistryState::Registered {
            RegistrationState::Registered
        } else {
            return Err(RequestError::InvalidTransition);
        };
        Ok(UnregisterServiceResponsePayload {
            service_id: self.service_id,
            registration_key: self.registration_key,
            registration_state: state,
        })
    }
}

/// Registry operation result classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RegistryDisposition {
    /// A new bounded record was prepared.
    Prepared,
    /// An identical operation confirmed an existing record.
    DuplicateIdentical,
    /// An identical registration key/service ID already exists.
    AlreadyPresent,
}

fn validate_registry_session(
    session: &Handshake,
    expected_local_role: Role,
    expected_epoch: u64,
    expected_binding: Option<OperationalSessionBinding>,
    feature: u64,
) -> Result<OperationalSessionBinding, RequestError> {
    let binding = session
        .operational_binding()
        .map_err(|_| RequestError::InvalidState)?;
    if binding.epoch != expected_epoch
        || binding.local_role != expected_local_role
        || binding.peer_role == expected_local_role
    {
        return Err(RequestError::WrongEndpoint);
    }
    if binding.selected_features & feature != feature {
        return Err(RequestError::FeatureNotNegotiated);
    }
    validate_feature_set(binding.selected_version(), binding.selected_features())
        .map_err(RequestError::InvalidPayload)?;
    if let Some(previous) = expected_binding {
        if previous != binding {
            return Err(RequestError::BindingMismatch);
        }
    }
    Ok(binding)
}

/// Bounded supervisor-owned service registry.
#[derive(Clone, Copy)]
pub struct ServiceRegistry {
    epoch: u64,
    connected: bool,
    next_service_id: u64,
    binding: Option<OperationalSessionBinding>,
    entries: [Option<ServiceRecord>; MAX_SERVICE_RECORDS],
}

impl ServiceRegistry {
    /// Creates an inactive empty registry.
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            connected: false,
            next_service_id: 1,
            binding: None,
            entries: [None; MAX_SERVICE_RECORDS],
        }
    }

    /// Starts the first supervisor service epoch.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch != 0 {
            return Err(RequestError::InvalidState);
        }
        let binding = validate_registry_session(
            session,
            Role::Supervisor,
            session.epoch(),
            None,
            FEATURE_SERVICE_REGISTRY | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.connected = true;
        Ok(())
    }

    /// Resumes the same binding without restoring discoverability.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch == 0 {
            return Err(RequestError::InvalidState);
        }
        validate_registry_session(
            session,
            Role::Supervisor,
            self.epoch,
            self.binding,
            FEATURE_SERVICE_REGISTRY | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        self.connected = true;
        Ok(())
    }

    /// Starts a newer epoch and invalidates all previous service identities.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected {
            return Err(RequestError::InvalidState);
        }
        let binding = validate_registry_session(
            session,
            Role::Supervisor,
            session.epoch(),
            None,
            FEATURE_SERVICE_REGISTRY | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        if binding.epoch <= self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.next_service_id = 1;
        self.entries = [None; MAX_SERVICE_RECORDS];
        self.connected = true;
        Ok(())
    }

    fn first_free(&self) -> Option<usize> {
        self.entries.iter().position(Option::is_none)
    }

    fn find_key(&self, key: ServiceRegistrationKey) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|value| value.registration_key == key))
    }

    fn find_service(&self, service_id: ServiceId) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|value| value.service_id == service_id))
    }

    fn allocate_service_id(&mut self) -> Result<ServiceId, RequestError> {
        if self.next_service_id == 0 || self.next_service_id == u64::MAX {
            return Err(RequestError::RequestIdExhausted);
        }
        let id = ServiceId::new(self.next_service_id).map_err(RequestError::InvalidPayload)?;
        self.next_service_id = self
            .next_service_id
            .checked_add(1)
            .ok_or(RequestError::RequestIdExhausted)?;
        Ok(id)
    }

    /// Prepares a registration and reserves its non-reusable service ID.
    pub(crate) fn prepare_register(
        &mut self,
        request_key: RequestKey,
        descriptor: RegisterServicePayload,
    ) -> Result<(RegistryDisposition, ServiceRecord), RequestError> {
        if !self.connected || request_key.epoch != self.epoch {
            return Err(RequestError::InvalidState);
        }
        descriptor
            .validate()
            .map_err(RequestError::InvalidPayload)?;
        if let Some(index) = self.find_key(descriptor.registration_key) {
            let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
            if record.descriptor != descriptor {
                return Err(RequestError::RequestConflict);
            }
            if record.state == ServiceRegistryState::RevalidationRequired {
                let record = self.entries[index]
                    .as_mut()
                    .ok_or(RequestError::UnknownRequest)?;
                record.previous_state = Some(ServiceRegistryState::RevalidationRequired);
                record.request_key = request_key;
                record.state = ServiceRegistryState::RevalidationPrepared;
                record.discoverable = false;
                return Ok((RegistryDisposition::Prepared, *record));
            }
            if matches!(
                record.state,
                ServiceRegistryState::Registered | ServiceRegistryState::UnregisterPrepared
            ) {
                return Ok((RegistryDisposition::AlreadyPresent, record));
            }
            return Err(RequestError::InvalidTransition);
        }
        let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
        let service_id = self.allocate_service_id()?;
        let record = ServiceRecord {
            registration_key: descriptor.registration_key,
            service_id,
            descriptor,
            state: ServiceRegistryState::RegisterPrepared,
            discoverable: false,
            request_key,
            binding: self.binding.ok_or(RequestError::BindingMismatch)?,
            previous_state: None,
        };
        self.entries[index] = Some(record);
        Ok((RegistryDisposition::Prepared, record))
    }

    /// Commits a prepared registration and makes it discoverable.
    pub(crate) fn commit_register(
        &mut self,
        registration_key: ServiceRegistrationKey,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_key(registration_key)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
        if !matches!(
            record.state,
            ServiceRegistryState::RegisterPrepared | ServiceRegistryState::RevalidationPrepared
        ) {
            return Err(RequestError::InvalidTransition);
        }
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        record.state = ServiceRegistryState::Registered;
        record.discoverable = true;
        record.previous_state = None;
        Ok(*record)
    }

    /// Cancels a prepared registration without publishing it.
    pub(crate) fn cancel_register(
        &mut self,
        registration_key: ServiceRegistrationKey,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_key(registration_key)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if !matches!(
            record.state,
            ServiceRegistryState::RegisterPrepared | ServiceRegistryState::RevalidationPrepared
        ) {
            return Err(RequestError::TooLateForRegistry);
        }
        record.state = if record.previous_state == Some(ServiceRegistryState::RevalidationRequired)
        {
            ServiceRegistryState::RevalidationRequired
        } else {
            ServiceRegistryState::Failed
        };
        record.discoverable = false;
        record.previous_state = None;
        Ok(*record)
    }

    /// Prepares removal of a currently registered service.
    pub(crate) fn prepare_unregister(
        &mut self,
        request_key: RequestKey,
        payload: UnregisterServicePayload,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        payload.validate().map_err(RequestError::InvalidPayload)?;
        let index = self
            .find_service(payload.service_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.registration_key != payload.registration_key {
            return Err(RequestError::RequestConflict);
        }
        if record.state == ServiceRegistryState::Unregistered {
            return Ok(*record);
        }
        if !matches!(
            record.state,
            ServiceRegistryState::Registered | ServiceRegistryState::RevalidationRequired
        ) {
            return Err(RequestError::InvalidTransition);
        }
        record.previous_state = Some(record.state);
        record.request_key = request_key;
        record.state = ServiceRegistryState::UnregisterPrepared;
        record.discoverable = true;
        Ok(*record)
    }

    /// Commits unregister and permanently retires the service ID.
    pub(crate) fn commit_unregister(
        &mut self,
        service_id: ServiceId,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_service(service_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ServiceRegistryState::UnregisterPrepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = ServiceRegistryState::Unregistered;
        record.discoverable = false;
        Ok(*record)
    }

    /// Cancels an unregister before its commit and restores its previous state.
    pub(crate) fn cancel_unregister(
        &mut self,
        service_id: ServiceId,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_service(service_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        let previous = record
            .previous_state
            .ok_or(RequestError::InvalidTransition)?;
        if record.state != ServiceRegistryState::UnregisterPrepared {
            return Err(RequestError::TooLateForRegistry);
        }
        record.state = previous;
        record.discoverable = previous == ServiceRegistryState::Registered;
        record.previous_state = None;
        Ok(*record)
    }

    /// Completes a committed registration without allowing post-commit cancel.
    pub(crate) fn complete_register(
        &mut self,
        registration_key: ServiceRegistrationKey,
        status: StatusCode,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_key(registration_key)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ServiceRegistryState::Registered {
            return Err(RequestError::InvalidTransition);
        }
        if status == StatusCode::CANCELLED {
            return Err(RequestError::TooLateForRegistry);
        }
        if status != StatusCode::OK {
            record.state = ServiceRegistryState::Failed;
            record.discoverable = false;
        }
        Ok(*record)
    }

    /// Completes a committed unregister without restoring discoverability.
    pub(crate) fn complete_unregister(
        &mut self,
        service_id: ServiceId,
        status: StatusCode,
    ) -> Result<ServiceRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_service(service_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ServiceRegistryState::Unregistered {
            return Err(RequestError::InvalidTransition);
        }
        if status == StatusCode::CANCELLED {
            return Err(RequestError::TooLateForRegistry);
        }
        if status != StatusCode::OK {
            record.state = ServiceRegistryState::Failed;
            record.discoverable = false;
        }
        Ok(*record)
    }

    /// Marks active services as requiring explicit revalidation on disconnect.
    pub(crate) fn on_disconnect(&mut self) -> Result<(), RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        self.connected = false;
        for entry in &mut self.entries {
            let Some(record) = entry.as_mut() else {
                continue;
            };
            if matches!(
                record.state,
                ServiceRegistryState::RegisterPrepared
                    | ServiceRegistryState::Registered
                    | ServiceRegistryState::UnregisterPrepared
                    | ServiceRegistryState::RevalidationPrepared
            ) {
                record.state = if matches!(record.state, ServiceRegistryState::RegisterPrepared) {
                    ServiceRegistryState::Failed
                } else {
                    ServiceRegistryState::RevalidationRequired
                };
                record.discoverable = false;
            }
        }
        Ok(())
    }

    /// Returns a retained service record.
    pub fn get(&self, service_id: ServiceId) -> Option<ServiceRecord> {
        self.find_service(service_id)
            .and_then(|index| self.entries[index])
    }

    /// Returns a retained service record by its stable guest registration key.
    pub fn get_by_registration_key(
        &self,
        registration_key: ServiceRegistrationKey,
    ) -> Option<ServiceRecord> {
        self.find_key(registration_key)
            .and_then(|index| self.entries[index])
    }

    /// Returns whether a service is currently discoverable.
    pub fn is_discoverable(&self, service_id: ServiceId) -> bool {
        self.get(service_id)
            .is_some_and(|record| record.discoverable)
    }
}

impl Default for ServiceRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Component desired state, deliberately separate from observed execution state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentDesiredState {
    /// No desired component instance.
    Absent,
    /// Caller desires a running component.
    Running,
    /// Caller desires a stopped component.
    Stopped,
}

/// Bounded guest-side component lifecycle state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentRegistryState {
    /// Start request is cancellable before launch commit.
    StartPrepared,
    /// Launch commit was crossed.
    Starting,
    /// Component is observed running.
    Running,
    /// Start failed or was cancelled; ID is retained.
    StartFailed,
    /// Start was cancelled before a component was created.
    StartCancelled,
    /// Stop request is cancellable before stop commit.
    StopPrepared,
    /// Stop commit was crossed.
    Stopping,
    /// Component is terminally stopped.
    Stopped,
    /// Stop reached a terminal failure.
    StopFailed,
    /// Stop was cancelled before its commit point.
    StopCancelled,
    /// Same-epoch reconnect requires explicit reconciliation.
    ReconciliationRequired,
}

/// Last lifecycle operation whose commit point was crossed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentOperation {
    /// Start authority was committed.
    Start,
    /// Stop authority was committed.
    Stop,
}

/// Explicit result of a same-epoch component reconciliation observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComponentReconciliationOutcome {
    /// The component is confirmed running.
    Running,
    /// The component is confirmed stopped.
    Stopped,
    /// The component start is confirmed absent or failed.
    StartFailed,
    /// The component stop failed and its physical state remains unsafe.
    StopFailed,
    /// The component identity is confirmed missing.
    Missing,
    /// No reliable observation exists.
    Unknown,
}

/// One bounded component registry record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ComponentRecord {
    /// Supervisor-issued instance identity.
    pub component_instance_id: ComponentInstanceId,
    /// Canonical start descriptor.
    pub descriptor: StartComponentPayload,
    /// Registry lifecycle state.
    pub state: ComponentRegistryState,
    /// Desired state retained for reconciliation.
    pub desired_state: ComponentDesiredState,
    /// Last observed wire-level state, if any.
    pub observed_state: Option<ComponentState>,
    /// Request that last changed this record.
    pub request_key: RequestKey,
    /// Session binding under which the component identity is valid.
    pub binding: OperationalSessionBinding,
    /// Last committed lifecycle operation, if any.
    pub last_committed_operation: Option<ComponentOperation>,
    previous_state: Option<ComponentRegistryState>,
}

impl ComponentRecord {
    /// Builds the canonical start response from the retained component state.
    pub fn start_response(
        &self,
        status: StatusCode,
        reason_code: u32,
    ) -> StartComponentResponsePayload {
        let state = if status == StatusCode::OK {
            ComponentState::Running
        } else if status == StatusCode::CANCELLED {
            ComponentState::NotStarted
        } else {
            ComponentState::StartFailed
        };
        StartComponentResponsePayload {
            component_instance_id: self.component_instance_id,
            state,
            reason_code,
        }
    }

    /// Builds the canonical stop response from the retained component state.
    pub fn stop_response(
        &self,
        status: StatusCode,
        reason_code: u32,
    ) -> StopComponentResponsePayload {
        let state = if status == StatusCode::OK {
            ComponentState::Stopped
        } else if status == StatusCode::CANCELLED
            && self.state == ComponentRegistryState::ReconciliationRequired
        {
            ComponentState::ReconciliationRequired
        } else if status == StatusCode::CANCELLED || self.state == ComponentRegistryState::Running {
            ComponentState::Running
        } else {
            ComponentState::StopFailed
        };
        StopComponentResponsePayload {
            component_instance_id: self.component_instance_id,
            state,
            reason_code,
        }
    }
}

/// Bounded guest-side component registry.
#[derive(Clone, Copy)]
pub struct ComponentRegistry {
    epoch: u64,
    connected: bool,
    binding: Option<OperationalSessionBinding>,
    entries: [Option<ComponentRecord>; MAX_COMPONENT_RECORDS],
}

impl ComponentRegistry {
    /// Creates an inactive empty component registry.
    pub const fn new() -> Self {
        Self {
            epoch: 0,
            connected: false,
            binding: None,
            entries: [None; MAX_COMPONENT_RECORDS],
        }
    }

    /// Starts the first guest component epoch.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch != 0 {
            return Err(RequestError::InvalidState);
        }
        let binding = validate_registry_session(
            session,
            Role::GuestAgent,
            session.epoch(),
            None,
            FEATURE_COMPONENT_LIFECYCLE | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.connected = true;
        Ok(())
    }

    /// Resumes the same binding while retaining reconciliation-required records.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected || self.epoch == 0 {
            return Err(RequestError::InvalidState);
        }
        validate_registry_session(
            session,
            Role::GuestAgent,
            self.epoch,
            self.binding,
            FEATURE_COMPONENT_LIFECYCLE | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        self.connected = true;
        Ok(())
    }

    /// Starts a newer epoch and invalidates all old component IDs.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        if self.connected {
            return Err(RequestError::InvalidState);
        }
        let binding = validate_registry_session(
            session,
            Role::GuestAgent,
            session.epoch(),
            None,
            FEATURE_COMPONENT_LIFECYCLE | FEATURE_BIDIRECTIONAL_REQUESTS,
        )?;
        if binding.epoch <= self.epoch {
            return Err(RequestError::InvalidEpoch);
        }
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.entries = [None; MAX_COMPONENT_RECORDS];
        self.connected = true;
        Ok(())
    }

    fn find_index(&self, id: ComponentInstanceId) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.is_some_and(|value| value.component_instance_id == id))
    }

    fn first_free(&self) -> Option<usize> {
        self.entries.iter().position(Option::is_none)
    }

    /// Prepares a component start without creating a running component.
    pub(crate) fn prepare_start(
        &mut self,
        request_key: RequestKey,
        descriptor: StartComponentPayload,
    ) -> Result<(RegistryDisposition, ComponentRecord), RequestError> {
        if !self.connected || request_key.epoch != self.epoch {
            return Err(RequestError::InvalidState);
        }
        descriptor
            .validate()
            .map_err(RequestError::InvalidPayload)?;
        if let Some(index) = self.find_index(descriptor.component_instance_id) {
            let record = self.entries[index].ok_or(RequestError::UnknownRequest)?;
            if record.descriptor != descriptor {
                return Err(RequestError::RequestConflict);
            }
            if matches!(
                record.state,
                ComponentRegistryState::StartPrepared
                    | ComponentRegistryState::Starting
                    | ComponentRegistryState::Running
            ) {
                return Ok((RegistryDisposition::AlreadyPresent, record));
            }
            return Err(RequestError::InvalidTransition);
        }
        let index = self.first_free().ok_or(RequestError::ResourceExhausted)?;
        let record = ComponentRecord {
            component_instance_id: descriptor.component_instance_id,
            descriptor,
            state: ComponentRegistryState::StartPrepared,
            desired_state: ComponentDesiredState::Running,
            observed_state: None,
            request_key,
            binding: self.binding.ok_or(RequestError::BindingMismatch)?,
            last_committed_operation: None,
            previous_state: None,
        };
        self.entries[index] = Some(record);
        Ok((RegistryDisposition::Prepared, record))
    }

    /// Crosses the component launch commit point.
    pub(crate) fn commit_start(
        &mut self,
        id: ComponentInstanceId,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ComponentRegistryState::StartPrepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = ComponentRegistryState::Starting;
        record.last_committed_operation = Some(ComponentOperation::Start);
        Ok(*record)
    }

    /// Completes start and records observed running or terminal failure.
    pub(crate) fn complete_start(
        &mut self,
        id: ComponentInstanceId,
        status: StatusCode,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ComponentRegistryState::Starting {
            return Err(RequestError::InvalidTransition);
        }
        if status == StatusCode::CANCELLED {
            return Err(RequestError::TooLateForRegistry);
        }
        if status == StatusCode::OK {
            record.state = ComponentRegistryState::Running;
            record.observed_state = Some(ComponentState::Running);
        } else {
            record.state = ComponentRegistryState::StartFailed;
            record.observed_state = Some(ComponentState::StartFailed);
        }
        Ok(*record)
    }

    /// Cancels a start before commit; no component is created.
    pub(crate) fn cancel_start(
        &mut self,
        id: ComponentInstanceId,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ComponentRegistryState::StartPrepared {
            return Err(RequestError::TooLateForRegistry);
        }
        record.state = ComponentRegistryState::StartCancelled;
        record.observed_state = Some(ComponentState::NotStarted);
        record.desired_state = ComponentDesiredState::Absent;
        Ok(*record)
    }

    /// Prepares a graceful stop for a running component.
    pub(crate) fn prepare_stop(
        &mut self,
        request_key: RequestKey,
        payload: StopComponentPayload,
    ) -> Result<ComponentRecord, RequestError> {
        payload.encode().map_err(RequestError::InvalidPayload)?;
        let index = self
            .find_index(payload.component_instance_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        if !matches!(
            record.state,
            ComponentRegistryState::Running | ComponentRegistryState::StopCancelled
        ) {
            return Err(RequestError::InvalidTransition);
        }
        record.previous_state = Some(record.state);
        record.request_key = request_key;
        record.state = ComponentRegistryState::StopPrepared;
        record.desired_state = ComponentDesiredState::Stopped;
        Ok(*record)
    }

    /// Crosses the component stop commit point.
    pub(crate) fn commit_stop(
        &mut self,
        id: ComponentInstanceId,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ComponentRegistryState::StopPrepared {
            return Err(RequestError::InvalidTransition);
        }
        record.state = ComponentRegistryState::Stopping;
        record.last_committed_operation = Some(ComponentOperation::Stop);
        Ok(*record)
    }

    /// Completes stop and permanently retires the component ID.
    pub(crate) fn complete_stop(
        &mut self,
        id: ComponentInstanceId,
        status: StatusCode,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ComponentRegistryState::Stopping {
            return Err(RequestError::InvalidTransition);
        }
        if status == StatusCode::CANCELLED {
            return Err(RequestError::TooLateForRegistry);
        }
        if status == StatusCode::OK {
            record.state = ComponentRegistryState::Stopped;
            record.observed_state = Some(ComponentState::Stopped);
        } else {
            record.state = ComponentRegistryState::StopFailed;
            record.observed_state = Some(ComponentState::StopFailed);
        }
        Ok(*record)
    }

    /// Cancels a stop before commit and restores the running desired state.
    pub(crate) fn cancel_stop(
        &mut self,
        id: ComponentInstanceId,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self.find_index(id).ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.state != ComponentRegistryState::StopPrepared {
            return Err(RequestError::TooLateForRegistry);
        }
        record.state = ComponentRegistryState::StopCancelled;
        record.desired_state = ComponentDesiredState::Running;
        record.observed_state = Some(ComponentState::Running);
        record.previous_state = None;
        Ok(*record)
    }

    /// Marks running or in-flight components as requiring reconciliation.
    pub(crate) fn on_disconnect(&mut self) -> Result<(), RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        self.connected = false;
        for entry in &mut self.entries {
            let Some(record) = entry.as_mut() else {
                continue;
            };
            match record.state {
                ComponentRegistryState::StartPrepared => {
                    record.state = ComponentRegistryState::StartCancelled;
                    record.desired_state = ComponentDesiredState::Absent;
                    record.observed_state = Some(ComponentState::NotStarted);
                }
                ComponentRegistryState::StopPrepared
                | ComponentRegistryState::Starting
                | ComponentRegistryState::Running
                | ComponentRegistryState::Stopping => {
                    record.state = ComponentRegistryState::ReconciliationRequired;
                    record.observed_state = None;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Explicitly reconciles a same-epoch component descriptor as running.
    pub fn reconcile_running(
        &mut self,
        descriptor: StartComponentPayload,
    ) -> Result<ComponentRecord, RequestError> {
        self.reconcile_observation(descriptor, ComponentReconciliationOutcome::Running)
    }

    /// Applies one explicit same-epoch reconciliation observation.
    pub fn reconcile_observation(
        &mut self,
        descriptor: StartComponentPayload,
        outcome: ComponentReconciliationOutcome,
    ) -> Result<ComponentRecord, RequestError> {
        if !self.connected {
            return Err(RequestError::InvalidState);
        }
        let index = self
            .find_index(descriptor.component_instance_id)
            .ok_or(RequestError::UnknownRequest)?;
        let record = self.entries[index]
            .as_mut()
            .ok_or(RequestError::UnknownRequest)?;
        if record.descriptor != descriptor
            || record.state != ComponentRegistryState::ReconciliationRequired
        {
            return Err(if record.descriptor == descriptor {
                RequestError::InvalidTransition
            } else {
                RequestError::RequestConflict
            });
        }
        match outcome {
            ComponentReconciliationOutcome::Running => {
                record.state = ComponentRegistryState::Running;
                record.observed_state = Some(ComponentState::Running);
            }
            ComponentReconciliationOutcome::Stopped => {
                record.state = ComponentRegistryState::Stopped;
                record.observed_state = Some(ComponentState::Stopped);
            }
            ComponentReconciliationOutcome::StartFailed => {
                record.state = ComponentRegistryState::StartFailed;
                record.observed_state = Some(ComponentState::StartFailed);
            }
            ComponentReconciliationOutcome::StopFailed => {
                record.state = ComponentRegistryState::StopFailed;
                record.observed_state = Some(ComponentState::StopFailed);
            }
            ComponentReconciliationOutcome::Missing => {
                record.state = ComponentRegistryState::StartFailed;
                record.observed_state = None;
            }
            ComponentReconciliationOutcome::Unknown => {
                record.state = ComponentRegistryState::ReconciliationRequired;
                record.observed_state = None;
            }
        }
        Ok(*record)
    }

    /// Retains an explicit unknown observation without inventing a state.
    pub fn reconcile_unknown(
        &mut self,
        descriptor: StartComponentPayload,
    ) -> Result<ComponentRecord, RequestError> {
        self.reconcile_observation(descriptor, ComponentReconciliationOutcome::Unknown)
    }

    /// Records a confirmed missing component without implicitly starting it.
    pub fn reconcile_missing(
        &mut self,
        descriptor: StartComponentPayload,
    ) -> Result<ComponentRecord, RequestError> {
        self.reconcile_observation(descriptor, ComponentReconciliationOutcome::Missing)
    }

    /// Returns a retained component record.
    pub fn get(&self, id: ComponentInstanceId) -> Option<ComponentRecord> {
        self.find_index(id).and_then(|index| self.entries[index])
    }
}

impl Default for ComponentRegistry {
    fn default() -> Self {
        Self::new()
    }
}

fn validate_control_token(
    token: AdmittedRequestToken,
    binding: Option<OperationalSessionBinding>,
    expected_role: Role,
    expected_kind: MessageType,
) -> Result<(), RequestError> {
    let binding = binding.ok_or(RequestError::InvalidState)?;
    if token.binding != binding
        || token.key.epoch != binding.epoch
        || token.key.origin_role != expected_role
        || token.message_type != expected_kind
        || token.key.request_id == 0
        || token.key.request_id == u64::MAX
        || token.binding.selected_version().minor < MIN_SUPPORTED_MINOR + 1
    {
        return Err(RequestError::BindingMismatch);
    }
    let feature = feature_for_message(expected_kind).ok_or(RequestError::InvalidRequestKind)?;
    if binding.selected_features() & feature != feature {
        return Err(RequestError::FeatureNotNegotiated);
    }
    validate_feature_set(binding.selected_version(), binding.selected_features())
        .map_err(RequestError::InvalidPayload)?;
    Ok(())
}

fn validate_shutdown_token(
    token: AdmittedRequestToken,
    binding: Option<OperationalSessionBinding>,
) -> Result<(), RequestError> {
    let binding = binding.ok_or(RequestError::InvalidState)?;
    if token.binding != binding
        || token.key.epoch != binding.epoch
        || token.key.origin_role != Role::Supervisor
        || token.message_type != MessageType::ShutdownGuest
        || token.key.request_id == 0
        || token.key.request_id == u64::MAX
        || token.binding.selected_version().minor < MIN_SUPPORTED_MINOR + 1
    {
        return Err(RequestError::BindingMismatch);
    }
    validate_feature_set(binding.selected_version(), binding.selected_features())
        .map_err(RequestError::InvalidPayload)
}

/// Supervisor grant descriptor before authoritative identities are allocated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantDescriptor {
    /// Resource object identity.
    pub resource_object_id: ResourceObjectId,
    /// Resource class identity.
    pub resource_class_id: ResourceClassId,
    /// Target lifecycle kind.
    pub grantee_kind: ResourceGranteeKind,
    /// Target identity; zero is valid only for `GuestSession`.
    pub grantee_id: u64,
    /// Rights requested by the caller.
    pub requested_rights: u32,
    /// Protocol grant flags.
    pub grant_flags: u32,
    /// Resource generation or policy generation.
    pub generation: u64,
}

impl GrantDescriptor {
    fn validate(self) -> Result<(), RequestError> {
        GrantResourcePayload {
            grant_id: ResourceGrantId::new(1).map_err(RequestError::InvalidPayload)?,
            resource_handle: ResourceHandle::new(1).map_err(RequestError::InvalidPayload)?,
            resource_object_id: self.resource_object_id,
            resource_class_id: self.resource_class_id,
            grantee_kind: self.grantee_kind,
            grantee_id: self.grantee_id,
            requested_rights: self.requested_rights,
            grant_flags: self.grant_flags,
            generation: self.generation,
        }
        .validate()
        .map_err(RequestError::InvalidPayload)
    }
}

/// Coordinated supervisor-side GCP-5 control plane.
///
/// The public mutation surface accepts only admission tokens. The contained
/// registries remain bounded implementation state, so a failed transition is
/// discarded with the trial copy and cannot leave a partial ledger update.
#[derive(Clone, Copy)]
pub struct SupervisorControlPlane {
    inbound: InboundRequestLedger,
    outbound: OutboundRequestTracker,
    services: ServiceRegistry,
    grants: GrantRegistry,
    grant_allocator: GrantIdentityAllocator,
    grantee_mirror: GrantGranteeMirror,
}

impl SupervisorControlPlane {
    /// Creates an inactive supervisor control plane.
    pub const fn new() -> Self {
        Self {
            inbound: InboundRequestLedger::new(),
            outbound: OutboundRequestTracker::new(),
            services: ServiceRegistry::new(),
            grants: GrantRegistry::new(),
            grant_allocator: GrantIdentityAllocator::new(),
            grantee_mirror: GrantGranteeMirror::new(),
        }
    }

    /// Starts all bounded state machines for an initial operational session.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.start_initial_epoch(session)?;
        trial.outbound.start_initial_epoch(session)?;
        trial.services.start_initial_epoch(session)?;
        trial
            .grants
            .start_initial_epoch_for_role(session, Role::Supervisor)?;
        *self = trial;
        Ok(())
    }

    /// Resumes the exact same session binding after reconnect.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.resume_same_epoch(session)?;
        trial.outbound.resume_same_epoch(session)?;
        trial.services.resume_same_epoch(session)?;
        trial
            .grants
            .resume_same_epoch_for_role(session, Role::Supervisor)?;
        *self = trial;
        Ok(())
    }

    /// Starts a newer epoch and invalidates prior registry identities.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.start_new_epoch(session)?;
        trial.outbound.start_new_epoch(session)?;
        trial.services.start_new_epoch(session)?;
        trial
            .grants
            .start_new_epoch_for_role(session, Role::Supervisor)?;
        trial.grant_allocator.reset();
        trial.grantee_mirror.reset();
        *self = trial;
        Ok(())
    }

    /// Marks the current connection lost and terminalizes pre-commit work.
    pub fn on_disconnect(&mut self, epoch: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let outbound_before_disconnect = trial.outbound.entries;
        trial.inbound.on_disconnect(epoch)?;
        trial.outbound.on_disconnect(epoch)?;
        trial.services.on_disconnect()?;
        trial.grantee_mirror.mark_disconnected();
        for request in outbound_before_disconnect.into_iter().flatten() {
            if request.kind != MessageType::GrantResource {
                continue;
            }
            let grant = GrantResourcePayload::decode(request.request_payload_bytes())
                .map_err(RequestError::InvalidPayload)?;
            match request.state {
                OutboundRequestState::Prepared => {
                    trial.grants.cancel_unsent_grant(grant.grant_id)?;
                }
                OutboundRequestState::NotSent => {
                    trial.grants.mark_grant_not_sent(grant.grant_id)?;
                }
                OutboundRequestState::SendAttempted
                | OutboundRequestState::TimedOutBeforeKnownDelivery => {
                    trial
                        .grants
                        .mark_supervisor_delivery_unknown(grant.grant_id, false)?;
                }
                _ => {
                    trial
                        .grants
                        .mark_supervisor_delivery_unknown(grant.grant_id, true)?;
                }
            }
        }
        trial.grants.on_disconnect()?;
        trial.reconcile_service_disconnect_responses()?;
        *self = trial;
        Ok(())
    }

    fn reconcile_service_disconnect_responses(&mut self) -> Result<(), RequestError> {
        let requests: [Option<InboundRequest>; MAX_INBOUND_RECORDS] = self.inbound.entries;
        for request in requests.into_iter().flatten() {
            if request.state != InboundRequestState::Cancelled {
                continue;
            }
            let mut encoded = [0u8; MAX_GCP_PAYLOAD_LEN];
            let payload_len = match request.kind {
                MessageType::RegisterService => {
                    let payload = RegisterServicePayload::decode(request.request_payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    let Some(record) = self
                        .services
                        .get_by_registration_key(payload.registration_key)
                    else {
                        continue;
                    };
                    if record.state != ServiceRegistryState::RevalidationRequired {
                        continue;
                    }
                    let response = RegisterServiceResponsePayload {
                        registration_key: payload.registration_key,
                        service_id: record.service_id.into(),
                        accepted_interface_major: payload.interface_major,
                        accepted_interface_minor: payload.interface_minor,
                        accepted_features: payload.advertised_features,
                        registration_state: RegistrationState::RevalidationRequired,
                    }
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                    encoded[..response.len()].copy_from_slice(&response);
                    response.len()
                }
                MessageType::UnregisterService => {
                    let payload = UnregisterServicePayload::decode(request.request_payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    let Some(record) = self.services.get(payload.service_id) else {
                        continue;
                    };
                    if record.state != ServiceRegistryState::RevalidationRequired {
                        continue;
                    }
                    let response = UnregisterServiceResponsePayload {
                        service_id: payload.service_id,
                        registration_key: payload.registration_key,
                        registration_state: RegistrationState::RevalidationRequired,
                    }
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                    encoded[..response.len()].copy_from_slice(&response);
                    response.len()
                }
                _ => continue,
            };
            self.inbound.replace_cancelled_response(
                request.id,
                StatusCode::CANCELLED,
                &encoded[..payload_len],
            )?;
        }
        Ok(())
    }

    /// Reserves a supervisor grant identity and outbound request atomically.
    ///
    /// This import path exists only for in-crate restore tests; production
    /// callers must use [`Self::prepare_grant_descriptor`].
    #[cfg(test)]
    pub(crate) fn prepare_grant(
        &mut self,
        session: &Handshake,
        payload: GrantResourcePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let mut trial = *self;
        if trial.grants.get(payload.grant_id).is_none() {
            trial
                .grant_allocator
                .reserve(payload.grant_id, payload.resource_handle)?;
        }
        let request = trial.prepare_grant_with_payload(session, payload, deadline)?;
        *self = trial;
        Ok(request)
    }

    /// Allocates authoritative grant identities and prepares the outbound request.
    pub fn prepare_grant_descriptor(
        &mut self,
        session: &Handshake,
        descriptor: GrantDescriptor,
        deadline: u64,
    ) -> Result<(OutboundRequest, GrantResourcePayload), RequestError> {
        descriptor.validate()?;
        let mut trial = *self;
        let (grant_id, resource_handle) = trial.grant_allocator.allocate()?;
        let payload = GrantResourcePayload {
            grant_id,
            resource_handle,
            resource_object_id: descriptor.resource_object_id,
            resource_class_id: descriptor.resource_class_id,
            grantee_kind: descriptor.grantee_kind,
            grantee_id: descriptor.grantee_id,
            requested_rights: descriptor.requested_rights,
            grant_flags: descriptor.grant_flags,
            generation: descriptor.generation,
        };
        let request = trial.prepare_grant_with_payload(session, payload, deadline)?;
        *self = trial;
        Ok((request, payload))
    }

    fn prepare_grant_with_payload(
        &mut self,
        session: &Handshake,
        payload: GrantResourcePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let mut trial = *self;
        if payload.grantee_kind == ResourceGranteeKind::Service {
            let service_id =
                ServiceId::new(payload.grantee_id).map_err(RequestError::InvalidPayload)?;
            let service = trial
                .services
                .get(service_id)
                .ok_or(RequestError::UnknownRequest)?;
            if service.state != ServiceRegistryState::Registered
                || !service.discoverable
                || Some(service.binding) != trial.grants.binding
            {
                return Err(RequestError::InvalidState);
            }
        } else if payload.grantee_kind == ResourceGranteeKind::Component {
            let binding = trial.grants.binding.ok_or(RequestError::BindingMismatch)?;
            let component_id = ComponentInstanceId::new(payload.grantee_id)
                .map_err(RequestError::InvalidPayload)?;
            if !trial.grantee_mirror.contains(
                ResourceGranteeKind::Component,
                component_id.raw(),
                binding,
            ) {
                return Err(RequestError::UnknownRequest);
            }
        }
        let request = trial
            .outbound
            .prepare_grant_resource(session, payload, deadline)?;
        trial.grants.prepare_grant(request.key(), payload)?;
        *self = trial;
        Ok(request)
    }

    /// Crosses the supervisor grant-install commit point before transmission.
    pub fn commit_grant(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::GrantResource {
            return Err(RequestError::InvalidRequestKind);
        }
        if request.state != OutboundRequestState::Prepared {
            return Err(RequestError::InvalidTransition);
        }
        let payload = GrantResourcePayload::decode(request.request_payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        let accepted_rights = payload.requested_rights & trial.grants.policy_allowed_rights();
        trial
            .grants
            .select_grant_rights(payload.grant_id, accepted_rights)?;
        trial.grants.commit_grant_for_send(payload.grant_id)?;
        *self = trial;
        Ok(())
    }

    /// Commits supervisor grant acknowledgement state after a validated peer response.
    pub fn apply_grant_response(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<ResponseDisposition, RequestError> {
        let mut trial = *self;
        let disposition = trial.outbound.apply_response(session, meta, payload)?;
        let response =
            GrantResourceResponsePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
        if disposition == ResponseDisposition::Accepted {
            trial.grants.complete_supervisor_grant(
                response.grant_id,
                meta.status,
                response.accepted_rights,
            )?;
        }
        *self = trial;
        Ok(disposition)
    }

    /// Records adapter send attempt for a grant without implying delivery.
    pub fn mark_grant_send_attempted(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::GrantResource {
            return Err(RequestError::InvalidRequestKind);
        }
        let payload = GrantResourcePayload::decode(request.request_payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        trial.outbound.mark_send_attempted(request_id)?;
        trial
            .grants
            .mark_supervisor_send_attempted(payload.grant_id)?;
        *self = trial;
        Ok(())
    }

    /// Records adapter send acceptance for a grant without implying delivery.
    pub fn mark_grant_send_accepted(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::GrantResource {
            return Err(RequestError::InvalidRequestKind);
        }
        let payload = GrantResourcePayload::decode(request.request_payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        trial.outbound.mark_send_accepted(request_id)?;
        trial
            .grants
            .mark_supervisor_send_accepted(payload.grant_id)?;
        *self = trial;
        Ok(())
    }

    /// Enters pending delivery bookkeeping for a grant.
    pub fn mark_grant_pending(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::GrantResource {
            return Err(RequestError::InvalidRequestKind);
        }
        let payload = GrantResourcePayload::decode(request.request_payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        trial.outbound.mark_pending(request_id)?;
        trial.grants.mark_supervisor_pending(payload.grant_id)?;
        *self = trial;
        Ok(())
    }

    /// Commits local authority removal before reserving a revoke request.
    pub fn revoke_grant(
        &mut self,
        session: &Handshake,
        payload: RevokeResourcePayload,
        deadline: u64,
    ) -> Result<OutboundRequest, RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .prepare_revoke_resource(session, payload, deadline)?;
        trial.grants.prepare_revoke(request.key(), payload)?;
        trial.grants.commit_authority_revoke(payload.grant_id)?;
        *self = trial;
        Ok(request)
    }

    /// Applies a revoke acknowledgement without restoring local authority.
    pub fn apply_revoke_response(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<ResponseDisposition, RequestError> {
        let mut trial = *self;
        let disposition = trial.outbound.apply_response(session, meta, payload)?;
        let response =
            RevokeResourceResponsePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
        if matches!(
            disposition,
            ResponseDisposition::Accepted | ResponseDisposition::LateResponse
        ) {
            trial
                .grants
                .complete_revoke(response.grant_id, response.result)?;
        }
        *self = trial;
        Ok(disposition)
    }

    /// Records adapter send acceptance for a revoke without implying delivery.
    pub fn mark_revoke_send_accepted(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::RevokeResource {
            return Err(RequestError::InvalidRequestKind);
        }
        trial.outbound.mark_send_accepted(request_id)?;
        *self = trial;
        Ok(())
    }

    /// Records adapter send attempt for a revoke without implying delivery.
    pub fn mark_revoke_send_attempted(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::RevokeResource {
            return Err(RequestError::InvalidRequestKind);
        }
        trial.outbound.mark_send_attempted(request_id)?;
        *self = trial;
        Ok(())
    }

    /// Enters pending delivery bookkeeping for a revoke.
    pub fn mark_revoke_pending(&mut self, request_id: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        let request = trial
            .outbound
            .get(request_id)
            .ok_or(RequestError::UnknownRequest)?;
        if request.kind != MessageType::RevokeResource {
            return Err(RequestError::InvalidRequestKind);
        }
        trial.outbound.mark_pending(request_id)?;
        *self = trial;
        Ok(())
    }

    /// Expires outbound requests and reconciles every revoke with unknown delivery.
    pub fn advance_time(&mut self, now: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.outbound.expire(now)?;
        let outbound_entries = trial.outbound.entries;
        for entry in outbound_entries.into_iter().flatten() {
            if !matches!(
                entry.state,
                OutboundRequestState::NotSent
                    | OutboundRequestState::TimedOutBeforeKnownDelivery
                    | OutboundRequestState::OutcomeUnknown
            ) {
                continue;
            }
            match entry.kind {
                MessageType::GrantResource => {
                    let grant = GrantResourcePayload::decode(entry.request_payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    if entry.state == OutboundRequestState::NotSent {
                        trial.grants.mark_grant_not_sent(grant.grant_id)?;
                    } else if entry.state == OutboundRequestState::TimedOutBeforeKnownDelivery {
                        trial
                            .grants
                            .mark_supervisor_delivery_unknown(grant.grant_id, false)?;
                    } else {
                        trial
                            .grants
                            .mark_supervisor_delivery_unknown(grant.grant_id, true)?;
                    }
                }
                MessageType::RevokeResource => {
                    let revoke = RevokeResourcePayload::decode(entry.request_payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    trial.grants.mark_revoke_indeterminate(revoke.grant_id)?;
                }
                _ => {}
            }
        }
        *self = trial;
        Ok(())
    }

    /// Admits a guest-originated request into the coordinated ledger.
    pub fn admit_request(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<RequestAdmission, RequestError> {
        let mut trial = *self;
        let admission = trial
            .inbound
            .admit_request_with_token(session, meta, payload)?;
        if let (MessageType::CancelRequest, RequestDisposition::Accepted) =
            (meta.message_type, admission.disposition)
        {
            trial.cancel_service_target(&admission)?;
        }
        *self = trial;
        Ok(admission)
    }

    fn cancel_service_target(&mut self, admission: &RequestAdmission) -> Result<(), RequestError> {
        let Some(response) = admission.response else {
            return Ok(());
        };
        let cancel = CancelResponsePayload::decode(response.payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        if cancel.result != CancelResult::Accepted {
            return Ok(());
        }
        let Some(request) = self.inbound.get(cancel.target_request_id) else {
            // The inbound ledger has already retained the pre-cancel
            // tombstone. There is no registry record to roll back until the
            // target arrives and is classified as CancelledBeforeArrival.
            return Ok(());
        };
        let target_key = request.key();
        match request.kind {
            MessageType::RegisterService => {
                let payload = RegisterServicePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self
                    .services
                    .get_by_registration_key(payload.registration_key)
                {
                    if record.request_key != target_key {
                        return Err(RequestError::RequestConflict);
                    }
                    if matches!(
                        record.state,
                        ServiceRegistryState::RegisterPrepared
                            | ServiceRegistryState::RevalidationPrepared
                    ) {
                        self.services.cancel_register(payload.registration_key)?;
                    }
                }
            }
            MessageType::UnregisterService => {
                let payload = UnregisterServicePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.services.get(payload.service_id) {
                    if record.request_key != target_key {
                        return Err(RequestError::RequestConflict);
                    }
                    if record.state == ServiceRegistryState::UnregisterPrepared {
                        self.services.cancel_unregister(payload.service_id)?;
                    }
                }
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        Ok(())
    }

    fn rollback_preparation(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let request = self
            .inbound
            .get(token.key.request_id)
            .ok_or(RequestError::UnknownRequest)?;
        match request.kind {
            MessageType::RegisterService => {
                let payload = RegisterServicePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self
                    .services
                    .get_by_registration_key(payload.registration_key)
                {
                    if record.request_key == token.key
                        && matches!(
                            record.state,
                            ServiceRegistryState::RegisterPrepared
                                | ServiceRegistryState::RevalidationPrepared
                        )
                    {
                        self.services.cancel_register(payload.registration_key)?;
                    }
                }
            }
            MessageType::UnregisterService => {
                let payload = UnregisterServicePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.services.get(payload.service_id) {
                    if record.request_key == token.key
                        && record.state == ServiceRegistryState::UnregisterPrepared
                    {
                        self.services.cancel_unregister(payload.service_id)?;
                    }
                }
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        Ok(())
    }

    /// Retains a canonical terminal rejection before the service commit point.
    pub fn reject_before_commit(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let mut trial = *self;
        trial.rollback_preparation(token)?;
        let response = trial.inbound.reject_token(token, status)?;
        *self = trial;
        Ok(response)
    }

    /// Prepares a service operation and its ledger record atomically.
    #[allow(clippy::too_many_lines)]
    pub fn prepare(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let mut trial = *self;
        validate_control_token(
            token,
            trial.services.binding,
            Role::GuestAgent,
            token.message_type,
        )?;
        let result = (|| {
            match token.message_type {
                MessageType::RegisterService => {
                    let payload = RegisterServicePayload::decode(token.payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    trial.services.prepare_register(token.key, payload)?;
                }
                MessageType::UnregisterService => {
                    let payload = UnregisterServicePayload::decode(token.payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    if trial
                        .grants
                        .has_active_grant(ResourceGranteeKind::Service, payload.service_id.raw())
                    {
                        return Err(RequestError::InvalidState);
                    }
                    trial.services.prepare_unregister(token.key, payload)?;
                }
                _ => return Err(RequestError::InvalidRequestKind),
            }
            trial.inbound.prepare_token(token)
        })();
        match result {
            Ok(()) => {
                *self = trial;
                Ok(())
            }
            Err(error) => {
                let Some(status) = precommit_rejection_status(token.message_type, error) else {
                    return Err(error);
                };
                trial.rollback_preparation(token)?;
                trial.inbound.reject_token(token, status)?;
                *self = trial;
                Ok(())
            }
        }
    }

    /// Commits a prepared service operation and its ledger record atomically.
    pub fn commit(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let mut trial = *self;
        validate_control_token(
            token,
            trial.services.binding,
            Role::GuestAgent,
            token.message_type,
        )?;
        match token.message_type {
            MessageType::RegisterService => {
                let payload = RegisterServicePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let _ = trial.services.commit_register(payload.registration_key)?;
            }
            MessageType::UnregisterService => {
                let payload = UnregisterServicePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let _ = trial.services.commit_unregister(payload.service_id)?;
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        trial.inbound.commit_token(token)?;
        *self = trial;
        Ok(())
    }

    /// Completes a committed service operation with a canonical response.
    pub fn complete(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let mut trial = *self;
        validate_control_token(
            token,
            trial.services.binding,
            Role::GuestAgent,
            token.message_type,
        )?;
        let mut encoded_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
        let payload_len = match token.message_type {
            MessageType::RegisterService => {
                let request = RegisterServicePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let record = trial
                    .services
                    .complete_register(request.registration_key, status)?;
                let encoded = record
                    .registration_response(status)?
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                encoded_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::UnregisterService => {
                let request = UnregisterServicePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let record = trial
                    .services
                    .complete_unregister(request.service_id, status)?;
                let encoded = record
                    .unregister_response(status)?
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                encoded_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            _ => return Err(RequestError::InvalidRequestKind),
        };
        let response =
            trial
                .inbound
                .complete_after_commit(token, status, &encoded_payload[..payload_len])?;
        *self = trial;
        Ok(response)
    }

    /// Returns the inbound ledger for read-only inspection and response replay.
    pub const fn inbound(&self) -> &InboundRequestLedger {
        &self.inbound
    }

    /// Returns the service registry for read-only inspection.
    pub const fn services(&self) -> &ServiceRegistry {
        &self.services
    }

    /// Returns the outbound tracker for response coordination.
    pub const fn outbound(&self) -> &OutboundRequestTracker {
        &self.outbound
    }

    /// Returns the supervisor-side grant authority registry.
    pub const fn grants(&self) -> &GrantRegistry {
        &self.grants
    }

    /// Restricts rights that the guest may accept for future grants.
    pub fn set_grant_policy_allowed_rights(&mut self, rights: u32) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.grants.set_policy_allowed_rights(rights)?;
        *self = trial;
        Ok(())
    }

    /// Returns opaque component lifecycle evidence for supervisor grant checks.
    pub fn observe_component_grantee(
        &mut self,
        snapshot: ComponentGranteeSnapshot,
    ) -> Result<(), RequestError> {
        self.grantee_mirror.observe_component(snapshot)
    }

    /// Returns opaque service lifecycle evidence owned by this control plane.
    pub fn service_grantee_snapshot(
        &self,
        service_id: ServiceId,
    ) -> Result<ServiceGranteeSnapshot, RequestError> {
        self.services
            .get(service_id)
            .map(ServiceGranteeSnapshot::from_record)
            .ok_or(RequestError::UnknownRequest)
    }
}

impl Default for SupervisorControlPlane {
    fn default() -> Self {
        Self::new()
    }
}

/// Coordinated guest-side GCP-5 control plane.
#[derive(Clone, Copy)]
pub struct GuestControlPlane {
    inbound: InboundRequestLedger,
    outbound: OutboundRequestTracker,
    components: ComponentRegistry,
    grants: GrantRegistry,
    grantee_mirror: GrantGranteeMirror,
}

impl GuestControlPlane {
    /// Creates an inactive guest control plane.
    pub const fn new() -> Self {
        Self {
            inbound: InboundRequestLedger::new(),
            outbound: OutboundRequestTracker::new(),
            components: ComponentRegistry::new(),
            grants: GrantRegistry::new(),
            grantee_mirror: GrantGranteeMirror::new(),
        }
    }

    /// Starts all bounded state machines for an initial operational session.
    pub fn start_initial_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.start_initial_epoch(session)?;
        trial.outbound.start_initial_epoch(session)?;
        trial.components.start_initial_epoch(session)?;
        trial.grants.start_initial_epoch(session)?;
        *self = trial;
        Ok(())
    }

    /// Resumes the exact same session binding after reconnect.
    pub fn resume_same_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.resume_same_epoch(session)?;
        trial.outbound.resume_same_epoch(session)?;
        trial.components.resume_same_epoch(session)?;
        trial.grants.resume_same_epoch(session)?;
        *self = trial;
        Ok(())
    }

    /// Starts a newer epoch and invalidates prior component identities.
    pub fn start_new_epoch(&mut self, session: &Handshake) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.start_new_epoch(session)?;
        trial.outbound.start_new_epoch(session)?;
        trial.components.start_new_epoch(session)?;
        trial.grants.start_new_epoch(session)?;
        trial.grantee_mirror.reset();
        *self = trial;
        Ok(())
    }

    /// Marks the current connection lost and terminalizes pre-commit work.
    pub fn on_disconnect(&mut self, epoch: u64) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.inbound.on_disconnect(epoch)?;
        trial.outbound.on_disconnect(epoch)?;
        trial.components.on_disconnect()?;
        trial.grants.on_disconnect()?;
        trial.grantee_mirror.mark_disconnected();
        trial.reconcile_component_disconnect_responses()?;
        *self = trial;
        Ok(())
    }

    fn reconcile_component_disconnect_responses(&mut self) -> Result<(), RequestError> {
        let requests: [Option<InboundRequest>; MAX_INBOUND_RECORDS] = self.inbound.entries;
        for request in requests.into_iter().flatten() {
            if request.state != InboundRequestState::Cancelled {
                continue;
            }
            let component_id = match request.kind {
                MessageType::StartComponent => {
                    StartComponentPayload::decode(request.request_payload_bytes())
                        .map_err(RequestError::InvalidPayload)?
                        .component_instance_id
                }
                MessageType::StopComponent => {
                    StopComponentPayload::decode(request.request_payload_bytes())
                        .map_err(RequestError::InvalidPayload)?
                        .component_instance_id
                }
                _ => continue,
            };
            let Some(record) = self.components.get(component_id) else {
                continue;
            };
            if record.state != ComponentRegistryState::ReconciliationRequired {
                continue;
            }
            let mut encoded = [0u8; MAX_GCP_PAYLOAD_LEN];
            let payload_len = match request.kind {
                MessageType::StartComponent => {
                    let response = StartComponentResponsePayload {
                        component_instance_id: component_id,
                        state: ComponentState::ReconciliationRequired,
                        reason_code: 0,
                    }
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                    encoded[..response.len()].copy_from_slice(&response);
                    response.len()
                }
                MessageType::StopComponent => {
                    let response = StopComponentResponsePayload {
                        component_instance_id: component_id,
                        state: ComponentState::ReconciliationRequired,
                        reason_code: 0,
                    }
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                    encoded[..response.len()].copy_from_slice(&response);
                    response.len()
                }
                _ => continue,
            };
            self.inbound.replace_cancelled_response(
                request.id,
                StatusCode::CANCELLED,
                &encoded[..payload_len],
            )?;
        }
        Ok(())
    }

    /// Admits a supervisor-originated request into the coordinated ledger.
    pub fn admit_request(
        &mut self,
        session: &Handshake,
        meta: RequestMeta,
        payload: &[u8],
    ) -> Result<RequestAdmission, RequestError> {
        let mut trial = *self;
        let mut admission = trial
            .inbound
            .admit_request_with_token(session, meta, payload)?;
        if let (MessageType::GrantResource, RequestDisposition::Accepted) =
            (meta.message_type, admission.disposition)
        {
            let grant =
                GrantResourcePayload::decode(payload).map_err(RequestError::InvalidPayload)?;
            if trial.grants.has_pre_revoke_tombstone(grant) {
                if let Some(token) = admission.token {
                    admission.response = Some(trial.inbound.cancel_token(token)?);
                    admission.disposition = RequestDisposition::CancelledBeforeArrival;
                    admission.token = None;
                }
            }
        }
        if let (MessageType::CancelRequest, RequestDisposition::Accepted) =
            (meta.message_type, admission.disposition)
        {
            trial.cancel_component_target(&admission)?;
        }
        *self = trial;
        Ok(admission)
    }

    fn cancel_component_target(
        &mut self,
        admission: &RequestAdmission,
    ) -> Result<(), RequestError> {
        let Some(response) = admission.response else {
            return Ok(());
        };
        let cancel = CancelResponsePayload::decode(response.payload_bytes())
            .map_err(RequestError::InvalidPayload)?;
        if cancel.result != CancelResult::Accepted {
            return Ok(());
        }
        let request = self
            .inbound
            .get(cancel.target_request_id)
            .ok_or(RequestError::UnknownRequest)?;
        let target_key = request.key();
        match request.kind {
            MessageType::StartComponent => {
                let payload = StartComponentPayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.components.get(payload.component_instance_id) {
                    if record.request_key != target_key {
                        return Err(RequestError::RequestConflict);
                    }
                    if record.state == ComponentRegistryState::StartPrepared {
                        self.components
                            .cancel_start(payload.component_instance_id)?;
                    }
                }
            }
            MessageType::StopComponent => {
                let payload = StopComponentPayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.components.get(payload.component_instance_id) {
                    if record.request_key != target_key {
                        return Err(RequestError::RequestConflict);
                    }
                    if record.state == ComponentRegistryState::StopPrepared {
                        self.components.cancel_stop(payload.component_instance_id)?;
                    }
                }
            }
            MessageType::GrantResource => {
                let payload = GrantResourcePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.grants.get(payload.grant_id) {
                    if record.request_key != target_key {
                        return Err(RequestError::RequestConflict);
                    }
                    if record.state == GrantRegistryState::GrantPrepared {
                        self.grants.cancel_grant(payload.grant_id)?;
                    }
                }
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        Ok(())
    }

    fn rollback_preparation(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let request = self
            .inbound
            .get(token.key.request_id)
            .ok_or(RequestError::UnknownRequest)?;
        match request.kind {
            MessageType::StartComponent => {
                let payload = StartComponentPayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.components.get(payload.component_instance_id) {
                    if record.request_key == token.key
                        && record.state == ComponentRegistryState::StartPrepared
                    {
                        self.components
                            .cancel_start(payload.component_instance_id)?;
                    }
                }
            }
            MessageType::StopComponent => {
                let payload = StopComponentPayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.components.get(payload.component_instance_id) {
                    if record.request_key == token.key
                        && record.state == ComponentRegistryState::StopPrepared
                    {
                        self.components.cancel_stop(payload.component_instance_id)?;
                    }
                }
            }
            MessageType::GrantResource => {
                let payload = GrantResourcePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.grants.get(payload.grant_id) {
                    if record.request_key == token.key
                        && record.state == GrantRegistryState::GrantPrepared
                    {
                        self.grants.cancel_grant(payload.grant_id)?;
                    }
                }
            }
            MessageType::RevokeResource => {
                let payload = RevokeResourcePayload::decode(request.request_payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                if let Some(record) = self.grants.get(payload.grant_id) {
                    if record.request_key == token.key
                        && record.state == GrantRegistryState::RevokePrepared
                    {
                        self.grants.cancel_revoke_precommit(payload.grant_id)?;
                    }
                }
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        Ok(())
    }

    /// Retains a canonical terminal rejection before a component/grant commit.
    pub fn reject_before_commit(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let mut trial = *self;
        trial.rollback_preparation(token)?;
        let response = trial.inbound.reject_token(token, status)?;
        *self = trial;
        Ok(response)
    }

    /// Prepares a supervisor-originated clean-shutdown request.
    pub fn prepare_shutdown(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let mut trial = *self;
        validate_shutdown_token(token, trial.grants.binding)?;
        trial.inbound.prepare(token.key.request_id)?;
        *self = trial;
        Ok(())
    }

    /// Commits shutdown in the guest handshake before the response is sent.
    pub fn commit_shutdown(
        &mut self,
        session: &mut Handshake,
        token: AdmittedRequestToken,
    ) -> Result<(), RequestError> {
        let mut trial = *self;
        validate_shutdown_token(token, trial.grants.binding)?;
        trial
            .inbound
            .commit_shutdown(session, token.key.request_id)?;
        *self = trial;
        Ok(())
    }

    /// Completes a committed shutdown with its canonical response.
    pub fn complete_shutdown(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let mut trial = *self;
        validate_shutdown_token(token, trial.grants.binding)?;
        let response = trial
            .inbound
            .complete_shutdown(token.key.request_id, status)?;
        *self = trial;
        Ok(response)
    }

    /// Prepares a component operation and its ledger record atomically.
    #[allow(clippy::too_many_lines)]
    pub fn prepare(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let mut trial = *self;
        validate_control_token(
            token,
            trial.components.binding,
            Role::Supervisor,
            token.message_type,
        )?;
        let result = (|| {
            match token.message_type {
                MessageType::StartComponent => {
                    let payload = StartComponentPayload::decode(token.payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    trial.components.prepare_start(token.key, payload)?;
                }
                MessageType::StopComponent => {
                    let payload = StopComponentPayload::decode(token.payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    if trial.grants.has_active_grant(
                        ResourceGranteeKind::Component,
                        payload.component_instance_id.raw(),
                    ) {
                        return Err(RequestError::InvalidState);
                    }
                    trial.components.prepare_stop(token.key, payload)?;
                }
                MessageType::GrantResource => {
                    let payload = GrantResourcePayload::decode(token.payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    match payload.grantee_kind {
                        ResourceGranteeKind::GuestSession => {}
                        ResourceGranteeKind::Service => {
                            let service_id = ServiceId::new(payload.grantee_id)
                                .map_err(RequestError::InvalidPayload)?;
                            let binding =
                                trial.grants.binding.ok_or(RequestError::BindingMismatch)?;
                            if !trial.grantee_mirror.contains(
                                ResourceGranteeKind::Service,
                                service_id.raw(),
                                binding,
                            ) {
                                return Err(RequestError::UnknownRequest);
                            }
                        }
                        ResourceGranteeKind::Component => {
                            let component_id = ComponentInstanceId::new(payload.grantee_id)
                                .map_err(RequestError::InvalidPayload)?;
                            let binding =
                                trial.grants.binding.ok_or(RequestError::BindingMismatch)?;
                            if !trial.grantee_mirror.contains(
                                ResourceGranteeKind::Component,
                                component_id.raw(),
                                binding,
                            ) {
                                return Err(RequestError::UnknownRequest);
                            }
                            let component = trial
                                .components
                                .get(component_id)
                                .ok_or(RequestError::UnknownRequest)?;
                            if component.binding != binding
                                || component.state != ComponentRegistryState::Running
                                || component.observed_state != Some(ComponentState::Running)
                            {
                                return Err(RequestError::InvalidState);
                            }
                        }
                    }
                    let (_, record) = trial.grants.prepare_grant(token.key, payload)?;
                    if record.state == GrantRegistryState::Cancelled {
                        trial.inbound.cancel_token(token)?;
                        *self = trial;
                        return Ok(());
                    }
                    let accepted_rights =
                        payload.requested_rights & trial.grants.policy_allowed_rights();
                    trial
                        .grants
                        .select_grant_rights(payload.grant_id, accepted_rights)?;
                }
                MessageType::RevokeResource => {
                    let payload = RevokeResourcePayload::decode(token.payload_bytes())
                        .map_err(RequestError::InvalidPayload)?;
                    trial.grants.prepare_revoke(token.key, payload)?;
                }
                _ => return Err(RequestError::InvalidRequestKind),
            }
            trial.inbound.prepare_token(token)
        })();
        match result {
            Ok(()) => {
                *self = trial;
                Ok(())
            }
            Err(error) => {
                let Some(status) = precommit_rejection_status(token.message_type, error) else {
                    return Err(error);
                };
                trial.rollback_preparation(token)?;
                trial.inbound.reject_token(token, status)?;
                *self = trial;
                Ok(())
            }
        }
    }

    /// Commits a prepared component operation and its ledger record atomically.
    pub fn commit(&mut self, token: AdmittedRequestToken) -> Result<(), RequestError> {
        let mut trial = *self;
        validate_control_token(
            token,
            trial.components.binding,
            Role::Supervisor,
            token.message_type,
        )?;
        if trial
            .inbound
            .get(token.key.request_id)
            .is_none_or(|record| record.state != InboundRequestState::Prepared)
        {
            return Err(RequestError::InvalidTransition);
        }
        match token.message_type {
            MessageType::StartComponent => {
                let payload = StartComponentPayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                trial
                    .components
                    .commit_start(payload.component_instance_id)?;
            }
            MessageType::StopComponent => {
                let payload = StopComponentPayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                trial
                    .components
                    .commit_stop(payload.component_instance_id)?;
            }
            MessageType::GrantResource => {
                let payload = GrantResourcePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                trial.grants.commit_grant(payload.grant_id)?;
            }
            MessageType::RevokeResource => {
                let payload = RevokeResourcePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                trial.grants.commit_revoke(payload.grant_id)?;
            }
            _ => return Err(RequestError::InvalidRequestKind),
        }
        trial.inbound.commit_token(token)?;
        *self = trial;
        Ok(())
    }

    /// Completes a committed component operation with a canonical response.
    #[allow(clippy::too_many_lines)]
    pub fn complete(
        &mut self,
        token: AdmittedRequestToken,
        status: StatusCode,
    ) -> Result<InboundResponse, RequestError> {
        let mut trial = *self;
        validate_control_token(
            token,
            trial.components.binding,
            Role::Supervisor,
            token.message_type,
        )?;
        let mut encoded_payload = [0u8; MAX_GCP_PAYLOAD_LEN];
        let payload_len = match token.message_type {
            MessageType::StartComponent => {
                let request = StartComponentPayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let record = trial
                    .components
                    .complete_start(request.component_instance_id, status)?;
                trial
                    .grantee_mirror
                    .observe_component(ComponentGranteeSnapshot::from_record(record))?;
                let encoded = record
                    .start_response(status, 0)
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                encoded_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::StopComponent => {
                let request = StopComponentPayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let record = trial
                    .components
                    .complete_stop(request.component_instance_id, status)?;
                trial
                    .grantee_mirror
                    .observe_component(ComponentGranteeSnapshot::from_record(record))?;
                let encoded = record
                    .stop_response(status, 0)
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                encoded_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::GrantResource => {
                let request = GrantResourcePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let existing = trial
                    .grants
                    .get(request.grant_id)
                    .ok_or(RequestError::UnknownRequest)?;
                let record = trial.grants.complete_grant(
                    request.grant_id,
                    status,
                    if status == StatusCode::OK {
                        existing.accepted_rights
                    } else {
                        0
                    },
                )?;
                let encoded = record
                    .grant_response(status)?
                    .encode()
                    .map_err(RequestError::InvalidPayload)?;
                encoded_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            MessageType::RevokeResource => {
                let request = RevokeResourcePayload::decode(token.payload_bytes())
                    .map_err(RequestError::InvalidPayload)?;
                let result = if status == StatusCode::TERMINAL_FAILURE {
                    RevokeResult::TerminalFailure
                } else if let Some(record) = trial.grants.get(request.grant_id) {
                    record.revoke_response(status)?.result
                } else {
                    RevokeResult::UnknownGrant
                };
                if trial.grants.get(request.grant_id).is_some() {
                    trial.grants.complete_revoke(request.grant_id, result)?;
                }
                let encoded = if let Some(record) = trial.grants.get(request.grant_id) {
                    record
                        .revoke_response(status)?
                        .encode()
                        .map_err(RequestError::InvalidPayload)?
                } else {
                    RevokeResourceResponsePayload {
                        grant_id: request.grant_id,
                        resource_handle: request.resource_handle,
                        result: RevokeResult::UnknownGrant,
                        reason_code: 0,
                        generation: request.generation,
                    }
                    .encode()
                    .map_err(RequestError::InvalidPayload)?
                };
                encoded_payload[..encoded.len()].copy_from_slice(&encoded);
                encoded.len()
            }
            _ => return Err(RequestError::InvalidRequestKind),
        };
        let response =
            trial
                .inbound
                .complete_after_commit(token, status, &encoded_payload[..payload_len])?;
        *self = trial;
        Ok(response)
    }

    /// Returns the inbound ledger for read-only inspection.
    pub const fn inbound(&self) -> &InboundRequestLedger {
        &self.inbound
    }

    /// Returns the component registry for read-only inspection.
    pub const fn components(&self) -> &ComponentRegistry {
        &self.components
    }

    /// Returns the bounded grant registry for read-only inspection.
    pub const fn grants(&self) -> &GrantRegistry {
        &self.grants
    }

    /// Returns the outbound tracker for response coordination.
    pub const fn outbound(&self) -> &OutboundRequestTracker {
        &self.outbound
    }

    /// Restricts rights that the guest may accept for future grants.
    pub fn set_grant_policy_allowed_rights(&mut self, rights: u32) -> Result<(), RequestError> {
        let mut trial = *self;
        trial.grants.set_policy_allowed_rights(rights)?;
        *self = trial;
        Ok(())
    }

    /// Publishes opaque service lifecycle evidence for guest grant checks.
    pub fn observe_service_grantee(
        &mut self,
        snapshot: ServiceGranteeSnapshot,
        binding: OperationalSessionBinding,
    ) -> Result<(), RequestError> {
        self.grantee_mirror.observe_service(snapshot, binding)
    }

    /// Publishes opaque component lifecycle evidence for guest grant checks.
    pub fn observe_component_grantee(
        &mut self,
        snapshot: ComponentGranteeSnapshot,
    ) -> Result<(), RequestError> {
        self.grantee_mirror.observe_component(snapshot)
    }

    /// Returns opaque component lifecycle evidence owned by this control plane.
    pub fn component_grantee_snapshot(
        &self,
        component_id: ComponentInstanceId,
    ) -> Result<ComponentGranteeSnapshot, RequestError> {
        self.components
            .get(component_id)
            .map(ComponentGranteeSnapshot::from_record)
            .ok_or(RequestError::UnknownRequest)
    }
}

impl Default for GuestControlPlane {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors produced by deterministic version selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VersionSelectionError {
    /// An advertised range or minimum is malformed.
    InvalidOffer,
    /// The two offers have no compatible major/minor version.
    NoCommonVersion,
    /// A selected version is outside one of the advertised constraints.
    SelectionOutsideOffer,
    /// The selected version violates a peer's minimum acceptable version.
    MinimumNotMet,
}

/// Selects the highest common version from two single-major intervals.
pub fn select_version(
    local_range: VersionRange,
    local_minimum: Version,
    peer_range: VersionRange,
    peer_minimum: Version,
) -> Result<Version, VersionSelectionError> {
    local_range
        .validate()
        .map_err(|_| VersionSelectionError::InvalidOffer)?;
    peer_range
        .validate()
        .map_err(|_| VersionSelectionError::InvalidOffer)?;
    if !local_range.contains(local_minimum) || !peer_range.contains(peer_minimum) {
        return Err(VersionSelectionError::InvalidOffer);
    }
    if local_range.min.major != peer_range.min.major {
        return Err(VersionSelectionError::NoCommonVersion);
    }
    let common_min = if local_range.min.minor > peer_range.min.minor {
        local_range.min.minor
    } else {
        peer_range.min.minor
    };
    let common_max = if local_range.max.minor < peer_range.max.minor {
        local_range.max.minor
    } else {
        peer_range.max.minor
    };
    if common_min > common_max {
        return Err(VersionSelectionError::NoCommonVersion);
    }
    let selected = Version {
        major: local_range.min.major,
        minor: common_max,
    };
    if selected < local_minimum || selected < peer_minimum {
        return Err(VersionSelectionError::MinimumNotMet);
    }
    Ok(selected)
}

fn validate_selection(
    local: HelloPayload,
    peer: HelloPayload,
    selection: VersionSelectionPayload,
    expected_instance_id: u64,
    expected_session_nonce: u64,
) -> Result<(), HandshakeError> {
    selection
        .validate()
        .map_err(HandshakeError::InvalidPayload)?;
    validate_feature_set(selection.version, selection.features)
        .map_err(HandshakeError::InvalidPayload)?;
    if selection.peer_instance_id != expected_instance_id
        || selection.session_nonce != expected_session_nonce
    {
        return Err(HandshakeError::SelectionBindingMismatch);
    }
    if !local.versions.contains(selection.version) || !peer.versions.contains(selection.version) {
        return Err(HandshakeError::SelectionOutsideOffer);
    }
    if selection.version < local.minimum_acceptable || selection.version < peer.minimum_acceptable {
        return Err(HandshakeError::MinimumNotMet);
    }
    if selection.features & !(local.features & peer.features & SUPPORTED_FEATURES) != 0 {
        return Err(HandshakeError::UnsupportedFeatures);
    }
    Ok(())
}

/// Precise handshake/session states. There are no independent boolean flags.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeState {
    /// No usable transport is attached.
    Disconnected,
    /// Transport exists and no HELLO has been accepted.
    TransportReady,
    /// The local HELLO is ready/committed for transport send; remote HELLO is absent.
    LocalHelloReady,
    /// A valid remote HELLO arrived before the local HELLO was committed.
    RemoteHelloReceived,
    /// Both local and remote HELLO values are known and committed.
    HelloExchanged,
    /// A version selection is awaiting its correlated confirmation.
    Negotiating,
    /// A version is committed and operational messages are allowed.
    Operational,
    /// Transport returned after a disconnect; a fresh HELLO is required.
    Reconnecting,
    /// A reset is pending; no operational messages are accepted.
    ResetProposed,
    /// New epoch is committed locally but requires a fresh HELLO.
    ResetCommitted,
    /// Transport loss occurred while reset outcome was unknowable.
    ResetIndeterminate,
    /// Handshake failed closed and requires reprovisioning.
    Incompatible,
    /// Clean shutdown is in progress.
    ShuttingDown,
    /// Session is closed.
    Closed,
}

/// Typed failures for handshake, reconnect, and reset transitions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeError {
    /// The state does not permit the requested operation.
    InvalidTransition,
    /// A peer role is invalid or equal to the local role.
    InvalidRole,
    /// The payload failed bounded semantic validation.
    InvalidPayload(PayloadError),
    /// A peer advertised an older epoch.
    StaleEpoch,
    /// A peer advertised an unauthorized future epoch.
    FutureEpoch,
    /// Epoch zero or the fail-closed sentinel was requested.
    InvalidEpoch,
    /// HELLO instance identity does not match the established peer.
    ConflictingHello,
    /// An identical duplicate was received in a context where it is not useful.
    DuplicateHello,
    /// Negotiation request/response has no matching pending request.
    UnexpectedResponse,
    /// A response was received more than once or after completion.
    DuplicateResponse,
    /// The selected version is not in both offers.
    SelectionOutsideOffer,
    /// The selected version violates a minimum acceptable version.
    MinimumNotMet,
    /// The selection is not implemented by this peer.
    UnsupportedVersion,
    /// The selected feature bits are not in the common feature set.
    UnsupportedFeatures,
    /// Selection does not bind to the peer HELLO instance.
    SelectionBindingMismatch,
    /// A second reset conflicts with the pending proposal.
    ResetConflict,
    /// Request ID is zero or does not match the pending operation.
    InvalidRequestId,
    /// Reset cannot be recovered safely after timeout.
    ResetTimeout,
    /// Reset outcome is unknowable because transport was lost during reset.
    ResetIndeterminate,
    /// An operational frame arrived before negotiation or after reset.
    OperationalFrameTooEarly,
    /// Frame epoch does not match the only accepted epoch.
    InvalidFrameEpoch,
}

/// Result classification for a received HELLO.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HelloDisposition {
    /// First valid HELLO for this handshake.
    Accepted,
    /// Byte-identical HELLO repeated without changing state.
    DuplicateIdentical,
}

/// Result classification for a received negotiation or reset message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandshakeDisposition {
    /// First valid message was accepted.
    Accepted,
    /// Byte-identical request was repeated and has the same result.
    DuplicateIdentical,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PendingNegotiation {
    request_id: u64,
    selection: VersionSelectionPayload,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PendingReset {
    request_id: u64,
    payload: ResetEpochPayload,
    old_epoch: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PeerIdentity {
    role: Role,
    epoch: u64,
    instance_id: u64,
    session_nonce: u64,
}

/// Exact semantic identity of one committed operational session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OperationalSessionBinding {
    /// Active epoch.
    epoch: u64,
    /// Version committed by bilateral negotiation.
    selected_version: Version,
    /// Local endpoint role.
    local_role: Role,
    /// Local HELLO instance identity.
    local_instance_id: u64,
    /// Local HELLO session nonce.
    local_session_nonce: u64,
    /// Peer endpoint role.
    peer_role: Role,
    /// Peer HELLO instance identity.
    peer_instance_id: u64,
    /// Peer HELLO session nonce.
    peer_session_nonce: u64,
    /// Feature bits selected by negotiation.
    selected_features: u64,
}

impl OperationalSessionBinding {
    /// Returns the bound epoch.
    pub const fn epoch(self) -> u64 {
        self.epoch
    }
    /// Returns the negotiated version.
    pub const fn selected_version(self) -> Version {
        self.selected_version
    }
    /// Returns the local role.
    pub const fn local_role(self) -> Role {
        self.local_role
    }
    /// Returns the local instance identity.
    pub const fn local_instance_id(self) -> u64 {
        self.local_instance_id
    }
    /// Returns the local session nonce.
    pub const fn local_session_nonce(self) -> u64 {
        self.local_session_nonce
    }
    /// Returns the peer role.
    pub const fn peer_role(self) -> Role {
        self.peer_role
    }
    /// Returns the peer instance identity.
    pub const fn peer_instance_id(self) -> u64 {
        self.peer_instance_id
    }
    /// Returns the peer session nonce.
    pub const fn peer_session_nonce(self) -> u64 {
        self.peer_session_nonce
    }
    /// Returns the negotiated feature bits.
    pub const fn selected_features(self) -> u64 {
        self.selected_features
    }
}

impl PeerIdentity {
    const fn from_hello(hello: HelloPayload) -> Self {
        Self {
            role: hello.role,
            epoch: hello.epoch,
            instance_id: hello.instance_id,
            session_nonce: hello.session_nonce,
        }
    }
}

/// Bounded, role-aware handshake state machine for GCP-2.
pub struct Handshake {
    local: HelloPayload,
    peer: Option<HelloPayload>,
    expected_peer: Option<PeerIdentity>,
    state: HandshakeState,
    selected: Option<VersionSelectionPayload>,
    pending_negotiation: Option<PendingNegotiation>,
    pending_reset: Option<PendingReset>,
}

impl Handshake {
    /// Creates a handshake from a supervisor-issued local HELLO.
    pub fn new(local: HelloPayload) -> Result<Self, HandshakeError> {
        local.validate().map_err(HandshakeError::InvalidPayload)?;
        Ok(Self {
            local,
            peer: None,
            expected_peer: None,
            state: HandshakeState::Disconnected,
            selected: None,
            pending_negotiation: None,
            pending_reset: None,
        })
    }

    /// Returns the current state.
    pub const fn state(&self) -> HandshakeState {
        self.state
    }

    /// Returns the only epoch currently accepted by this session.
    pub const fn epoch(&self) -> u64 {
        self.local.epoch
    }

    /// Returns the local HELLO, including its current epoch.
    pub const fn local_hello(&self) -> HelloPayload {
        self.local
    }

    /// Returns the accepted peer HELLO, if any.
    pub const fn peer_hello(&self) -> Option<HelloPayload> {
        self.peer
    }

    /// Returns the committed version, if negotiation completed.
    pub const fn selected_version(&self) -> Option<Version> {
        match self.selected {
            Some(selection) => Some(selection.version),
            None => None,
        }
    }

    /// Returns the exact binding of a committed operational session.
    pub fn operational_binding(&self) -> Result<OperationalSessionBinding, HandshakeError> {
        if !matches!(
            self.state,
            HandshakeState::Operational | HandshakeState::ShuttingDown
        ) {
            return Err(HandshakeError::InvalidTransition);
        }
        let peer = self.peer.ok_or(HandshakeError::InvalidTransition)?;
        let selected = self.selected.ok_or(HandshakeError::InvalidTransition)?;
        Ok(OperationalSessionBinding {
            epoch: self.local.epoch,
            selected_version: selected.version,
            local_role: self.local.role,
            local_instance_id: self.local.instance_id,
            local_session_nonce: self.local.session_nonce,
            peer_role: peer.role,
            peer_instance_id: peer.instance_id,
            peer_session_nonce: peer.session_nonce,
            selected_features: selected.features,
        })
    }

    /// Makes a transport available without implying peer delivery or ordering.
    pub fn transport_ready(&mut self) -> Result<(), HandshakeError> {
        let retain_peer_identity = matches!(
            self.state,
            HandshakeState::Reconnecting | HandshakeState::ResetCommitted
        );
        if !matches!(
            self.state,
            HandshakeState::Disconnected
                | HandshakeState::Reconnecting
                | HandshakeState::ResetCommitted
        ) {
            return Err(HandshakeError::InvalidTransition);
        }
        if !retain_peer_identity {
            self.expected_peer = None;
        }
        self.peer = None;
        self.selected = None;
        self.pending_negotiation = None;
        self.pending_reset = None;
        self.state = HandshakeState::TransportReady;
        Ok(())
    }

    /// Returns the local HELLO and records that it is available for sending.
    pub fn local_hello_to_send(&mut self) -> Result<HelloPayload, HandshakeError> {
        if !matches!(
            self.state,
            HandshakeState::TransportReady
                | HandshakeState::LocalHelloReady
                | HandshakeState::RemoteHelloReceived
        ) {
            return Err(HandshakeError::InvalidTransition);
        }
        if self.state == HandshakeState::RemoteHelloReceived {
            self.state = HandshakeState::HelloExchanged;
        } else {
            self.state = HandshakeState::LocalHelloReady;
        }
        Ok(self.local)
    }

    /// Accepts a remote HELLO, with identical duplicates being harmless.
    pub fn receive_hello(
        &mut self,
        hello: HelloPayload,
    ) -> Result<HelloDisposition, HandshakeError> {
        hello.validate().map_err(HandshakeError::InvalidPayload)?;
        if hello.role == self.local.role {
            return Err(HandshakeError::InvalidRole);
        }
        if hello.epoch < self.local.epoch {
            return Err(HandshakeError::StaleEpoch);
        }
        if hello.epoch > self.local.epoch {
            return Err(HandshakeError::FutureEpoch);
        }
        if let Some(expected) = self.expected_peer {
            if expected != PeerIdentity::from_hello(hello) {
                return Err(HandshakeError::ConflictingHello);
            }
        }
        if let Some(previous) = self.peer {
            if previous == hello {
                return Ok(HelloDisposition::DuplicateIdentical);
            }
            return Err(HandshakeError::ConflictingHello);
        }
        if !matches!(
            self.state,
            HandshakeState::TransportReady
                | HandshakeState::LocalHelloReady
                | HandshakeState::RemoteHelloReceived
        ) {
            return Err(HandshakeError::InvalidTransition);
        }
        self.peer = Some(hello);
        self.expected_peer = Some(PeerIdentity::from_hello(hello));
        if self.state == HandshakeState::LocalHelloReady {
            self.state = HandshakeState::HelloExchanged;
        } else {
            self.state = HandshakeState::RemoteHelloReceived;
        }
        Ok(HelloDisposition::Accepted)
    }

    /// Selects the highest common version. Only the supervisor may initiate it.
    pub fn begin_negotiation(
        &mut self,
        request_id: u64,
    ) -> Result<VersionSelectionPayload, HandshakeError> {
        if self.local.role != Role::Supervisor || request_id == 0 {
            return Err(if request_id == 0 {
                HandshakeError::InvalidRequestId
            } else {
                HandshakeError::InvalidRole
            });
        }
        if self.state != HandshakeState::HelloExchanged {
            return Err(HandshakeError::InvalidTransition);
        }
        let peer = self.peer.ok_or(HandshakeError::InvalidTransition)?;
        let version = select_version(
            self.local.versions,
            self.local.minimum_acceptable,
            peer.versions,
            peer.minimum_acceptable,
        )
        .map_err(|error| match error {
            VersionSelectionError::InvalidOffer => {
                HandshakeError::InvalidPayload(PayloadError::InvalidVersionRange)
            }
            VersionSelectionError::NoCommonVersion
            | VersionSelectionError::SelectionOutsideOffer => HandshakeError::SelectionOutsideOffer,
            VersionSelectionError::MinimumNotMet => HandshakeError::MinimumNotMet,
        })?;
        if version.major != SUPPORTED_MAJOR || version.minor > MAX_SUPPORTED_MINOR {
            return Err(HandshakeError::UnsupportedVersion);
        }
        let selection = VersionSelectionPayload {
            version,
            features: if version.minor >= 1 {
                self.local.features & peer.features & SUPPORTED_FEATURES
            } else {
                0
            },
            peer_instance_id: peer.instance_id,
            session_nonce: peer.session_nonce,
        };
        selection
            .validate()
            .map_err(HandshakeError::InvalidPayload)?;
        self.pending_negotiation = Some(PendingNegotiation {
            request_id,
            selection,
        });
        self.state = HandshakeState::Negotiating;
        Ok(selection)
    }

    /// Accepts a supervisor's version selection on the guest side.
    pub fn receive_negotiation(
        &mut self,
        request_id: u64,
        selection: VersionSelectionPayload,
    ) -> Result<HandshakeDisposition, HandshakeError> {
        if self.local.role != Role::GuestAgent || request_id == 0 {
            return Err(if request_id == 0 {
                HandshakeError::InvalidRequestId
            } else {
                HandshakeError::InvalidRole
            });
        }
        let peer = self.peer.ok_or(HandshakeError::InvalidTransition)?;
        if self.state == HandshakeState::Negotiating {
            if self.pending_negotiation
                == Some(PendingNegotiation {
                    request_id,
                    selection,
                })
            {
                return Ok(HandshakeDisposition::DuplicateIdentical);
            }
            return Err(HandshakeError::DuplicateResponse);
        }
        if self.state != HandshakeState::HelloExchanged {
            return Err(HandshakeError::InvalidTransition);
        }
        validate_selection(
            self.local,
            peer,
            selection,
            self.local.instance_id,
            self.local.session_nonce,
        )?;
        self.pending_negotiation = Some(PendingNegotiation {
            request_id,
            selection,
        });
        self.state = HandshakeState::Negotiating;
        Ok(HandshakeDisposition::Accepted)
    }

    /// Confirms a pending selection after the correlated response/ack was sent or received.
    pub fn confirm_negotiation(
        &mut self,
        request_id: u64,
        selection: VersionSelectionPayload,
    ) -> Result<(), HandshakeError> {
        let peer = self.peer.ok_or(HandshakeError::InvalidTransition)?;
        if self.state != HandshakeState::Negotiating {
            return if self.state == HandshakeState::Operational && self.selected == Some(selection)
            {
                Err(HandshakeError::DuplicateResponse)
            } else {
                Err(HandshakeError::UnexpectedResponse)
            };
        }
        if self.pending_negotiation
            != Some(PendingNegotiation {
                request_id,
                selection,
            })
        {
            return Err(HandshakeError::UnexpectedResponse);
        }
        let expected_instance_id = if self.local.role == Role::Supervisor {
            peer.instance_id
        } else {
            self.local.instance_id
        };
        let expected_session_nonce = if self.local.role == Role::Supervisor {
            peer.session_nonce
        } else {
            self.local.session_nonce
        };
        validate_selection(
            self.local,
            peer,
            selection,
            expected_instance_id,
            expected_session_nonce,
        )?;
        self.selected = Some(selection);
        self.pending_negotiation = None;
        self.state = HandshakeState::Operational;
        Ok(())
    }

    /// Marks a transport loss. It never implies delivery or replay of requests.
    pub fn disconnect(&mut self) -> Result<(), HandshakeError> {
        if matches!(
            self.state,
            HandshakeState::Incompatible | HandshakeState::Closed | HandshakeState::ShuttingDown
        ) {
            return Err(HandshakeError::InvalidTransition);
        }
        if matches!(
            self.state,
            HandshakeState::ResetProposed | HandshakeState::ResetCommitted
        ) {
            self.state = HandshakeState::ResetIndeterminate;
            return Err(HandshakeError::ResetIndeterminate);
        }
        self.peer = None;
        self.selected = None;
        self.pending_negotiation = None;
        self.state = HandshakeState::Reconnecting;
        Ok(())
    }

    /// Proposes a strictly newer epoch. The current epoch remains active only for reset control.
    pub fn propose_reset(
        &mut self,
        request_id: u64,
        new_epoch: u64,
    ) -> Result<ResetEpochPayload, HandshakeError> {
        if self.local.role != Role::Supervisor || request_id == 0 {
            return Err(if request_id == 0 {
                HandshakeError::InvalidRequestId
            } else {
                HandshakeError::InvalidRole
            });
        }
        if self.state != HandshakeState::Operational {
            return Err(HandshakeError::InvalidTransition);
        }
        if new_epoch <= self.local.epoch || new_epoch == 0 || new_epoch > MAX_ACTIVE_EPOCH {
            return Err(HandshakeError::InvalidEpoch);
        }
        let peer = self.peer.ok_or(HandshakeError::InvalidTransition)?;
        let payload = ResetEpochPayload {
            new_epoch,
            peer_instance_id: peer.instance_id,
            session_nonce: peer.session_nonce,
        };
        payload.validate().map_err(HandshakeError::InvalidPayload)?;
        self.pending_reset = Some(PendingReset {
            request_id,
            payload,
            old_epoch: self.local.epoch,
        });
        self.state = HandshakeState::ResetProposed;
        Ok(payload)
    }

    /// Accepts a reset request on the guest without activating the new epoch yet.
    pub fn receive_reset(
        &mut self,
        request_id: u64,
        payload: ResetEpochPayload,
    ) -> Result<HandshakeDisposition, HandshakeError> {
        if self.local.role != Role::GuestAgent || request_id == 0 {
            return Err(if request_id == 0 {
                HandshakeError::InvalidRequestId
            } else {
                HandshakeError::InvalidRole
            });
        }
        payload.validate().map_err(HandshakeError::InvalidPayload)?;
        if payload.peer_instance_id != self.local.instance_id
            || payload.session_nonce != self.local.session_nonce
        {
            return Err(HandshakeError::SelectionBindingMismatch);
        }
        if payload.new_epoch <= self.local.epoch {
            return Err(HandshakeError::StaleEpoch);
        }
        let pending = PendingReset {
            request_id,
            payload,
            old_epoch: self.local.epoch,
        };
        if self.state == HandshakeState::ResetProposed {
            return if self.pending_reset == Some(pending) {
                Ok(HandshakeDisposition::DuplicateIdentical)
            } else {
                Err(HandshakeError::ResetConflict)
            };
        }
        if self.state != HandshakeState::Operational {
            return Err(HandshakeError::InvalidTransition);
        }
        self.pending_reset = Some(pending);
        self.state = HandshakeState::ResetProposed;
        Ok(HandshakeDisposition::Accepted)
    }

    /// Commits after the guest's transport `send()` accepted the old-epoch ACK.
    ///
    /// `sent` means local adapter acceptance only; it does not mean delivery,
    /// peer receipt, or bilateral commit. Loss after this point is indeterminate.
    pub fn commit_reset_ack_sent(&mut self, request_id: u64) -> Result<(), HandshakeError> {
        if self.local.role != Role::GuestAgent {
            return Err(HandshakeError::InvalidRole);
        }
        self.commit_reset(request_id)
    }

    /// Commits a reset after the supervisor receives the old-epoch acknowledgement.
    pub fn accept_reset_ack(
        &mut self,
        request_id: u64,
        payload: ResetEpochPayload,
    ) -> Result<(), HandshakeError> {
        if self.local.role != Role::Supervisor || self.state != HandshakeState::ResetProposed {
            return Err(HandshakeError::InvalidTransition);
        }
        let pending = self
            .pending_reset
            .ok_or(HandshakeError::UnexpectedResponse)?;
        if pending.request_id != request_id
            || pending.payload != payload
            || pending.old_epoch != self.local.epoch
        {
            return Err(HandshakeError::UnexpectedResponse);
        }
        self.commit_reset(request_id)
    }

    fn commit_reset(&mut self, request_id: u64) -> Result<(), HandshakeError> {
        let pending = self
            .pending_reset
            .ok_or(HandshakeError::UnexpectedResponse)?;
        if pending.request_id != request_id {
            return Err(HandshakeError::UnexpectedResponse);
        }
        self.local.epoch = pending.payload.new_epoch;
        if let Some(expected) = self.expected_peer {
            self.expected_peer = Some(PeerIdentity {
                epoch: pending.payload.new_epoch,
                ..expected
            });
        }
        self.peer = None;
        self.selected = None;
        self.pending_negotiation = None;
        self.pending_reset = None;
        self.state = HandshakeState::ResetCommitted;
        Ok(())
    }

    /// Fails closed if reset control times out before both sides commit.
    pub fn reset_timeout(&mut self) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::ResetProposed {
            return Err(HandshakeError::InvalidTransition);
        }
        self.state = HandshakeState::Incompatible;
        Err(HandshakeError::ResetTimeout)
    }

    /// Validates whether a frame can be admitted to this state machine.
    pub fn validate_frame(
        &self,
        message_type: MessageType,
        epoch: u64,
    ) -> Result<(), HandshakeError> {
        if epoch < self.local.epoch {
            return Err(HandshakeError::StaleEpoch);
        }
        if epoch > self.local.epoch {
            return Err(HandshakeError::FutureEpoch);
        }
        match message_type {
            MessageType::Hello => Ok(()),
            MessageType::NegotiateVersion if self.state == HandshakeState::Negotiating => Ok(()),
            MessageType::ResetEpoch
                if matches!(
                    self.state,
                    HandshakeState::Operational | HandshakeState::ResetProposed
                ) =>
            {
                Ok(())
            }
            _ if self.state == HandshakeState::Operational => Ok(()),
            _ => Err(HandshakeError::OperationalFrameTooEarly),
        }
    }

    /// Begins clean shutdown; no new negotiation or reset can start afterwards.
    pub fn begin_shutdown(&mut self) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::Operational {
            return Err(HandshakeError::InvalidTransition);
        }
        self.state = HandshakeState::ShuttingDown;
        Ok(())
    }

    /// Closes a previously initiated shutdown.
    pub fn close(&mut self) -> Result<(), HandshakeError> {
        if self.state != HandshakeState::ShuttingDown {
            return Err(HandshakeError::InvalidTransition);
        }
        self.state = HandshakeState::Closed;
        Ok(())
    }
}

// ─── Adapter-level HELLO / capability negotiation (lane 05 seam) ───────
//
// `Handshake` is the full GCP-2 session machine: bilateral HELLO, version
// selection via `NEGOTIATE_VERSION`, epoch reset, shutdown. The transport
// adapter needs a narrower bring-up before any negotiated-feature frame
// may be admitted: send the local HELLO, accept the peer's HELLO, commit
// the feature intersection, then gate dispatch on the result. That seam is
// `Negotiation` — allocation-free, bounded, and deliberately strict
// (linear states, duplicate HELLO rejected, deadline-enforced, fail-closed
// on contradictory peer input).

/// Precise states of the adapter-level capability negotiation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NegotiationState {
    /// No local HELLO has been committed for sending.
    Init,
    /// Local HELLO committed; the peer's capability HELLO must arrive
    /// before the send-committed deadline.
    HelloSent,
    /// Peer HELLO accepted; the pending feature intersection is computed
    /// and awaits [`Negotiation::commit`].
    CapsExchanged,
    /// The negotiated feature set is committed; `negotiated_features` and
    /// `feature_negotiated` are authoritative for dispatch gating.
    Ready,
    /// Terminal failure: deadline expiry, contradictory peer input, or
    /// caller veto. A `Failed` machine never recovers — a new transport
    /// requires a fresh `Negotiation`.
    Failed,
}

/// Typed failures for the adapter-level capability negotiation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NegotiationError {
    /// The current state does not permit the operation.
    InvalidTransition,
    /// A HELLO payload failed bounded semantic validation.
    InvalidHello(PayloadError),
    /// The peer HELLO claimed the local endpoint's own role.
    InvalidRole,
    /// The peer HELLO advertised an older epoch.
    StaleEpoch,
    /// The peer HELLO advertised a future epoch.
    FutureEpoch,
    /// A second HELLO contradicted the accepted peer identity.
    ConflictingHello,
    /// A HELLO repeated after capability exchange — the seam rejects
    /// re-negotiation; a fresh `Negotiation` is required instead.
    DuplicateHello,
    /// The configured timeout is zero or the committed deadline overflowed.
    InvalidDeadline,
    /// Logical time moved backwards.
    TickWentBackwards,
    /// Negotiation did not reach `Ready` before the committed deadline.
    Timeout,
}

/// Bounded adapter-level HELLO/capability negotiation machine.
///
/// Strict linear bring-up: `Init` → `HelloSent` → `CapsExchanged` →
/// `Ready`, with terminal `Failed`. The local endpoint speaks first (this
/// seam is the initiator side — e.g. the supervisor on the linux-bridge
/// UART); a peer HELLO before the local send is a sequencing error.
/// The peer HELLO's `features` word is masked to [`NEGOTIABLE_FEATURES`]
/// — this build's negotiable feature table — before intersection, so an
/// unknown or unoffered bit can never appear in the committed set. A
/// negotiated bit (for the draft: `FEATURE_GUEST_EXEC`) is the *only* key
/// that unlocks admission of negotiated-feature extension frames.
///
/// Failure discipline: a peer HELLO that fails validation or contradicts
/// the session (same role, stale/future epoch, conflicting second HELLO)
/// moves the machine to `Failed` alongside the error — such input can
/// never lead to a negotiated session. A byte-identical repeat after
/// acceptance is refused with [`NegotiationError::DuplicateHello`]
/// *without* killing the exchange. `tick` enforces the send-committed
/// deadline; `fail` lets the caller veto (transport loss, teardown).
pub struct Negotiation {
    local: HelloPayload,
    peer: Option<HelloPayload>,
    state: NegotiationState,
    /// `local.features & NEGOTIABLE_FEATURES` — what this build offers.
    offered: u64,
    /// Pending intersection computed at `CapsExchanged`.
    pending: u64,
    /// Committed negotiated set — authoritative only in `Ready`.
    negotiated: u64,
    /// Configured peer-HELLO window in logical ticks (non-zero).
    timeout: u64,
    /// Absolute logical deadline committed by `local_hello_to_send`.
    deadline: u64,
    /// Last logical tick observed — regression is an error.
    last_tick: u64,
}

impl Negotiation {
    /// Creates a negotiation bound to the local HELLO. `timeout` is the
    /// logical-tick window in which the peer HELLO must arrive after the
    /// local send commit; it must be non-zero. The local HELLO is fully
    /// validated and its `features` word masked to the negotiable table,
    /// so a bit this build does not implement can never be offered.
    pub fn new(local: HelloPayload, timeout: u64) -> Result<Self, NegotiationError> {
        local.validate().map_err(NegotiationError::InvalidHello)?;
        if timeout == 0 {
            return Err(NegotiationError::InvalidDeadline);
        }
        Ok(Self {
            local,
            peer: None,
            state: NegotiationState::Init,
            offered: local.features & NEGOTIABLE_FEATURES,
            pending: 0,
            negotiated: 0,
            timeout,
            deadline: 0,
            last_tick: 0,
        })
    }

    /// Returns the current state.
    pub const fn state(&self) -> NegotiationState {
        self.state
    }

    /// Returns the local HELLO bound at construction.
    pub const fn local_hello(&self) -> HelloPayload {
        self.local
    }

    /// Returns the accepted peer HELLO, if any.
    pub const fn peer_hello(&self) -> Option<HelloPayload> {
        self.peer
    }

    /// Returns the local feature offer after masking to the negotiable
    /// table.
    pub const fn offered_features(&self) -> u64 {
        self.offered
    }

    /// Returns the committed negotiated feature set — zero until `Ready`.
    pub const fn negotiated_features(&self) -> u64 {
        if matches!(self.state, NegotiationState::Ready) {
            self.negotiated
        } else {
            0
        }
    }

    /// Tests whether a single feature bit was negotiated: `Ready` and the
    /// bit is present in the committed set. `bit` must be non-zero.
    pub const fn feature_negotiated(&self, bit: u64) -> bool {
        matches!(self.state, NegotiationState::Ready)
            && bit != 0
            && self.negotiated & bit == bit
    }

    /// Returns the absolute logical deadline committed at send, if any.
    pub const fn deadline(&self) -> u64 {
        self.deadline
    }

    /// Returns the local HELLO for serialization and commits the peer
    /// deadline — `Init` → `HelloSent`. In `HelloSent` the identical
    /// payload is returned again for byte-level retransmission; the
    /// deadline does not move (it bounds the negotiation, not one emit).
    pub fn local_hello_to_send(&mut self, now: u64) -> Result<HelloPayload, NegotiationError> {
        if now < self.last_tick {
            return Err(NegotiationError::TickWentBackwards);
        }
        match self.state {
            NegotiationState::Init => {
                self.deadline = now
                    .checked_add(self.timeout)
                    .ok_or(NegotiationError::InvalidDeadline)?;
                self.last_tick = now;
                self.state = NegotiationState::HelloSent;
                Ok(self.local)
            }
            NegotiationState::HelloSent => Ok(self.local),
            _ => Err(NegotiationError::InvalidTransition),
        }
    }

    /// Accepts the peer's capability HELLO — `HelloSent` →
    /// `CapsExchanged`. The pending negotiated set is the local offer
    /// intersected with the peer's offer masked to [`NEGOTIABLE_FEATURES`].
    ///
    /// Semantic failures are fail-closed (`Failed`): a HELLO that is
    /// invalid, claims the local role, or carries a stale/future epoch
    /// can never produce a negotiated session. A byte-identical repeat in
    /// `CapsExchanged`/`Ready` is `DuplicateHello` without state change; a
    /// *different* second HELLO is `ConflictingHello` and fails closed.
    pub fn receive_hello(&mut self, peer: HelloPayload) -> Result<(), NegotiationError> {
        match self.state {
            NegotiationState::HelloSent => {}
            NegotiationState::CapsExchanged | NegotiationState::Ready => {
                if self.peer == Some(peer) {
                    return Err(NegotiationError::DuplicateHello);
                }
                self.state = NegotiationState::Failed;
                return Err(NegotiationError::ConflictingHello);
            }
            _ => return Err(NegotiationError::InvalidTransition),
        }
        peer.validate()
            .map_err(|error| self.fail_closed(NegotiationError::InvalidHello(error)))?;
        if peer.role == self.local.role {
            return Err(self.fail_closed(NegotiationError::InvalidRole));
        }
        if peer.epoch < self.local.epoch {
            return Err(self.fail_closed(NegotiationError::StaleEpoch));
        }
        if peer.epoch > self.local.epoch {
            return Err(self.fail_closed(NegotiationError::FutureEpoch));
        }
        self.pending = self.offered & (peer.features & NEGOTIABLE_FEATURES);
        self.peer = Some(peer);
        self.state = NegotiationState::CapsExchanged;
        Ok(())
    }

    /// Commits the pending intersection as the session's negotiated set —
    /// `CapsExchanged` → `Ready`. Returns the committed bits; a zero
    /// result is legal and simply gates nothing open.
    pub fn commit(&mut self) -> Result<u64, NegotiationError> {
        if self.state != NegotiationState::CapsExchanged {
            return Err(NegotiationError::InvalidTransition);
        }
        self.negotiated = self.pending;
        self.state = NegotiationState::Ready;
        Ok(self.negotiated)
    }

    /// Pumps the negotiation deadline. `HelloSent`/`CapsExchanged` past
    /// the committed deadline fail closed with [`NegotiationError::Timeout`]
    /// — the negotiation never reaches `Ready`, so negotiated-feature
    /// frames stay inadmissible. Terminal states ignore ticks.
    pub fn tick(&mut self, now: u64) -> Result<(), NegotiationError> {
        if now < self.last_tick {
            return Err(NegotiationError::TickWentBackwards);
        }
        self.last_tick = now;
        match self.state {
            NegotiationState::HelloSent | NegotiationState::CapsExchanged
                if now >= self.deadline =>
            {
                self.state = NegotiationState::Failed;
                Err(NegotiationError::Timeout)
            }
            _ => Ok(()),
        }
    }

    /// Fails the negotiation terminally — transport loss, teardown, or a
    /// caller veto. Legal from every state including `Ready` (a negotiated
    /// set must not outlive its transport); idempotent on `Failed`.
    pub fn fail(&mut self) {
        self.state = NegotiationState::Failed;
    }

    /// Moves the machine to `Failed` and returns the error.
    fn fail_closed(&mut self, error: NegotiationError) -> NegotiationError {
        self.state = NegotiationState::Failed;
        error
    }
}

/// Metadata needed to admit one telemetry event without coupling core to a transport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TelemetryMeta {
    /// Message kind.
    pub message_type: MessageType,
    /// Must be exactly `EVENT` for GCP-3.
    pub flags: Flags,
    /// Must be zero for an event.
    pub request_id: u64,
    /// Frame epoch.
    pub epoch: u64,
    /// Must be zero for GCP-3.
    pub service_id: u64,
    /// Must be `OK` for an event.
    pub status: StatusCode,
    /// Must equal the selected handshake version.
    pub version: Version,
}

/// Telemetry admission and liveness errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TelemetryError {
    /// Handshake is not operational or monitor is not active.
    InvalidState,
    /// Event came from the wrong endpoint role.
    WrongEndpoint,
    /// Header fields do not match the GCP-3 event contract.
    InvalidHeader,
    /// Event epoch does not equal the operational epoch.
    InvalidEpoch,
    /// Event version is not the selected version.
    InvalidVersion,
    /// Reconnect identity does not equal the retained operational binding.
    BindingMismatch,
    /// Payload failed bounded validation.
    InvalidPayload(PayloadError),
    /// Sequence is older than the retained floor.
    StaleSequence,
    /// Same sequence carried different content.
    ConflictingDuplicate,
    /// Guest logical tick regressed.
    TickWentBackwards,
    /// Telemetry work budget for this logical tick is exhausted.
    WorkLimit,
    /// A logical-time calculation would overflow.
    ArithmeticOverflow,
    /// Crash is terminal within the current epoch.
    CrashedTerminal,
    /// Recovery requires an explicit supervisor commit.
    RecoveryRequired,
}

/// Classification of a valid, bounded telemetry event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TelemetryDisposition {
    /// New content advanced a stream.
    Accepted,
    /// Byte-identical content repeated without effects.
    DuplicateIdentical,
    /// Older content was safely ignored.
    Stale,
}

/// Supervisor-side liveness state, deliberately separate from handshake state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LivenessState {
    /// No operational telemetry context is active.
    Inactive,
    /// Operational handshake exists but no new heartbeat arrived.
    AwaitingFirstHeartbeat,
    /// Recent heartbeat activity is present.
    Healthy,
    /// Heartbeat absence crossed the degraded threshold.
    Degraded,
    /// Heartbeat absence crossed the unresponsive threshold.
    Unresponsive,
    /// Activity returned after unresponsive; explicit recovery is required.
    RecoveryPending,
    /// A crash report made the epoch terminal.
    Crashed,
}

/// Deterministically derived effective runtime status.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum EffectiveRuntimeStatus {
    /// No active operational context.
    Inactive,
    /// Operational context has not yet demonstrated liveness.
    AwaitingHeartbeat,
    /// Healthy is the least severe active status.
    Healthy,
    /// Degraded liveness or health.
    Degraded,
    /// Unhealthy declared health or recovery pending.
    Unhealthy,
    /// Liveness is unresponsive.
    Unresponsive,
    /// Crash is terminal.
    Crashed,
}

/// Bounded logical-time and telemetry-work configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TelemetryConfig {
    /// Deadline for the first heartbeat after operational commit.
    pub first_heartbeat_after: u64,
    /// Silence threshold for `Degraded`.
    pub degraded_after: u64,
    /// Silence threshold for `Unresponsive`.
    pub unresponsive_after: u64,
    /// Maximum accepted telemetry events per supervisor tick.
    pub max_events_per_tick: u16,
}

impl TelemetryConfig {
    /// Validates non-zero ordered thresholds and bounded work.
    pub const fn validate(self) -> Result<(), TelemetryError> {
        if self.first_heartbeat_after == 0
            || self.degraded_after == 0
            || self.unresponsive_after == 0
            || self.first_heartbeat_after > self.degraded_after
            || self.degraded_after >= self.unresponsive_after
            || self.max_events_per_tick == 0
        {
            return Err(TelemetryError::InvalidState);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CrashRecord {
    sequence: u64,
    guest_logical_tick: u64,
    scope: CrashScope,
    kind: CrashKind,
    reason_code: u32,
    detail_len: usize,
    detail_digest: u64,
}

/// Public terminal crash summary retained for the remainder of an epoch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CrashSummary {
    /// Crash report sequence.
    pub sequence: u64,
    /// Guest logical tick at the crash.
    pub guest_logical_tick: u64,
    /// Crash scope.
    pub scope: CrashScope,
    /// Crash kind.
    pub kind: CrashKind,
    /// Opaque diagnostic reason code.
    pub reason_code: u32,
    /// Detail length in bytes.
    pub detail_len: usize,
    /// Non-authenticating diagnostic digest.
    pub detail_digest: u64,
}

impl From<CrashRecord> for CrashSummary {
    fn from(record: CrashRecord) -> Self {
        Self {
            sequence: record.sequence,
            guest_logical_tick: record.guest_logical_tick,
            scope: record.scope,
            kind: record.kind,
            reason_code: record.reason_code,
            detail_len: record.detail_len,
            detail_digest: record.detail_digest,
        }
    }
}

impl CrashRecord {
    const fn from_report(report: CrashReport<'_>) -> Self {
        Self {
            sequence: report.sequence,
            guest_logical_tick: report.guest_logical_tick,
            scope: report.scope,
            kind: report.kind,
            reason_code: report.reason_code,
            detail_len: report.detail.len(),
            detail_digest: report.detail_digest,
        }
    }
}

/// Bounded supervisor telemetry monitor. No heap or transport types are used.
pub struct TelemetryMonitor {
    config: TelemetryConfig,
    epoch: u64,
    active: bool,
    liveness: LivenessState,
    started_at: u64,
    last_supervisor_tick: u64,
    work_tick: u64,
    work_count: u16,
    heartbeat_floor: u64,
    last_heartbeat: Option<HeartbeatPayload>,
    last_heartbeat_at: Option<u64>,
    last_guest_logical_tick: Option<u64>,
    health_floor: u64,
    last_health: Option<HealthPayload>,
    crash_floor: u64,
    last_crash: Option<CrashRecord>,
    binding: Option<OperationalSessionBinding>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TelemetryPlan {
    liveness: LivenessState,
    last_supervisor_tick: u64,
    work_tick: u64,
    work_count: u16,
}

impl TelemetryMonitor {
    /// Creates an inactive monitor with validated bounded configuration.
    pub fn new(config: TelemetryConfig) -> Result<Self, TelemetryError> {
        config.validate()?;
        Ok(Self {
            config,
            epoch: 0,
            active: false,
            liveness: LivenessState::Inactive,
            started_at: 0,
            last_supervisor_tick: 0,
            work_tick: 0,
            work_count: 0,
            heartbeat_floor: 0,
            last_heartbeat: None,
            last_heartbeat_at: None,
            last_guest_logical_tick: None,
            health_floor: 0,
            last_health: None,
            crash_floor: 0,
            last_crash: None,
            binding: None,
        })
    }

    /// Returns liveness state.
    pub const fn liveness(&self) -> LivenessState {
        self.liveness
    }

    /// Returns the active epoch, or zero when inactive.
    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Returns the retained heartbeat sequence floor.
    pub const fn heartbeat_floor(&self) -> u64 {
        self.heartbeat_floor
    }

    /// Returns the retained health sequence floor.
    pub const fn health_floor(&self) -> u64 {
        self.health_floor
    }

    /// Returns the retained crash sequence floor.
    pub const fn crash_floor(&self) -> u64 {
        self.crash_floor
    }

    /// Returns the number of valid event admissions consumed in the current tick.
    pub const fn work_count(&self) -> u16 {
        self.work_count
    }

    /// Returns the logical tick whose admission budget is active.
    pub const fn work_tick(&self) -> u64 {
        self.work_tick
    }

    /// Returns the latest supervisor logical tick observed by the monitor.
    pub const fn last_supervisor_tick(&self) -> u64 {
        self.last_supervisor_tick
    }

    /// Returns the single guest logical tick floor shared by all telemetry streams.
    pub const fn last_guest_logical_tick(&self) -> Option<u64> {
        self.last_guest_logical_tick
    }

    /// Returns the last declared health report, if one was accepted.
    pub const fn last_reported_health(&self) -> Option<HealthPayload> {
        self.last_health
    }

    /// Returns the first terminal crash summary retained for this epoch.
    pub fn last_crash(&self) -> Option<CrashSummary> {
        self.last_crash.map(CrashSummary::from)
    }

    /// Derives effective status from liveness, health and crash severity.
    pub fn effective_status(&self) -> EffectiveRuntimeStatus {
        if self.liveness == LivenessState::Inactive {
            return EffectiveRuntimeStatus::Inactive;
        }
        if self.liveness == LivenessState::Crashed || self.last_crash.is_some() {
            return EffectiveRuntimeStatus::Crashed;
        }
        let liveness = match self.liveness {
            LivenessState::Inactive => EffectiveRuntimeStatus::Inactive,
            LivenessState::AwaitingFirstHeartbeat => EffectiveRuntimeStatus::AwaitingHeartbeat,
            LivenessState::Healthy => EffectiveRuntimeStatus::Healthy,
            LivenessState::Degraded => EffectiveRuntimeStatus::Degraded,
            LivenessState::Unresponsive => EffectiveRuntimeStatus::Unresponsive,
            LivenessState::RecoveryPending => EffectiveRuntimeStatus::Unhealthy,
            LivenessState::Crashed => EffectiveRuntimeStatus::Crashed,
        };
        match self.last_health.map(|value| value.state) {
            None | Some(HealthState::Healthy) => liveness,
            Some(HealthState::Degraded) => liveness.max(EffectiveRuntimeStatus::Degraded),
            Some(HealthState::Unhealthy | HealthState::Recovering) => {
                liveness.max(EffectiveRuntimeStatus::Unhealthy)
            }
        }
    }

    fn validate_operational_session(
        session: &Handshake,
        expected_epoch: u64,
    ) -> Result<OperationalSessionBinding, TelemetryError> {
        let binding = session
            .operational_binding()
            .map_err(|_| TelemetryError::InvalidState)?;
        if binding.epoch != expected_epoch {
            return Err(TelemetryError::InvalidEpoch);
        }
        Ok(binding)
    }

    fn activate_epoch(
        &mut self,
        binding: OperationalSessionBinding,
        start_tick: u64,
        clear_streams: bool,
    ) {
        if clear_streams {
            self.heartbeat_floor = 0;
            self.last_heartbeat = None;
            self.health_floor = 0;
            self.last_health = None;
            self.crash_floor = 0;
            self.last_crash = None;
            self.last_guest_logical_tick = None;
        }
        self.epoch = binding.epoch;
        self.binding = Some(binding);
        self.active = true;
        self.started_at = start_tick;
        self.last_supervisor_tick = start_tick;
        self.work_tick = start_tick;
        self.work_count = 0;
        self.last_heartbeat_at = None;
        self.liveness = LivenessState::AwaitingFirstHeartbeat;
    }

    /// Starts the first operational epoch from an operational handshake.
    pub fn start_initial_epoch(
        &mut self,
        session: &Handshake,
        start_tick: u64,
    ) -> Result<(), TelemetryError> {
        if self.active || self.epoch != 0 {
            return Err(TelemetryError::InvalidState);
        }
        if start_tick > MAX_TELEMETRY_SEQUENCE {
            return Err(TelemetryError::InvalidEpoch);
        }
        let epoch = session.epoch();
        let binding = Self::validate_operational_session(session, epoch)?;
        if epoch == 0 || epoch > MAX_ACTIVE_EPOCH {
            return Err(TelemetryError::InvalidEpoch);
        }
        self.activate_epoch(binding, start_tick, true);
        Ok(())
    }

    /// Resumes a disconnected same-epoch handshake without clearing telemetry floors.
    pub fn resume_same_epoch(
        &mut self,
        session: &Handshake,
        start_tick: u64,
    ) -> Result<(), TelemetryError> {
        if self.active {
            return Err(TelemetryError::InvalidState);
        }
        if self.liveness == LivenessState::Crashed {
            return Err(TelemetryError::CrashedTerminal);
        }
        if self.epoch == 0 || start_tick > MAX_TELEMETRY_SEQUENCE {
            return Err(TelemetryError::InvalidEpoch);
        }
        let binding = Self::validate_operational_session(session, self.epoch)?;
        if self.binding != Some(binding) {
            return Err(TelemetryError::BindingMismatch);
        }
        self.activate_epoch(binding, start_tick, false);
        Ok(())
    }

    /// Starts a strictly newer operational epoch and clears all old telemetry state.
    pub fn start_new_epoch(
        &mut self,
        session: &Handshake,
        start_tick: u64,
    ) -> Result<(), TelemetryError> {
        if self.active || self.epoch == 0 || start_tick > MAX_TELEMETRY_SEQUENCE {
            return Err(if self.active {
                TelemetryError::InvalidState
            } else {
                TelemetryError::InvalidEpoch
            });
        }
        let epoch = session.epoch();
        let binding = Self::validate_operational_session(session, epoch)?;
        if epoch <= self.epoch || epoch > MAX_ACTIVE_EPOCH {
            return Err(TelemetryError::InvalidEpoch);
        }
        self.activate_epoch(binding, start_tick, true);
        Ok(())
    }

    /// Marks disconnect while retaining same-epoch sequence floors.
    pub fn on_disconnect(&mut self, epoch: u64) -> Result<(), TelemetryError> {
        if !self.active || epoch != self.epoch {
            return Err(TelemetryError::InvalidEpoch);
        }
        self.active = false;
        if self.liveness != LivenessState::Crashed {
            self.liveness = LivenessState::Inactive;
        }
        self.last_heartbeat_at = None;
        Ok(())
    }

    fn validate_meta(
        &self,
        session: &Handshake,
        meta: TelemetryMeta,
        expected: MessageType,
    ) -> Result<(), TelemetryError> {
        if session.state() != HandshakeState::Operational || !self.active {
            return Err(TelemetryError::InvalidState);
        }
        let local = session.local_hello();
        let peer = session.peer_hello().ok_or(TelemetryError::WrongEndpoint)?;
        if local.role != Role::Supervisor || peer.role != Role::GuestAgent {
            return Err(TelemetryError::WrongEndpoint);
        }
        let selected = session
            .selected_version()
            .ok_or(TelemetryError::InvalidState)?;
        let binding = session
            .operational_binding()
            .map_err(|_| TelemetryError::InvalidState)?;
        if self.binding != Some(binding) {
            return Err(TelemetryError::BindingMismatch);
        }
        if meta.epoch != session.epoch() {
            return Err(TelemetryError::InvalidEpoch);
        }
        if meta.message_type != expected
            || meta.flags.bits() != Flags::EVENT
            || meta.request_id != 0
            || meta.service_id != 0
            || meta.status != StatusCode::OK
        {
            return Err(TelemetryError::InvalidHeader);
        }
        if meta.version != selected || self.epoch != meta.epoch {
            return Err(if meta.version == selected {
                TelemetryError::InvalidEpoch
            } else {
                TelemetryError::InvalidVersion
            });
        }
        Ok(())
    }

    fn temporal_plan(&self, now: u64) -> Result<TelemetryPlan, TelemetryError> {
        if !self.active {
            return Err(TelemetryError::InvalidState);
        }
        if now < self.last_supervisor_tick {
            return Err(TelemetryError::TickWentBackwards);
        }
        let origin = self.last_heartbeat_at.unwrap_or(self.started_at);
        let elapsed = now
            .checked_sub(origin)
            .ok_or(TelemetryError::ArithmeticOverflow)?;
        let mut liveness = self.liveness;
        match liveness {
            LivenessState::AwaitingFirstHeartbeat => {
                if elapsed >= self.config.unresponsive_after {
                    liveness = LivenessState::Unresponsive;
                } else if elapsed >= self.config.first_heartbeat_after {
                    liveness = LivenessState::Degraded;
                }
            }
            LivenessState::Healthy => {
                if elapsed >= self.config.unresponsive_after {
                    liveness = LivenessState::Unresponsive;
                } else if elapsed >= self.config.degraded_after {
                    liveness = LivenessState::Degraded;
                }
            }
            LivenessState::Degraded if elapsed >= self.config.unresponsive_after => {
                liveness = LivenessState::Unresponsive;
            }
            _ => {}
        }
        let (work_tick, work_count) = if now > self.work_tick {
            (now, 0)
        } else {
            (self.work_tick, self.work_count)
        };
        Ok(TelemetryPlan {
            liveness,
            last_supervisor_tick: now,
            work_tick,
            work_count,
        })
    }

    fn plan_with_work(&self, mut plan: TelemetryPlan) -> Result<TelemetryPlan, TelemetryError> {
        if plan.work_count >= self.config.max_events_per_tick {
            return Err(TelemetryError::WorkLimit);
        }
        plan.work_count = plan
            .work_count
            .checked_add(1)
            .ok_or(TelemetryError::ArithmeticOverflow)?;
        Ok(plan)
    }

    fn apply_plan(&mut self, plan: TelemetryPlan) {
        self.liveness = plan.liveness;
        self.last_supervisor_tick = plan.last_supervisor_tick;
        self.work_tick = plan.work_tick;
        self.work_count = plan.work_count;
    }

    /// Processes logical time and applies threshold transitions exactly at limits.
    /// Repeating the same tick is idempotent and never renews the event budget.
    pub fn advance(&mut self, now: u64) -> Result<LivenessState, TelemetryError> {
        let plan = self.temporal_plan(now)?;
        self.apply_plan(plan);
        Ok(self.liveness)
    }

    /// Admits one new or duplicate heartbeat event atomically.
    pub fn accept_heartbeat(
        &mut self,
        session: &Handshake,
        meta: TelemetryMeta,
        payload: HeartbeatPayload,
        now: u64,
    ) -> Result<TelemetryDisposition, TelemetryError> {
        payload.validate().map_err(TelemetryError::InvalidPayload)?;
        self.validate_meta(session, meta, MessageType::Heartbeat)?;
        if self.liveness == LivenessState::Crashed {
            return Err(TelemetryError::CrashedTerminal);
        }
        if payload.sequence < self.heartbeat_floor {
            let plan = self.plan_with_work(self.temporal_plan(now)?)?;
            self.apply_plan(plan);
            return Ok(TelemetryDisposition::Stale);
        }
        if payload.sequence == self.heartbeat_floor {
            return if self.last_heartbeat == Some(payload) {
                let plan = self.plan_with_work(self.temporal_plan(now)?)?;
                self.apply_plan(plan);
                Ok(TelemetryDisposition::DuplicateIdentical)
            } else {
                Err(TelemetryError::ConflictingDuplicate)
            };
        }
        if let Some(last_tick) = self.last_guest_logical_tick {
            if payload.guest_logical_tick < last_tick {
                return Err(TelemetryError::TickWentBackwards);
            }
        }
        let mut plan = self.temporal_plan(now)?;
        plan = self.plan_with_work(plan)?;
        self.heartbeat_floor = payload.sequence;
        self.last_heartbeat = Some(payload);
        self.last_heartbeat_at = Some(now);
        self.last_guest_logical_tick = Some(payload.guest_logical_tick);
        self.apply_plan(plan);
        self.liveness = match plan.liveness {
            LivenessState::AwaitingFirstHeartbeat | LivenessState::Degraded => {
                LivenessState::Healthy
            }
            LivenessState::Unresponsive => LivenessState::RecoveryPending,
            other => other,
        };
        Ok(TelemetryDisposition::Accepted)
    }

    /// Admits one new or duplicate health report without changing liveness.
    pub fn accept_health(
        &mut self,
        session: &Handshake,
        meta: TelemetryMeta,
        payload: HealthPayload,
        now: u64,
    ) -> Result<TelemetryDisposition, TelemetryError> {
        payload.validate().map_err(TelemetryError::InvalidPayload)?;
        self.validate_meta(session, meta, MessageType::ReportHealth)?;
        if self.liveness == LivenessState::Crashed {
            if payload.sequence < self.health_floor {
                return Ok(TelemetryDisposition::Stale);
            }
            if payload.sequence == self.health_floor && self.last_health == Some(payload) {
                return Ok(TelemetryDisposition::DuplicateIdentical);
            }
            return Err(TelemetryError::CrashedTerminal);
        }
        if payload.sequence < self.health_floor {
            let plan = self.plan_with_work(self.temporal_plan(now)?)?;
            self.apply_plan(plan);
            return Ok(TelemetryDisposition::Stale);
        }
        if payload.sequence == self.health_floor {
            return if self.last_health == Some(payload) {
                let plan = self.plan_with_work(self.temporal_plan(now)?)?;
                self.apply_plan(plan);
                Ok(TelemetryDisposition::DuplicateIdentical)
            } else {
                Err(TelemetryError::ConflictingDuplicate)
            };
        }
        if let Some(last_tick) = self.last_guest_logical_tick {
            if payload.guest_logical_tick < last_tick {
                return Err(TelemetryError::TickWentBackwards);
            }
        }
        let plan = self.plan_with_work(self.temporal_plan(now)?)?;
        self.health_floor = payload.sequence;
        self.last_health = Some(payload);
        self.last_guest_logical_tick = Some(payload.guest_logical_tick);
        self.apply_plan(plan);
        Ok(TelemetryDisposition::Accepted)
    }

    /// Admits a borrowed crash report and makes the current epoch terminal.
    pub fn accept_crash(
        &mut self,
        session: &Handshake,
        meta: TelemetryMeta,
        report: CrashReport<'_>,
        now: u64,
    ) -> Result<TelemetryDisposition, TelemetryError> {
        report.validate().map_err(TelemetryError::InvalidPayload)?;
        self.validate_meta(session, meta, MessageType::ReportCrash)?;
        let record = CrashRecord::from_report(report);
        if self.last_crash.is_some() {
            if record.sequence < self.crash_floor {
                return Ok(TelemetryDisposition::Stale);
            }
            if record.sequence == self.crash_floor {
                return if self.last_crash == Some(record) {
                    Ok(TelemetryDisposition::DuplicateIdentical)
                } else {
                    Err(TelemetryError::ConflictingDuplicate)
                };
            }
            return Err(TelemetryError::CrashedTerminal);
        }
        if record.sequence < self.crash_floor {
            let plan = self.plan_with_work(self.temporal_plan(now)?)?;
            self.apply_plan(plan);
            return Ok(TelemetryDisposition::Stale);
        }
        if record.sequence == self.crash_floor {
            return if self.last_crash == Some(record) {
                let plan = self.plan_with_work(self.temporal_plan(now)?)?;
                self.apply_plan(plan);
                Ok(TelemetryDisposition::DuplicateIdentical)
            } else {
                Err(TelemetryError::ConflictingDuplicate)
            };
        }
        if let Some(last_tick) = self.last_guest_logical_tick {
            if record.guest_logical_tick < last_tick {
                return Err(TelemetryError::TickWentBackwards);
            }
        }
        let plan = self.plan_with_work(self.temporal_plan(now)?)?;
        self.crash_floor = record.sequence;
        self.last_crash = Some(record);
        self.last_guest_logical_tick = Some(record.guest_logical_tick);
        self.apply_plan(plan);
        self.liveness = LivenessState::Crashed;
        Ok(TelemetryDisposition::Accepted)
    }

    /// Commits recovery after an explicit supervisor policy decision.
    pub fn commit_recovery_after_policy(&mut self, now: u64) -> Result<(), TelemetryError> {
        if self.liveness != LivenessState::RecoveryPending {
            return Err(TelemetryError::RecoveryRequired);
        }
        let plan = self.temporal_plan(now)?;
        self.apply_plan(plan);
        self.liveness = LivenessState::Healthy;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guest_control::wire::{ResourceClassId, ResourceGranteeKind, ResourceObjectId, RevokeMode};

    fn hello(role: Role, epoch: u64, instance_id: u64, nonce: u64, max_minor: u16) -> HelloPayload {
        hello_with_features(
            role,
            epoch,
            instance_id,
            nonce,
            max_minor,
            u64::from(max_minor != MIN_SUPPORTED_MINOR),
        )
    }

    fn hello_with_features(
        role: Role,
        epoch: u64,
        instance_id: u64,
        nonce: u64,
        max_minor: u16,
        features: u64,
    ) -> HelloPayload {
        HelloPayload {
            role,
            versions: VersionRange::new(
                Version { major: 1, minor: 0 },
                Version {
                    major: 1,
                    minor: max_minor,
                },
            ),
            minimum_acceptable: Version { major: 1, minor: 0 },
            epoch,
            instance_id,
            features,
            max_message_len: crate::guest_control::wire::MAX_MESSAGE_LEN,
            max_pending_requests: 64,
            session_nonce: nonce,
        }
    }

    fn operational_pair_at(epoch: u64) -> (Handshake, Handshake) {
        operational_pair_at_with_features(epoch, 1)
    }

    fn operational_pair_at_with_features(epoch: u64, features: u64) -> (Handshake, Handshake) {
        let (supervisor_id, guest_id, supervisor_nonce, guest_nonce) = if epoch == 1 {
            (10, 20, 100, 200)
        } else {
            (10 + epoch, 20 + epoch, 100 + epoch, 200 + epoch)
        };
        let mut supervisor = Handshake::new(hello_with_features(
            Role::Supervisor,
            epoch,
            supervisor_id,
            supervisor_nonce,
            1,
            features,
        ))
        .unwrap();
        let mut guest = Handshake::new(hello_with_features(
            Role::GuestAgent,
            epoch,
            guest_id,
            guest_nonce,
            1,
            features,
        ))
        .unwrap();
        supervisor.transport_ready().unwrap();
        guest.transport_ready().unwrap();
        let supervisor_hello = supervisor.local_hello_to_send().unwrap();
        let guest_hello = guest.local_hello_to_send().unwrap();
        assert_eq!(
            supervisor.receive_hello(guest_hello),
            Ok(HelloDisposition::Accepted)
        );
        assert_eq!(
            guest.receive_hello(supervisor_hello),
            Ok(HelloDisposition::Accepted)
        );
        let selection = supervisor.begin_negotiation(features).unwrap();
        assert_eq!(
            guest.receive_negotiation(features, selection),
            Ok(HandshakeDisposition::Accepted)
        );
        guest.confirm_negotiation(features, selection).unwrap();
        supervisor.confirm_negotiation(features, selection).unwrap();
        (supervisor, guest)
    }

    fn operational_pair() -> (Handshake, Handshake) {
        operational_pair_at(1)
    }

    fn pending_negotiation_pair(
        supervisor_hello: HelloPayload,
        guest_hello: HelloPayload,
    ) -> (Handshake, Handshake, VersionSelectionPayload) {
        let mut supervisor = Handshake::new(supervisor_hello).unwrap();
        let mut guest = Handshake::new(guest_hello).unwrap();
        supervisor.transport_ready().unwrap();
        guest.transport_ready().unwrap();
        let supervisor_hello = supervisor.local_hello_to_send().unwrap();
        let guest_hello = guest.local_hello_to_send().unwrap();
        supervisor.receive_hello(guest_hello).unwrap();
        guest.receive_hello(supervisor_hello).unwrap();
        let selection = supervisor.begin_negotiation(1).unwrap();
        (supervisor, guest, selection)
    }

    fn operational_gcp5_pair() -> (Handshake, Handshake) {
        operational_pair_at_with_features(
            1,
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY | FEATURE_COMPONENT_LIFECYCLE,
        )
    }

    fn operational_pair_with_parameters(
        epoch: u64,
        features: u64,
        max_minor: u16,
        supervisor_id: u64,
        guest_id: u64,
        supervisor_nonce: u64,
        guest_nonce: u64,
    ) -> (Handshake, Handshake) {
        let mut supervisor = Handshake::new(hello_with_features(
            Role::Supervisor,
            epoch,
            supervisor_id,
            supervisor_nonce,
            max_minor,
            features,
        ))
        .unwrap();
        let mut guest = Handshake::new(hello_with_features(
            Role::GuestAgent,
            epoch,
            guest_id,
            guest_nonce,
            max_minor,
            features,
        ))
        .unwrap();
        supervisor.transport_ready().unwrap();
        guest.transport_ready().unwrap();
        let supervisor_hello = supervisor.local_hello_to_send().unwrap();
        let guest_hello = guest.local_hello_to_send().unwrap();
        supervisor.receive_hello(guest_hello).unwrap();
        guest.receive_hello(supervisor_hello).unwrap();
        let selection = supervisor.begin_negotiation(features).unwrap();
        guest.receive_negotiation(features, selection).unwrap();
        guest.confirm_negotiation(features, selection).unwrap();
        supervisor.confirm_negotiation(features, selection).unwrap();
        (supervisor, guest)
    }

    #[test]
    fn version_selection_is_highest_common_and_rejects_downgrade_constraints() {
        let selected = select_version(
            VersionRange::new(
                Version { major: 1, minor: 0 },
                Version { major: 1, minor: 4 },
            ),
            Version { major: 1, minor: 1 },
            VersionRange::new(
                Version { major: 1, minor: 2 },
                Version { major: 1, minor: 3 },
            ),
            Version { major: 1, minor: 2 },
        )
        .unwrap();
        assert_eq!(selected, Version { major: 1, minor: 3 });
        assert_eq!(
            select_version(
                VersionRange::new(
                    Version { major: 1, minor: 0 },
                    Version { major: 1, minor: 1 }
                ),
                Version { major: 1, minor: 0 },
                VersionRange::new(
                    Version { major: 2, minor: 0 },
                    Version { major: 2, minor: 1 }
                ),
                Version { major: 2, minor: 0 },
            ),
            Err(VersionSelectionError::NoCommonVersion)
        );
        assert_eq!(
            select_version(
                VersionRange::new(
                    Version { major: 1, minor: 0 },
                    Version { major: 1, minor: 1 }
                ),
                Version { major: 1, minor: 1 },
                VersionRange::new(
                    Version { major: 1, minor: 0 },
                    Version { major: 1, minor: 0 }
                ),
                Version { major: 1, minor: 0 },
            ),
            Err(VersionSelectionError::MinimumNotMet)
        );
        assert_eq!(
            select_version(
                VersionRange::new(
                    Version { major: 1, minor: 1 },
                    Version { major: 1, minor: 2 }
                ),
                Version { major: 1, minor: 1 },
                VersionRange::new(
                    Version { major: 1, minor: 1 },
                    Version { major: 1, minor: 2 }
                ),
                Version { major: 1, minor: 1 },
            ),
            Ok(Version { major: 1, minor: 2 })
        );
        let future_hello = |role| HelloPayload {
            role,
            versions: VersionRange::new(
                Version { major: 1, minor: 1 },
                Version { major: 1, minor: 2 },
            ),
            minimum_acceptable: Version { major: 1, minor: 1 },
            epoch: 1,
            instance_id: if role == Role::Supervisor { 40 } else { 41 },
            features: 0,
            max_message_len: crate::guest_control::wire::MAX_MESSAGE_LEN,
            max_pending_requests: 4,
            session_nonce: if role == Role::Supervisor { 400 } else { 401 },
        };
        let mut future_supervisor = Handshake::new(future_hello(Role::Supervisor)).unwrap();
        let mut future_guest = Handshake::new(future_hello(Role::GuestAgent)).unwrap();
        future_supervisor.transport_ready().unwrap();
        future_guest.transport_ready().unwrap();
        let supervisor_hello = future_supervisor.local_hello_to_send().unwrap();
        let guest_hello = future_guest.local_hello_to_send().unwrap();
        future_supervisor.receive_hello(guest_hello).unwrap();
        future_guest.receive_hello(supervisor_hello).unwrap();
        assert_eq!(
            future_supervisor.begin_negotiation(1),
            Err(HandshakeError::UnsupportedVersion)
        );
        assert_eq!(future_supervisor.state(), HandshakeState::HelloExchanged);
    }

    #[test]
    fn selection_validation_rejects_each_received_binding_boundary() {
        let supervisor = hello_with_features(Role::Supervisor, 1, 10, 100, 1, 1);
        let guest = hello_with_features(Role::GuestAgent, 1, 20, 200, 1, 1);

        let (_, mut guest_session, mut selection) = pending_negotiation_pair(supervisor, guest);
        selection.peer_instance_id = 21;
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Err(HandshakeError::SelectionBindingMismatch)
        );

        let (_, mut guest_session, mut selection) = pending_negotiation_pair(supervisor, guest);
        selection.session_nonce = 201;
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Err(HandshakeError::SelectionBindingMismatch)
        );

        let supervisor = hello_with_features(Role::Supervisor, 1, 10, 100, 1, 1);
        let mut guest = hello_with_features(Role::GuestAgent, 1, 20, 200, 1, 1);
        guest.versions = VersionRange::new(
            Version { major: 1, minor: 1 },
            Version { major: 1, minor: 1 },
        );
        guest.minimum_acceptable = Version { major: 1, minor: 1 };
        let (_, mut guest_session, mut selection) = pending_negotiation_pair(supervisor, guest);
        selection.version = Version { major: 1, minor: 0 };
        selection.features = 0;
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Err(HandshakeError::SelectionOutsideOffer)
        );

        let supervisor = hello_with_features(Role::Supervisor, 1, 10, 100, 1, 1);
        let guest = hello_with_features(Role::GuestAgent, 1, 20, 200, 1, 0);
        let (_, mut guest_session, mut selection) = pending_negotiation_pair(supervisor, guest);
        selection.features = 1;
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Err(HandshakeError::UnsupportedFeatures)
        );

        let supervisor = hello_with_features(Role::Supervisor, 1, 10, 100, 1, 0);
        let mut guest = hello_with_features(Role::GuestAgent, 1, 20, 200, 1, 0);
        guest.minimum_acceptable = Version { major: 1, minor: 1 };
        let (_, mut guest_session, _) = pending_negotiation_pair(supervisor, guest);
        let selection = VersionSelectionPayload {
            version: Version { major: 1, minor: 0 },
            features: 0,
            peer_instance_id: 20,
            session_nonce: 200,
        };
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Err(HandshakeError::MinimumNotMet)
        );

        let supervisor = hello_with_features(Role::Supervisor, 1, 10, 100, 1, 0);
        let mut guest = hello_with_features(Role::GuestAgent, 1, 20, 200, 1, 0);
        guest.minimum_acceptable = Version { major: 1, minor: 0 };
        let (_, mut guest_session, mut selection) = pending_negotiation_pair(supervisor, guest);
        selection.version = Version { major: 1, minor: 0 };
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Ok(HandshakeDisposition::Accepted)
        );

        let mut supervisor = hello_with_features(Role::Supervisor, 1, 10, 100, 1, 0);
        supervisor.minimum_acceptable = Version { major: 1, minor: 0 };
        let guest = hello_with_features(Role::GuestAgent, 1, 20, 200, 1, 0);
        let (_, mut guest_session, mut selection) = pending_negotiation_pair(supervisor, guest);
        selection.version = Version { major: 1, minor: 0 };
        assert_eq!(
            guest_session.receive_negotiation(1, selection),
            Ok(HandshakeDisposition::Accepted)
        );
    }

    #[test]
    fn handshake_is_complete_and_duplicate_hello_is_idempotent_only_when_identical() {
        let mut supervisor = Handshake::new(hello(Role::Supervisor, 1, 10, 100, 2)).unwrap();
        let guest_hello = hello(Role::GuestAgent, 1, 20, 200, 1);
        supervisor.transport_ready().unwrap();
        supervisor.local_hello_to_send().unwrap();
        assert_eq!(
            supervisor.receive_hello(guest_hello),
            Ok(HelloDisposition::Accepted)
        );
        assert_eq!(
            supervisor.receive_hello(guest_hello),
            Ok(HelloDisposition::DuplicateIdentical)
        );
        let mut conflicting = guest_hello;
        conflicting.session_nonce = 201;
        assert_eq!(
            supervisor.receive_hello(conflicting),
            Err(HandshakeError::ConflictingHello)
        );
        assert_eq!(supervisor.state(), HandshakeState::HelloExchanged);
    }

    #[test]
    fn hello_progress_requires_both_local_and_remote_hello() {
        let supervisor_hello = hello(Role::Supervisor, 1, 10, 100, 0);
        let guest_hello = hello(Role::GuestAgent, 1, 20, 200, 0);
        let mut supervisor = Handshake::new(supervisor_hello).unwrap();
        supervisor.transport_ready().unwrap();
        assert_eq!(
            supervisor.receive_hello(guest_hello),
            Ok(HelloDisposition::Accepted)
        );
        assert_eq!(supervisor.state(), HandshakeState::RemoteHelloReceived);
        assert_eq!(
            supervisor.begin_negotiation(1),
            Err(HandshakeError::InvalidTransition)
        );
        supervisor.local_hello_to_send().unwrap();
        assert_eq!(supervisor.state(), HandshakeState::HelloExchanged);
        let selection = supervisor.begin_negotiation(1).unwrap();
        assert_eq!(selection.version, Version { major: 1, minor: 0 });

        let mut guest = Handshake::new(guest_hello).unwrap();
        guest.transport_ready().unwrap();
        guest.local_hello_to_send().unwrap();
        assert_eq!(guest.begin_negotiation(1), Err(HandshakeError::InvalidRole));
        assert_eq!(guest.state(), HandshakeState::LocalHelloReady);
    }

    #[test]
    fn closed_is_terminal_and_requires_a_new_handshake_context() {
        let (mut supervisor, _) = operational_pair();
        supervisor.begin_shutdown().unwrap();
        supervisor.close().unwrap();
        assert_eq!(
            supervisor.transport_ready(),
            Err(HandshakeError::InvalidTransition)
        );
        assert_eq!(
            supervisor.local_hello_to_send(),
            Err(HandshakeError::InvalidTransition)
        );
    }

    #[test]
    fn handshake_rejects_orphan_response_and_renegotiation() {
        let (mut supervisor, guest) = operational_pair();
        let selection = VersionSelectionPayload {
            version: Version { major: 1, minor: 0 },
            features: 1,
            peer_instance_id: 20,
            session_nonce: 200,
        };
        assert_eq!(
            supervisor.confirm_negotiation(77, selection),
            Err(HandshakeError::UnexpectedResponse)
        );
        assert_eq!(
            supervisor.begin_negotiation(2),
            Err(HandshakeError::InvalidTransition)
        );
        assert_eq!(guest.validate_frame(MessageType::Heartbeat, 1), Ok(()));
        let mut pre_operational = Handshake::new(hello(Role::Supervisor, 1, 30, 300, 1)).unwrap();
        pre_operational.transport_ready().unwrap();
        pre_operational.local_hello_to_send().unwrap();
        assert_eq!(
            pre_operational.confirm_negotiation(77, selection),
            Err(HandshakeError::InvalidTransition)
        );
    }

    #[test]
    fn reconnect_requires_fresh_hello_and_rejects_stale_or_future_epochs() {
        let (mut supervisor, mut guest) = operational_pair();
        supervisor.disconnect().unwrap();
        guest.disconnect().unwrap();
        assert_eq!(supervisor.state(), HandshakeState::Reconnecting);
        supervisor.transport_ready().unwrap();
        guest.transport_ready().unwrap();
        let supervisor_hello = supervisor.local_hello_to_send().unwrap();
        let mut divergent_guest = Handshake::new(hello(Role::GuestAgent, 1, 21, 201, 1)).unwrap();
        divergent_guest.transport_ready().unwrap();
        let divergent_hello = divergent_guest.local_hello_to_send().unwrap();
        assert_eq!(
            supervisor.receive_hello(divergent_hello),
            Err(HandshakeError::ConflictingHello)
        );
        let guest_hello = guest.local_hello_to_send().unwrap();
        assert_eq!(
            supervisor.receive_hello(guest_hello),
            Ok(HelloDisposition::Accepted)
        );
        assert_eq!(
            guest.receive_hello(supervisor_hello),
            Ok(HelloDisposition::Accepted)
        );
        assert_eq!(
            supervisor.validate_frame(MessageType::Heartbeat, 0),
            Err(HandshakeError::StaleEpoch)
        );
        assert_eq!(
            supervisor.validate_frame(MessageType::Heartbeat, 2),
            Err(HandshakeError::FutureEpoch)
        );
        let selection = supervisor.begin_negotiation(2).unwrap();
        guest.receive_negotiation(2, selection).unwrap();
        guest.confirm_negotiation(2, selection).unwrap();
        supervisor.confirm_negotiation(2, selection).unwrap();
        assert_eq!(supervisor.state(), HandshakeState::Operational);
    }

    #[test]
    fn reboot_epoch_is_rejected_by_old_context_but_works_in_new_context() {
        let (mut old_supervisor, _) = operational_pair();
        old_supervisor.disconnect().unwrap();
        old_supervisor.transport_ready().unwrap();
        old_supervisor.local_hello_to_send().unwrap();
        let mut rebooted_guest = Handshake::new(hello(Role::GuestAgent, 2, 22, 202, 1)).unwrap();
        rebooted_guest.transport_ready().unwrap();
        let rebooted_hello = rebooted_guest.local_hello_to_send().unwrap();
        assert_eq!(
            old_supervisor.receive_hello(rebooted_hello),
            Err(HandshakeError::FutureEpoch)
        );

        let mut new_supervisor = Handshake::new(hello(Role::Supervisor, 2, 12, 102, 1)).unwrap();
        new_supervisor.transport_ready().unwrap();
        let supervisor_hello = new_supervisor.local_hello_to_send().unwrap();
        new_supervisor.receive_hello(rebooted_hello).unwrap();
        assert_eq!(
            rebooted_guest.receive_hello(supervisor_hello),
            Ok(HelloDisposition::Accepted)
        );
        let selection = new_supervisor.begin_negotiation(1).unwrap();
        rebooted_guest.receive_negotiation(1, selection).unwrap();
        rebooted_guest.confirm_negotiation(1, selection).unwrap();
        new_supervisor.confirm_negotiation(1, selection).unwrap();
        assert_eq!(new_supervisor.state(), HandshakeState::Operational);
    }

    #[test]
    fn reset_has_no_dual_epoch_and_requires_new_hello() {
        let (mut supervisor, mut guest) = operational_pair();
        let payload = supervisor.propose_reset(9, 2).unwrap();
        assert_eq!(supervisor.state(), HandshakeState::ResetProposed);
        assert_eq!(
            guest.receive_reset(9, payload),
            Ok(HandshakeDisposition::Accepted)
        );
        assert_eq!(
            guest.receive_reset(9, payload),
            Ok(HandshakeDisposition::DuplicateIdentical)
        );
        guest.commit_reset_ack_sent(9).unwrap();
        supervisor.accept_reset_ack(9, payload).unwrap();
        assert_eq!(supervisor.state(), HandshakeState::ResetCommitted);
        assert_eq!(guest.state(), HandshakeState::ResetCommitted);
        assert_eq!(supervisor.epoch(), 2);
        assert_eq!(guest.epoch(), 2);
        assert_eq!(
            supervisor.validate_frame(MessageType::Heartbeat, 1),
            Err(HandshakeError::StaleEpoch)
        );
        assert_eq!(
            supervisor.validate_frame(MessageType::Heartbeat, 2),
            Err(HandshakeError::OperationalFrameTooEarly)
        );
        supervisor.transport_ready().unwrap();
        guest.transport_ready().unwrap();
        let supervisor_hello = supervisor.local_hello_to_send().unwrap();
        let guest_hello = guest.local_hello_to_send().unwrap();
        supervisor.receive_hello(guest_hello).unwrap();
        guest.receive_hello(supervisor_hello).unwrap();
        let selection = supervisor.begin_negotiation(10).unwrap();
        guest.receive_negotiation(10, selection).unwrap();
        guest.confirm_negotiation(10, selection).unwrap();
        supervisor.confirm_negotiation(10, selection).unwrap();
        assert_eq!(supervisor.state(), HandshakeState::Operational);
    }

    #[test]
    fn reset_timeout_fails_closed_and_invalid_transition_is_atomic() {
        let (mut supervisor, _) = operational_pair();
        supervisor.propose_reset(5, 2).unwrap();
        assert_eq!(
            supervisor.reset_timeout(),
            Err(HandshakeError::ResetTimeout)
        );
        assert_eq!(supervisor.state(), HandshakeState::Incompatible);
        assert_eq!(
            supervisor.propose_reset(6, 3),
            Err(HandshakeError::InvalidTransition)
        );
    }

    #[test]
    fn disconnect_during_reset_is_indeterminate_and_cannot_reconnect_normally() {
        let (mut supervisor, mut guest) = operational_pair();
        let payload = supervisor.propose_reset(12, 2).unwrap();
        assert_eq!(
            supervisor.disconnect(),
            Err(HandshakeError::ResetIndeterminate)
        );
        assert_eq!(supervisor.state(), HandshakeState::ResetIndeterminate);
        assert!(supervisor.pending_reset.is_some());
        assert_eq!(
            supervisor.transport_ready(),
            Err(HandshakeError::InvalidTransition)
        );
        guest.receive_reset(12, payload).unwrap();
        assert_eq!(guest.disconnect(), Err(HandshakeError::ResetIndeterminate));
        assert_eq!(guest.state(), HandshakeState::ResetIndeterminate);
        assert!(guest.pending_reset.is_some());
        assert_eq!(
            guest.transport_ready(),
            Err(HandshakeError::InvalidTransition)
        );
    }

    #[test]
    fn disconnect_after_reset_commit_is_still_indeterminate_until_new_hello() {
        let (mut supervisor, mut guest) = operational_pair();
        let payload = supervisor.propose_reset(13, 2).unwrap();
        guest.receive_reset(13, payload).unwrap();
        guest.commit_reset_ack_sent(13).unwrap();
        assert_eq!(guest.disconnect(), Err(HandshakeError::ResetIndeterminate));
        assert_eq!(guest.state(), HandshakeState::ResetIndeterminate);
        assert_eq!(
            guest.validate_frame(MessageType::Heartbeat, 1),
            Err(HandshakeError::StaleEpoch)
        );
        assert_eq!(
            guest.validate_frame(MessageType::Heartbeat, 2),
            Err(HandshakeError::OperationalFrameTooEarly)
        );
    }

    fn telemetry_meta(session: &Handshake, message_type: MessageType) -> TelemetryMeta {
        TelemetryMeta {
            message_type,
            flags: Flags::from_bits(Flags::EVENT).unwrap(),
            request_id: 0,
            epoch: session.epoch(),
            service_id: 0,
            status: StatusCode::OK,
            version: session.selected_version().unwrap(),
        }
    }

    fn telemetry_monitor() -> TelemetryMonitor {
        TelemetryMonitor::new(TelemetryConfig {
            first_heartbeat_after: 3,
            degraded_after: 5,
            unresponsive_after: 10,
            max_events_per_tick: 4,
        })
        .unwrap()
    }

    fn heartbeat(sequence: u64, guest_logical_tick: u64) -> HeartbeatPayload {
        HeartbeatPayload {
            sequence,
            guest_logical_tick,
            last_health_sequence: 0,
        }
    }

    fn health(sequence: u64, guest_logical_tick: u64, state: HealthState) -> HealthPayload {
        HealthPayload {
            sequence,
            guest_logical_tick,
            state,
            reason_code: 7,
        }
    }

    fn crash(sequence: u64, guest_logical_tick: u64, detail: &[u8]) -> CrashReport<'_> {
        CrashReport {
            sequence,
            guest_logical_tick,
            scope: CrashScope::Guest,
            kind: CrashKind::GuestFailure,
            reason_code: 9,
            detail_digest: crate::guest_control::wire::diagnostic_digest(detail),
            detail,
        }
    }

    fn request_meta(
        session: &Handshake,
        message_type: MessageType,
        request_id: u64,
    ) -> RequestMeta {
        let flags = if message_type == MessageType::CancelRequest {
            Flags::from_bits(Flags::CANCEL).unwrap()
        } else {
            Flags::empty()
        };
        RequestMeta {
            message_type,
            flags,
            request_id,
            epoch: session.epoch(),
            service_id: 0,
            status: StatusCode::OK,
            version: session.selected_version().unwrap(),
        }
    }

    fn response_meta(
        session: &Handshake,
        message_type: MessageType,
        request_id: u64,
        status: StatusCode,
    ) -> RequestMeta {
        RequestMeta {
            message_type,
            flags: Flags::from_bits(Flags::RESPONSE | Flags::ACK).unwrap(),
            request_id,
            epoch: session.epoch(),
            service_id: 0,
            status,
            version: session.selected_version().unwrap(),
        }
    }

    fn shutdown_payload() -> ShutdownGuestPayload {
        ShutdownGuestPayload {
            mode: crate::guest_control::wire::ShutdownMode::Graceful,
            reason_code: 17,
        }
    }

    fn shutdown_response_payload() -> [u8; crate::guest_control::wire::SHUTDOWN_RESPONSE_PAYLOAD_LEN] {
        ShutdownGuestResponsePayload {
            mode: crate::guest_control::wire::ShutdownMode::Graceful,
            reason_code: 17,
        }
        .encode()
        .unwrap()
    }

    fn register_payload() -> RegisterServicePayload {
        RegisterServicePayload {
            registration_key: ServiceRegistrationKey::new(7).unwrap(),
            interface_id: crate::guest_control::wire::InterfaceId::new([3; 16]).unwrap(),
            interface_major: 1,
            interface_minor: 2,
            service_flags: 0,
            advertised_features: 5,
            bounded_capacity: 4,
        }
    }

    fn start_component_payload() -> StartComponentPayload {
        StartComponentPayload {
            component_instance_id: ComponentInstanceId::new(9).unwrap(),
            component_type_id: crate::guest_control::wire::ComponentTypeId::new([4; 16]).unwrap(),
            launch_profile_id: crate::guest_control::wire::LaunchProfileId::new(11).unwrap(),
            start_flags: 0,
        }
    }

    fn stop_component_payload() -> StopComponentPayload {
        StopComponentPayload {
            component_instance_id: ComponentInstanceId::new(9).unwrap(),
            mode: crate::guest_control::wire::ShutdownMode::Graceful,
            reason_code: 12,
        }
    }

    #[test]
    fn response_status_domains_reject_cross_operation_statuses() {
        for status in [
            StatusCode::OK,
            StatusCode::CANCELLED,
            StatusCode::TOO_LATE,
            StatusCode::UNKNOWN_HANDLE,
            StatusCode::NOT_CANCELLABLE,
            StatusCode::REQUEST_CONFLICT,
        ] {
            assert!(is_cancel_response_status(status));
        }
        for status in [
            StatusCode::INVALID_MESSAGE,
            StatusCode::INVALID_STATE,
            StatusCode::STALE_EPOCH,
            StatusCode::DUPLICATE_REQUEST,
            StatusCode::TIMED_OUT,
            StatusCode::RESOURCE_EXHAUSTED,
        ] {
            assert!(!is_cancel_response_status(status));
        }
        for status in [
            StatusCode::OK,
            StatusCode::UNKNOWN_HANDLE,
            StatusCode::REQUEST_CONFLICT,
            StatusCode::TERMINAL_FAILURE,
        ] {
            assert!(is_revoke_response_status(status));
        }
        assert!(!is_revoke_response_status(StatusCode::CANCELLED));
        assert!(!is_revoke_response_status(StatusCode::TOO_LATE));
    }

    #[test]
    fn prepare_cancel_covers_each_pre_cancel_delivery_state_and_feature_gate() {
        let (supervisor, _) = operational_pair();
        for state in 0..4 {
            let mut tracker = OutboundRequestTracker::new();
            tracker.start_initial_epoch(&supervisor).unwrap();
            let target = tracker
                .prepare_shutdown(
                    &supervisor,
                    shutdown_payload(),
                    compute_deadline(0, 20).unwrap(),
                )
                .unwrap();
            if state >= 1 {
                tracker.mark_send_attempted(target.id).unwrap();
            }
            if state >= 2 {
                tracker.mark_send_accepted(target.id).unwrap();
            }
            if state >= 3 {
                tracker.mark_pending(target.id).unwrap();
            }
            let (_, payload) = tracker
                .prepare_cancel(&supervisor, target.id, 9, compute_deadline(0, 10).unwrap())
                .unwrap();
            assert_eq!(payload.target_request_id, target.id);
            assert!(matches!(
                tracker.get(target.id).unwrap().state,
                OutboundRequestState::CancelPending { .. }
            ));
        }

        let (_, limited_guest) = operational_gcp5_pair();
        let mut limited = OutboundRequestTracker::new();
        limited.start_initial_epoch(&limited_guest).unwrap();
        let target = limited
            .prepare_register_service(
                &limited_guest,
                register_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        limited.binding.as_mut().unwrap().selected_features = 0;
        assert_eq!(
            limited.prepare_cancel(
                &limited_guest,
                target.id,
                1,
                compute_deadline(0, 10).unwrap(),
            ),
            Err(RequestError::FeatureNotNegotiated)
        );
        let (_, success_guest) = operational_pair_at_with_features(
            1,
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY,
        );
        let mut supported = OutboundRequestTracker::new();
        supported.start_initial_epoch(&success_guest).unwrap();
        let supported_target = supported
            .prepare_register_service(
                &success_guest,
                register_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        assert!(supported
            .prepare_cancel(
                &success_guest,
                supported_target.id,
                1,
                compute_deadline(0, 10).unwrap(),
            )
            .is_ok());
    }

    #[test]
    fn telemetry_requires_operational_guest_events_and_exact_headers() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        let payload = heartbeat(1, 1);
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, payload, 0),
            Err(TelemetryError::InvalidState)
        );

        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let mut bad = meta;
        bad.request_id = 1;
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, bad, payload, 0),
            Err(TelemetryError::InvalidHeader)
        );
        let mut bad = meta;
        bad.epoch = 2;
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, bad, payload, 0),
            Err(TelemetryError::InvalidEpoch)
        );
        let mut bad = meta;
        bad.version = Version { major: 1, minor: 0 };
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, bad, payload, 0),
            Err(TelemetryError::InvalidVersion)
        );
        assert_eq!(monitor.heartbeat_floor(), 0);

        let mut bad = meta;
        bad.service_id = 4;
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, bad, payload, 0),
            Err(TelemetryError::InvalidHeader)
        );
        let mut bad = meta;
        bad.flags = Flags::from_bits(Flags::RESPONSE).unwrap();
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, bad, payload, 0),
            Err(TelemetryError::InvalidHeader)
        );
        assert_eq!(monitor.heartbeat_floor(), 0);
    }

    #[test]
    fn heartbeat_sequence_ticks_duplicates_stale_and_reordering_are_deterministic() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);

        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(0, 0), 0),
            Err(TelemetryError::InvalidPayload(
                PayloadError::InvalidSequence
            ))
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 3), 0),
            Ok(TelemetryDisposition::Accepted)
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 3), 4),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        assert_eq!(monitor.advance(5), Ok(LivenessState::Degraded));
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 3), 5),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 4), 5),
            Err(TelemetryError::ConflictingDuplicate)
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(2, 2), 5),
            Err(TelemetryError::TickWentBackwards)
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(2, 4), 5),
            Ok(TelemetryDisposition::Accepted)
        );
        assert_eq!(monitor.liveness(), LivenessState::Healthy);
        assert_eq!(monitor.heartbeat_floor(), 2);
    }

    #[test]
    fn liveness_uses_logical_thresholds_and_requires_explicit_recovery() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        assert_eq!(
            monitor.advance(2),
            Ok(LivenessState::AwaitingFirstHeartbeat)
        );
        assert_eq!(monitor.advance(3), Ok(LivenessState::Degraded));
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(1, 4), 4)
            .unwrap();
        assert_eq!(monitor.advance(9), Ok(LivenessState::Degraded));
        assert_eq!(monitor.advance(14), Ok(LivenessState::Unresponsive));
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(2, 5), 15)
            .unwrap();
        assert_eq!(monitor.liveness(), LivenessState::RecoveryPending);
        monitor.commit_recovery_after_policy(15).unwrap();
        assert_eq!(monitor.liveness(), LivenessState::Healthy);
    }

    #[test]
    fn health_is_separate_from_liveness_and_crash_is_terminal_per_epoch() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let health_meta = telemetry_meta(&supervisor, MessageType::ReportHealth);
        assert_eq!(
            monitor.accept_health(
                &supervisor,
                health_meta,
                health(1, 1, HealthState::Unhealthy),
                0
            ),
            Ok(TelemetryDisposition::Accepted)
        );
        assert_eq!(
            monitor.accept_health(
                &supervisor,
                health_meta,
                health(1, 1, HealthState::Unhealthy),
                0
            ),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        assert_eq!(
            monitor.accept_health(
                &supervisor,
                health_meta,
                health(1, 2, HealthState::Unhealthy),
                0
            ),
            Err(TelemetryError::ConflictingDuplicate)
        );
        assert_eq!(monitor.liveness(), LivenessState::AwaitingFirstHeartbeat);
        assert_eq!(
            monitor.effective_status(),
            EffectiveRuntimeStatus::Unhealthy
        );

        let detail = b"guest panic";
        let crash_meta = telemetry_meta(&supervisor, MessageType::ReportCrash);
        assert_eq!(
            monitor.accept_crash(&supervisor, crash_meta, crash(2, 2, detail), 1),
            Ok(TelemetryDisposition::Accepted)
        );
        assert_eq!(monitor.liveness(), LivenessState::Crashed);
        assert_eq!(monitor.effective_status(), EffectiveRuntimeStatus::Crashed);
        assert_eq!(
            monitor.accept_heartbeat(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::Heartbeat),
                heartbeat(1, 3),
                2
            ),
            Err(TelemetryError::CrashedTerminal)
        );
        assert_eq!(
            monitor.accept_crash(&supervisor, crash_meta, crash(2, 2, detail), 2),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        assert_eq!(
            monitor.accept_crash(&supervisor, crash_meta, crash(2, 2, b"different"), 2),
            Err(TelemetryError::ConflictingDuplicate)
        );
        assert_eq!(
            monitor.accept_crash(&supervisor, crash_meta, crash(1, 1, b"old"), 2),
            Ok(TelemetryDisposition::Stale)
        );
        assert_eq!(
            monitor.accept_health(
                &supervisor,
                health_meta,
                health(2, 3, HealthState::Healthy),
                2
            ),
            Err(TelemetryError::CrashedTerminal)
        );
        assert_eq!(monitor.effective_status(), EffectiveRuntimeStatus::Crashed);
        monitor.on_disconnect(1).unwrap();
        assert_eq!(
            monitor.resume_same_epoch(&supervisor, 4),
            Err(TelemetryError::CrashedTerminal)
        );
        let (new_supervisor, _) = operational_pair_at(2);
        monitor.start_new_epoch(&new_supervisor, 0).unwrap();
        assert_eq!(monitor.liveness(), LivenessState::AwaitingFirstHeartbeat);
        assert_eq!(
            monitor.effective_status(),
            EffectiveRuntimeStatus::AwaitingHeartbeat
        );
    }

    #[test]
    fn reconnect_preserves_sequence_floors_but_new_epoch_resets_streams() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(5, 5), 0)
            .unwrap();
        monitor.on_disconnect(1).unwrap();
        monitor.resume_same_epoch(&supervisor, 10).unwrap();
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(4, 6), 10),
            Ok(TelemetryDisposition::Stale)
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(5, 5), 10),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(6, 6), 10)
            .unwrap();
        monitor.on_disconnect(1).unwrap();
        let (new_supervisor, _) = operational_pair_at(2);
        monitor.start_new_epoch(&new_supervisor, 0).unwrap();
        assert_eq!(monitor.heartbeat_floor(), 0);
    }

    #[test]
    fn telemetry_work_is_bounded_per_logical_tick() {
        let (supervisor, _) = operational_pair();
        let mut monitor = TelemetryMonitor::new(TelemetryConfig {
            first_heartbeat_after: 1,
            degraded_after: 2,
            unresponsive_after: 4,
            max_events_per_tick: 2,
        })
        .unwrap();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(1, 1), 0)
            .unwrap();
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 1), 0),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 1), 0),
            Err(TelemetryError::WorkLimit)
        );
        assert_eq!(monitor.heartbeat_floor(), 1);
    }

    #[test]
    fn repeated_advance_does_not_renew_budget_and_tick_change_does() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(1, 0), 0)
            .unwrap();
        assert_eq!(monitor.work_tick(), 0);
        assert_eq!(monitor.work_count(), 1);
        monitor.advance(0).unwrap();
        monitor.advance(0).unwrap();
        assert_eq!(monitor.work_count(), 1);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(1, 0), 0)
            .unwrap();
        assert_eq!(monitor.work_count(), 2);
        monitor.advance(1).unwrap();
        assert_eq!(monitor.work_tick(), 1);
        assert_eq!(monitor.work_count(), 0);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(2, 1), 1)
            .unwrap();
        assert_eq!(monitor.work_count(), 1);
        assert_eq!(monitor.last_supervisor_tick(), 1);
        assert!(TelemetryMonitor::new(TelemetryConfig {
            first_heartbeat_after: 1,
            degraded_after: 2,
            unresponsive_after: 4,
            max_events_per_tick: u16::MAX,
        })
        .is_ok());
    }

    #[test]
    fn stale_and_identical_duplicate_admissions_consume_budget_but_conflicts_do_not() {
        let (supervisor, _) = operational_pair();
        let mut monitor = TelemetryMonitor::new(TelemetryConfig {
            first_heartbeat_after: 1,
            degraded_after: 2,
            unresponsive_after: 4,
            max_events_per_tick: 3,
        })
        .unwrap();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        monitor
            .accept_heartbeat(&supervisor, meta, heartbeat(2, 2), 0)
            .unwrap();
        let before_conflict = (
            monitor.liveness(),
            monitor.work_count(),
            monitor.last_supervisor_tick(),
            monitor.heartbeat_floor(),
            monitor.last_guest_logical_tick(),
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(2, 3), 4),
            Err(TelemetryError::ConflictingDuplicate)
        );
        assert_eq!(
            (
                monitor.liveness(),
                monitor.work_count(),
                monitor.last_supervisor_tick(),
                monitor.heartbeat_floor(),
                monitor.last_guest_logical_tick(),
            ),
            before_conflict
        );
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(1, 0), 0),
            Ok(TelemetryDisposition::Stale)
        );
        assert_eq!(monitor.work_count(), 2);
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(2, 2), 0),
            Ok(TelemetryDisposition::DuplicateIdentical)
        );
        assert_eq!(monitor.work_count(), 3);
        assert_eq!(
            monitor.accept_heartbeat(&supervisor, meta, heartbeat(2, 2), 0),
            Err(TelemetryError::WorkLimit)
        );
    }

    #[test]
    fn event_order_and_advance_order_have_the_same_liveness_decision() {
        let (supervisor, _) = operational_pair();
        let mut advanced_first = telemetry_monitor();
        let mut event_first = telemetry_monitor();
        advanced_first.start_initial_epoch(&supervisor, 0).unwrap();
        event_first.start_initial_epoch(&supervisor, 0).unwrap();
        let meta = telemetry_meta(&supervisor, MessageType::Heartbeat);
        advanced_first.advance(100).unwrap();
        advanced_first
            .accept_heartbeat(&supervisor, meta, heartbeat(1, 100), 100)
            .unwrap();
        event_first
            .accept_heartbeat(&supervisor, meta, heartbeat(1, 100), 100)
            .unwrap();
        assert_eq!(advanced_first.liveness(), LivenessState::RecoveryPending);
        assert_eq!(advanced_first.liveness(), event_first.liveness());
        assert_eq!(
            advanced_first.heartbeat_floor(),
            event_first.heartbeat_floor()
        );
        assert_eq!(
            advanced_first.last_guest_logical_tick(),
            event_first.last_guest_logical_tick()
        );
        assert_eq!(advanced_first.work_count(), event_first.work_count());
        assert_eq!(event_first.work_count(), 1);
    }

    #[test]
    fn lifecycle_callbacks_are_explicit_and_epoch_ordered() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        assert_eq!(
            monitor.start_initial_epoch(&supervisor, 1),
            Err(TelemetryError::InvalidState)
        );
        assert_eq!(
            monitor.start_new_epoch(&supervisor, 1),
            Err(TelemetryError::InvalidState)
        );
        monitor.on_disconnect(1).unwrap();
        assert_eq!(
            monitor.start_new_epoch(&supervisor, 0),
            Err(TelemetryError::InvalidEpoch)
        );
        monitor.resume_same_epoch(&supervisor, 5).unwrap();
        assert_eq!(monitor.liveness(), LivenessState::AwaitingFirstHeartbeat);
        monitor.on_disconnect(1).unwrap();
        let (new_supervisor, _) = operational_pair_at(2);
        monitor.start_new_epoch(&new_supervisor, 0).unwrap();
        assert_eq!(monitor.epoch(), 2);
        assert_eq!(monitor.heartbeat_floor(), 0);
        assert_eq!(monitor.last_guest_logical_tick(), None);
    }

    #[test]
    fn telemetry_same_epoch_resume_uses_the_shared_binding() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        monitor.on_disconnect(1).unwrap();
        let (same_supervisor, _) = operational_pair();
        monitor.resume_same_epoch(&same_supervisor, 1).unwrap();
        monitor.on_disconnect(1).unwrap();
        let (different_supervisor, _) = operational_pair_with_parameters(1, 1, 1, 99, 20, 100, 200);
        assert_eq!(
            monitor.resume_same_epoch(&different_supervisor, 1),
            Err(TelemetryError::BindingMismatch)
        );
    }

    #[test]
    fn guest_tick_is_global_across_health_heartbeat_and_crash_streams() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        monitor
            .accept_health(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::ReportHealth),
                health(1, 100, HealthState::Healthy),
                0,
            )
            .unwrap();
        assert_eq!(monitor.last_guest_logical_tick(), Some(100));
        assert_eq!(
            monitor.accept_heartbeat(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::Heartbeat),
                heartbeat(1, 99),
                1,
            ),
            Err(TelemetryError::TickWentBackwards)
        );
        assert_eq!(
            monitor.accept_crash(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::ReportCrash),
                crash(1, 99, b"old tick"),
                1,
            ),
            Err(TelemetryError::TickWentBackwards)
        );
        assert_eq!(monitor.last_guest_logical_tick(), Some(100));
    }

    #[test]
    fn first_crash_is_retained_and_new_crash_cannot_replace_it() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        monitor
            .accept_crash(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::ReportCrash),
                crash(1, 1, b"first"),
                0,
            )
            .unwrap();
        assert_eq!(monitor.last_crash().unwrap().sequence, 1);
        assert_eq!(
            monitor.accept_crash(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::ReportCrash),
                crash(2, 2, b"second"),
                1,
            ),
            Err(TelemetryError::CrashedTerminal)
        );
        assert_eq!(monitor.last_crash().unwrap().sequence, 1);
    }

    #[test]
    fn inactive_effective_status_does_not_promote_retained_health() {
        let (supervisor, _) = operational_pair();
        let mut monitor = telemetry_monitor();
        monitor.start_initial_epoch(&supervisor, 0).unwrap();
        monitor
            .accept_health(
                &supervisor,
                telemetry_meta(&supervisor, MessageType::ReportHealth),
                health(1, 1, HealthState::Unhealthy),
                0,
            )
            .unwrap();
        monitor.on_disconnect(1).unwrap();
        assert_eq!(monitor.liveness(), LivenessState::Inactive);
        assert_eq!(monitor.effective_status(), EffectiveRuntimeStatus::Inactive);
        assert_eq!(
            monitor.last_reported_health().unwrap().state,
            HealthState::Unhealthy
        );
    }

    #[test]
    fn request_id_allocator_is_monotonic_epoch_scoped_and_bounded() {
        let mut allocator = RequestIdAllocator::new();
        assert_eq!(allocator.allocate(), Err(RequestError::InvalidState));
        allocator.start_initial_epoch(1).unwrap();
        assert_eq!(allocator.allocate(), Ok(1));
        assert_eq!(allocator.allocate(), Ok(2));
        assert_eq!(
            allocator.start_new_epoch(1),
            Err(RequestError::InvalidEpoch)
        );
        assert_eq!(
            allocator.start_new_epoch(0),
            Err(RequestError::InvalidEpoch)
        );
        allocator.next_id = MAX_REQUEST_ID;
        assert_eq!(allocator.allocate(), Ok(MAX_REQUEST_ID));
        assert_eq!(allocator.allocate(), Err(RequestError::RequestIdExhausted));
        allocator.start_new_epoch(2).unwrap();
        assert_eq!(allocator.allocate(), Ok(1));
    }

    #[test]
    fn outbound_capacity_is_exact_and_terminal_slots_are_not_evicted() {
        let (supervisor, _) = operational_pair();
        let mut tracker = OutboundRequestTracker::new();
        tracker.start_initial_epoch(&supervisor).unwrap();
        for _ in 0..MAX_OUTBOUND_RECORDS {
            tracker
                .prepare_shutdown(
                    &supervisor,
                    shutdown_payload(),
                    compute_deadline(0, 100).unwrap(),
                )
                .unwrap();
        }
        assert_eq!(
            tracker.prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 100).unwrap(),
            ),
            Err(RequestError::ResourceExhausted)
        );
    }

    #[test]
    fn outbound_request_response_duplicates_late_and_orphan_are_deterministic() {
        let (supervisor, _) = operational_pair();
        let mut tracker = OutboundRequestTracker::new();
        tracker.start_initial_epoch(&supervisor).unwrap();
        let payload = shutdown_payload();
        let request = tracker
            .prepare_shutdown(&supervisor, payload, compute_deadline(0, 10).unwrap())
            .unwrap();
        tracker.mark_send_attempted(request.id).unwrap();
        tracker.mark_send_accepted(request.id).unwrap();
        tracker.mark_pending(request.id).unwrap();
        let response_payload = shutdown_response_payload();
        let meta = response_meta(
            &supervisor,
            MessageType::ShutdownGuest,
            request.id,
            StatusCode::OK,
        );
        assert_eq!(
            tracker.apply_response(&supervisor, meta, &response_payload),
            Ok(ResponseDisposition::Accepted)
        );
        assert_eq!(
            tracker.apply_response(&supervisor, meta, &response_payload),
            Ok(ResponseDisposition::DuplicateIdentical)
        );
        let mut divergent = response_payload;
        divergent[4] ^= 1;
        assert_eq!(
            tracker.apply_response(&supervisor, meta, &divergent),
            Err(RequestError::RequestConflict)
        );
        assert_eq!(
            tracker.get(request.id).unwrap().state,
            OutboundRequestState::Completed(StatusCode::OK)
        );
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(&supervisor, MessageType::ShutdownGuest, 99, StatusCode::OK),
                &response_payload,
            ),
            Err(RequestError::OrphanResponse)
        );
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn response_admission_is_lifecycle_safe_and_atomic() {
        let (supervisor, _) = operational_pair();
        let response_payload = shutdown_response_payload();

        let mut prepared = OutboundRequestTracker::new();
        prepared.start_initial_epoch(&supervisor).unwrap();
        let request = prepared
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        let meta = response_meta(
            &supervisor,
            MessageType::ShutdownGuest,
            request.id,
            StatusCode::OK,
        );
        assert_eq!(
            prepared.apply_response(&supervisor, meta, &response_payload),
            Err(RequestError::InvalidTransition)
        );
        assert_eq!(
            prepared.get(request.id).unwrap().state,
            OutboundRequestState::Prepared
        );

        let mut attempted = OutboundRequestTracker::new();
        attempted.start_initial_epoch(&supervisor).unwrap();
        let request = attempted
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        attempted.mark_send_attempted(request.id).unwrap();
        assert_eq!(
            attempted.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::OK
                ),
                &response_payload,
            ),
            Err(RequestError::InvalidTransition)
        );
        assert_eq!(
            attempted.get(request.id).unwrap().state,
            OutboundRequestState::SendAttempted
        );

        for accepted_state in [false, true] {
            let mut tracker = OutboundRequestTracker::new();
            tracker.start_initial_epoch(&supervisor).unwrap();
            let request = tracker
                .prepare_shutdown(
                    &supervisor,
                    shutdown_payload(),
                    compute_deadline(0, 10).unwrap(),
                )
                .unwrap();
            tracker.mark_send_accepted(request.id).unwrap();
            if accepted_state {
                tracker.mark_pending(request.id).unwrap();
            }
            assert_eq!(
                tracker.apply_response(
                    &supervisor,
                    response_meta(
                        &supervisor,
                        MessageType::ShutdownGuest,
                        request.id,
                        StatusCode::OK
                    ),
                    &response_payload,
                ),
                Ok(ResponseDisposition::Accepted)
            );
        }

        let mut cancel_pending = OutboundRequestTracker::new();
        cancel_pending.start_initial_epoch(&supervisor).unwrap();
        let target = cancel_pending
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 20).unwrap(),
            )
            .unwrap();
        cancel_pending.mark_send_accepted(target.id).unwrap();
        cancel_pending.mark_pending(target.id).unwrap();
        cancel_pending
            .prepare_cancel(&supervisor, target.id, 1, compute_deadline(0, 10).unwrap())
            .unwrap();
        assert_eq!(
            cancel_pending.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    target.id,
                    StatusCode::OK
                ),
                &response_payload,
            ),
            Ok(ResponseDisposition::Accepted)
        );

        let mut not_sent = OutboundRequestTracker::new();
        not_sent.start_initial_epoch(&supervisor).unwrap();
        let request = not_sent
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 1).unwrap(),
            )
            .unwrap();
        not_sent.expire(1).unwrap();
        assert_eq!(
            not_sent.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::OK
                ),
                &response_payload,
            ),
            Err(RequestError::InvalidTransition)
        );
        assert_eq!(not_sent.get(request.id).unwrap().response_status, None);
    }

    #[test]
    fn malformed_duplicate_and_late_responses_are_rejected_before_retention() {
        let (supervisor, _) = operational_pair();
        let mut tracker = OutboundRequestTracker::new();
        tracker.start_initial_epoch(&supervisor).unwrap();
        let request = tracker
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 2).unwrap(),
            )
            .unwrap();
        tracker.mark_send_accepted(request.id).unwrap();
        tracker.mark_pending(request.id).unwrap();
        tracker.expire(2).unwrap();
        let mut truncated = shutdown_response_payload().to_vec();
        truncated.pop();
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::OK
                ),
                &truncated,
            ),
            Err(RequestError::InvalidPayload(PayloadError::InvalidLength))
        );
        assert_eq!(tracker.get(request.id).unwrap().response_status, None);

        let request = tracker
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(2, 10).unwrap(),
            )
            .unwrap();
        tracker.mark_send_accepted(request.id).unwrap();
        tracker.mark_pending(request.id).unwrap();
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::OK
                ),
                &shutdown_response_payload(),
            ),
            Ok(ResponseDisposition::Accepted)
        );
        let mut invalid_duplicate = shutdown_response_payload();
        invalid_duplicate[2] = 0xff;
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::OK
                ),
                &invalid_duplicate,
            ),
            Err(RequestError::InvalidPayload(PayloadError::ReservedNotZero))
        );
        assert_eq!(
            tracker.get(request.id).unwrap().response_payload_bytes(),
            &shutdown_response_payload()
        );
    }

    #[test]
    fn shutdown_response_status_domain_and_echo_are_operation_specific() {
        let (supervisor, _) = operational_pair();
        let mut tracker = OutboundRequestTracker::new();
        tracker.start_initial_epoch(&supervisor).unwrap();
        let request = tracker
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        tracker.mark_send_accepted(request.id).unwrap();
        tracker.mark_pending(request.id).unwrap();
        let mut divergent = shutdown_response_payload();
        divergent[4] ^= 1;
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::OK
                ),
                &divergent,
            ),
            Err(RequestError::RequestConflict)
        );
        assert_eq!(tracker.get(request.id).unwrap().response_status, None);
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    request.id,
                    StatusCode::TOO_LATE
                ),
                &shutdown_response_payload(),
            ),
            Err(RequestError::InvalidStatus)
        );
        assert_eq!(tracker.get(request.id).unwrap().response_status, None);
    }

    #[test]
    fn outbound_timeout_distinguishes_not_sent_attempted_and_unknown_outcomes() {
        let (supervisor, _) = operational_pair();
        let payload = shutdown_payload();
        let mut tracker = OutboundRequestTracker::new();
        tracker.start_initial_epoch(&supervisor).unwrap();
        let not_sent = tracker
            .prepare_shutdown(&supervisor, payload, compute_deadline(0, 2).unwrap())
            .unwrap();
        tracker.expire(2).unwrap();
        assert_eq!(
            tracker.get(not_sent.id).unwrap().state,
            OutboundRequestState::NotSent
        );
        let attempted = tracker
            .prepare_shutdown(&supervisor, payload, compute_deadline(2, 2).unwrap())
            .unwrap();
        tracker.mark_send_attempted(attempted.id).unwrap();
        tracker.expire(4).unwrap();
        assert_eq!(
            tracker.get(attempted.id).unwrap().state,
            OutboundRequestState::TimedOutBeforeKnownDelivery
        );
        let accepted = tracker
            .prepare_shutdown(&supervisor, payload, compute_deadline(4, 2).unwrap())
            .unwrap();
        tracker.mark_send_accepted(accepted.id).unwrap();
        tracker.mark_pending(accepted.id).unwrap();
        tracker.expire(6).unwrap();
        assert_eq!(
            tracker.get(accepted.id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );
        let response_payload = shutdown_response_payload();
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    accepted.id,
                    StatusCode::OK
                ),
                &response_payload,
            ),
            Ok(ResponseDisposition::LateResponse)
        );
        assert_eq!(
            tracker.get(accepted.id).unwrap().state,
            OutboundRequestState::OutcomeUnknown
        );
        assert_eq!(tracker.expire(5), Err(RequestError::TickWentBackwards));
    }

    #[test]
    fn outbound_cancel_races_have_separate_cancel_and_target_outcomes() {
        let (supervisor, _) = operational_pair();
        let mut tracker = OutboundRequestTracker::new();
        tracker.start_initial_epoch(&supervisor).unwrap();
        let target = tracker
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 20).unwrap(),
            )
            .unwrap();
        tracker.mark_send_accepted(target.id).unwrap();
        tracker.mark_pending(target.id).unwrap();
        let (cancel, cancel_payload) = tracker
            .prepare_cancel(&supervisor, target.id, 3, compute_deadline(0, 10).unwrap())
            .unwrap();
        assert!(matches!(
            tracker.get(target.id).unwrap().state,
            OutboundRequestState::CancelPending {
                previous: CancelPreviousState::Pending
            }
        ));
        tracker.mark_send_attempted(cancel.id).unwrap();
        tracker.mark_send_accepted(cancel.id).unwrap();
        tracker.mark_pending(cancel.id).unwrap();
        let cancel_response = CancelResponsePayload {
            target_request_id: cancel_payload.target_request_id,
            result: CancelResult::Accepted,
        }
        .encode()
        .unwrap();
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::CancelRequest,
                    cancel.id,
                    StatusCode::TOO_LATE,
                ),
                &cancel_response,
            ),
            Err(RequestError::InvalidStatus)
        );
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::CancelRequest,
                    cancel.id,
                    StatusCode::OK
                ),
                &cancel_response,
            ),
            Ok(ResponseDisposition::Accepted)
        );
        let target_response = shutdown_response_payload();
        assert_eq!(
            tracker.apply_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::ShutdownGuest,
                    target.id,
                    StatusCode::CANCELLED,
                ),
                &target_response,
            ),
            Ok(ResponseDisposition::Accepted)
        );
        assert_eq!(
            tracker.get(target.id).unwrap().state,
            OutboundRequestState::Cancelled
        );
        assert_eq!(
            tracker.prepare_cancel(&supervisor, target.id, 3, compute_deadline(0, 10).unwrap()),
            Err(RequestError::AlreadyTerminal)
        );
    }

    #[test]
    fn inbound_pre_cancel_tombstone_blocks_target_execution_and_duplicates_cache() {
        let (_, guest) = operational_pair();
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&guest).unwrap();
        let target_payload = shutdown_payload().encode().unwrap();
        let target_fingerprint = request_fingerprint(MessageType::ShutdownGuest, &target_payload);
        let cancel_payload = CancelRequestPayload {
            target_request_id: 77,
            target_message_type: MessageType::ShutdownGuest,
            reason_code: 4,
            target_fingerprint,
        }
        .encode()
        .unwrap();
        let cancel_meta = request_meta(&guest, MessageType::CancelRequest, 1);
        let (cancel_disposition, cancel_response) = ledger
            .admit_request(&guest, cancel_meta, &cancel_payload)
            .unwrap();
        assert_eq!(cancel_disposition, RequestDisposition::Accepted);
        assert_eq!(cancel_response.unwrap().status, StatusCode::OK);
        let target_meta = request_meta(&guest, MessageType::ShutdownGuest, 77);
        let (target_disposition, target_response) = ledger
            .admit_request(&guest, target_meta, &target_payload)
            .unwrap();
        assert_eq!(
            target_disposition,
            RequestDisposition::CancelledBeforeArrival
        );
        assert_eq!(target_response.unwrap().status, StatusCode::CANCELLED);
        assert_eq!(
            ledger.get(77).unwrap().state,
            InboundRequestState::Cancelled
        );
        let (_, second_cancel_response) = ledger
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::CancelRequest, 2),
                &cancel_payload,
            )
            .unwrap();
        assert_eq!(
            second_cancel_response.unwrap().status,
            StatusCode::CANCELLED
        );
        assert_eq!(
            ledger.admit_request(&guest, target_meta, &target_payload),
            Ok((RequestDisposition::DuplicateIdentical, target_response))
        );
        let mut divergent = target_payload;
        divergent[4] ^= 1;
        assert_eq!(
            ledger.admit_request(&guest, target_meta, &divergent),
            Err(RequestError::RequestConflict)
        );
    }

    #[test]
    fn pre_cancel_tombstone_conflicts_do_not_become_duplicate_successes() {
        let (_, guest) = operational_pair();
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&guest).unwrap();
        let target_payload = shutdown_payload().encode().unwrap();
        let fingerprint = request_fingerprint(MessageType::ShutdownGuest, &target_payload);
        let cancel = CancelRequestPayload {
            target_request_id: 77,
            target_message_type: MessageType::ShutdownGuest,
            reason_code: 4,
            target_fingerprint: fingerprint,
        };
        ledger
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::CancelRequest, 1),
                &cancel.encode().unwrap(),
            )
            .unwrap();

        let mut wrong_kind = cancel;
        wrong_kind.target_message_type = MessageType::RegisterService;
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::CancelRequest, 2),
                &wrong_kind.encode().unwrap(),
            ),
            Err(RequestError::RequestConflict)
        );

        let mut wrong_fingerprint = cancel;
        wrong_fingerprint.target_fingerprint ^= 1;
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::CancelRequest, 3),
                &wrong_fingerprint.encode().unwrap(),
            ),
            Err(RequestError::RequestConflict)
        );

        let divergent_target = ShutdownGuestPayload {
            mode: crate::guest_control::wire::ShutdownMode::Graceful,
            reason_code: 18,
        }
        .encode()
        .unwrap();
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 77),
                &divergent_target,
            ),
            Err(RequestError::RequestConflict)
        );
        ledger.tombstones[0].as_mut().unwrap().origin_role = Role::Supervisor;
        ledger.tombstones[0].as_mut().unwrap().epoch = 2;
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 77),
                &target_payload,
            ),
            Err(RequestError::RequestConflict)
        );
        ledger.tombstones[0].as_mut().unwrap().epoch = 1;
        ledger.tombstones[0].as_mut().unwrap().origin_role = Role::GuestAgent;
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 77),
                &target_payload,
            ),
            Err(RequestError::RequestConflict)
        );
        ledger.tombstones[0].as_mut().unwrap().origin_role = Role::Supervisor;
        ledger.tombstones[0].as_mut().unwrap().epoch = 2;
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::CancelRequest, 4),
                &cancel.encode().unwrap(),
            ),
            Err(RequestError::RequestConflict)
        );
        ledger.tombstones[0].as_mut().unwrap().epoch = 1;
        ledger.tombstones[0].as_mut().unwrap().origin_role = Role::GuestAgent;
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::CancelRequest, 5),
                &cancel.encode().unwrap(),
            ),
            Err(RequestError::RequestConflict)
        );
    }

    #[test]
    fn service_pre_cancel_tombstone_checks_kind_and_fingerprint() {
        let (supervisor, _) = operational_gcp5_pair();
        let target_payload = register_payload().encode().unwrap();
        let target_fingerprint = request_fingerprint(MessageType::RegisterService, &target_payload);

        let mut kind_ledger = InboundRequestLedger::new();
        kind_ledger.start_initial_epoch(&supervisor).unwrap();
        let kind_cancel = CancelRequestPayload {
            target_request_id: 77,
            target_message_type: MessageType::UnregisterService,
            reason_code: 4,
            target_fingerprint,
        }
        .encode()
        .unwrap();
        kind_ledger
            .admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::CancelRequest, 1),
                &kind_cancel,
            )
            .unwrap();
        assert_eq!(
            kind_ledger.admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::RegisterService, 77),
                &target_payload,
            ),
            Err(RequestError::RequestConflict)
        );
        {
            let tombstone = kind_ledger.tombstones[0].as_mut().unwrap();
            tombstone.target_message_type = MessageType::RegisterService;
            tombstone.target_fingerprint = target_fingerprint;
            tombstone.epoch = 2;
        }
        assert_eq!(
            kind_ledger.admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::RegisterService, 77),
                &target_payload,
            ),
            Err(RequestError::RequestConflict)
        );
        {
            let tombstone = kind_ledger.tombstones[0].as_mut().unwrap();
            tombstone.epoch = 1;
            tombstone.origin_role = Role::Supervisor;
        }
        assert_eq!(
            kind_ledger.admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::RegisterService, 77),
                &target_payload,
            ),
            Err(RequestError::RequestConflict)
        );

        let mut fingerprint_ledger = InboundRequestLedger::new();
        fingerprint_ledger.start_initial_epoch(&supervisor).unwrap();
        let fingerprint_cancel = CancelRequestPayload {
            target_request_id: 77,
            target_message_type: MessageType::RegisterService,
            reason_code: 4,
            target_fingerprint: target_fingerprint ^ 1,
        }
        .encode()
        .unwrap();
        fingerprint_ledger
            .admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::CancelRequest, 1),
                &fingerprint_cancel,
            )
            .unwrap();
        assert_eq!(
            fingerprint_ledger.admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::RegisterService, 77),
                &target_payload,
            ),
            Err(RequestError::RequestConflict)
        );
    }

    #[test]
    fn inbound_self_cancel_is_rejected_without_mutation() {
        let (_, guest) = operational_pair();
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&guest).unwrap();
        let target_payload = shutdown_payload().encode().unwrap();
        let cancel_meta = request_meta(&guest, MessageType::CancelRequest, 9);
        let cancel_payload = CancelRequestPayload {
            target_request_id: cancel_meta.request_id,
            target_message_type: MessageType::ShutdownGuest,
            reason_code: 1,
            target_fingerprint: request_fingerprint(MessageType::ShutdownGuest, &target_payload),
        }
        .encode()
        .unwrap();

        assert_eq!(
            ledger.admit_request(&guest, cancel_meta, &cancel_payload),
            Err(RequestError::InvalidRequestId)
        );
        assert!(ledger.get(cancel_meta.request_id).is_none());
    }

    #[test]
    fn inbound_shutdown_commit_point_rejects_cancel_and_new_requests_after_commit() {
        let (_, mut guest) = operational_pair();
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&guest).unwrap();
        let payload = shutdown_payload().encode().unwrap();
        let target_meta = request_meta(&guest, MessageType::ShutdownGuest, 1);
        ledger.admit_request(&guest, target_meta, &payload).unwrap();
        ledger.prepare(1).unwrap();
        ledger.commit_shutdown(&mut guest, 1).unwrap();
        assert_eq!(guest.state(), HandshakeState::ShuttingDown);
        let fingerprint = request_fingerprint(MessageType::ShutdownGuest, &payload);
        let cancel_payload = CancelRequestPayload {
            target_request_id: 1,
            target_message_type: MessageType::ShutdownGuest,
            reason_code: 5,
            target_fingerprint: fingerprint,
        }
        .encode()
        .unwrap();
        let cancel_meta = request_meta(&guest, MessageType::CancelRequest, 2);
        let (_, response) = ledger
            .admit_request(&guest, cancel_meta, &cancel_payload)
            .unwrap();
        assert_eq!(response.unwrap().status, StatusCode::TOO_LATE);
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 3),
                &payload
            ),
            Err(RequestError::InvalidState)
        );
        let response = ledger.complete_shutdown(1, StatusCode::OK).unwrap();
        assert_eq!(response.status, StatusCode::OK);
        assert_eq!(
            ledger.get(1).unwrap().state,
            InboundRequestState::Completed(StatusCode::OK)
        );
        guest.close().unwrap();
        assert_eq!(guest.state(), HandshakeState::Closed);
    }

    #[test]
    fn shutdown_commit_and_completion_reject_combined_invalid_inputs() {
        let (mut supervisor, _) = operational_gcp5_pair();
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&supervisor).unwrap();
        let register = register_payload().encode().unwrap();
        ledger
            .admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::RegisterService, 1),
                &register,
            )
            .unwrap();
        assert_eq!(
            ledger.commit_shutdown(&mut supervisor, 1),
            Err(RequestError::InvalidTransition)
        );
        assert_eq!(supervisor.state(), HandshakeState::Operational);
        assert_eq!(ledger.get(1).unwrap().state, InboundRequestState::Validated);

        let (_, mut unprepared_guest) = operational_pair();
        let mut unprepared_ledger = InboundRequestLedger::new();
        unprepared_ledger
            .start_initial_epoch(&unprepared_guest)
            .unwrap();
        let payload = shutdown_payload().encode().unwrap();
        unprepared_ledger
            .admit_request(
                &unprepared_guest,
                request_meta(&unprepared_guest, MessageType::ShutdownGuest, 1),
                &payload,
            )
            .unwrap();
        assert_eq!(
            unprepared_ledger.commit_shutdown(&mut unprepared_guest, 1),
            Err(RequestError::InvalidTransition)
        );
        assert_eq!(unprepared_guest.state(), HandshakeState::Operational);

        let (_, mut guest) = operational_pair();
        let mut shutdown_ledger = InboundRequestLedger::new();
        shutdown_ledger.start_initial_epoch(&guest).unwrap();
        let payload = shutdown_payload().encode().unwrap();
        shutdown_ledger
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 1),
                &payload,
            )
            .unwrap();
        shutdown_ledger.prepare(1).unwrap();
        shutdown_ledger.commit_shutdown(&mut guest, 1).unwrap();
        assert_eq!(
            shutdown_ledger.complete_shutdown(1, StatusCode::REQUEST_CONFLICT),
            Err(RequestError::InvalidStatus)
        );
        assert_eq!(
            shutdown_ledger.get(1).unwrap().state,
            InboundRequestState::Committed
        );
    }

    #[test]
    fn duplicate_shutdown_is_checked_before_shutdown_state_gating() {
        let (_, mut guest) = operational_pair();
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&guest).unwrap();
        let payload = shutdown_payload().encode().unwrap();
        let meta = request_meta(&guest, MessageType::ShutdownGuest, 1);
        assert_eq!(
            ledger.admit_request(&guest, meta, &payload),
            Ok((RequestDisposition::Accepted, None))
        );
        assert_eq!(
            ledger.admit_request(&guest, meta, &payload),
            Ok((RequestDisposition::DuplicateIdentical, None))
        );
        ledger.prepare(1).unwrap();
        assert_eq!(
            ledger.admit_request(&guest, meta, &payload),
            Ok((RequestDisposition::DuplicateIdentical, None))
        );
        ledger.commit_shutdown(&mut guest, 1).unwrap();
        assert_eq!(guest.state(), HandshakeState::ShuttingDown);
        assert_eq!(
            ledger.admit_request(&guest, meta, &payload),
            Ok((RequestDisposition::DuplicateIdentical, None))
        );
        let response = ledger.complete_shutdown(1, StatusCode::OK).unwrap();
        assert_eq!(
            ledger.admit_request(&guest, meta, &payload),
            Ok((RequestDisposition::DuplicateIdentical, Some(response)))
        );
        let mut divergent = payload;
        divergent[0] ^= 1;
        assert_eq!(
            ledger.admit_request(&guest, meta, &divergent),
            Err(RequestError::RequestConflict)
        );
        assert_eq!(
            ledger.admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 2),
                &payload,
            ),
            Err(RequestError::InvalidState)
        );
    }

    #[test]
    fn same_epoch_reconnect_requires_the_exact_operational_binding() {
        let (supervisor, _) = operational_pair();
        let mut outbound = OutboundRequestTracker::new();
        outbound.start_initial_epoch(&supervisor).unwrap();
        outbound.on_disconnect(1).unwrap();
        let (same_supervisor, _) = operational_pair();
        outbound.resume_same_epoch(&same_supervisor).unwrap();
        outbound.on_disconnect(1).unwrap();

        let (different_identity, _) = operational_pair_with_parameters(1, 1, 1, 99, 20, 100, 200);
        assert_eq!(
            outbound.resume_same_epoch(&different_identity),
            Err(RequestError::BindingMismatch)
        );
        let (different_features, _) = operational_pair_at_with_features(1, 3);
        assert_eq!(
            outbound.resume_same_epoch(&different_features),
            Err(RequestError::BindingMismatch)
        );
        let (new_epoch, _) = operational_pair_at(2);
        outbound.start_new_epoch(&new_epoch).unwrap();
        assert_eq!(outbound.epoch(), 2);
    }

    #[test]
    fn request_ledgers_preserve_same_epoch_records_and_clear_on_new_epoch() {
        let (supervisor, guest) = operational_pair();
        let payload = shutdown_payload().encode().unwrap();
        let mut outbound = OutboundRequestTracker::new();
        outbound.start_initial_epoch(&supervisor).unwrap();
        let request = outbound
            .prepare_shutdown(
                &supervisor,
                shutdown_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        outbound.mark_send_accepted(request.id).unwrap();
        outbound.mark_pending(request.id).unwrap();
        outbound.on_disconnect(1).unwrap();
        assert_eq!(
            outbound.get(request.id).unwrap().state,
            OutboundRequestState::TransportLost
        );
        let (new_supervisor, _new_guest) = operational_pair_at(2);
        outbound.start_new_epoch(&new_supervisor).unwrap();
        assert!(outbound.get(request.id).is_none());
        let mut inbound = InboundRequestLedger::new();
        inbound.start_initial_epoch(&guest).unwrap();
        inbound
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::ShutdownGuest, 1),
                &payload,
            )
            .unwrap();
        inbound.on_disconnect(1).unwrap();
        inbound.resume_same_epoch(&guest).unwrap();
        assert!(inbound.get(1).is_some());
        let (_, new_guest) = operational_pair_at(2);
        inbound.on_disconnect(1).unwrap();
        inbound.start_new_epoch(&new_guest).unwrap();
        assert!(inbound.get(1).is_none());
    }

    #[test]
    fn gcp5_request_namespaces_are_direction_scoped_and_feature_gated() {
        let (supervisor, guest) = operational_pair_at_with_features(
            1,
            FEATURE_BIDIRECTIONAL_REQUESTS | FEATURE_SERVICE_REGISTRY | FEATURE_COMPONENT_LIFECYCLE,
        );
        let mut supervisor_outbound = OutboundRequestTracker::new();
        let mut guest_outbound = OutboundRequestTracker::new();
        supervisor_outbound
            .start_initial_epoch(&supervisor)
            .unwrap();
        guest_outbound.start_initial_epoch(&guest).unwrap();
        assert_eq!(
            supervisor_outbound
                .prepare_cancel(&supervisor, 1, 1, compute_deadline(0, 10).unwrap(),),
            Err(RequestError::UnknownRequest)
        );
        let start = supervisor_outbound
            .prepare_start_component(
                &supervisor,
                start_component_payload(),
                compute_deadline(0, 10).unwrap(),
            )
            .unwrap();
        let register = guest_outbound
            .prepare_register_service(&guest, register_payload(), compute_deadline(0, 10).unwrap())
            .unwrap();
        assert_eq!(start.id, 1);
        assert_eq!(register.id, 1);
        let (supervisor_without_gcp5, guest_without_gcp5) = operational_pair();
        let mut guest_without_feature = OutboundRequestTracker::new();
        guest_without_feature
            .start_initial_epoch(&guest_without_gcp5)
            .unwrap();
        assert_eq!(
            guest_without_feature.prepare_register_service(
                &guest_without_gcp5,
                register_payload(),
                compute_deadline(0, 10).unwrap(),
            ),
            Err(RequestError::FeatureNotNegotiated)
        );
        let _ = supervisor_without_gcp5;
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn service_registry_has_commit_idempotence_cancellation_and_revalidation() {
        let (supervisor, _) = operational_gcp5_pair();
        let mut registry = ServiceRegistry::new();
        registry.start_initial_epoch(&supervisor).unwrap();
        let key = ServiceRegistrationKey::new(7).unwrap();
        let request_key = RequestKey {
            epoch: 1,
            origin_role: Role::GuestAgent,
            request_id: 1,
        };
        let (disposition, prepared) = registry
            .prepare_register(request_key, register_payload())
            .unwrap();
        assert_eq!(disposition, RegistryDisposition::Prepared);
        assert_eq!(prepared.state, ServiceRegistryState::RegisterPrepared);
        assert!(!registry.is_discoverable(prepared.service_id));
        let cancelled = registry.cancel_register(key).unwrap();
        assert_eq!(cancelled.state, ServiceRegistryState::Failed);
        assert!(!registry.is_discoverable(cancelled.service_id));

        let mut descriptor = register_payload();
        descriptor.registration_key = ServiceRegistrationKey::new(8).unwrap();
        let (_, second) = registry
            .prepare_register(
                RequestKey {
                    request_id: 2,
                    ..request_key
                },
                descriptor,
            )
            .unwrap();
        assert_ne!(cancelled.service_id, second.service_id);
        let committed = registry.commit_register(second.registration_key).unwrap();
        assert!(registry.is_discoverable(committed.service_id));
        assert_eq!(
            registry.complete_register(second.registration_key, StatusCode::CANCELLED),
            Err(RequestError::TooLateForRegistry)
        );
        assert_eq!(
            registry
                .complete_register(second.registration_key, StatusCode::OK)
                .unwrap()
                .state,
            ServiceRegistryState::Registered
        );
        assert_eq!(
            registry
                .prepare_register(
                    RequestKey {
                        request_id: 3,
                        ..request_key
                    },
                    descriptor,
                )
                .unwrap(),
            (RegistryDisposition::AlreadyPresent, committed)
        );
        let mut divergent = descriptor;
        divergent.interface_minor += 1;
        assert_eq!(
            registry.prepare_register(
                RequestKey {
                    request_id: 4,
                    ..request_key
                },
                divergent,
            ),
            Err(RequestError::RequestConflict)
        );

        registry.on_disconnect().unwrap();
        assert_eq!(
            registry.get(committed.service_id).unwrap().state,
            ServiceRegistryState::RevalidationRequired
        );
        assert!(!registry.is_discoverable(committed.service_id));
        registry.resume_same_epoch(&supervisor).unwrap();
        let (_, revalidated) = registry
            .prepare_register(
                RequestKey {
                    request_id: 5,
                    ..request_key
                },
                descriptor,
            )
            .unwrap();
        assert_eq!(revalidated.service_id, committed.service_id);
        assert!(!registry.is_discoverable(committed.service_id));
        registry
            .commit_register(revalidated.registration_key)
            .unwrap();
        assert!(registry.is_discoverable(committed.service_id));

        let unregister = UnregisterServicePayload {
            service_id: committed.service_id,
            registration_key: descriptor.registration_key,
            reason_code: 1,
        };
        registry
            .prepare_unregister(
                RequestKey {
                    request_id: 6,
                    ..request_key
                },
                unregister,
            )
            .unwrap();
        assert!(registry.is_discoverable(committed.service_id));
        registry.cancel_unregister(committed.service_id).unwrap();
        assert!(registry.is_discoverable(committed.service_id));
        registry
            .prepare_unregister(
                RequestKey {
                    request_id: 7,
                    ..request_key
                },
                unregister,
            )
            .unwrap();
        let removed = registry.commit_unregister(committed.service_id).unwrap();
        assert_eq!(removed.state, ServiceRegistryState::Unregistered);
        assert!(!registry.is_discoverable(committed.service_id));
        assert_eq!(
            registry.complete_unregister(committed.service_id, StatusCode::CANCELLED),
            Err(RequestError::TooLateForRegistry)
        );
        assert_eq!(
            registry
                .complete_unregister(committed.service_id, StatusCode::OK)
                .unwrap()
                .state,
            ServiceRegistryState::Unregistered
        );
        assert_eq!(
            registry.prepare_unregister(
                RequestKey {
                    request_id: 8,
                    ..request_key
                },
                unregister,
            ),
            Ok(removed)
        );
        assert_eq!(
            registry.cancel_unregister(committed.service_id),
            Err(RequestError::TooLateForRegistry)
        );
    }

    #[test]
    fn service_registry_capacity_and_new_epoch_invalidate_ids() {
        let (supervisor, _) = operational_gcp5_pair();
        let mut registry = ServiceRegistry::new();
        registry.start_initial_epoch(&supervisor).unwrap();
        for index in 0..MAX_SERVICE_RECORDS {
            let mut descriptor = register_payload();
            descriptor.registration_key = ServiceRegistrationKey::new(index as u64 + 1).unwrap();
            registry
                .prepare_register(
                    RequestKey {
                        epoch: 1,
                        origin_role: Role::GuestAgent,
                        request_id: index as u64 + 1,
                    },
                    descriptor,
                )
                .unwrap();
        }
        let mut extra = register_payload();
        extra.registration_key = ServiceRegistrationKey::new(1000).unwrap();
        assert_eq!(
            registry.prepare_register(
                RequestKey {
                    epoch: 1,
                    origin_role: Role::GuestAgent,
                    request_id: 1000,
                },
                extra,
            ),
            Err(RequestError::ResourceExhausted)
        );
        registry.on_disconnect().unwrap();
        let (new_supervisor, _) = operational_pair_at_with_features(2, 7);
        registry.start_new_epoch(&new_supervisor).unwrap();
        assert!(registry.get(ServiceId::new(1).unwrap()).is_none());
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn component_registry_has_explicit_start_stop_commit_and_reconciliation() {
        let (_, guest) = operational_gcp5_pair();
        let mut registry = ComponentRegistry::new();
        registry.start_initial_epoch(&guest).unwrap();
        let descriptor = start_component_payload();
        let request_key = RequestKey {
            epoch: 1,
            origin_role: Role::Supervisor,
            request_id: 1,
        };
        let (disposition, prepared) = registry.prepare_start(request_key, descriptor).unwrap();
        assert_eq!(disposition, RegistryDisposition::Prepared);
        assert_eq!(prepared.state, ComponentRegistryState::StartPrepared);
        let cancelled = registry
            .cancel_start(descriptor.component_instance_id)
            .unwrap();
        assert_eq!(cancelled.state, ComponentRegistryState::StartCancelled);
        assert_eq!(
            registry.prepare_start(
                RequestKey {
                    request_id: 2,
                    ..request_key
                },
                descriptor,
            ),
            Err(RequestError::InvalidTransition)
        );

        let mut descriptor = descriptor;
        descriptor.component_instance_id = ComponentInstanceId::new(10).unwrap();
        registry.prepare_start(request_key, descriptor).unwrap();
        registry
            .commit_start(descriptor.component_instance_id)
            .unwrap();
        let running = registry
            .complete_start(descriptor.component_instance_id, StatusCode::OK)
            .unwrap();
        assert_eq!(running.state, ComponentRegistryState::Running);
        assert_eq!(
            registry.prepare_start(
                RequestKey {
                    request_id: 3,
                    ..request_key
                },
                descriptor,
            ),
            Ok((RegistryDisposition::AlreadyPresent, running))
        );
        let mut divergent = descriptor;
        divergent.start_flags = 1;
        assert_eq!(
            registry.prepare_start(
                RequestKey {
                    request_id: 4,
                    ..request_key
                },
                divergent,
            ),
            Err(RequestError::RequestConflict)
        );

        let stop = stop_component_payload();
        registry
            .prepare_stop(
                RequestKey {
                    request_id: 5,
                    ..request_key
                },
                StopComponentPayload {
                    component_instance_id: descriptor.component_instance_id,
                    ..stop
                },
            )
            .unwrap();
        registry
            .cancel_stop(descriptor.component_instance_id)
            .unwrap();
        assert_eq!(
            registry
                .get(descriptor.component_instance_id)
                .unwrap()
                .state,
            ComponentRegistryState::StopCancelled
        );
        registry
            .prepare_stop(
                RequestKey {
                    request_id: 6,
                    ..request_key
                },
                StopComponentPayload {
                    component_instance_id: descriptor.component_instance_id,
                    ..stop
                },
            )
            .unwrap();
        registry
            .commit_stop(descriptor.component_instance_id)
            .unwrap();
        let stopped = registry
            .complete_stop(descriptor.component_instance_id, StatusCode::OK)
            .unwrap();
        assert_eq!(stopped.state, ComponentRegistryState::Stopped);
        assert_eq!(
            registry.commit_start(descriptor.component_instance_id),
            Err(RequestError::InvalidTransition)
        );

        let mut running_descriptor = start_component_payload();
        running_descriptor.component_instance_id = ComponentInstanceId::new(11).unwrap();
        registry
            .prepare_start(request_key, running_descriptor)
            .unwrap();
        registry
            .commit_start(running_descriptor.component_instance_id)
            .unwrap();
        registry
            .complete_start(running_descriptor.component_instance_id, StatusCode::OK)
            .unwrap();
        registry.on_disconnect().unwrap();
        assert_eq!(
            registry
                .get(running_descriptor.component_instance_id)
                .unwrap()
                .state,
            ComponentRegistryState::ReconciliationRequired
        );
        registry.resume_same_epoch(&guest).unwrap();
        assert_eq!(
            registry
                .reconcile_running(running_descriptor)
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );
        let (new_supervisor, new_guest) = operational_pair_at_with_features(2, 7);
        let _ = new_supervisor;
        registry.on_disconnect().unwrap();
        registry.start_new_epoch(&new_guest).unwrap();
        assert!(registry
            .get(running_descriptor.component_instance_id)
            .is_none());
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn coordinators_commit_ledger_and_registry_atomically_for_gcp5_and_gcp6() {
        let (supervisor, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut supervisor_plane = SupervisorControlPlane::new();
        supervisor_plane.start_initial_epoch(&supervisor).unwrap();

        let register = register_payload();
        let register_bytes = register.encode().unwrap();
        let register_meta = request_meta(&supervisor, MessageType::RegisterService, 1);
        let admission = supervisor_plane
            .admit_request(&supervisor, register_meta, &register_bytes)
            .unwrap();
        let token = admission.token().unwrap();
        supervisor_plane.prepare(token).unwrap();
        let service_id = supervisor_plane
            .services()
            .get_by_registration_key(register.registration_key)
            .unwrap()
            .service_id;
        assert!(!supervisor_plane.services().is_discoverable(service_id));
        supervisor_plane.commit(token).unwrap();
        assert!(supervisor_plane.services().is_discoverable(service_id));
        let response = supervisor_plane.complete(token, StatusCode::OK).unwrap();
        assert_eq!(response.status, StatusCode::OK);

        let cancel_register = RegisterServicePayload {
            registration_key: ServiceRegistrationKey::new(88).unwrap(),
            ..register
        };
        let cancel_bytes = cancel_register.encode().unwrap();
        let cancel_meta = request_meta(&supervisor, MessageType::RegisterService, 2);
        let pending = supervisor_plane
            .admit_request(&supervisor, cancel_meta, &cancel_bytes)
            .unwrap();
        let pending_token = pending.token().unwrap();
        supervisor_plane.prepare(pending_token).unwrap();
        let cancel = CancelRequestPayload {
            target_request_id: 2,
            target_message_type: MessageType::RegisterService,
            reason_code: 4,
            target_fingerprint: request_fingerprint(MessageType::RegisterService, &cancel_bytes),
        }
        .encode()
        .unwrap();
        let cancel_admission = supervisor_plane
            .admit_request(
                &supervisor,
                request_meta(&supervisor, MessageType::CancelRequest, 3),
                &cancel,
            )
            .unwrap();
        assert_eq!(cancel_admission.response.unwrap().status, StatusCode::OK);
        assert_eq!(
            supervisor_plane
                .inbound()
                .get(2)
                .unwrap()
                .response()
                .unwrap()
                .status,
            StatusCode::CANCELLED
        );
        assert_eq!(
            supervisor_plane
                .services()
                .get_by_registration_key(cancel_register.registration_key)
                .unwrap()
                .state,
            ServiceRegistryState::Failed
        );

        let mut guest_plane = GuestControlPlane::new();
        guest_plane.start_initial_epoch(&guest).unwrap();
        guest_plane
            .observe_service_grantee(
                supervisor_plane
                    .service_grantee_snapshot(service_id)
                    .unwrap(),
                guest.operational_binding().unwrap(),
            )
            .unwrap();
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(9).unwrap(),
            resource_handle: ResourceHandle::new(10).unwrap(),
            resource_object_id: ResourceObjectId::new([3; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([4; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::Service,
            grantee_id: service_id.raw(),
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        let grant_bytes = grant.encode().unwrap();
        let grant_admission = guest_plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 4),
                &grant_bytes,
            )
            .unwrap();
        let grant_token = grant_admission.token().unwrap();
        guest_plane.prepare(grant_token).unwrap();
        guest_plane.commit(grant_token).unwrap();
        assert_eq!(
            guest_plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::Installed
        );
        guest_plane.complete(grant_token, StatusCode::OK).unwrap();

        let revoke = RevokeResourcePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            generation: grant.generation,
            mode: RevokeMode::ImmediateAuthorityRemoval,
            reason_code: 1,
        };
        let revoke_bytes = revoke.encode().unwrap();
        let revoke_admission = guest_plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::RevokeResource, 5),
                &revoke_bytes,
            )
            .unwrap();
        let revoke_token = revoke_admission.token().unwrap();
        guest_plane.prepare(revoke_token).unwrap();
        guest_plane.commit(revoke_token).unwrap();
        assert_eq!(
            guest_plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::Revoked
        );
        guest_plane.complete(revoke_token, StatusCode::OK).unwrap();
    }

    #[test]
    fn inbound_completion_requires_commit_and_never_executes_prepared_work() {
        let (supervisor, _) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut ledger = InboundRequestLedger::new();
        ledger.start_initial_epoch(&supervisor).unwrap();
        let request = register_payload();
        let request_bytes = request.encode().unwrap();
        let admission = ledger
            .admit_request_with_token(
                &supervisor,
                request_meta(&supervisor, MessageType::RegisterService, 1),
                &request_bytes,
            )
            .unwrap();
        let token = admission.token().unwrap();
        ledger.prepare_token(token).unwrap();
        let cancelled = RegisterServiceResponsePayload {
            registration_key: request.registration_key,
            service_id: OptionalServiceId::new(0).unwrap(),
            accepted_interface_major: request.interface_major,
            accepted_interface_minor: request.interface_minor,
            accepted_features: 0,
            registration_state: RegistrationState::Cancelled,
        }
        .encode()
        .unwrap();
        assert_eq!(
            ledger.complete_after_commit(token, StatusCode::CANCELLED, &cancelled),
            Err(RequestError::InvalidTransition)
        );
        assert_eq!(ledger.get(1).unwrap().state, InboundRequestState::Prepared);
    }

    #[test]
    fn grant_receiver_accepts_unordered_ids_but_allocator_remains_monotonic() {
        let (supervisor, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut registry = GrantRegistry::new();
        registry.start_initial_epoch(&guest).unwrap();
        for (request_id, grant_id) in [30_u64, 10, 20, 40].into_iter().enumerate() {
            let grant_id = ResourceGrantId::new(grant_id).unwrap();
            let payload = GrantResourcePayload {
                grant_id,
                resource_handle: ResourceHandle::new(grant_id.raw() + 100).unwrap(),
                resource_object_id: ResourceObjectId::new([1; 16]).unwrap(),
                resource_class_id: ResourceClassId::new([2; 16]).unwrap(),
                grantee_kind: ResourceGranteeKind::GuestSession,
                grantee_id: 0,
                requested_rights: ResourceRights::READ,
                grant_flags: 0,
                generation: 1,
            };
            let key = RequestKey::new(1, Role::Supervisor, request_id as u64 + 1).unwrap();
            assert_eq!(
                registry.prepare_grant(key, payload).unwrap().0,
                RegistryDisposition::Prepared
            );
        }
        let mut allocator = GrantIdentityAllocator::new();
        assert_eq!(allocator.allocate().unwrap().0.raw(), 1);
        allocator
            .reserve(
                ResourceGrantId::new(30).unwrap(),
                ResourceHandle::new(30).unwrap(),
            )
            .unwrap();
        assert_eq!(allocator.allocate().unwrap().0.raw(), 31);
        assert_eq!(supervisor.epoch(), 1);
    }

    #[test]
    fn revoke_authority_cleanup_and_terminal_failure_are_distinct() {
        let (_, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut registry = GrantRegistry::new();
        registry.start_initial_epoch(&guest).unwrap();
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(1).unwrap(),
            resource_handle: ResourceHandle::new(2).unwrap(),
            resource_object_id: ResourceObjectId::new([3; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([4; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        let key = RequestKey::new(1, Role::Supervisor, 1).unwrap();
        registry.prepare_grant(key, grant).unwrap();
        registry
            .select_grant_rights(grant.grant_id, ResourceRights::READ)
            .unwrap();
        registry.commit_grant(grant.grant_id).unwrap();
        let revoke = RevokeResourcePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            generation: grant.generation,
            mode: RevokeMode::ImmediateAuthorityRemoval,
            reason_code: 0,
        };
        registry.prepare_revoke(key, revoke).unwrap();
        registry.commit_authority_revoke(grant.grant_id).unwrap();
        assert_eq!(
            registry.get(grant.grant_id).unwrap().state,
            GrantRegistryState::AuthorityRemovedAwaitingCleanup
        );
        registry.on_disconnect().unwrap();
        assert_eq!(
            registry.get(grant.grant_id).unwrap().state,
            GrantRegistryState::RevokeIndeterminate
        );
        let (_, resumed_guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        registry.resume_same_epoch(&resumed_guest).unwrap();
        registry
            .complete_revoke(grant.grant_id, RevokeResult::TerminalFailure)
            .unwrap();
        assert_eq!(
            registry.get(grant.grant_id).unwrap().state,
            GrantRegistryState::TerminalRevokeFailure
        );
        registry
            .reconcile(
                grant,
                ResourceRights::READ,
                GrantReconciliationOutcome::CleanupConfirmed,
            )
            .unwrap_err();
    }

    #[test]
    fn component_reconciliation_reports_unknown_and_observed_outcomes() {
        let (_, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut registry = ComponentRegistry::new();
        registry.start_initial_epoch(&guest).unwrap();
        let descriptor = StartComponentPayload {
            component_instance_id: ComponentInstanceId::new(9).unwrap(),
            component_type_id: crate::guest_control::wire::ComponentTypeId::new([5; 16]).unwrap(),
            launch_profile_id: crate::guest_control::wire::LaunchProfileId::new(6).unwrap(),
            start_flags: 0,
        };
        let key = RequestKey::new(1, Role::Supervisor, 1).unwrap();
        registry.prepare_start(key, descriptor).unwrap();
        registry
            .commit_start(descriptor.component_instance_id)
            .unwrap();
        registry.on_disconnect().unwrap();
        let (_, resumed_guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        registry.resume_same_epoch(&resumed_guest).unwrap();
        registry.reconcile_unknown(descriptor).unwrap();
        assert_eq!(
            registry
                .get(descriptor.component_instance_id)
                .unwrap()
                .observed_state,
            None
        );
        registry
            .reconcile_observation(descriptor, ComponentReconciliationOutcome::Running)
            .unwrap();
        assert_eq!(
            registry
                .get(descriptor.component_instance_id)
                .unwrap()
                .state,
            ComponentRegistryState::Running
        );
    }

    #[test]
    fn grant_rights_are_selected_explicitly_and_completion_requires_commit() {
        let (_, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut registry = GrantRegistry::new();
        registry.start_initial_epoch(&guest).unwrap();
        registry
            .set_policy_allowed_rights(ResourceRights::READ)
            .unwrap();
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(51).unwrap(),
            resource_handle: ResourceHandle::new(61).unwrap(),
            resource_object_id: ResourceObjectId::new([7; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([8; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ | ResourceRights::WRITE,
            grant_flags: 0,
            generation: 1,
        };
        let key = RequestKey::new(1, Role::Supervisor, 51).unwrap();
        let (_, prepared) = registry.prepare_grant(key, grant).unwrap();
        assert_eq!(prepared.accepted_rights, 0);
        assert_eq!(
            registry.commit_grant(grant.grant_id),
            Err(RequestError::InvalidStatus)
        );
        assert_eq!(
            registry.select_grant_rights(grant.grant_id, ResourceRights::WRITE),
            Err(RequestError::InvalidStatus)
        );
        registry
            .select_grant_rights(grant.grant_id, ResourceRights::READ)
            .unwrap();
        registry.commit_grant(grant.grant_id).unwrap();
        assert_eq!(
            registry
                .complete_grant(grant.grant_id, StatusCode::OK, ResourceRights::READ)
                .unwrap()
                .accepted_rights,
            ResourceRights::READ
        );
        assert_eq!(
            registry
                .get(grant.grant_id)
                .unwrap()
                .grant_response(StatusCode::CANCELLED),
            Err(RequestError::InvalidTransition)
        );
    }

    #[test]
    fn pre_revoke_tombstones_cancel_arrival_without_exposing_a_terminal_token() {
        let (_, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut plane = GuestControlPlane::new();
        plane.start_initial_epoch(&guest).unwrap();
        let revoke = RevokeResourcePayload {
            grant_id: ResourceGrantId::new(71).unwrap(),
            resource_handle: ResourceHandle::new(81).unwrap(),
            generation: 3,
            mode: RevokeMode::ImmediateAuthorityRemoval,
            reason_code: 0,
        };
        let revoke_bytes = revoke.encode().unwrap();
        let admission = plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::RevokeResource, 71),
                &revoke_bytes,
            )
            .unwrap();
        let token = admission.token().unwrap();
        plane.prepare(token).unwrap();
        plane.commit(token).unwrap();
        plane.complete(token, StatusCode::UNKNOWN_HANDLE).unwrap();

        let grant = GrantResourcePayload {
            grant_id: revoke.grant_id,
            resource_handle: revoke.resource_handle,
            resource_object_id: ResourceObjectId::new([9; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([10; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: revoke.generation,
        };
        let bytes = grant.encode().unwrap();
        let blocked = plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 72),
                &bytes,
            )
            .unwrap();
        assert_eq!(
            blocked.disposition,
            RequestDisposition::CancelledBeforeArrival
        );
        assert!(blocked.token().is_none());
        assert_eq!(blocked.response.unwrap().status, StatusCode::CANCELLED);
        let duplicate = plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 72),
                &bytes,
            )
            .unwrap();
        assert_eq!(
            duplicate.disposition,
            RequestDisposition::DuplicateIdentical
        );
        assert!(duplicate.token().is_none());
    }

    #[test]
    fn supervisor_disconnect_distinguishes_unsent_and_uncertain_grants() {
        let (supervisor, _) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut plane = SupervisorControlPlane::new();
        plane.start_initial_epoch(&supervisor).unwrap();
        let make_grant = |id, handle| GrantResourcePayload {
            grant_id: ResourceGrantId::new(id).unwrap(),
            resource_handle: ResourceHandle::new(handle).unwrap(),
            resource_object_id: ResourceObjectId::new([11; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([12; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        plane
            .prepare_grant(&supervisor, make_grant(91, 101), 10)
            .unwrap();
        let uncertain = plane
            .prepare_grant(&supervisor, make_grant(92, 102), 10)
            .unwrap();
        plane.commit_grant(uncertain.id).unwrap();
        plane.mark_grant_send_attempted(uncertain.id).unwrap();
        plane.mark_grant_send_accepted(uncertain.id).unwrap();
        plane.on_disconnect(1).unwrap();
        assert_eq!(
            plane
                .grants()
                .get(ResourceGrantId::new(91).unwrap())
                .unwrap()
                .state,
            GrantRegistryState::Cancelled
        );
        assert_eq!(
            plane
                .grants()
                .get(ResourceGrantId::new(92).unwrap())
                .unwrap()
                .state,
            GrantRegistryState::ReconciliationRequired
        );
    }

    #[test]
    fn supervisor_descriptor_allocation_and_pre_send_timeout_are_authoritative() {
        let (supervisor, _) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut plane = SupervisorControlPlane::new();
        plane.start_initial_epoch(&supervisor).unwrap();
        let descriptor = GrantDescriptor {
            resource_object_id: ResourceObjectId::new([31; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([32; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        let (first, first_payload) = plane
            .prepare_grant_descriptor(&supervisor, descriptor, 10)
            .unwrap();
        assert_eq!(first_payload.grant_id.raw(), 1);
        assert_eq!(first_payload.resource_handle.raw(), 1);
        plane.commit_grant(first.id).unwrap();
        assert_eq!(
            plane.grants().get(first_payload.grant_id).unwrap().state,
            GrantRegistryState::GrantCommittedForSend
        );
        assert!(!plane
            .grants()
            .has_active_grant(ResourceGranteeKind::GuestSession, 0));
        plane.advance_time(10).unwrap();
        assert_eq!(
            plane.grants().get(first_payload.grant_id).unwrap().state,
            GrantRegistryState::NotSent
        );
        assert!(!plane
            .grants()
            .has_active_grant(ResourceGranteeKind::GuestSession, 0));
        let (_, second_payload) = plane
            .prepare_grant_descriptor(&supervisor, descriptor, 20)
            .unwrap();
        assert_eq!(second_payload.grant_id.raw(), 2);
        assert_eq!(second_payload.resource_handle.raw(), 2);
    }

    #[test]
    fn precommit_rejection_is_canonical_replayable_and_blocks_commit() {
        let (_, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut plane = GuestControlPlane::new();
        plane.start_initial_epoch(&guest).unwrap();
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(71).unwrap(),
            resource_handle: ResourceHandle::new(81).unwrap(),
            resource_object_id: ResourceObjectId::new([41; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([42; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::Service,
            grantee_id: 7,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        let bytes = grant.encode().unwrap();
        let admission = plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 71),
                &bytes,
            )
            .unwrap();
        let token = admission.token().unwrap();
        plane.prepare(token).unwrap();
        let record = plane.inbound().get(token.key.request_id).unwrap();
        assert_eq!(
            record.state,
            InboundRequestState::Rejected(StatusCode::UNKNOWN_HANDLE)
        );
        let response = record.response().unwrap();
        assert_eq!(response.status, StatusCode::UNKNOWN_HANDLE);
        let response_payload =
            GrantResourceResponsePayload::decode(response.payload_bytes()).unwrap();
        assert_eq!(response_payload.grant_state, GrantState::Rejected);
        assert_eq!(response_payload.accepted_rights, 0);
        assert_eq!(plane.commit(token), Err(RequestError::InvalidTransition));
        let duplicate = plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 71),
                &bytes,
            )
            .unwrap();
        assert_eq!(
            duplicate.disposition,
            RequestDisposition::DuplicateIdentical
        );
        assert_eq!(
            duplicate.response.unwrap().status,
            StatusCode::UNKNOWN_HANDLE
        );
    }

    #[test]
    fn prepared_rejection_and_zero_rights_are_protocol_responses() {
        let (_, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut plane = GuestControlPlane::new();
        plane.start_initial_epoch(&guest).unwrap();
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(91).unwrap(),
            resource_handle: ResourceHandle::new(92).unwrap(),
            resource_object_id: ResourceObjectId::new([51; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([52; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        let bytes = grant.encode().unwrap();
        let admission = plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 91),
                &bytes,
            )
            .unwrap();
        let token = admission.token().unwrap();
        plane.prepare(token).unwrap();
        assert_eq!(
            plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::GrantPrepared
        );
        plane
            .reject_before_commit(token, StatusCode::INVALID_STATE)
            .unwrap();
        assert_eq!(
            plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::Cancelled
        );
        assert_eq!(
            plane.inbound().get(91).unwrap().state,
            InboundRequestState::Rejected(StatusCode::INVALID_STATE)
        );

        let mut zero_plane = GuestControlPlane::new();
        zero_plane.start_initial_epoch(&guest).unwrap();
        zero_plane
            .set_grant_policy_allowed_rights(ResourceRights::READ)
            .unwrap();
        let zero_grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(93).unwrap(),
            resource_handle: ResourceHandle::new(94).unwrap(),
            requested_rights: ResourceRights::WRITE,
            ..grant
        };
        let zero_bytes = zero_grant.encode().unwrap();
        let zero_admission = zero_plane
            .admit_request(
                &guest,
                request_meta(&guest, MessageType::GrantResource, 93),
                &zero_bytes,
            )
            .unwrap();
        zero_plane.prepare(zero_admission.token().unwrap()).unwrap();
        assert_eq!(
            zero_plane.inbound().get(93).unwrap().state,
            InboundRequestState::Rejected(StatusCode::INVALID_STATE)
        );
    }

    #[test]
    fn grantee_mirror_preserves_terminality_and_requires_provenance() {
        let (supervisor, guest) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let binding = guest.operational_binding().unwrap();
        let owner_binding = supervisor.operational_binding().unwrap();
        let service_id = ServiceId::new(17).unwrap();
        let service = ServiceGranteeSnapshot {
            service_id,
            binding: owner_binding,
            state: ServiceRegistryState::Registered,
            discoverable: true,
            generation: 1,
        };
        let mut mirror = GrantGranteeMirror::new();
        mirror.observe_service(service, binding).unwrap();
        mirror.mark_disconnected();
        assert_eq!(
            mirror.eligibility(ResourceGranteeKind::Service, service_id.raw(), binding),
            Some(GranteeEligibility::RevalidationRequired)
        );
        assert_eq!(
            mirror.observe_service(service, binding),
            Err(RequestError::InvalidState)
        );
        mirror.revalidate_service(service, binding).unwrap();
        assert_eq!(
            mirror.eligibility(ResourceGranteeKind::Service, service_id.raw(), binding),
            Some(GranteeEligibility::Eligible)
        );

        let removed = ServiceGranteeSnapshot {
            state: ServiceRegistryState::Unregistered,
            discoverable: false,
            generation: 2,
            ..service
        };
        mirror.observe_service(removed, binding).unwrap();
        mirror.mark_disconnected();
        assert_eq!(
            mirror.eligibility(ResourceGranteeKind::Service, service_id.raw(), binding),
            Some(GranteeEligibility::Removed)
        );
        assert_eq!(
            mirror.revalidate_service(service, binding),
            Err(RequestError::RequestConflict)
        );

        let component_id = ComponentInstanceId::new(23).unwrap();
        let component = ComponentGranteeSnapshot {
            component_instance_id: component_id,
            binding,
            state: ComponentRegistryState::Running,
            observed_state: Some(ComponentState::Running),
            generation: 1,
        };
        mirror.observe_component(component).unwrap();
        mirror.mark_disconnected();
        assert_eq!(
            mirror.eligibility(ResourceGranteeKind::Component, component_id.raw(), binding),
            Some(GranteeEligibility::ReconciliationRequired)
        );
        assert_eq!(
            mirror.observe_component(component),
            Err(RequestError::InvalidState)
        );
        mirror.revalidate_component(component).unwrap();

        let stopped = ComponentGranteeSnapshot {
            state: ComponentRegistryState::Stopped,
            observed_state: Some(ComponentState::Stopped),
            generation: 2,
            ..component
        };
        mirror.observe_component(stopped).unwrap();
        mirror.mark_disconnected();
        assert_eq!(
            mirror.eligibility(ResourceGranteeKind::Component, component_id.raw(), binding),
            Some(GranteeEligibility::Ineligible)
        );
        assert_eq!(
            mirror.revalidate_component(component),
            Err(RequestError::RequestConflict)
        );
    }

    #[test]
    fn late_revoke_ack_resolves_indeterminate_cleanup_without_restoring_authority() {
        let (supervisor, _) = operational_pair_at_with_features(1, SUPPORTED_FEATURES);
        let mut plane = SupervisorControlPlane::new();
        plane.start_initial_epoch(&supervisor).unwrap();
        let grant = GrantResourcePayload {
            grant_id: ResourceGrantId::new(121).unwrap(),
            resource_handle: ResourceHandle::new(131).unwrap(),
            resource_object_id: ResourceObjectId::new([15; 16]).unwrap(),
            resource_class_id: ResourceClassId::new([16; 16]).unwrap(),
            grantee_kind: ResourceGranteeKind::GuestSession,
            grantee_id: 0,
            requested_rights: ResourceRights::READ,
            grant_flags: 0,
            generation: 1,
        };
        let grant_request = plane.prepare_grant(&supervisor, grant, 5).unwrap();
        plane.commit_grant(grant_request.id).unwrap();
        assert_eq!(
            plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::GrantCommittedForSend
        );
        assert!(!plane
            .grants()
            .has_active_grant(ResourceGranteeKind::GuestSession, 0));
        plane.mark_grant_send_attempted(grant_request.id).unwrap();
        plane.mark_grant_send_accepted(grant_request.id).unwrap();
        plane.mark_grant_pending(grant_request.id).unwrap();
        let grant_response = GrantResourceResponsePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            accepted_rights: ResourceRights::READ,
            grant_state: GrantState::Installed,
            reason_code: 0,
            generation: grant.generation,
        }
        .encode()
        .unwrap();
        plane
            .apply_grant_response(
                &supervisor,
                response_meta(
                    &supervisor,
                    MessageType::GrantResource,
                    grant_request.id,
                    StatusCode::OK,
                ),
                &grant_response,
            )
            .unwrap();

        let revoke = RevokeResourcePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            generation: grant.generation,
            mode: RevokeMode::ImmediateAuthorityRemoval,
            reason_code: 0,
        };
        let revoke_request = plane.revoke_grant(&supervisor, revoke, 10).unwrap();
        assert_eq!(
            plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::AuthorityRemovedAwaitingCleanup
        );
        plane.mark_revoke_send_accepted(revoke_request.id).unwrap();
        plane.mark_revoke_pending(revoke_request.id).unwrap();
        plane.advance_time(10).unwrap();
        assert_eq!(
            plane.grants().get(grant.grant_id).unwrap().state,
            GrantRegistryState::RevokeIndeterminate
        );
        let revoke_response = RevokeResourceResponsePayload {
            grant_id: grant.grant_id,
            resource_handle: grant.resource_handle,
            result: RevokeResult::Revoked,
            reason_code: 0,
            generation: grant.generation,
        }
        .encode()
        .unwrap();
        assert_eq!(
            plane
                .apply_revoke_response(
                    &supervisor,
                    response_meta(
                        &supervisor,
                        MessageType::RevokeResource,
                        revoke_request.id,
                        StatusCode::OK,
                    ),
                    &revoke_response,
                )
                .unwrap(),
            ResponseDisposition::LateResponse
        );
        let record = plane.grants().get(grant.grant_id).unwrap();
        assert_eq!(record.state, GrantRegistryState::Revoked);
        assert_eq!(record.accepted_rights, 0);
    }


    #[test]
    fn request_roles_and_registry_manifest_are_aligned() {
        let registry = include_str!("wire-registry.toml");
        let guest_requests = [MessageType::RegisterService, MessageType::UnregisterService];
        let supervisor_requests = [
            MessageType::GrantResource,
            MessageType::RevokeResource,
            MessageType::StartComponent,
            MessageType::StopComponent,
            MessageType::ShutdownGuest,
        ];
        for message in guest_requests {
            assert!(request_allowed_for_role(message, Role::GuestAgent));
            assert!(!request_allowed_for_role(message, Role::Supervisor));
            assert!(inbound_request_allowed_for_role(message, Role::Supervisor));
            assert!(!inbound_request_allowed_for_role(message, Role::GuestAgent));
        }
        for message in supervisor_requests {
            assert!(request_allowed_for_role(message, Role::Supervisor));
            assert!(!request_allowed_for_role(message, Role::GuestAgent));
            assert!(inbound_request_allowed_for_role(message, Role::GuestAgent));
            assert!(!inbound_request_allowed_for_role(message, Role::Supervisor));
        }
        assert!(request_allowed_for_role(
            MessageType::CancelRequest,
            Role::GuestAgent
        ));
        assert!(request_allowed_for_role(
            MessageType::CancelRequest,
            Role::Supervisor
        ));
        assert!(registry.contains("[message.negotiate_version]"));
        assert!(registry.contains("[message.reset_epoch]"));
        assert!(registry.contains("request_direction = \"target-inherited\""));
        assert!(registry.contains("feature_dependencies = [\"resource_grants\", \"resource_revocation\", \"bidirectional_requests\"]"));
        assert!(registry.contains("allowed_flags = [\"CANCEL\", \"RESPONSE|ACK\"]"));
    }
}
