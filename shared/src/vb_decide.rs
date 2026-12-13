//! VeridianOS Linux-bridge (Lane 5, Wave-6/8): pure vbridge
//! decision core plus pure HELLO-session transitions.
//!
//! Total, host-testable decision functions and one pure transition
//! machine, with no codec, no wire IO and no transport (per
//! ADR-0016):
//!
//! * [`negotiate_version`] — HELLO version negotiation with one error
//!   variant per failure mode.
//! * [`negotiate_features`] — HELLO feature negotiation as a pure
//!   mask over the v1 feature set (wave-6 completeness audit).
//! * [`negotiate_hello`] — the combined HELLO decision: version
//!   window × feature-mask intersection in one typed outcome,
//!   composing the two above with version refusal dominating
//!   (alpha session precedence, grep-verified).
//! * [`VbSession::on_hello`] / [`VbSession::on_non_hello`] /
//!   [`VbSession::close`] — the pure session transitions over
//!   [`negotiate_hello`] (wave-8): pre-HELLO traffic refused, a
//!   version refusal terminal with `VB_ERR_UNSUPPORTED_VERSION`, an
//!   accepted HELLO atomically `Ready`, a second HELLO refused,
//!   and close terminal from any state. State only: nothing here
//!   sends or receives.
//! * [`dispatch`] — the pure Ready-state op skeleton (wave-9),
//!   extended in wave 10 with the BYE confirm ordering and the
//!   attach/export/tag sub-state, and in wave 11 with FUNC
//!   correlation pairing: one non-HELLO op kind in, a per-op
//!   accepted event carrying the negotiated version/features
//!   context out, or a typed state refusal (`VB_ERR_BAD_STATE`)
//!   when awaiting HELLO, when awaiting the BYE confirm, or when
//!   closed. `BYE` in `Ready` now lands in the awaiting-confirm
//!   state and only `BYE_ACK` closes terminally; attach/export/tag
//!   presence is tracked as typed flags on `Ready` (see
//!   [`VbReadySubState`]), set only by dispatching their ops.
//!   Wave 11 records each accepted `FuncReq` request id in a
//!   bounded outstanding table beside `Ready` (see
//!   [`VbFuncCorrelation`]): a matching `FuncResp` completes it,
//!   an unknown or duplicate response id and a full table refuse
//!   typed and fail-closed, and `BYE` clears the table. Wave 12
//!   gives the liveness pair the same treatment in a single slot
//!   beside `Ready` (see [`VbPingOutstanding`]): an accepted
//!   `Ping` records its tag + nonce, a matching `Pong` completes
//!   it, a second `Ping` and an unmatched `Pong` refuse typed
//!   (the FUNC codes, mirrored), and `BYE` clears the slot.
//!   Wave 13 enforces the attach/export ordering inside
//!   [`dispatch`]: `Attach`/`AttachAck` require the `exported`
//!   flag (the contract's `ATTACH` names the `export_id` only an
//!   export mints), and `DETACH`/`DETACH_ACK` clear `attached`
//!   (the contract's "close one attachment" / detach confirm).
//!   Wave 14 enforces the §6 gate the earlier waves deferred:
//!   `FuncReq` requires the attach-acknowledged flag (set only
//!   by an accepted `AttachAck`, cleared by the detach pair),
//!   refusing `VB_ERR_BAD_STATE` untouched before it.
//!   Wave 15 is a clearing-completeness audit over the same
//!   beside-states: every Ready exit (BYE, the BYE_ACK confirm,
//!   close) and every Ready entry (a first HELLO) is pinned to
//!   erase or enter fresh in all three, and `Closed` is pinned
//!   to never re-enter `Ready` — no production change was
//!   needed. Wave 16 gives the export sub-state its first
//!   value: `export_id` on [`VbReadySubState`], minted once by
//!   the first accepted `Export`/`ExportAck` from a
//!   session-local counter starting at `1`, stable across
//!   re-export and detach, cleared to `0` on every Ready exit
//!   — a skeleton-local value only, carried by no payload.
//!   Wave 17 adds the accessor surface for that value:
//!   [`VbSession::export_id`] reports the held sub-state value
//!   in `Ready` and `0` in every other state — still
//!   skeleton-local, not a wire value (the contract's `u32`
//!   wire field stays deferred with the codec).
//!   Wave 19 extends the accessor agreement grid from
//!   `export_id` to the remaining beside-state accessors:
//!   [`VbSession::ready_sub_state`],
//!   [`VbSession::func_correlation`] (with
//!   [`VbSession::is_func_request_outstanding`]) and
//!   [`VbSession::outstanding_ping`] are pinned against the
//!   held sub-state fields after every op across the
//!   transition grid, `EMPTY` outside `Ready` — test-only, no
//!   behaviour change.
//!   Wave 20 pins every VB1 refusal's §6 error code
//!   behaviourally (the exhaustive state-by-op dispatch grid,
//!   the specialized correlation cells, and the session
//!   HELLO/non-HELLO grid), with snapshot proof that refused
//!   dispatches mutate nothing — test-only, no behaviour
//!   change and no production defect found. Wave 23 pins the
//!   detach lifecycle corners: an accepted `Detach`/
//!   `DetachAck` now also forgets the FUNC table and the ping
//!   slot (the wave-13/14 detach-survival decision reversed),
//!   so a late `FuncResp`/`Pong` refuses
//!   `VB_ERR_REQ_UNKNOWN` untouched and the same id is fresh
//!   after a re-`AttachAck`.
//!   Wave 47 (correlation review): dispatch defines no
//!   timeout or abandonment of its own — an outstanding
//!   `FuncReq` never expires across unrelated ops and is
//!   forgotten only at epoch end (`Detach`/`DetachAck`,
//!   `BYE`, close), after which a late `FuncResp` refuses
//!   `VB_ERR_REQ_UNKNOWN`; the contract's epoch-abandoned
//!   `VB_ERR_FAULT` is a local-surface code, not a dispatch
//!   refusal. Tag identity is per pair kind at this layer
//!   (the op distinguishes `FUNC_RESP` from `PONG`), so the
//!   same tag value may be outstanding as a `Ping` and a
//!   `FuncReq` concurrently and each completion consumes
//!   only its own pair.
//!   No wire behaviour is decided (see the dispatch section).
//! * [`route_class_family`] — class + function-family routing to a
//!   handler id with one error variant per failure mode.
//! * §5 op-space validators ([`class_known`], [`op_known`],
//!   [`op_min_payload`], [`bye_reason_known`], [`check_op_payload`]) —
//!   fail-closed membership and minimum-payload predicates over the
//!   wave-4 landed §5 constants. Home choice (one line): op-space
//!   membership is a class decision like [`route_class_family`], while
//!   `vb_frame_bounds` is by its own doc §2 lengths only — so the §5
//!   validators live here, not there.
//!
//! Provenance: verified against `origin/alpha/l5-linux-bridge`
//! (`shared/src/vbridge_contract.rs`) before authoring. The alpha
//! source has NO pure form of either decision: its
//! `negotiate_version(peer_min, peer_max) -> Option<u16>` collapses
//! every failure into `None`, and it has no routing function, no
//! handler ids and no family-membership check at all. Both decisions
//! below are therefore AUTHORED (typed-error refinements of the alpha
//! semantics: greatest version inside both windows; families routable
//! only inside their class). The error taxonomy, precedence rules and
//! the routable set are documented on the items themselves. The
//! combined [`negotiate_hello`] ordering is alpha-verified: the alpha
//! session matches the version first and answers refusal + close
//! without ever consulting features; only the typed struct wrapping
//! that order is solo-defined.
//!
//! `no_std`-clean, dependency-free, `const`-evaluable; consumes the
//! [`crate::vbridge_contract`] constants, never magic numbers.

use crate::vbridge_contract::{
    VB_BYE_RESET, VB_BYE_SHUTDOWN, VB_CLASS_CTL, VB_CLASS_FUNC, VB_ERR_BAD_STATE,
    VB_ERR_INFLIGHT_FULL, VB_ERR_REQ_UNKNOWN, VB_ERR_UNKNOWN_CLASS, VB_ERR_UNKNOWN_OP,
    VB_ERR_UNSUPPORTED_VERSION, VB_FEATURES_V1, VB_FUNC_CLASS_BLK, VB_FUNC_CLASS_NET, VB_OP_ATTACH,
    VB_OP_ATTACH_ACK, VB_OP_BYE, VB_OP_BYE_ACK, VB_OP_DETACH, VB_OP_DETACH_ACK, VB_OP_ERR,
    VB_OP_EXPORT, VB_OP_EXPORT_ACK, VB_OP_FUNC_REQ, VB_OP_FUNC_RESP, VB_OP_HELLO, VB_OP_HELLO_ACK,
    VB_OP_PING, VB_OP_PONG, VB_TAG_NONE, VB_VERSION_MAX, VB_VERSION_MIN,
};

// ── Version negotiation ──────────────────────────────────────────────

/// HELLO version-negotiation failure. One variant per failure mode —
/// a refusal is always typed, never a silent fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbVersionError {
    /// The peer window admits no common version and the cause is not
    /// one of the directed cases below: the window pair as given is
    /// empty (e.g. our own window is inverted). Unreachable with the
    /// frozen [1,1] window through [`negotiate_version`]; reachable
    /// through [`negotiate_version_in`] with `our_min > our_max`.
    NoOverlap,
    /// The peer window itself is empty (`peer_min > peer_max`).
    InvertedWindow,
    /// The peer window lies entirely below ours
    /// (`peer_max < our_min`).
    PeerBelowMin,
    /// The peer window lies entirely above ours
    /// (`peer_min > our_max`).
    PeerAboveMax,
}

/// HELLO version negotiation over explicit windows: the greatest
/// version inside both windows.
///
/// Evaluation order (first match wins):
/// 1. `peer_min > peer_max` → [`VbVersionError::InvertedWindow`].
/// 2. `our_min > our_max` → [`VbVersionError::NoOverlap`].
/// 3. `peer_max < our_min` → [`VbVersionError::PeerBelowMin`].
/// 4. `peer_min > our_max` → [`VbVersionError::PeerAboveMax`].
/// 5. Otherwise `max(peer_min, our_min) <= min(peer_max, our_max)`
///    holds and the upper end is returned.
pub const fn negotiate_version_in(
    peer_min: u16,
    peer_max: u16,
    our_min: u16,
    our_max: u16,
) -> Result<u16, VbVersionError> {
    if peer_min > peer_max {
        return Err(VbVersionError::InvertedWindow);
    }
    if our_min > our_max {
        return Err(VbVersionError::NoOverlap);
    }
    if peer_max < our_min {
        return Err(VbVersionError::PeerBelowMin);
    }
    if peer_min > our_max {
        return Err(VbVersionError::PeerAboveMax);
    }
    let hi = if peer_max < our_max { peer_max } else { our_max };
    Ok(hi)
}

/// HELLO version negotiation against this implementation's window
/// ([`VB_VERSION_MIN`], [`VB_VERSION_MAX`]): the greatest version
/// inside both windows. See [`negotiate_version_in`] for the
/// evaluation order.
pub const fn negotiate_version(peer_min: u16, peer_max: u16) -> Result<u16, VbVersionError> {
    negotiate_version_in(peer_min, peer_max, VB_VERSION_MIN, VB_VERSION_MAX)
}

/// The §6 ERR code a HELLO version refusal answers with. The
/// contract gives every version failure the same wire answer —
/// `ERR(VB_ERR_UNSUPPORTED_VERSION)` then close, whatever the
/// typed cause — so all four [`VbVersionError`] variants map to
/// that one code; the variant stays available locally for
/// diagnostics and never reaches the wire. No wildcard arm: a
/// new refusal variant breaks compilation until its §6 code is
/// decided, mirroring the frame-length mapping in
/// `vb_frame_bounds`.
pub const fn vb_version_error_code(error: VbVersionError) -> u32 {
    match error {
        VbVersionError::NoOverlap
        | VbVersionError::InvertedWindow
        | VbVersionError::PeerBelowMin
        | VbVersionError::PeerAboveMax => VB_ERR_UNSUPPORTED_VERSION,
    }
}

/// HELLO feature negotiation: the offered set intersected with what
/// v1 defines ([`VB_FEATURES_V1`]). Unknown bits are masked — never
/// granted, never fatal.
///
/// PORT (`orch2/lane5-bridge5` completeness audit): verbatim alpha
/// semantics (`offered & VB_FEATURES_V1`). This was the last
/// portable-pure item in the alpha contract with no solo equivalent:
/// a pure `u32` predicate over an offered mask and the landed v1
/// mask constant, so it sits safely inside the ADR-0016 boundary —
/// no bytes are read, no wire behaviour is decided. At v1 the mask
/// is empty, so every offer negotiates to zero today; the predicate
/// stays correct if a later contract revision defines feature bits.
pub const fn negotiate_features(offered: u32) -> u32 {
    offered & VB_FEATURES_V1
}

// ── Combined HELLO negotiation ───────────────────────────────────────

/// The combined HELLO outcome when both negotiations succeed: the
/// negotiated version and the granted feature mask, in one value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbHelloNegotiated {
    /// Greatest version inside both windows ([`negotiate_version_in`]).
    pub version: u16,
    /// Granted features: the offer intersected with the v1 set
    /// ([`negotiate_features`]).
    pub features: u32,
}

/// HELLO negotiation over explicit windows: version window × feature
/// mask intersection in one typed outcome.
///
/// Precedence (fail-closed): the version negotiation runs first and
/// its refusal dominates — on `Err` the offered features are never
/// consulted and no granted mask escapes (the `Err` carries only the
/// [`VbVersionError`]). There is no feature error to precedence
/// against: feature negotiation is a total mask (unknown bits
/// masked, never fatal), so the version error is the sole refusal
/// source and no fallback version or partial grant is produced.
///
/// AUTHORED-IN-PLACE ordering, alpha-verified by grep on
/// `origin/alpha/l5-linux-bridge`: the alpha session's `on_hello`
/// (`vmm_smoke/src/vb1/session.rs`) matches `negotiate_version`
/// first — `None` is answered `VB_ERR_UNSUPPORTED_VERSION` + close
/// without consulting features — and runs `negotiate_features` only
/// on the `Some` arm before composing `HELLO_ACK`. Alpha has no pure
/// combined function (the grant lives in session state), so this
/// typed composition is the solo-defined pure surface; its
/// precedence is the alpha session's, not a new invention.
pub const fn negotiate_hello_in(
    peer_min: u16,
    peer_max: u16,
    our_min: u16,
    our_max: u16,
    offered_features: u32,
) -> Result<VbHelloNegotiated, VbVersionError> {
    let negotiated = negotiate_version_in(peer_min, peer_max, our_min, our_max);
    let version = match negotiated {
        Ok(version) => version,
        Err(err) => return Err(err),
    };
    Ok(VbHelloNegotiated {
        version,
        features: negotiate_features(offered_features),
    })
}

/// Combined HELLO negotiation against this implementation's window
/// ([`VB_VERSION_MIN`], [`VB_VERSION_MAX`]): the greatest version
/// inside both windows paired with the offered features intersected
/// with the v1 set. See [`negotiate_hello_in`] for the fail-closed
/// precedence (version refusal dominates; features are consulted
/// only on success).
pub const fn negotiate_hello(
    peer_min: u16,
    peer_max: u16,
    offered_features: u32,
) -> Result<VbHelloNegotiated, VbVersionError> {
    negotiate_hello_in(
        peer_min,
        peer_max,
        VB_VERSION_MIN,
        VB_VERSION_MAX,
        offered_features,
    )
}

// ── Pure HELLO session transitions (no transport) ────────────────────
//
// AUTHORED-IN-PLACE (wave-8): the pure transition machine over
// [`negotiate_hello`]. No bytes are read or written and nothing is
// sent: a caller feeds one HELLO offer (or a non-HELLO arrival, or
// an explicit close) and receives the typed event plus the new
// state. The deferred codec and transport stay absent — this
// machine decides state only.
//
// Precedence, alpha-verified in wave 7 (see [`negotiate_hello_in`]):
// the alpha session matches the version first, so a version
// refusal answers `VB_ERR_UNSUPPORTED_VERSION` and closes without
// ever consulting features. [`VbSession::on_hello`] preserves that
// order by delegating the whole negotiation atomically: on refusal
// the event and the terminal state carry the typed version error
// and the §6 code, and no granted features exist anywhere.
// Bad-state refusals (pre-HELLO traffic, a second HELLO) answer
// `VB_ERR_BAD_STATE` — the contract's §6 name for exactly those
// cases — and leave the state unchanged; only a version refusal
// and [`VbSession::close`] close the session.

/// One peer HELLO offer: the version window and the offered feature
/// mask — the three integers [`negotiate_hello`] decides over.
/// Pure values; no bytes are attached to this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbHello {
    /// Lowest version the peer accepts.
    pub peer_min: u16,
    /// Highest version the peer accepts.
    pub peer_max: u16,
    /// Features the peer offers (unknown bits are masked at
    /// negotiation, never granted).
    pub offered_features: u32,
}

impl VbHello {
    /// Build an offer from its window and mask.
    pub const fn new(peer_min: u16, peer_max: u16, offered_features: u32) -> Self {
        Self {
            peer_min,
            peer_max,
            offered_features,
        }
    }
}

/// HELLO-session state. `Closed` is terminal: no transition leaves
/// it, and HELLO or non-HELLO arrivals there are answered
/// [`VbSessionEvent::Closed`] without reopening anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbSessionState {
    /// Fresh session. HELLO is the only legal arrival; everything
    /// else is refused bad-state (see [`VbSession::on_non_hello`]).
    AwaitingHello,
    /// Negotiated. Carries [`negotiate_hello`]'s atomic result —
    /// the granted version and features together, never one
    /// without the other. The attach/export/tag presence flags,
    /// the FUNC outstanding-request table and the single-slot
    /// outstanding liveness ping live beside this state on the
    /// session (see [`VbReadySubState`], [`VbFuncCorrelation`]
    /// and [`VbPingOutstanding`]); the flags are set only by
    /// dispatching their ops in `Ready`, and all three beside-
    /// states are cleared when the session leaves `Ready`. This
    /// variant's shape is unchanged by any beside-state
    /// (waves 10–12).
    Ready {
        /// Granted version (the negotiated result's `version`).
        version: u16,
        /// Granted features (the negotiated result's `features`).
        features: u32,
    },
    /// BYE sent, confirm outstanding (wave 10): a dispatched
    /// [`VbDispatchOp::Bye`] in [`VbSessionState::Ready`] landed
    /// here instead of closing at once. Carries the held
    /// negotiation verbatim until the confirm arrives. Only a
    /// dispatched `BYE_ACK` (or [`VbSession::close`]) leaves this
    /// state, for the terminal [`VbSessionState::Closed`]; every
    /// other dispatch — a duplicate `BYE` included — is refused
    /// bad-state and leaves the state unchanged.
    AwaitingByeAck {
        /// Granted version (the negotiated result's `version`).
        version: u16,
        /// Granted features (the negotiated result's `features`).
        features: u32,
    },
    /// Terminal. Reached by a version refusal, by a confirmed
    /// BYE (`BYE_ACK` while awaiting the confirm), or by
    /// [`VbSession::close`] from any state.
    Closed,
}

/// Outcome of one [`VbSession`] transition. Refusals carry their
/// §6 code so a caller never re-derives which refusal happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbSessionEvent {
    /// HELLO accepted in [`VbSessionState::AwaitingHello`]; the
    /// payload is [`negotiate_hello`]'s atomic result, now held in
    /// [`VbSessionState::Ready`].
    HelloAccepted(VbHelloNegotiated),
    /// HELLO refused on version grounds in
    /// [`VbSessionState::AwaitingHello`]. `code` is always
    /// `VB_ERR_UNSUPPORTED_VERSION`; features were never consulted
    /// and no grant escapes. The session is now
    /// [`VbSessionState::Closed`].
    HelloRefused {
        /// The typed version refusal (version dominates features,
        /// per [`negotiate_hello_in`]).
        error: VbVersionError,
        /// §6 refusal code: `VB_ERR_UNSUPPORTED_VERSION`.
        code: u32,
    },
    /// Refused bad-state: non-HELLO traffic pre-HELLO, a second
    /// HELLO in [`VbSessionState::Ready`], or any unclassified
    /// arrival in [`VbSessionState::AwaitingByeAck`]. `code` is
    /// always `VB_ERR_BAD_STATE`. The state is unchanged — a
    /// pre-HELLO refusal still admits a later HELLO, and a second
    /// HELLO leaves the negotiated `Ready` intact.
    RefusedBadState {
        /// §6 refusal code: `VB_ERR_BAD_STATE`.
        code: u32,
    },
    /// Non-HELLO arrival in [`VbSessionState::Ready`]. This
    /// machine records only that the session stays `Ready`; it
    /// does not judge the arrival further (no transport, no op
    /// handling lives here).
    NonHelloAccepted,
    /// The session is [`VbSessionState::Closed`]: either this
    /// transition closed it ([`VbSession::close`]), or an arrival
    /// reached an already-closed session. Terminal either way.
    Closed,
}

/// Typed attach/export/tag presence flags for a
/// [`VbSessionState::Ready`] session (wave 10). One flag per
/// deferred wave-9 sub-state, modeled minimally as presence only —
/// no attachment handle or tag value is held here (those are
/// transport territory and stay absent). Wave 16 adds the first
/// export *value*: `export_id` below, a skeleton-local mint (see
/// its field doc); handles stay absent:
///
/// * `attached` — an `ATTACH` or `ATTACH_ACK` dispatch was accepted
///   in `Ready` (wave 13: only once `exported` is set — see
///   [`dispatch`]) and no `DETACH`/`DETACH_ACK` dispatch has
///   cleared it since.
/// * `attach_acknowledged` — an `ATTACH_ACK` dispatch (only, of
///   the attach pair) was accepted in `Ready` and no
///   `DETACH`/`DETACH_ACK` dispatch has cleared it since
///   (wave 14; the flag [`dispatch`] gates `FuncReq` on).
/// * `exported` — an `EXPORT` or `EXPORT_ACK` dispatch was accepted
///   in `Ready`.
/// * `export_id` — the value minted by the first accepted export
///   dispatch in `Ready` (wave 16; `0` until then). See the field
///   doc for the skeleton-local mint semantics.
/// * `tagged` — a `FUNC_REQ` dispatch was accepted in `Ready`,
///   or a `FuncResp` dispatch completed an outstanding request
///   there (wave 11; a refused FUNC dispatch sets nothing).
///
/// Flags are set only by an accepted [`dispatch`] of their ops
/// while `Ready` (the liveness pair sets none): they cannot be
/// set pre-HELLO (every pre-HELLO dispatch refuses), they start
/// clear on entering `Ready`, and
/// they are cleared when the session leaves `Ready` — on a
/// dispatched `BYE`, on the confirming `BYE_ACK`, and on
/// [`VbSession::close`] alike. Inside `Ready` the one dispatch
/// that clears a flag is the detach pair (wave 13, reversing the
/// wave-10 close-only choice on contract evidence): the
/// contract defines `DETACH` as "close one attachment" and
/// `DETACH_ACK` as the detach confirm, so an accepted
/// `Detach`/`DetachAck` clears `attached` and (wave 14)
/// `attach_acknowledged` with it — closing the attachment
/// closes its acknowledgement, so a post-detach `FuncReq`
/// refuses bad-state until a fresh `AttachAck`:
/// the contract has no un-export op (an export
/// announcement and its ACK are the only export kinds), and
/// `DETACH` names an `fh`, not an `export_id`, so `exported`,
/// `export_id` (wave 16: the minted value stands, exactly as the
/// flag does) and `tagged` survive a detach, leaving a re-`Attach`
/// legal without a new `Export`; wave 23 adds that the detach
/// pair forgets the FUNC table and the ping slot beside this
/// sub-state (the flags above still stand). A completed
/// `FuncResp` sets `tagged` like its request counterpart.
/// Outside `Ready` the
/// held value is always [`VbReadySubState::EMPTY`], so reading
/// it in any other state reports no presence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbReadySubState {
    /// An attach request or its ACK was dispatched (accepted)
    /// in `Ready` since the last detach dispatch there (or
    /// session entry): currently attached, minimally.
    pub attached: bool,
    /// An `ATTACH_ACK` was dispatched (accepted) in `Ready`
    /// since the last detach dispatch there (or session
    /// entry). An `ATTACH` dispatch alone (the request, not
    /// its ACK) and either export dispatch never set this.
    pub attach_acknowledged: bool,
    /// An export announcement or its ACK was dispatched in `Ready`.
    pub exported: bool,
    /// A FUNC request was accepted, or a FUNC response completed
    /// an outstanding request, in `Ready`.
    pub tagged: bool,
    /// Epoch-scoped export id minted by the first accepted
    /// `Export`/`ExportAck` dispatch in `Ready` (wave 16); `0`
    /// means none minted yet.
    ///
    /// Skeleton-local semantics (design decision, minimal value):
    /// the contract mints the epoch-scoped id at `EXPORT_ACK` and
    /// carries it as a `u32` wire payload, but this held value is
    /// NOT a wire value yet — no payload carries it, neither
    /// export op variant carries an id, and dispatch events are
    /// unchanged. It is a session-local counter starting at `1`
    /// (armed on the session, re-armed on entering `Ready`): the
    /// first accepted export dispatch issues the counter's value
    /// and advances it (saturating, never wrapping to `0`), and
    /// re-export while `exported` stands does NOT remint, so the
    /// id is stable for the rest of the `Ready` epoch. The detach
    /// pair leaves it standing with `exported`; every Ready exit
    /// clears it to `0` with [`Self::EMPTY`] (wave-15 paths).
    pub export_id: u64,
}

impl VbReadySubState {
    /// No presence flags set: the value held in every non-`Ready`
    /// state and on entering `Ready`.
    pub const EMPTY: Self = Self {
        attached: false,
        attach_acknowledged: false,
        exported: false,
        tagged: false,
        export_id: 0,
    };

    /// Whether every presence flag is clear and no export id is
    /// minted.
    pub const fn is_clear(self) -> bool {
        !self.attached
            && !self.attach_acknowledged
            && !self.exported
            && !self.tagged
            && self.export_id == 0
    }
}

/// Cap on simultaneously outstanding FUNC requests recorded by
/// [`dispatch`] (wave 11): at most this many request ids may be
/// in flight in `Ready` at once. This is this implementation's
/// deliberately small bound, stricter than the contract's
/// `VB_MAX_INFLIGHT` sender ceiling — a `FuncReq` arriving while
/// the table holds the cap is refused `VB_ERR_INFLIGHT_FULL`
/// (see [`VbDispatchError::InflightFull`]); the oldest entry is
/// never evicted silently to make room.
pub const VB_FUNC_OUTSTANDING_CAP: usize = 8;

/// Bounded outstanding-FUNC-request table for a
/// [`VbSessionState::Ready`] session (wave 11): the request ids
/// recorded by accepted `FuncReq` dispatches and not yet
/// completed by a matching `FuncResp`.
///
/// Lives beside the `Ready` variant on the session, exactly as
/// the wave-10 [`VbReadySubState`] flags do — the variant's shape
/// is unchanged. A slot holding [`VB_TAG_NONE`] is empty: the
/// contract reserves that tag value as unattributable, and
/// request ops never carry it, so it can never be an outstanding
/// id. The table is mutated only by [`dispatch`] in `Ready`
/// (record on `FuncReq`, remove on a completing `FuncResp`,
/// forgotten by an accepted `Detach`/`DetachAck` — wave 23)
/// and is cleared when the session leaves `Ready` — on a dispatched
/// `BYE` into [`VbSessionState::AwaitingByeAck`], on the
/// confirming `BYE_ACK`, and on [`VbSession::close`] alike.
/// Outside `Ready` the held value is always
/// [`VbFuncCorrelation::EMPTY`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbFuncCorrelation {
    slots: [u32; VB_FUNC_OUTSTANDING_CAP],
}

impl VbFuncCorrelation {
    /// No outstanding requests: the value held in every
    /// non-`Ready` state and on entering `Ready`.
    pub const EMPTY: Self = Self {
        slots: [VB_TAG_NONE; VB_FUNC_OUTSTANDING_CAP],
    };

    /// Number of outstanding request ids currently recorded.
    pub const fn len(self) -> usize {
        let mut count = 0usize;
        let mut i = 0usize;
        while i < VB_FUNC_OUTSTANDING_CAP {
            if self.slots[i] != VB_TAG_NONE {
                count += 1;
            }
            i += 1;
        }
        count
    }

    /// Whether no request is outstanding.
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// Whether `request_id` is currently outstanding. The
    /// reserved [`VB_TAG_NONE`] is never outstanding.
    pub const fn contains(self, request_id: u32) -> bool {
        if request_id == VB_TAG_NONE {
            return false;
        }
        let mut i = 0usize;
        while i < VB_FUNC_OUTSTANDING_CAP {
            if self.slots[i] == request_id {
                return true;
            }
            i += 1;
        }
        false
    }

    /// Record `request_id` in the first empty slot. Callers
    /// ([`dispatch`]) have already refused the reserved tag, a
    /// duplicate id and a full table, so this fails only if the
    /// table is full.
    const fn insert(&mut self, request_id: u32) -> bool {
        let mut i = 0usize;
        while i < VB_FUNC_OUTSTANDING_CAP {
            if self.slots[i] == VB_TAG_NONE {
                self.slots[i] = request_id;
                return true;
            }
            i += 1;
        }
        false
    }

    /// Drop `request_id` from its slot, leaving it empty for
    /// reuse. Returns whether the id was present.
    const fn remove(&mut self, request_id: u32) -> bool {
        let mut i = 0usize;
        while i < VB_FUNC_OUTSTANDING_CAP {
            if self.slots[i] == request_id && request_id != VB_TAG_NONE {
                self.slots[i] = VB_TAG_NONE;
                return true;
            }
            i += 1;
        }
        false
    }

    /// Forget every outstanding request.
    const fn clear(&mut self) {
        let mut i = 0usize;
        while i < VB_FUNC_OUTSTANDING_CAP {
            self.slots[i] = VB_TAG_NONE;
            i += 1;
        }
    }
}

/// The one outstanding liveness ping of a
/// [`VbSessionState::Ready`] session (wave 12): the frame tag and
/// nonce of an accepted `Ping` [`dispatch`] not yet completed by
/// a matching `Pong`.
///
/// The contract defines `PONG` as echoing "the PING tag + nonce",
/// so the correlation identity is the pair — a `Pong` matches
/// only when both halves equal the recorded ones (see
/// [`dispatch`]). Lives beside the `Ready` variant on the
/// session, exactly as the wave-10 flags and the wave-11 FUNC
/// table do — the variant's shape is unchanged. A single slot
/// is this implementation's deliberately strict bound (the
/// contract's sender ceiling is `VB_MAX_INFLIGHT` = 64, as with
/// the wave-11 FUNC cap of 8): a second `Ping` before the `Pong`
/// refuses typed, never silently replaces the outstanding ping.
/// The slot is cleared when the session leaves `Ready` — on a
/// dispatched `BYE` into [`VbSessionState::AwaitingByeAck`], on
/// the confirming `BYE_ACK`, and on [`VbSession::close`] alike —
/// and forgotten by an accepted `Detach`/`DetachAck` inside
/// `Ready` (wave 23).
/// Outside `Ready` no ping is outstanding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbPingOutstanding {
    /// Frame tag of the outstanding `Ping` (never the reserved
    /// [`VB_TAG_NONE`], which request ops never carry).
    pub tag: u32,
    /// Liveness nonce of the outstanding `Ping` (any `u64`; the
    /// contract reserves no nonce value).
    pub nonce: u64,
}

/// Pure VB1 HELLO-session state machine over [`negotiate_hello`].
///
/// Transition table (first matching row wins):
///
/// | state | arrival | event | next state |
/// |---|---|---|---|
/// | `AwaitingHello` | HELLO, negotiates | `HelloAccepted` | `Ready` |
/// | `AwaitingHello` | HELLO, refused | `HelloRefused` | `Closed` |
/// | `AwaitingHello` | non-HELLO | `RefusedBadState` | `AwaitingHello` |
/// | `Ready` | HELLO (any window) | `RefusedBadState` | `Ready` |
/// | `Ready` | non-HELLO | `NonHelloAccepted` | `Ready` |
/// | `AwaitingByeAck` | HELLO (any window) | `RefusedBadState` | `AwaitingByeAck` |
/// | `AwaitingByeAck` | non-HELLO | `RefusedBadState` | `AwaitingByeAck` |
/// | any | close | `Closed` | `Closed` |
/// | `Closed` | HELLO or non-HELLO | `Closed` | `Closed` |
///
/// The `AwaitingByeAck` rows are the unclassified-arrival twins of
/// the dispatch rows in [`dispatch`]: the op-aware confirm arrives
/// only through `dispatch` of `BYE_ACK`, so an unclassified
/// HELLO/non-HELLO arrival here refuses bad-state (state
/// unchanged) rather than being accepted into a teardown already
/// in flight. Leaving `Ready` by any path — close, or the
/// dispatch BYE/BYE_ACK pair — clears the [`VbReadySubState`]
/// flags, the [`VbFuncCorrelation`] table and the outstanding
/// ping with the state.
///
/// The current state is checked before any negotiation runs, so a
/// second HELLO reports bad-state even when its window would also
/// refuse — it can neither renegotiate nor close a `Ready`
/// session. Construct with [`VbSession::new`] (or `Default`); the
/// only way in is [`VbSession::on_hello`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VbSession {
    state: VbSessionState,
    /// Attach/export/tag presence flags. Meaningful only while
    /// `Ready`; held at [`VbReadySubState::EMPTY`] in every other
    /// state (cleared on leaving `Ready`, never settable outside
    /// it — see [`VbReadySubState`]).
    sub_state: VbReadySubState,
    /// Outstanding FUNC request ids. Meaningful only while
    /// `Ready`; held at [`VbFuncCorrelation::EMPTY`] in every
    /// other state (cleared on leaving `Ready`, never recordable
    /// outside it — see [`VbFuncCorrelation`]).
    func_correlation: VbFuncCorrelation,
    /// Outstanding liveness ping. Meaningful only while
    /// `Ready`; `None` in every other state (cleared on leaving
    /// `Ready`, never recordable outside it — see
    /// [`VbPingOutstanding`]).
    ping_outstanding: Option<VbPingOutstanding>,
    /// Session-local counter minting `export_id` values (wave
    /// 16): starts at `1`, re-armed to `1` on entering `Ready`
    /// with the [`VbReadySubState::EMPTY`] reset, advanced
    /// (saturating) by each mint in [`dispatch`]. Skeleton-local
    /// only — never carried on any payload (see
    /// [`VbReadySubState::export_id`]).
    next_export_id: u64,
}

impl VbSession {
    /// A fresh session in [`VbSessionState::AwaitingHello`] with
    /// clear sub-state flags.
    pub const fn new() -> Self {
        Self {
            state: VbSessionState::AwaitingHello,
            sub_state: VbReadySubState::EMPTY,
            func_correlation: VbFuncCorrelation::EMPTY,
            ping_outstanding: None,
            next_export_id: 1,
        }
    }

    /// The current state.
    pub const fn state(self) -> VbSessionState {
        self.state
    }

    /// The attach/export/tag presence flags. Meaningful only in
    /// [`VbSessionState::Ready`], where [`dispatch`] of the flag
    /// ops sets them; [`VbReadySubState::EMPTY`] in every other
    /// state (a refusal grants nothing, so there is never a
    /// partial presence to read back).
    pub const fn ready_sub_state(self) -> VbReadySubState {
        self.sub_state
    }

    /// The skeleton-local export id (wave 17).
    ///
    /// In [`VbSessionState::Ready`] this is the held
    /// [`VbReadySubState::export_id`] value: `0` before the
    /// first accepted export dispatch, otherwise the value
    /// that dispatch minted (see [`VbReadySubState::export_id`]
    /// for the mint-once semantics). In every other state
    /// ([`VbSessionState::AwaitingHello`],
    /// [`VbSessionState::AwaitingByeAck`] and
    /// [`VbSessionState::Closed`]) this is `0`: no export has
    /// minted there, or the Ready exit has cleared the held
    /// value (the sub-state is held at
    /// [`VbReadySubState::EMPTY`] outside `Ready`).
    ///
    /// Skeleton-local only — not a wire value: no payload
    /// carries this `u64`, and the contract's `u32` wire field
    /// for the epoch-scoped export id stays deferred with the
    /// codec.
    pub fn export_id(&self) -> u64 {
        match self.state {
            VbSessionState::Ready { .. } => self.sub_state.export_id,
            _ => 0,
        }
    }

    /// The outstanding FUNC request table. Meaningful only in
    /// [`VbSessionState::Ready`], where [`dispatch`] of `FuncReq`
    /// records ids and a matching `FuncResp` removes them;
    /// [`VbFuncCorrelation::EMPTY`] in every other state.
    pub const fn func_correlation(self) -> VbFuncCorrelation {
        self.func_correlation
    }

    /// Whether `request_id` is currently outstanding in
    /// [`VbSessionState::Ready`] (see [`VbFuncCorrelation::contains`]).
    pub const fn is_func_request_outstanding(self, request_id: u32) -> bool {
        self.func_correlation.contains(request_id)
    }

    /// The outstanding liveness ping. Meaningful only in
    /// [`VbSessionState::Ready`], where [`dispatch`] of `Ping`
    /// records the slot and a matching `Pong` clears it;
    /// `None` in every other state (see
    /// [`VbPingOutstanding`]).
    pub const fn outstanding_ping(self) -> Option<VbPingOutstanding> {
        self.ping_outstanding
    }

    /// The negotiated result while [`VbSessionState::Ready`] or
    /// [`VbSessionState::AwaitingByeAck`] (the grant is held until
    /// the BYE confirm closes the session); `None` in every other
    /// state (a refusal grants nothing, so there is never a
    /// partial grant to read back).
    pub const fn negotiated(self) -> Option<VbHelloNegotiated> {
        match self.state {
            VbSessionState::Ready { version, features }
            | VbSessionState::AwaitingByeAck { version, features } => {
                Some(VbHelloNegotiated { version, features })
            }
            _ => None,
        }
    }

    /// Whether the session has negotiated and is
    /// [`VbSessionState::Ready`].
    pub const fn is_ready(self) -> bool {
        matches!(self.state, VbSessionState::Ready { .. })
    }

    /// Whether the session dispatched `BYE` and is awaiting the
    /// `BYE_ACK` confirm ([`VbSessionState::AwaitingByeAck`]).
    pub const fn is_awaiting_bye_ack(self) -> bool {
        matches!(self.state, VbSessionState::AwaitingByeAck { .. })
    }

    /// Whether the session is terminally
    /// [`VbSessionState::Closed`].
    pub const fn is_closed(self) -> bool {
        matches!(self.state, VbSessionState::Closed)
    }

    /// Feed one HELLO offer. In [`VbSessionState::AwaitingHello`]
    /// the offer is decided atomically by [`negotiate_hello`]:
    /// success moves to [`VbSessionState::Ready`] carrying the
    /// result; refusal moves to the terminal
    /// [`VbSessionState::Closed`] with `VB_ERR_UNSUPPORTED_VERSION`
    /// (features never consulted — version dominates). In
    /// [`VbSessionState::Ready`] any HELLO is a refused second
    /// HELLO (`VB_ERR_BAD_STATE`, state unchanged, negotiation not
    /// re-run) — and likewise in
    /// [`VbSessionState::AwaitingByeAck`], where a teardown is
    /// already in flight; in [`VbSessionState::Closed`] the answer
    /// is [`VbSessionEvent::Closed`] and nothing reopens.
    pub const fn on_hello(&mut self, hello: VbHello) -> VbSessionEvent {
        match self.state {
            VbSessionState::Closed => VbSessionEvent::Closed,
            VbSessionState::Ready { .. } | VbSessionState::AwaitingByeAck { .. } => {
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                }
            }
            VbSessionState::AwaitingHello => {
                match negotiate_hello(hello.peer_min, hello.peer_max, hello.offered_features) {
                    Ok(negotiated) => {
                        self.state = VbSessionState::Ready {
                            version: negotiated.version,
                            features: negotiated.features,
                        };
                        self.sub_state = VbReadySubState::EMPTY;
                        self.func_correlation = VbFuncCorrelation::EMPTY;
                        self.ping_outstanding = None;
                        // Wave 16: entering `Ready` re-arms the
                        // skeleton-local mint counter at `1`
                        // with the EMPTY reset (held id `0`).
                        self.next_export_id = 1;
                        VbSessionEvent::HelloAccepted(negotiated)
                    }
                    Err(error) => {
                        self.state = VbSessionState::Closed;
                        self.sub_state = VbReadySubState::EMPTY;
                        self.func_correlation = VbFuncCorrelation::EMPTY;
                        self.ping_outstanding = None;
                        VbSessionEvent::HelloRefused {
                            error,
                            code: vb_version_error_code(error),
                        }
                    }
                }
            }
        }
    }

    /// Feed one non-HELLO arrival. Pre-HELLO everything else is
    /// refused (`VB_ERR_BAD_STATE`, state unchanged — HELLO is the
    /// only legal first arrival). In [`VbSessionState::Ready`] the
    /// session simply stays `Ready`: judging the arrival further
    /// belongs to the deferred transport/op handling, not here. In
    /// [`VbSessionState::AwaitingByeAck`] an unclassified arrival
    /// is likewise refused bad-state (state unchanged): the
    /// op-aware `BYE_ACK` confirm belongs to [`dispatch`], and
    /// accepting an unclassified arrival into an in-flight
    /// teardown would lose the confirm ordering. In
    /// [`VbSessionState::Closed`] the answer is
    /// [`VbSessionEvent::Closed`].
    pub const fn on_non_hello(&mut self) -> VbSessionEvent {
        match self.state {
            VbSessionState::AwaitingHello | VbSessionState::AwaitingByeAck { .. } => {
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                }
            }
            VbSessionState::Ready { .. } => VbSessionEvent::NonHelloAccepted,
            VbSessionState::Closed => VbSessionEvent::Closed,
        }
    }

    /// Close the session from any state. Terminal and idempotent:
    /// closing a `Closed` session stays `Closed`, and no later
    /// arrival of either kind reopens it. Closing also clears the
    /// [`VbReadySubState`] flags, the [`VbFuncCorrelation`]
    /// table and the outstanding ping with the state, from
    /// whichever state it runs — `Ready` flags, outstanding ids
    /// and an outstanding ping never survive a close.
    pub const fn close(&mut self) -> VbSessionEvent {
        self.state = VbSessionState::Closed;
        self.sub_state = VbReadySubState::EMPTY;
        self.func_correlation = VbFuncCorrelation::EMPTY;
        self.ping_outstanding = None;
        VbSessionEvent::Closed
    }
}

impl Default for VbSession {
    fn default() -> Self {
        Self::new()
    }
}

// ── Ready-state op dispatch (pure skeleton, no transport) ────────────
//
// AUTHORED-IN-PLACE (wave-9): the Ready-state dispatch skeleton over
// [`VbSession`]. Wave 8 decided the session transitions; this layer
// decides what one non-HELLO op kind does against the current state:
// a per-op accepted event carrying the negotiated context, or a
// typed state refusal. Alpha couples dispatch to its
// session/transport and has no pure form to port (the wave-7 grep
// verification behind [`negotiate_hello_in`] found the session
// precedence only), so the semantics below are solo-defined and
// deliberately minimal: no wire behaviour is decided, and the
// deferred codec/transport items stay absent by name (pinned
// host-side in `r_l5_bridge`).
//
// Wave-10 sub-state (modeled here, minimally): the BYE→BYE_ACK
// confirm ordering — BYE in Ready lands in
// [`VbSessionState::AwaitingByeAck`], non-BYE_ACK dispatches there
// (a duplicate BYE included) refuse bad-state, and BYE_ACK closes
// terminally — plus attach/export/tag presence as the typed
// [`VbReadySubState`] flags on Ready, set only by dispatching
// their ops (Attach/AttachAck, Export/ExportAck, FuncReq/FuncResp)
// and cleared on leaving Ready.
//
// Wave-11 FUNC correlation (modeled here): the FUNC pair now
// carries its request id (the frame tag, `u32`). An accepted
// `FuncReq` in Ready records the id in the bounded
// [`VbFuncCorrelation`] table beside `Ready`; a `FuncResp` whose
// id matches an outstanding entry completes it (the event
// carries the id) and frees the slot; a `FuncResp` with no
// matching entry — unknown, or a duplicate of an already
// completed id — refuses typed `VB_ERR_REQ_UNKNOWN`; a
// `FuncReq` reusing an outstanding id refuses typed
// `VB_ERR_BAD_STATE` (the contract's tag-reuse case), the
// reserved tag value refuses likewise, and a `FuncReq` arriving
// at a full table refuses typed `VB_ERR_INFLIGHT_FULL` without
// evicting the oldest entry. `BYE` clears the table as it leaves
// Ready. Deliberately still NOT modeled at that wave: the §6
// "FUNC_REQ before ATTACH_ACK" gate (enforced wave 14, below),
// no handle or export id is held, and direction is not enforced.
// HELLO itself is not a
// dispatch op: it stays on the [`VbSession::on_hello`] path,
// negotiation included.
//
// Wave-12 liveness pairing (modeled here): the PING/PONG pair
// now carries its correlation identity — the frame tag plus the
// nonce the contract says a PONG echoes. An accepted `Ping` in
// Ready records the pair in the single outstanding slot beside
// `Ready` (see [`VbPingOutstanding`]); a `Pong` matching both
// halves completes it (the event carries the pair) and frees
// the slot; a `Pong` with no slot filled, or either half
// mismatched — including a duplicate of an already completed
// ping — refuses typed `VB_ERR_REQ_UNKNOWN`. A second `Ping`
// before the `Pong` refuses typed and never replaces the
// outstanding ping: the reserved tag refuses
// `VB_ERR_BAD_STATE`, a fresh tag refuses
// `VB_ERR_INFLIGHT_FULL` (the single slot is full; the FUNC
// mirror), and reusing the outstanding tag refuses
// `VB_ERR_BAD_STATE` — the contract's tag-reuse case, exactly
// as the FUNC duplicate-id refusal. `BYE` with a ping
// outstanding still lands in AwaitingByeAck (the teardown
// ordering is unchanged); the slot is cleared with the move.
// The liveness pair sets no presence flag.
//
// Wave-13 attach/export ordering (modeled here): the wave-10
// flags recorded presence but gated nothing — an `Attach`
// dispatched before any `Export` was accepted and set
// `attached`. Contract evidence for the order: `ATTACH` (A→C)
// carries `{export_id}` — "request an attachment" answered by
// `ATTACH_ACK` / ERR(`VB_ERR_FUNCTION_UNKNOWN` |
// `VB_ERR_FUNCTION_BUSY`) — and the only op that mints an
// `export_id` is `EXPORT_ACK` ("the epoch-scoped export id",
// answering the C→A `EXPORT` announcement). An attach naming
// no minted id is exactly the unknown-export case, so:
// `Attach`/`AttachAck` in `Ready` require `exported` set (by
// either `Export` or `ExportAck`), else they refuse typed
// `VB_ERR_BAD_STATE` — §6's legal-op/illegal-state code, the
// same refusal the state rows use, so no new error variant is
// introduced — leaving state, flags and both outstanding
// tables untouched. DESIGN DECISION: the contract states this
// order only through the payload dependency (no sentence says
// "EXPORT before ATTACH"), so the enforced sequence —
// Export/ExportAck before Attach/AttachAck — is the minimal
// order the payloads allow, modeled as a design decision
// here. `Export`/`ExportAck` themselves require nothing in
// `Ready` beyond the state gate (the contract is silent, and
// a second announcement names a second function). Symmetrically
// the detach pair now clears: `DETACH` is "close one
// attachment" and `DETACH_ACK` its confirm, so an accepted
// `Detach`/`DetachAck` clears `attached` (wave 14:
// `attach_acknowledged` with it; wave 23: the FUNC table and
// ping slot are forgotten too — see [`VbReadySubState`]); it
// is not gated on `attached`, because
// `DETACH` on a dead `fh` is `VB_ERR_FUNCTION_UNKNOWN` — a
// value judgement needing the handle this skeleton does not
// hold — so a detach with nothing attached is an idempotent
// clear, accepted like the stray `BYE_ACK` row.
//
// Wave-14 FUNC_REQ/ATTACH_ACK gate (modeled here): §6 names
// "FUNC_REQ before ATTACH_ACK" a `VB_ERR_BAD_STATE` case, so
// in `Ready` a `FuncReq` requires the attach-acknowledged
// flag — set ONLY by an accepted `AttachAck` dispatch (the
// ACK receipt: an `Attach` send sets `attached` but never
// this flag, and neither export kind touches it) and cleared
// with `attached` by the detach pair. Before it, `FuncReq`
// refuses `BadState { VB_ERR_BAD_STATE }` — the wave-13
// attach gate's refusal — with state, flags, the FUNC table
// and the ping slot all untouched; the gate is checked
// before the correlation identity (reserved-tag, duplicate,
// full), exactly as the session state is checked before the
// op kind, so a pre-ACK `FuncReq` never reaches correlation
// at all. DESIGN DECISION (precedence): on an acknowledged
// session the wave-11 order below the gate is unchanged
// (reserved, then duplicate, then full). No symmetric ack
// gate on `FuncResp`: §6 names only `FUNC_REQ` (its
// dead-`fh` case likewise names `FUNC_REQ`/`DETACH`, not the
// response), and a response already refuses typed
// `VB_ERR_REQ_UNKNOWN` when its tag matches no in-flight
// request — which, the request being gated, cannot have been
// recorded pre-ACK. The wave-14 decision that such a response
// still completes after a detach (entries standing) is
// REVERSED in wave 23: the detach pair forgets the FUNC table
// and ping slot, so a late response refuses
// `VB_ERR_REQ_UNKNOWN` untouched and the id is fresh after a
// re-AttachAck. Still NOT modeled:
// direction enforcement and handle *values* (the skeleton
// holds flags and, since wave 16, the skeleton-local
// `export_id` — never an `fh`).
//
// Wave-16 export_id mint (modeled here): the contract mints
// the epoch-scoped export id at `EXPORT_ACK`; the skeleton
// now holds that first value as `VbReadySubState::export_id`
// (`u64`, `0` = none). The first accepted `Export` OR
// `ExportAck` dispatch in `Ready` mints the next value of a
// session-local counter starting at `1` (beside `Ready` on
// the session, re-armed on Ready entry); re-export while
// already exported does NOT remint, so the id is stable for
// the epoch. `Detach`/`DetachAck` leave it standing with
// `exported` (wave-13 decision mirrored: no un-export op
// exists). Every Ready exit — BYE, the BYE_ACK confirm,
// `close()`, and the version-refusal entry into `Closed` —
// clears it to `0` with `VbReadySubState::EMPTY` (the
// wave-15 paths, unchanged). DESIGN DECISION (skeleton-local
// semantics): this is NOT a wire value yet — no payload
// carries it, the export op variants and dispatch events
// carry no id, and the held `u64` is this skeleton's own
// counter value, not the contract's `u32` payload field.

/// One non-HELLO op kind a session can dispatch: every `(class, op)`
/// pair the contract defines beyond HELLO — the twelve CTL kinds
/// `HELLO_ACK..=PONG` plus the two FUNC kinds. Op identity is the
/// pair, never the bare numeric: the FUNC numerics overlap CTL by
/// design (see [`op_known`]), so `FuncReq` and HELLO share the number
/// `0x0001` under different classes. Direction notes are the
/// contract's (§5); enforcing them belongs to the deferred
/// transport, so at skeleton level direction never refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbDispatchOp {
    /// CTL `HELLO_ACK` (A→C): negotiated version, granted features,
    /// session epoch.
    HelloAck,
    /// CTL `EXPORT` (C→A): announce a served function. The
    /// first accepted export dispatch (either kind) mints the
    /// skeleton-local `export_id` (wave 16; see
    /// [`VbReadySubState::export_id`]).
    Export,
    /// CTL `EXPORT_ACK` (A→C): the epoch-scoped export id.
    /// Carries no id at skeleton level; an accepted dispatch
    /// mints the skeleton-local `export_id` exactly as
    /// `Export` does (wave 16).
    ExportAck,
    /// CTL `ATTACH` (A→C): request an attachment, naming an
    /// `export_id`. In `Ready` it requires the `exported`
    /// flag — an export dispatch must precede it (wave 13;
    /// see [`dispatch`]). Accepted it sets `attached` only:
    /// sending the request is not its acknowledgement
    /// (wave 14).
    Attach,
    /// CTL `ATTACH_ACK` (C→A): the epoch-scoped function handle.
    /// Gated on `exported` exactly like `Attach` (wave 13);
    /// accepted it alone sets `attach_acknowledged`, the flag
    /// `FuncReq` requires (wave 14).
    AttachAck,
    /// CTL `DETACH` (either direction): close one attachment.
    /// Accepted in `Ready` it clears `attached` (wave 13)
    /// and `attach_acknowledged` (wave 14) and forgets the
    /// FUNC table and ping slot (wave 23); `exported` and
    /// `export_id` stand (wave 16).
    Detach,
    /// CTL `DETACH_ACK` (either direction): detach confirm.
    /// Accepted in `Ready` it clears `attached` (wave 13)
    /// and `attach_acknowledged` (wave 14) and forgets the
    /// FUNC table and ping slot (wave 23); `exported` and
    /// `export_id` stand (wave 16).
    DetachAck,
    /// CTL `BYE` (either direction): orderly teardown. Dispatching
    /// it in `Ready` moves the session to awaiting the confirm
    /// (see [`dispatch`]).
    Bye,
    /// CTL `BYE_ACK` (either direction): teardown confirm.
    ByeAck,
    /// CTL `ERR` (either direction): the typed-error surface.
    Err,
    /// CTL `PING` (either direction): liveness probe. Carries
    /// the correlation pair [`dispatch`] records as outstanding
    /// when the dispatch is accepted in `Ready`: the frame tag
    /// plus the payload nonce a `PONG` echoes.
    Ping {
        /// Correlation tag of this ping (the frame tag). The
        /// reserved tag value is refused (see
        /// [`VbDispatchError::InvalidRequestId`]).
        tag: u32,
        /// Liveness nonce echoed by the answering `PONG`. Any
        /// `u64` is admissible; the contract reserves none.
        nonce: u64,
    },
    /// CTL `PONG` (either direction): echoes the PING tag +
    /// nonce. Carries the pair it answers; [`dispatch`]
    /// completes the outstanding ping only when both halves
    /// match the recorded pair.
    Pong {
        /// Correlation tag echoed from the `PING` it answers.
        tag: u32,
        /// Nonce echoed from the `PING` it answers.
        nonce: u64,
    },
    /// FUNC `FUNC_REQ` (A→C): function request, fh-routed; the
    /// payload beyond the handle is family-owned and opaque here.
    /// In `Ready` it requires `attach_acknowledged` (wave 14:
    /// an accepted `AttachAck` must precede it — §6's
    /// "FUNC_REQ before ATTACH_ACK" case). Carries the request
    /// id (the frame tag) [`dispatch`] records as outstanding
    /// when the dispatch is accepted in `Ready`.
    FuncReq {
        /// Correlation id of this request (the frame tag). The
        /// reserved tag value is refused (see
        /// [`VbDispatchError::InvalidRequestId`]).
        request_id: u32,
    },
    /// FUNC `FUNC_RESP` (C→A): function response echoing the REQ
    /// tag; `status` is family-owned but mandatory there.
    /// Carries the request id it answers; [`dispatch`] completes
    /// the outstanding entry only when the id matches one.
    FuncResp {
        /// Correlation id of the request this response completes
        /// (the echoed frame tag).
        request_id: u32,
    },
}

impl VbDispatchOp {
    /// Every dispatchable kind, in contract order: the CTL block
    /// `HELLO_ACK..=PONG`, then the FUNC pair. HELLO is absent by
    /// construction (it owns the [`VbSession::on_hello`] path).
    /// The FUNC kinds carry the representative request id `1` and
    /// the liveness kinds the representative pair `(tag 1,
    /// nonce 1)` — enumeration only; callers dispatching real
    /// traffic construct the variant with the identity they mean.
    pub const ALL: [Self; 14] = [
        Self::HelloAck,
        Self::Export,
        Self::ExportAck,
        Self::Attach,
        Self::AttachAck,
        Self::Detach,
        Self::DetachAck,
        Self::Bye,
        Self::ByeAck,
        Self::Err,
        Self::Ping { tag: 1, nonce: 1 },
        Self::Pong { tag: 1, nonce: 1 },
        Self::FuncReq { request_id: 1 },
        Self::FuncResp { request_id: 1 },
    ];

    /// The contract class carrying this kind ([`VB_CLASS_CTL`] for
    /// every CTL kind, [`VB_CLASS_FUNC`] for the FUNC pair) — the
    /// [`crate::vbridge_contract`] constants, never literals.
    pub const fn class(self) -> u16 {
        match self {
            Self::HelloAck
            | Self::Export
            | Self::ExportAck
            | Self::Attach
            | Self::AttachAck
            | Self::Detach
            | Self::DetachAck
            | Self::Bye
            | Self::ByeAck
            | Self::Err
            | Self::Ping { .. }
            | Self::Pong { .. } => VB_CLASS_CTL,
            Self::FuncReq { .. } | Self::FuncResp { .. } => VB_CLASS_FUNC,
        }
    }

    /// The correlation request id carried by the FUNC kinds;
    /// `None` for every CTL kind (the liveness pair's identity
    /// is the tag + nonce pair — see [`Self::ping_correlation`]).
    pub const fn request_id(self) -> Option<u32> {
        match self {
            Self::FuncReq { request_id } | Self::FuncResp { request_id } => Some(request_id),
            _ => None,
        }
    }

    /// The liveness correlation pair (frame tag, nonce) carried
    /// by the `Ping`/`Pong` kinds; `None` for every other kind.
    pub const fn ping_correlation(self) -> Option<(u32, u64)> {
        match self {
            Self::Ping { tag, nonce } | Self::Pong { tag, nonce } => Some((tag, nonce)),
            _ => None,
        }
    }

    /// The contract op code of this kind within its class (the
    /// `VB_OP_*` constants) — paired with [`Self::class`] this is
    /// exactly the `(class, op)` the §5 validators decide over.
    pub const fn op(self) -> u16 {
        match self {
            Self::HelloAck => VB_OP_HELLO_ACK,
            Self::Export => VB_OP_EXPORT,
            Self::ExportAck => VB_OP_EXPORT_ACK,
            Self::Attach => VB_OP_ATTACH,
            Self::AttachAck => VB_OP_ATTACH_ACK,
            Self::Detach => VB_OP_DETACH,
            Self::DetachAck => VB_OP_DETACH_ACK,
            Self::Bye => VB_OP_BYE,
            Self::ByeAck => VB_OP_BYE_ACK,
            Self::Err => VB_OP_ERR,
            Self::Ping { .. } => VB_OP_PING,
            Self::Pong { .. } => VB_OP_PONG,
            Self::FuncReq { .. } => VB_OP_FUNC_REQ,
            Self::FuncResp { .. } => VB_OP_FUNC_RESP,
        }
    }
}

/// Outcome of one accepted [`dispatch`] in
/// [`VbSessionState::Ready`]. Every variant carries the held
/// negotiation verbatim — the granted version and features the
/// session negotiated at HELLO — so a handler never re-derives its
/// context and a refusal (which carries no grant) can never be
/// mistaken for acceptance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbDispatchEvent {
    /// One non-BYE kind accepted in `Ready`. The session stays
    /// `Ready` holding the same negotiation; the attach/export/tag
    /// ops among the kinds additionally set their
    /// [`VbReadySubState`] flag (see [`dispatch`]). An accepted
    /// `FuncReq` additionally records its request id as
    /// outstanding (see [`VbFuncCorrelation`]), and an accepted
    /// `Ping` records its tag + nonce in the single liveness
    /// slot (see [`VbPingOutstanding`]).
    Accepted {
        /// The dispatched kind, echoed so the handler matches on
        /// the op itself.
        op: VbDispatchOp,
        /// The held negotiation (`version` + `features`), verbatim.
        negotiated: VbHelloNegotiated,
    },
    /// `BYE` accepted in `Ready`: orderly teardown begins and the
    /// session is now [`VbSessionState::AwaitingByeAck`] — the
    /// dispatch that moves state out of `Ready` (wave 10; wave 9
    /// closed at once). Per the contract the peer replies
    /// `BYE_ACK` and both sides close: only that confirm, arriving
    /// here as a later `BYE_ACK` dispatch, closes terminally; every
    /// other dispatch meanwhile (a duplicate `BYE` included)
    /// refuses bad-state. The negotiated context is carried for
    /// the teardown path and is still held by the session while
    /// the confirm is outstanding. The Ready sub-state flags are
    /// cleared with the move out of `Ready`.
    ByeAccepted {
        /// The held negotiation at teardown (`version` +
        /// `features`), verbatim.
        negotiated: VbHelloNegotiated,
    },
    /// `BYE_ACK` accepted in [`VbSessionState::AwaitingByeAck`]:
    /// the confirm arrived, teardown completes and the session is
    /// now terminally [`VbSessionState::Closed`] — the grant and
    /// any sub-state flags are dropped with the state. (A `BYE_ACK`
    /// dispatched in `Ready`, with no BYE outstanding, stays the
    /// skeleton [`VbDispatchEvent::Accepted`] row: the confirm
    /// ordering is modeled only after a dispatched BYE.)
    ByeAckAccepted {
        /// The held negotiation at the confirm (`version` +
        /// `features`), verbatim.
        negotiated: VbHelloNegotiated,
    },
    /// `FuncResp` accepted in `Ready` with a request id matching
    /// an outstanding entry (wave 11): the entry is completed —
    /// removed from the table, freeing its slot — `tagged` is
    /// set, and the session stays `Ready`. The completed id is
    /// carried here so the handler pairs response to request
    /// without re-deriving it from the op.
    FuncRespCompleted {
        /// The completed request's correlation id, echoed from
        /// the dispatched `FuncResp`.
        request_id: u32,
        /// The held negotiation (`version` + `features`), verbatim.
        negotiated: VbHelloNegotiated,
    },
    /// `Pong` accepted in `Ready` matching the outstanding ping
    /// (wave 12): the slot is completed — cleared, freeing it for
    /// the next ping — and the session stays `Ready`. The
    /// completed tag + nonce pair is carried here so the handler
    /// pairs pong to ping without re-deriving it from the op.
    /// No presence flag is set (the liveness pair is flag-free).
    PongCompleted {
        /// The completed ping's frame tag, echoed from the
        /// dispatched `Pong`.
        tag: u32,
        /// The completed ping's nonce, echoed from the
        /// dispatched `Pong`.
        nonce: u64,
        /// The held negotiation (`version` + `features`), verbatim.
        negotiated: VbHelloNegotiated,
    },
}

/// Dispatch refusal. One variant per refusal kind; each carries
/// its §6 code. The state refusals ([`Self::BadState`],
/// [`Self::TerminalClosed`]) carry `VB_ERR_BAD_STATE` (the
/// contract's name for legal-op/illegal-state, pre-HELLO traffic
/// and post-BYE ops alike); the wave-11 FUNC-correlation refusals
/// carry the id they refused and the code named on each variant.
/// For the wave-12 liveness pair the carried `request_id` is the
/// frame tag of the refused `Ping`/`Pong`.
/// A refusal grants and holds nothing new — state, flags and the
/// outstanding table are all unchanged — so an `AwaitingHello`
/// refusal still admits a later HELLO, an `AwaitingByeAck`
/// refusal still admits the later `BYE_ACK` confirm, and a
/// refused `FuncResp` leaves the entries it did not match (and
/// the one it duplicated) exactly as they were; likewise a
/// refused `Pong` leaves the outstanding ping untouched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbDispatchError {
    /// Dispatched while [`VbSessionState::AwaitingHello`] (HELLO is
    /// the only legal first arrival), or while
    /// [`VbSessionState::AwaitingByeAck`] with any op other than
    /// `BYE_ACK` — a duplicate `BYE` included: the confirm is the
    /// only legal dispatch there; or, in
    /// [`VbSessionState::Ready`], an `Attach`/`AttachAck`
    /// dispatched before any `Export`/`ExportAck` set the
    /// `exported` flag (wave 13 ordering); or, in `Ready`, a
    /// `FuncReq` dispatched before any `AttachAck` set the
    /// `attach_acknowledged` flag (wave 14 — §6's "FUNC_REQ
    /// before ATTACH_ACK" case). `code` is always
    /// `VB_ERR_BAD_STATE`.
    BadState {
        /// §6 refusal code: `VB_ERR_BAD_STATE`.
        code: u32,
    },
    /// Dispatched while [`VbSessionState::Closed`] (by close, a
    /// version refusal, or a confirmed BYE): terminal, nothing
    /// reopens. `code` is always `VB_ERR_BAD_STATE`.
    TerminalClosed {
        /// §6 refusal code: `VB_ERR_BAD_STATE`.
        code: u32,
    },
    /// `FuncResp` dispatched in `Ready` whose request id matches
    /// no outstanding entry — never recorded, already completed
    /// (a duplicate response), or the reserved tag value, which
    /// is never outstanding. `code` is always
    /// `VB_ERR_REQ_UNKNOWN` (the contract's response-with-no-
    /// in-flight-request case). The table is unchanged. The
    /// wave-12 liveness twin: a `Pong` in `Ready` with no ping
    /// outstanding, or whose tag or nonce mismatches the
    /// outstanding ping (a duplicate `Pong` included), refuses
    /// the same way with the `Pong`'s tag carried here; the
    /// outstanding ping, if any, is unchanged.
    UnknownRequest {
        /// The unmatched response id (for `Pong`, its frame tag).
        request_id: u32,
        /// §6 refusal code: `VB_ERR_REQ_UNKNOWN`.
        code: u32,
    },
    /// `FuncReq` dispatched in `Ready` reusing a request id that
    /// is already outstanding (wave 11): the contract's
    /// tag-reuse case. `code` is always `VB_ERR_BAD_STATE`. The
    /// original entry stays outstanding; nothing is recorded.
    /// The wave-12 liveness twin: a second `Ping` reusing the
    /// outstanding ping's frame tag (whatever its nonce) refuses
    /// the same way — tag identity alone decides, mirroring the
    /// FUNC duplicate-id precedence over fullness.
    DuplicateRequest {
        /// The reused request id (for `Ping`, the reused tag).
        request_id: u32,
        /// §6 refusal code: `VB_ERR_BAD_STATE`.
        code: u32,
    },
    /// `FuncReq` dispatched in `Ready` carrying the reserved
    /// tag value ([`VB_TAG_NONE`]), which request ops never
    /// carry. `code` is always `VB_ERR_BAD_STATE`. Nothing is
    /// recorded. The wave-12 liveness twin: a `Ping` carrying
    /// the reserved tag refuses the same way.
    InvalidRequestId {
        /// The refused request id (always `VB_TAG_NONE`).
        request_id: u32,
        /// §6 refusal code: `VB_ERR_BAD_STATE`.
        code: u32,
    },
    /// `FuncReq` dispatched in `Ready` while the outstanding
    /// table already holds [`VB_FUNC_OUTSTANDING_CAP`] entries
    /// (wave 11). Fail-closed: the request is refused and the
    /// oldest entry is never evicted silently to make room.
    /// `code` is always `VB_ERR_INFLIGHT_FULL`. The wave-12
    /// liveness twin: a second `Ping` under a fresh tag while
    /// the single liveness slot is filled — the slot is this
    /// implementation's cap of one, stricter than the contract
    /// ceiling, exactly as the FUNC cap of
    /// [`VB_FUNC_OUTSTANDING_CAP`] is stricter than it.
    InflightFull {
        /// The refused request id (for `Ping`, its fresh tag;
        /// not recorded).
        request_id: u32,
        /// §6 refusal code: `VB_ERR_INFLIGHT_FULL`.
        code: u32,
    },
}

/// Dispatch one non-HELLO op kind against a session. Pure state
/// decision: nothing is sent, received or encoded.
///
/// | state | op | result | next state |
/// |---|---|---|---|
/// | `AwaitingHello` | any of [`VbDispatchOp::ALL`] | `Err(BadState)` | `AwaitingHello` |
/// | `Ready` | `Bye` | `Ok(ByeAccepted)` | `AwaitingByeAck` |
/// | `Ready` | `Export`/`ExportAck` (first) | `Ok(Accepted)` | `Ready`, `exported` set, `export_id` minted |
/// | `Ready` | `Export`/`ExportAck` (again) | `Ok(Accepted)` | `Ready`, unchanged (`export_id` stable) |
/// | `Ready` | `Attach`, `exported` set | `Ok(Accepted)` | `Ready`, `attached` set |
/// | `Ready` | `AttachAck`, `exported` set | `Ok(Accepted)` | `Ready`, `attached` + ack set |
/// | `Ready` | `Attach`/`AttachAck`, not exported | `Err(BadState)` | `Ready`, unchanged |
/// | `Ready` | `Detach`/`DetachAck` | `Ok(Accepted)` | `Ready`, `attached` + ack cleared, FUNC + ping forgotten (wave 23) |
/// | `Ready` | `FuncReq{id}`, not attach-acknowledged | `Err(BadState)` | `Ready`, unchanged |
/// | `Ready` | `FuncReq{id}`, acked, fresh id, not full | `Ok(Accepted)` | `Ready`, `tagged`, `id` recorded |
/// | `Ready` | `FuncReq{id}`, acked, `id` outstanding | `Err(DuplicateRequest)` | `Ready`, unchanged |
/// | `Ready` | `FuncReq{0}`, acked (reserved tag) | `Err(InvalidRequestId)` | `Ready`, unchanged |
/// | `Ready` | `FuncReq{id}`, acked, table full | `Err(InflightFull)` | `Ready`, unchanged (no eviction) |
/// | `Ready` | `FuncResp{id}`, `id` outstanding | `Ok(FuncRespCompleted)` | `Ready`, `tagged`, `id` removed |
/// | `Ready` | `FuncResp{id}`, no matching `id` | `Err(UnknownRequest)` | `Ready`, unchanged |
/// | `Ready` | `Ping{tag,nonce}`, slot empty, tag nonzero | `Ok(Accepted)` | `Ready`, pair recorded |
/// | `Ready` | `Ping{tag,nonce}`, `tag` outstanding | `Err(DuplicateRequest)` | `Ready`, unchanged |
/// | `Ready` | `Ping{0,nonce}` (reserved tag) | `Err(InvalidRequestId)` | `Ready`, unchanged |
/// | `Ready` | `Ping{tag,nonce}`, slot filled, fresh tag | `Err(InflightFull)` | `Ready`, unchanged (no replacement) |
/// | `Ready` | `Pong{tag,nonce}`, pair outstanding | `Ok(PongCompleted)` | `Ready`, slot cleared |
/// | `Ready` | `Pong{tag,nonce}`, no/mismatched pair | `Err(UnknownRequest)` | `Ready`, unchanged |
/// | `Ready` | any other kind | `Ok(Accepted)` | `Ready` |
/// | `AwaitingByeAck` | `ByeAck` | `Ok(ByeAckAccepted)` | `Closed` |
/// | `AwaitingByeAck` | any other kind (dup. `Bye` incl.) | `Err(BadState)` | `AwaitingByeAck` |
/// | `Closed` | any of [`VbDispatchOp::ALL`] | `Err(TerminalClosed)` | `Closed` |
///
/// State is checked before the op kind is examined, mirroring
/// [`VbSession::on_hello`]'s state-first order: a pre-HELLO or
/// closed dispatch refuses identically for every kind, including
/// BYE (which therefore cannot move an awaiting session — only
/// negotiation refusal and [`VbSession::close`] close from
/// `AwaitingHello`). Accepted events carry the held negotiation
/// verbatim ([`VbSession::negotiated`]); refusals carry only the
/// §6 code. In `Ready` the attach/export/tag flags
/// ([`VbReadySubState`]) are set by their ops above and cleared
/// when the session leaves `Ready` (the BYE row, or a close);
/// no refusal ever sets a flag, so flags are never settable
/// pre-HELLO. Beyond the flag rows and the BYE pair no state
/// changes, except the wave-11 correlation rows and their
/// wave-12 liveness twins: state is still checked first (a
/// pre-HELLO, awaiting-confirm or closed
/// `FuncReq`/`FuncResp`/`Ping`/`Pong` refuses on state alone
/// and records nothing), and within `Ready` the `FuncReq`
/// precedence is reserved-tag, then duplicate-id, then
/// table-full — a duplicate id on a full table therefore
/// refuses duplicate, not full. The `Ping` precedence mirrors
/// it exactly: reserved-tag, then outstanding-tag (duplicate,
/// whatever the nonce), then slot-full; a `Pong` matches only
/// when tag *and* nonce both equal the recorded pair.
/// `BYE` clears the outstanding table and the liveness slot as
/// it lands in `AwaitingByeAck` — a `BYE` dispatched with a
/// ping outstanding therefore still awaits the confirm, with
/// the ping gone. Wave 13 adds the attach/export ordering
/// rows: state is still checked first, and within `Ready` the
/// `Attach`/`AttachAck` gate reads the `exported` flag left by
/// earlier dispatches on the same session (a refused attach
/// sets nothing and disturbs neither outstanding table), while
/// an accepted `Detach`/`DetachAck` clears `attached` and
/// leaves `exported`/`tagged` standing (wave 23: it also
/// forgets the FUNC table and ping slot). Wave 14 adds the
/// FUNC_REQ-before-ATTACH_ACK row: within `Ready` the
/// `FuncReq` gate reads `attach_acknowledged`, checked before
/// the correlation precedence above (reserved, duplicate,
/// full — unchanged on an acknowledged session), so a refused
/// pre-ACK `FuncReq` records nothing and leaves flags, the
/// FUNC table and the ping slot untouched; `FuncResp` carries
/// no ack gate (see the dispatch section note). Direction and
/// handle/export *values* are deferred with the transport
/// (dispatch section note); the request-id and liveness
/// *pairing*, the attach/export *order*, and the
/// attach-acknowledgement *gate* are not.
///
/// Wave-15 clearing audit (pinned, no behaviour change): every
/// path that leaves `Ready` — the `Bye` row into
/// `AwaitingByeAck`, the confirming `ByeAck` row there into
/// `Closed`, and `close()` from either — erases all three
/// beside-states, and the only `Ready` entry (an accepted
/// first HELLO in `AwaitingHello`) enters with all three
/// fresh, as does the refusing HELLO into `Closed`. `Closed`
/// never re-enters `Ready` (HELLO, non-HELLO and every
/// dispatch there refuse terminally), and the non-exit
/// arrivals in `Ready` — a refused second HELLO, an
/// unclassified non-HELLO, a stray `BYE_ACK` — preserve the
/// beside-states exactly. Direction and handle/export
/// *values* stay deferred by name.
///
/// Wave 16 adds the `export_id` value to the export rows: the
/// first accepted `Export`/`ExportAck` in `Ready` mints the
/// session-local counter's next value (starting at `1`) into
/// [`VbReadySubState::export_id`] and sets `exported`; a
/// re-export while already exported accepts without reminting
/// (id stable), and the detach pair leaves the minted id
/// standing with `exported`. Every Ready exit above clears
/// the id to `0` with [`VbReadySubState::EMPTY`] (BYE,
/// BYE_ACK confirm, `close()`), as does the version-refusal
/// entry into `Closed`; entering `Ready` re-arms the counter
/// at `1`. Skeleton-local only: no payload carries the id
/// and no event shape changes. Handle *values* stay deferred
/// by name.
pub const fn dispatch(
    session: &mut VbSession,
    op: VbDispatchOp,
) -> Result<VbDispatchEvent, VbDispatchError> {
    match session.state {
        VbSessionState::AwaitingHello => Err(VbDispatchError::BadState {
            code: VB_ERR_BAD_STATE,
        }),
        VbSessionState::Closed => Err(VbDispatchError::TerminalClosed {
            code: VB_ERR_BAD_STATE,
        }),
        VbSessionState::Ready { version, features } => {
            let negotiated = VbHelloNegotiated { version, features };
            match op {
                VbDispatchOp::Bye => {
                    session.state = VbSessionState::AwaitingByeAck { version, features };
                    session.sub_state = VbReadySubState::EMPTY;
                    session.func_correlation.clear();
                    session.ping_outstanding = None;
                    Ok(VbDispatchEvent::ByeAccepted { negotiated })
                }
                VbDispatchOp::Export | VbDispatchOp::ExportAck => {
                    // Wave 16 mint: the first accepted export
                    // dispatch issues the session-local counter
                    // value (`1` on a fresh epoch) and advances
                    // it; re-export while already exported does
                    // NOT remint (the id is stable). Dependents:
                    // detach leaves the minted id standing with
                    // `exported`, and every Ready exit clears it
                    // to `0` via EMPTY. See VbReadySubState::
                    // export_id for the skeleton-local semantics.
                    if !session.sub_state.exported {
                        session.sub_state.exported = true;
                        session.sub_state.export_id = session.next_export_id;
                        session.next_export_id = session.next_export_id.saturating_add(1);
                    }
                    Ok(VbDispatchEvent::Accepted { op, negotiated })
                }
                VbDispatchOp::Attach => {
                    // Wave-13 ordering: an attach names the
                    // export_id only an export mints, so it
                    // requires `exported` — refused bad-state
                    // (nothing set, tables untouched) until an
                    // Export/ExportAck dispatch preceded it.
                    // Wave 14: the send sets `attached` alone;
                    // it never sets `attach_acknowledged`.
                    if session.sub_state.exported {
                        session.sub_state.attached = true;
                        Ok(VbDispatchEvent::Accepted { op, negotiated })
                    } else {
                        Err(VbDispatchError::BadState {
                            code: VB_ERR_BAD_STATE,
                        })
                    }
                }
                VbDispatchOp::AttachAck => {
                    // Wave-13 ordering gate as for `Attach`;
                    // wave 14: the ACK receipt alone also sets
                    // `attach_acknowledged` (the FuncReq gate).
                    if session.sub_state.exported {
                        session.sub_state.attached = true;
                        session.sub_state.attach_acknowledged = true;
                        Ok(VbDispatchEvent::Accepted { op, negotiated })
                    } else {
                        Err(VbDispatchError::BadState {
                            code: VB_ERR_BAD_STATE,
                        })
                    }
                }
                VbDispatchOp::Detach | VbDispatchOp::DetachAck => {
                    // Wave-13 clearing: close-one-attachment /
                    // its confirm clear `attached`; wave 14
                    // clears `attach_acknowledged` with it.
                    // `exported`, the wave-16 `export_id` and
                    // `tagged` stand (no un-export op exists;
                    // detach names an fh). Wave 23: the detach
                    // pair also forgets the outstanding FUNC
                    // table and the liveness slot, like `BYE` —
                    // a late `FuncResp`/`Pong` for a forgotten
                    // id then refuses `VB_ERR_REQ_UNKNOWN`, and
                    // the same id is fresh after a re-AttachAck.
                    session.sub_state.attached = false;
                    session.sub_state.attach_acknowledged = false;
                    session.func_correlation.clear();
                    session.ping_outstanding = None;
                    Ok(VbDispatchEvent::Accepted { op, negotiated })
                }
                VbDispatchOp::FuncReq { request_id } => {
                    if !session.sub_state.attach_acknowledged {
                        // Wave-14 gate (§6 "FUNC_REQ before
                        // ATTACH_ACK"): checked before the
                        // correlation identity, like state
                        // before op kind — refused bad-state
                        // with flags and both tables untouched.
                        Err(VbDispatchError::BadState {
                            code: VB_ERR_BAD_STATE,
                        })
                    } else if request_id == VB_TAG_NONE {
                        Err(VbDispatchError::InvalidRequestId {
                            request_id,
                            code: VB_ERR_BAD_STATE,
                        })
                    } else if session.func_correlation.contains(request_id) {
                        Err(VbDispatchError::DuplicateRequest {
                            request_id,
                            code: VB_ERR_BAD_STATE,
                        })
                    } else if session.func_correlation.len() >= VB_FUNC_OUTSTANDING_CAP {
                        Err(VbDispatchError::InflightFull {
                            request_id,
                            code: VB_ERR_INFLIGHT_FULL,
                        })
                    } else {
                        session.func_correlation.insert(request_id);
                        session.sub_state.tagged = true;
                        Ok(VbDispatchEvent::Accepted { op, negotiated })
                    }
                }
                VbDispatchOp::FuncResp { request_id } => {
                    if session.func_correlation.remove(request_id) {
                        session.sub_state.tagged = true;
                        Ok(VbDispatchEvent::FuncRespCompleted {
                            request_id,
                            negotiated,
                        })
                    } else {
                        Err(VbDispatchError::UnknownRequest {
                            request_id,
                            code: VB_ERR_REQ_UNKNOWN,
                        })
                    }
                }
                VbDispatchOp::Ping { tag, nonce } => {
                    if tag == VB_TAG_NONE {
                        Err(VbDispatchError::InvalidRequestId {
                            request_id: tag,
                            code: VB_ERR_BAD_STATE,
                        })
                    } else if match session.ping_outstanding {
                        Some(outstanding) => outstanding.tag == tag,
                        None => false,
                    } {
                        Err(VbDispatchError::DuplicateRequest {
                            request_id: tag,
                            code: VB_ERR_BAD_STATE,
                        })
                    } else if session.ping_outstanding.is_some() {
                        Err(VbDispatchError::InflightFull {
                            request_id: tag,
                            code: VB_ERR_INFLIGHT_FULL,
                        })
                    } else {
                        session.ping_outstanding = Some(VbPingOutstanding { tag, nonce });
                        Ok(VbDispatchEvent::Accepted { op, negotiated })
                    }
                }
                VbDispatchOp::Pong { tag, nonce } => {
                    let matched = match session.ping_outstanding {
                        Some(outstanding) => outstanding.tag == tag && outstanding.nonce == nonce,
                        None => false,
                    };
                    if matched {
                        session.ping_outstanding = None;
                        Ok(VbDispatchEvent::PongCompleted {
                            tag,
                            nonce,
                            negotiated,
                        })
                    } else {
                        Err(VbDispatchError::UnknownRequest {
                            request_id: tag,
                            code: VB_ERR_REQ_UNKNOWN,
                        })
                    }
                }
                _ => Ok(VbDispatchEvent::Accepted { op, negotiated }),
            }
        }
        VbSessionState::AwaitingByeAck { version, features } => match op {
            VbDispatchOp::ByeAck => {
                let negotiated = VbHelloNegotiated { version, features };
                session.state = VbSessionState::Closed;
                session.sub_state = VbReadySubState::EMPTY;
                session.func_correlation.clear();
                session.ping_outstanding = None;
                Ok(VbDispatchEvent::ByeAckAccepted { negotiated })
            }
            _ => Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
        },
    }
}

// ── Class routing ────────────────────────────────────────────────────

/// Function-family code carried alongside [`VB_CLASS_CTL`].
///
/// AUTHORED (not in the alpha contract, which defines no family code
/// for the control class): the CTL class carries lifecycle traffic,
/// not function payloads, so its family slot must read "none" (0) —
/// any real family there is a membership error, never a route.
pub const VB_FUNC_CLASS_NONE: u16 = 0;

/// Routable handler ids. AUTHORED (the alpha contract defines no
/// handler ids): one id per handler the router can target.
pub const VB_HANDLER_CTL: u16 = 0;
/// Block-function handler id (see [`VB_HANDLER_CTL`]).
pub const VB_HANDLER_BLK: u16 = 1;
/// Net-function handler id (see [`VB_HANDLER_CTL`]).
pub const VB_HANDLER_NET: u16 = 2;

/// The handler a (class, family) pair routes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbHandler {
    /// Session/control handler.
    Ctl,
    /// Block-function handler.
    Blk,
    /// Net-function handler.
    Net,
}

impl VbHandler {
    /// The handler's id ([`VB_HANDLER_CTL`] / [`VB_HANDLER_BLK`] /
    /// [`VB_HANDLER_NET`]).
    pub const fn id(self) -> u16 {
        match self {
            VbHandler::Ctl => VB_HANDLER_CTL,
            VbHandler::Blk => VB_HANDLER_BLK,
            VbHandler::Net => VB_HANDLER_NET,
        }
    }
}

/// Class + function-family routing failure. One variant per mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbRouteError {
    /// `class` is neither [`VB_CLASS_CTL`] nor [`VB_CLASS_FUNC`].
    UnknownClass,
    /// `family` is none of [`VB_FUNC_CLASS_NONE`],
    /// [`VB_FUNC_CLASS_BLK`], [`VB_FUNC_CLASS_NET`].
    UnknownFamily,
    /// A known family in a class that does not serve it: anything but
    /// [`VB_FUNC_CLASS_NONE`] under [`VB_CLASS_CTL`], anything but
    /// BLK/NET under [`VB_CLASS_FUNC`].
    FamilyNotInClass,
}

/// Whether `family` is an allocated family code (the authored
/// [`VB_FUNC_CLASS_NONE`] included).
pub const fn family_known(family: u16) -> bool {
    family == VB_FUNC_CLASS_NONE || family == VB_FUNC_CLASS_BLK || family == VB_FUNC_CLASS_NET
}

/// Route a (class, func-family) pair to its handler.
///
/// The documented routable set — exactly these pairs return `Ok`,
/// nothing else:
/// * (`VB_CLASS_CTL`, `VB_FUNC_CLASS_NONE`) → [`VbHandler::Ctl`].
/// * (`VB_CLASS_FUNC`, `VB_FUNC_CLASS_BLK`) → [`VbHandler::Blk`].
/// * (`VB_CLASS_FUNC`, `VB_FUNC_CLASS_NET`) → [`VbHandler::Net`].
///
/// Precedence (first match wins): unknown class beats everything
/// ([`VbRouteError::UnknownClass`]); then unknown family
/// ([`VbRouteError::UnknownFamily`]); then a known family outside its
/// class ([`VbRouteError::FamilyNotInClass`]).
pub const fn route_class_family(class: u16, family: u16) -> Result<VbHandler, VbRouteError> {
    if class != VB_CLASS_CTL && class != VB_CLASS_FUNC {
        return Err(VbRouteError::UnknownClass);
    }
    if !family_known(family) {
        return Err(VbRouteError::UnknownFamily);
    }
    match (class, family) {
        (VB_CLASS_CTL, VB_FUNC_CLASS_NONE) => Ok(VbHandler::Ctl),
        (VB_CLASS_FUNC, VB_FUNC_CLASS_BLK) => Ok(VbHandler::Blk),
        (VB_CLASS_FUNC, VB_FUNC_CLASS_NET) => Ok(VbHandler::Net),
        _ => Err(VbRouteError::FamilyNotInClass),
    }
}

/// The §6 ERR code a routing refusal answers with. Unlike the
/// dispatch/session refusals, [`VbRouteError`] carries no `code`
/// field, so without this mapping a future codec would re-derive
/// it at the call site. `UnknownClass` is the contract's
/// `VB_ERR_UNKNOWN_CLASS` ("`class` undefined at the negotiated
/// version"). The two family failures are `VB_ERR_UNKNOWN_OP`:
/// §6 defines that code for an op undefined for the
/// (class, version) pair, "a reserved `func_class` EXPORT
/// included", and the v1 accepter likewise refuses a
/// `func_class` it does not know with `VB_ERR_UNKNOWN_OP` (see
/// `ldd_app_contract::export_permitted`); a known family under a
/// class that does not serve it is the same pair-undefined case.
/// It is not `VB_ERR_FUNCTION_UNKNOWN` (unknown export-id / dead
/// fh) nor `VB_ERR_BAD_STATE` (legal op, illegal state — routing
/// judges no state). No wildcard arm: a new refusal variant
/// breaks compilation until its §6 code is decided, mirroring
/// [`vb_version_error_code`].
pub const fn vb_route_error_code(error: VbRouteError) -> u32 {
    match error {
        VbRouteError::UnknownClass => VB_ERR_UNKNOWN_CLASS,
        VbRouteError::UnknownFamily | VbRouteError::FamilyNotInClass => VB_ERR_UNKNOWN_OP,
    }
}

// ── §5 op-space validators (pure predicates, no codec) ───────────────
//
// AUTHORED-IN-PLACE (wave-4 follow-up): the alpha contract's pure
// membership validators (`class_known` / `op_known` / `op_min_payload`
// over its closed op table) ported in semantics and ranges — the
// table shape and the header-typed validation stay with the deferred
// codec, so membership here is a `match` over the landed constants,
// numerically identical to the alpha table. Min-payload values are
// verbatim from alpha (HELLO 8, HELLO_ACK 12, EXPORT/EXPORT_ACK/
// ATTACH/ATTACH_ACK/DETACH/BYE 4, DETACH_ACK/BYE_ACK 0, ERR/PING/
// PONG 8, FUNC_REQ/FUNC_RESP 8). Why this stays inside the ADR-0016
// boundary: every validator takes only integer codes and a payload
// length already in hand — no bytes are read or written, there is no
// header type, no encode/decode and no wire behaviour; a
// future codec would call these, but nothing here decides wire
// behaviour beyond the constants already frozen in `vbridge_contract`.

/// Whether `class` is allocated at v1 (alpha: `VB_ERR_UNKNOWN_CLASS`
/// when not).
pub const fn class_known(class: u16) -> bool {
    class == VB_CLASS_CTL || class == VB_CLASS_FUNC
}

/// Whether `op` is a defined CTL op: the closed block
/// `0x0001..=0x000D` (HELLO..=PONG). Fail-closed: `0x0000` and
/// `0x000E` and everything past are unknown.
pub const fn ctl_op_known(op: u16) -> bool {
    matches!(
        op,
        VB_OP_HELLO
            | VB_OP_HELLO_ACK
            | VB_OP_EXPORT
            | VB_OP_EXPORT_ACK
            | VB_OP_ATTACH
            | VB_OP_ATTACH_ACK
            | VB_OP_DETACH
            | VB_OP_DETACH_ACK
            | VB_OP_BYE
            | VB_OP_BYE_ACK
            | VB_OP_ERR
            | VB_OP_PING
            | VB_OP_PONG
    )
}

/// Whether `op` is a defined FUNC op: REQ (`0x0001`) / RESP
/// (`0x0002`) only. Fail-closed past `0x0002`.
pub const fn func_op_known(op: u16) -> bool {
    matches!(op, VB_OP_FUNC_REQ | VB_OP_FUNC_RESP)
}

/// Whether `(class, op)` is defined at v1. Op spaces are per-class —
/// the FUNC numerics overlap CTL by design, so the class decides:
/// `(FUNC, 0x0001)` is REQ while `(CTL, 0x0001)` is HELLO, and
/// `(FUNC, 0x0003)` is unknown even though `(CTL, 0x0003)` is EXPORT.
/// An unknown class knows no ops. Total over `u16` × `u16`.
pub const fn op_known(class: u16, op: u16) -> bool {
    if class == VB_CLASS_CTL {
        ctl_op_known(op)
    } else if class == VB_CLASS_FUNC {
        func_op_known(op)
    } else {
        false
    }
}

/// Whether `reason` is a reserved §5.1 BYE reason
/// ([`VB_BYE_SHUTDOWN`] / [`VB_BYE_RESET`]). Recognition only: per
/// §5.1 an unknown reason is *not* an error, so this predicate never
/// refuses a frame — it only tells a caller the value is one of the
/// two allocated ones.
pub const fn bye_reason_known(reason: u32) -> bool {
    reason == VB_BYE_SHUTDOWN || reason == VB_BYE_RESET
}

/// Minimum payload bytes an op's fixed prefix requires, or `None`
/// for an undefined `(class, op)` — the caller maps that to
/// `VB_ERR_UNKNOWN_OP`. Values verbatim from the alpha contract's
/// `op_min_payload` (grep-pinned in the host tests). Variable tails
/// keep their own caps in `vbridge_contract` (`VB_NAME_MAX`,
/// `VB_ERR_DETAIL_MAX`, `VB_MAX_PAYLOAD`), validated by
/// `vb_frame_bounds::check_op_frame_lengths`.
pub const fn op_min_payload(class: u16, op: u16) -> Option<u32> {
    Some(match (class, op) {
        (VB_CLASS_CTL, VB_OP_HELLO) => 8,
        (VB_CLASS_CTL, VB_OP_HELLO_ACK) => 12,
        (VB_CLASS_CTL, VB_OP_EXPORT) => 4,
        (VB_CLASS_CTL, VB_OP_EXPORT_ACK) => 4,
        (VB_CLASS_CTL, VB_OP_ATTACH) => 4,
        (VB_CLASS_CTL, VB_OP_ATTACH_ACK) => 4,
        (VB_CLASS_CTL, VB_OP_DETACH) => 4,
        (VB_CLASS_CTL, VB_OP_DETACH_ACK) => 0,
        (VB_CLASS_CTL, VB_OP_BYE) => 4,
        (VB_CLASS_CTL, VB_OP_BYE_ACK) => 0,
        (VB_CLASS_CTL, VB_OP_ERR) => 8,
        (VB_CLASS_CTL, VB_OP_PING) => 8,
        (VB_CLASS_CTL, VB_OP_PONG) => 8,
        (VB_CLASS_FUNC, VB_OP_FUNC_REQ) => 8,
        (VB_CLASS_FUNC, VB_OP_FUNC_RESP) => 8,
        _ => return None,
    })
}

/// Op-space validation failure. One variant per mode, precedence
/// mirroring the alpha frame validator: unknown class beats unknown
/// op, which beats a too-short payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VbOpError {
    /// `class` is neither [`VB_CLASS_CTL`] nor [`VB_CLASS_FUNC`]
    /// (the §6 `VB_ERR_UNKNOWN_CLASS` refusal).
    UnknownClass,
    /// Known class, undefined `op` (the §6 `VB_ERR_UNKNOWN_OP`
    /// refusal, incl. a CTL numeric replayed under FUNC).
    UnknownOp,
    /// Defined op whose payload `len` is below [`op_min_payload`]
    /// (the §6 `VB_ERR_MALFORMED` refusal).
    PayloadBelowMin,
}

/// Validate a payload *length* against the §5 minimum for
/// `(class, op)`: class known, op known, `len >= op_min_payload`.
/// Fail-closed — anything undefined is an `Err`, never a pass.
///
/// This is the length-taking twin of the alpha header validator,
/// minus its header type: it consumes no bytes, so the codec stays
/// deferred. The *upper* payload bound is not repeated here —
/// `vb_frame_bounds` owns oversize, tail caps and cross-field tail
/// fit. New callers should not compose the layers by hand: the
/// single composed entry is
/// `vb_frame_bounds::check_op_frame_lengths`, which runs this §5
/// check first (see that module for precedence and §6 mapping).
/// This function remains the §5 layer on its own.
pub const fn check_op_payload(class: u16, op: u16, len: u32) -> Result<(), VbOpError> {
    if !class_known(class) {
        return Err(VbOpError::UnknownClass);
    }
    match op_min_payload(class, op) {
        None => Err(VbOpError::UnknownOp),
        Some(min) => {
            if len < min {
                Err(VbOpError::PayloadBelowMin)
            } else {
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── Version negotiation ──

    #[test]
    fn version_exact_window_negotiates() {
        // Frozen window is [1,1]: exact-min and exact-max coincide.
        assert_eq!(negotiate_version(VB_VERSION_MIN, VB_VERSION_MAX), Ok(1));
        assert_eq!(negotiate_version(1, 1), Ok(1));
    }

    #[test]
    fn version_straddles_and_wide_windows_clamp() {
        assert_eq!(negotiate_version(0, 4), Ok(1));
        assert_eq!(negotiate_version(0, 1), Ok(1));
        assert_eq!(negotiate_version(1, 9), Ok(1));
        assert_eq!(negotiate_version(0, u16::MAX), Ok(1));
        // Greatest version inside both windows wins, not the floor.
        assert_eq!(negotiate_version_in(3, 9, 1, 5), Ok(5));
        assert_eq!(negotiate_version_in(0, 2, 1, 5), Ok(2));
    }

    #[test]
    fn version_adjacent_outside_is_directed() {
        // Adjacent-below the frozen floor: peer below min.
        assert_eq!(negotiate_version(0, 0), Err(VbVersionError::PeerBelowMin));
        // Adjacent-above the frozen ceiling: peer above max.
        assert_eq!(negotiate_version(2, 2), Err(VbVersionError::PeerAboveMax));
        assert_eq!(negotiate_version(2, 9), Err(VbVersionError::PeerAboveMax));
    }

    #[test]
    fn version_inverted_window_is_own_error() {
        assert_eq!(
            negotiate_version(5, 3),
            Err(VbVersionError::InvertedWindow)
        );
        assert_eq!(
            negotiate_version(1, 0),
            Err(VbVersionError::InvertedWindow)
        );
        // Inversion is checked before position: even an inverted
        // window that also sits above ours reports inversion.
        assert_eq!(
            negotiate_version_in(9, 2, 1, 1),
            Err(VbVersionError::InvertedWindow)
        );
    }

    #[test]
    fn version_no_overlap_needs_empty_our_window() {
        // With the frozen [1,1] window every valid disjoint peer
        // window classifies as below/above, so NoOverlap is reached
        // via an empty our-window through the explicit-window form.
        assert_eq!(
            negotiate_version_in(1, 1, 2, 1),
            Err(VbVersionError::NoOverlap)
        );
    }

    #[test]
    fn version_all_error_variants_reachable() {
        let errs = [
            negotiate_version(5, 3).unwrap_err(),
            negotiate_version(0, 0).unwrap_err(),
            negotiate_version(2, 2).unwrap_err(),
            negotiate_version_in(1, 1, 2, 1).unwrap_err(),
        ];
        assert!(errs.contains(&VbVersionError::InvertedWindow));
        assert!(errs.contains(&VbVersionError::PeerBelowMin));
        assert!(errs.contains(&VbVersionError::PeerAboveMax));
        assert!(errs.contains(&VbVersionError::NoOverlap));
    }

    #[test]
    fn version_is_const_evaluable() {
        const NEGO: Result<u16, VbVersionError> = negotiate_version(1, 1);
        assert_eq!(NEGO, Ok(1));
    }

    // ── Feature negotiation (wave-6 audit port) ──

    #[test]
    fn features_mask_to_the_empty_v1_set() {
        // Alpha pin verbatim: `negotiate_features(u32::MAX) == 0`.
        // v1 defines no feature bits, so every offer masks to none —
        // unknown bits are never granted and never fatal.
        assert_eq!(negotiate_features(0), 0);
        assert_eq!(negotiate_features(u32::MAX), 0);
        assert_eq!(negotiate_features(1), 0);
        assert_eq!(negotiate_features(VB_FEATURES_V1), 0);
        // The predicate is exactly the mask intersection, for any offer.
        for offered in [0u32, 1, 0xDEAD_BEEF, u32::MAX] {
            assert_eq!(negotiate_features(offered), offered & VB_FEATURES_V1);
        }
    }

    #[test]
    fn features_are_const_evaluable() {
        const GRANTED: u32 = negotiate_features(u32::MAX);
        assert_eq!(GRANTED, 0);
    }

    // ── Combined HELLO negotiation ──

    #[test]
    fn hello_exact_and_wide_windows_negotiate_to_v1() {
        let ok = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        assert_eq!(negotiate_hello(1, 1, 0), Ok(ok));
        // Every mask shape grants the same empty v1 set on success.
        assert_eq!(negotiate_hello(1, 1, VB_FEATURES_V1), Ok(ok));
        assert_eq!(negotiate_hello(1, 1, u32::MAX), Ok(ok));
        assert_eq!(negotiate_hello(0, u16::MAX, 0xDEAD_BEEF), Ok(ok));
        assert_eq!(negotiate_hello(0, 2, 1), Ok(ok));
        assert_eq!(negotiate_hello(1, 65535, u32::MAX), Ok(ok));
    }

    #[test]
    fn hello_version_refusal_dominates_every_offer() {
        // Fail-closed precedence: the same typed version refusal for
        // every mask (none, v1, unknown bits, all-ones) — no granted
        // mask escapes on the Err arm, whatever was offered.
        for offered in [0u32, VB_FEATURES_V1, 1, 0xDEAD_BEEF, u32::MAX] {
            assert_eq!(
                negotiate_hello(0, 0, offered),
                Err(VbVersionError::PeerBelowMin)
            );
            assert_eq!(
                negotiate_hello(2, 2, offered),
                Err(VbVersionError::PeerAboveMax)
            );
            assert_eq!(
                negotiate_hello(65535, 65535, offered),
                Err(VbVersionError::PeerAboveMax)
            );
            assert_eq!(
                negotiate_hello(2, 1, offered),
                Err(VbVersionError::InvertedWindow)
            );
            assert_eq!(
                negotiate_hello(65535, 0, offered),
                Err(VbVersionError::InvertedWindow)
            );
        }
    }

    #[test]
    fn hello_full_boundary_matrix_agrees_with_its_parts() {
        // Full cross-product: every (peer_min, peer_max) window drawn
        // from the boundary set {0, 1, 2, 65535} (16 windows, inverted
        // and straddling included) × every mask shape. The combined
        // decision must equal the parts composed by hand: version
        // refusal verbatim, else (version, offered & VB_FEATURES_V1).
        let bounds = [0u16, 1, 2, 65535];
        let masks = [0u32, VB_FEATURES_V1, 1, 0xDEAD_BEEF, u32::MAX];
        let mut accepted = 0u32;
        let mut refused = 0u32;
        for peer_min in bounds {
            for peer_max in bounds {
                for offered in masks {
                    let expected = match negotiate_version(peer_min, peer_max) {
                        Ok(version) => Ok(VbHelloNegotiated {
                            version,
                            features: negotiate_features(offered),
                        }),
                        Err(err) => Err(err),
                    };
                    assert_eq!(
                        negotiate_hello(peer_min, peer_max, offered),
                        expected,
                        "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                    );
                    match expected {
                        Ok(_) => accepted += 1,
                        Err(_) => refused += 1,
                    }
                }
            }
        }
        // 6 of the 16 windows admit v1 ((0|1, 1|2|65535)); × 5 masks.
        assert_eq!(accepted, 30);
        assert_eq!(refused, 50);
    }

    #[test]
    fn hello_in_explicit_windows_composes_the_same_way() {
        // Wider our-window: greatest common version, features still
        // masked to the (empty) v1 set.
        assert_eq!(
            negotiate_hello_in(3, 9, 1, 5, u32::MAX),
            Ok(VbHelloNegotiated {
                version: 5,
                features: 0,
            })
        );
        // Every version error variant dominates through the twin,
        // including NoOverlap (reachable only with an empty our-window).
        assert_eq!(
            negotiate_hello_in(1, 1, 2, 1, u32::MAX),
            Err(VbVersionError::NoOverlap)
        );
        assert_eq!(
            negotiate_hello_in(9, 2, 1, 1, 0),
            Err(VbVersionError::InvertedWindow)
        );
        assert_eq!(
            negotiate_hello_in(0, 0, 1, 1, u32::MAX),
            Err(VbVersionError::PeerBelowMin)
        );
        assert_eq!(
            negotiate_hello_in(2, 9, 1, 1, 0),
            Err(VbVersionError::PeerAboveMax)
        );
    }

    #[test]
    fn hello_is_const_evaluable() {
        const HELLO: Result<VbHelloNegotiated, VbVersionError> =
            negotiate_hello(1, 1, u32::MAX);
        const REFUSED: Result<VbHelloNegotiated, VbVersionError> =
            negotiate_hello(0, 0, 0);
        assert_eq!(
            HELLO,
            Ok(VbHelloNegotiated {
                version: 1,
                features: 0,
            })
        );
        assert_eq!(REFUSED, Err(VbVersionError::PeerBelowMin));
    }

    // ── Class routing ──

    #[test]
    fn route_routable_set_returns_handlers_and_ids() {
        assert_eq!(
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_NONE),
            Ok(VbHandler::Ctl)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_BLK),
            Ok(VbHandler::Blk)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_NET),
            Ok(VbHandler::Net)
        );
        assert_eq!(VbHandler::Ctl.id(), VB_HANDLER_CTL);
        assert_eq!(VbHandler::Blk.id(), VB_HANDLER_BLK);
        assert_eq!(VbHandler::Net.id(), VB_HANDLER_NET);
        assert_ne!(VB_HANDLER_CTL, VB_HANDLER_BLK);
        assert_ne!(VB_HANDLER_CTL, VB_HANDLER_NET);
        assert_ne!(VB_HANDLER_BLK, VB_HANDLER_NET);
    }

    #[test]
    fn route_unknown_class_beats_everything() {
        assert_eq!(
            route_class_family(2, VB_FUNC_CLASS_BLK),
            Err(VbRouteError::UnknownClass)
        );
        assert_eq!(
            route_class_family(0xFFFF, VB_FUNC_CLASS_NONE),
            Err(VbRouteError::UnknownClass)
        );
        // Class is checked first: an unknown family under an unknown
        // class still reports the class.
        assert_eq!(
            route_class_family(0xFFFF, 0xFFFF),
            Err(VbRouteError::UnknownClass)
        );
    }

    #[test]
    fn route_unknown_family_beats_membership() {
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, 3),
            Err(VbRouteError::UnknownFamily)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, 0xFFFF),
            Err(VbRouteError::UnknownFamily)
        );
        // Family is checked before membership: an undefined family
        // under CTL reports the family, not the class mismatch.
        assert_eq!(
            route_class_family(VB_CLASS_CTL, 3),
            Err(VbRouteError::UnknownFamily)
        );
    }

    #[test]
    fn route_known_family_in_wrong_class_is_membership_error() {
        assert_eq!(
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_BLK),
            Err(VbRouteError::FamilyNotInClass)
        );
        assert_eq!(
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_NET),
            Err(VbRouteError::FamilyNotInClass)
        );
        assert_eq!(
            route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_NONE),
            Err(VbRouteError::FamilyNotInClass)
        );
    }

    #[test]
    fn route_all_error_variants_reachable() {
        let errs = [
            route_class_family(7, VB_FUNC_CLASS_BLK).unwrap_err(),
            route_class_family(VB_CLASS_FUNC, 7).unwrap_err(),
            route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_BLK).unwrap_err(),
        ];
        assert!(errs.contains(&VbRouteError::UnknownClass));
        assert!(errs.contains(&VbRouteError::UnknownFamily));
        assert!(errs.contains(&VbRouteError::FamilyNotInClass));
    }

    #[test]
    fn route_error_code_table_is_exhaustive() {
        // Every VbRouteError variant pinned to its §6 code, inside
        // the closed 1..=VB_ERR_COUNT space, const-evaluable.
        let table = [
            (VbRouteError::UnknownClass, VB_ERR_UNKNOWN_CLASS, 3),
            (VbRouteError::UnknownFamily, VB_ERR_UNKNOWN_OP, 4),
            (VbRouteError::FamilyNotInClass, VB_ERR_UNKNOWN_OP, 4),
        ];
        for (error, code, literal) in table {
            assert_eq!(vb_route_error_code(error), code);
            assert_eq!(vb_route_error_code(error), literal);
            assert!(
                (1..=crate::vbridge_contract::VB_ERR_COUNT).contains(&vb_route_error_code(error))
            );
        }
        const CODE: u32 = vb_route_error_code(VbRouteError::UnknownFamily);
        assert_eq!(CODE, VB_ERR_UNKNOWN_OP);
    }

    #[test]
    fn route_refusals_answer_their_section6_code_end_to_end() {
        // Each refusal reachable through route_class_family maps
        // to the documented code; routable pairs carry no code.
        assert_eq!(
            vb_route_error_code(route_class_family(2, VB_FUNC_CLASS_BLK).unwrap_err()),
            VB_ERR_UNKNOWN_CLASS
        );
        assert_eq!(
            vb_route_error_code(route_class_family(VB_CLASS_FUNC, 3).unwrap_err()),
            VB_ERR_UNKNOWN_OP
        );
        assert_eq!(
            vb_route_error_code(route_class_family(VB_CLASS_CTL, VB_FUNC_CLASS_BLK).unwrap_err()),
            VB_ERR_UNKNOWN_OP
        );
        assert!(route_class_family(VB_CLASS_FUNC, VB_FUNC_CLASS_BLK).is_ok());
    }

    #[test]
    fn route_cross_product_is_exactly_the_routable_set() {
        let classes = [VB_CLASS_CTL, VB_CLASS_FUNC, 2, 0xFFFF];
        let families = [
            VB_FUNC_CLASS_NONE,
            VB_FUNC_CLASS_BLK,
            VB_FUNC_CLASS_NET,
            3,
            0xFFFF,
        ];
        let mut ok_count = 0u32;
        for class in classes {
            for family in families {
                match route_class_family(class, family) {
                    Ok(VbHandler::Ctl) => {
                        assert_eq!((class, family), (VB_CLASS_CTL, VB_FUNC_CLASS_NONE));
                        ok_count += 1;
                    }
                    Ok(VbHandler::Blk) => {
                        assert_eq!((class, family), (VB_CLASS_FUNC, VB_FUNC_CLASS_BLK));
                        ok_count += 1;
                    }
                    Ok(VbHandler::Net) => {
                        assert_eq!((class, family), (VB_CLASS_FUNC, VB_FUNC_CLASS_NET));
                        ok_count += 1;
                    }
                    Err(_) => {}
                }
            }
        }
        assert_eq!(ok_count, 3);
    }

    // ── §5 op-space validators ──

    #[test]
    fn class_known_is_exactly_the_two_v1_classes() {
        assert!(class_known(VB_CLASS_CTL));
        assert!(class_known(VB_CLASS_FUNC));
        assert!(!class_known(2));
        assert!(!class_known(0xFFFF));
    }

    #[test]
    fn ctl_op_boundaries_are_fail_closed() {
        // Boundary pins: 0x0000 below, 0x000D last, 0x000E past.
        assert!(!ctl_op_known(0x0000));
        assert!(ctl_op_known(0x0001));
        assert!(ctl_op_known(0x000D));
        assert!(!ctl_op_known(0x000E));
        assert!(!ctl_op_known(0xFFFF));
        for op in 1..=0x000D {
            assert!(ctl_op_known(op), "CTL op {op:#06x} must be known");
        }
    }

    #[test]
    fn func_and_per_class_overlap_are_exact() {
        assert!(func_op_known(0x0001));
        assert!(func_op_known(0x0002));
        assert!(!func_op_known(0x0000));
        assert!(!func_op_known(0x0003));
        // Per-class overlap: same numerics, class decides.
        assert!(op_known(VB_CLASS_CTL, VB_OP_HELLO));
        assert!(op_known(VB_CLASS_FUNC, VB_OP_FUNC_REQ));
        assert_eq!(VB_OP_HELLO, VB_OP_FUNC_REQ);
        assert!(op_known(VB_CLASS_CTL, VB_OP_EXPORT));
        assert!(!op_known(VB_CLASS_FUNC, VB_OP_EXPORT));
        assert!(op_known(VB_CLASS_FUNC, VB_OP_FUNC_RESP));
        // Unknown class knows no ops, even numerics valid elsewhere.
        assert!(!op_known(2, VB_OP_HELLO));
        assert!(!op_known(0xFFFF, VB_OP_FUNC_REQ));
    }

    #[test]
    fn op_min_payload_values_are_the_alpha_table() {
        // Verbatim alpha `op_min_payload` values, in table order.
        let expected = [
            ((VB_CLASS_CTL, VB_OP_HELLO), Some(8)),
            ((VB_CLASS_CTL, VB_OP_HELLO_ACK), Some(12)),
            ((VB_CLASS_CTL, VB_OP_EXPORT), Some(4)),
            ((VB_CLASS_CTL, VB_OP_EXPORT_ACK), Some(4)),
            ((VB_CLASS_CTL, VB_OP_ATTACH), Some(4)),
            ((VB_CLASS_CTL, VB_OP_ATTACH_ACK), Some(4)),
            ((VB_CLASS_CTL, VB_OP_DETACH), Some(4)),
            ((VB_CLASS_CTL, VB_OP_DETACH_ACK), Some(0)),
            ((VB_CLASS_CTL, VB_OP_BYE), Some(4)),
            ((VB_CLASS_CTL, VB_OP_BYE_ACK), Some(0)),
            ((VB_CLASS_CTL, VB_OP_ERR), Some(8)),
            ((VB_CLASS_CTL, VB_OP_PING), Some(8)),
            ((VB_CLASS_CTL, VB_OP_PONG), Some(8)),
            ((VB_CLASS_FUNC, VB_OP_FUNC_REQ), Some(8)),
            ((VB_CLASS_FUNC, VB_OP_FUNC_RESP), Some(8)),
        ];
        for ((class, op), min) in expected {
            assert_eq!(op_min_payload(class, op), min, "({class}, {op:#06x})");
            assert!(op_known(class, op));
        }
        // Fail-closed: boundaries and cross-class replay are `None`.
        assert_eq!(op_min_payload(VB_CLASS_CTL, 0x0000), None);
        assert_eq!(op_min_payload(VB_CLASS_CTL, 0x000E), None);
        assert_eq!(op_min_payload(VB_CLASS_FUNC, 0x0003), None);
        assert_eq!(op_min_payload(2, VB_OP_HELLO), None);
        assert_eq!(op_min_payload(0xFFFF, VB_OP_FUNC_REQ), None);
    }

    #[test]
    fn op_known_and_min_payload_agree_everywhere_probed() {
        for class in [VB_CLASS_CTL, VB_CLASS_FUNC, 2, 0xFFFF] {
            for op in 0..=0x0010u16 {
                assert_eq!(
                    op_known(class, op),
                    op_min_payload(class, op).is_some(),
                    "({class}, {op:#06x})"
                );
            }
            assert_eq!(op_known(class, 0xFFFF), op_min_payload(class, 0xFFFF).is_some());
        }
    }

    #[test]
    fn bye_reason_known_is_the_reserved_pair_only() {
        assert!(bye_reason_known(VB_BYE_SHUTDOWN));
        assert!(bye_reason_known(VB_BYE_RESET));
        assert!(!bye_reason_known(2));
        assert!(!bye_reason_known(u32::MAX));
    }

    #[test]
    fn check_op_payload_precedence_and_min_edge() {
        // Unknown class beats unknown op (and any length).
        assert_eq!(
            check_op_payload(2, 0xFFFF, 0),
            Err(VbOpError::UnknownClass)
        );
        assert_eq!(
            check_op_payload(0xFFFF, VB_OP_HELLO, 99),
            Err(VbOpError::UnknownClass)
        );
        // Known class, unknown op — incl. CTL numeric under FUNC.
        assert_eq!(
            check_op_payload(VB_CLASS_CTL, 0x0000, 99),
            Err(VbOpError::UnknownOp)
        );
        assert_eq!(
            check_op_payload(VB_CLASS_FUNC, 0x0003, 99),
            Err(VbOpError::UnknownOp)
        );
        // Exactly at the minimum passes; one below refuses.
        assert_eq!(check_op_payload(VB_CLASS_CTL, VB_OP_HELLO, 8), Ok(()));
        assert_eq!(
            check_op_payload(VB_CLASS_CTL, VB_OP_HELLO, 7),
            Err(VbOpError::PayloadBelowMin)
        );
        assert_eq!(
            check_op_payload(VB_CLASS_CTL, VB_OP_HELLO_ACK, 11),
            Err(VbOpError::PayloadBelowMin)
        );
        assert_eq!(check_op_payload(VB_CLASS_CTL, VB_OP_HELLO_ACK, 12), Ok(()));
        // Zero-minimum ops accept an empty payload.
        assert_eq!(check_op_payload(VB_CLASS_CTL, VB_OP_DETACH_ACK, 0), Ok(()));
        assert_eq!(check_op_payload(VB_CLASS_CTL, VB_OP_BYE_ACK, 0), Ok(()));
        assert_eq!(
            check_op_payload(VB_CLASS_FUNC, VB_OP_FUNC_RESP, 7),
            Err(VbOpError::PayloadBelowMin)
        );
        assert_eq!(check_op_payload(VB_CLASS_FUNC, VB_OP_FUNC_RESP, 8), Ok(()));
    }

    #[test]
    fn op_validators_are_const_evaluable() {
        const KNOWN: bool = op_known(VB_CLASS_CTL, VB_OP_PONG);
        const MIN: Option<u32> = op_min_payload(VB_CLASS_FUNC, VB_OP_FUNC_REQ);
        const CHECK: Result<(), VbOpError> = check_op_payload(VB_CLASS_CTL, VB_OP_BYE, 4);
        assert!(KNOWN);
        assert_eq!(MIN, Some(8));
        assert_eq!(CHECK, Ok(()));
    }

    // ── Pure HELLO session transitions ──

    #[test]
    fn session_hello_accepted_becomes_ready_atomically() {
        let negotiated = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for (peer_min, peer_max, offered) in [
            (1u16, 1u16, 0u32),
            (1, 1, VB_FEATURES_V1),
            (1, 1, u32::MAX),
            (0, u16::MAX, 0xDEAD_BEEF),
            (0, 2, 1),
        ] {
            let mut session = VbSession::new();
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
            assert_eq!(session.negotiated(), None);
            assert!(!session.is_ready());
            assert!(!session.is_closed());
            let event = session.on_hello(VbHello::new(peer_min, peer_max, offered));
            // The event and the held state carry negotiate_hello's
            // atomic result — composed by hand here as the oracle.
            let expected = negotiate_hello(peer_min, peer_max, offered).unwrap();
            assert_eq!(expected, negotiated);
            assert_eq!(event, VbSessionEvent::HelloAccepted(expected));
            assert_eq!(
                session.state(),
                VbSessionState::Ready {
                    version: expected.version,
                    features: expected.features,
                }
            );
            assert_eq!(session.negotiated(), Some(expected));
            assert!(session.is_ready());
            assert!(!session.is_closed());
        }
        // Default is the fresh awaiting state.
        assert_eq!(VbSession::default().state(), VbSessionState::AwaitingHello);
    }

    #[test]
    fn session_hello_refusal_closes_with_unsupported_version() {
        // Version refusal dominates every offer (alpha precedence):
        // identical typed refusal + §6 code, terminal Closed, and no
        // granted features anywhere — negotiated() stays None.
        let refusals = [
            ((0u16, 0u16), VbVersionError::PeerBelowMin),
            ((2, 2), VbVersionError::PeerAboveMax),
            ((65535, 65535), VbVersionError::PeerAboveMax),
            ((2, 1), VbVersionError::InvertedWindow),
            ((65535, 0), VbVersionError::InvertedWindow),
        ];
        for ((peer_min, peer_max), error) in refusals {
            for offered in [0u32, VB_FEATURES_V1, 1, 0xDEAD_BEEF, u32::MAX] {
                let mut session = VbSession::new();
                let event = session.on_hello(VbHello::new(peer_min, peer_max, offered));
                assert_eq!(
                    event,
                    VbSessionEvent::HelloRefused {
                        error,
                        code: VB_ERR_UNSUPPORTED_VERSION,
                    },
                    "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                );
                assert_eq!(session.state(), VbSessionState::Closed);
                assert_eq!(session.negotiated(), None);
                assert!(session.is_closed());
                // Terminal: even a perfect HELLO cannot reopen it,
                // and neither neighbour arrival changes that.
                assert_eq!(
                    session.on_hello(VbHello::new(1, 1, 0)),
                    VbSessionEvent::Closed
                );
                assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
                assert_eq!(session.close(), VbSessionEvent::Closed);
                assert_eq!(session.state(), VbSessionState::Closed);
            }
        }
        assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2);
    }

    #[test]
    fn session_pre_hello_rejects_everything_else() {
        // HELLO is the only legal first arrival: non-HELLO traffic
        // pre-HELLO is refused bad-state and leaves the session
        // awaiting — a later HELLO still negotiates.
        let mut session = VbSession::new();
        for _ in 0..3 {
            assert_eq!(
                session.on_non_hello(),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                }
            );
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
            assert_eq!(session.negotiated(), None);
        }
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let event = session.on_hello(VbHello::new(1, 1, u32::MAX));
        assert_eq!(
            event,
            VbSessionEvent::HelloAccepted(VbHelloNegotiated {
                version: 1,
                features: 0,
            })
        );
        assert!(session.is_ready());
    }

    #[test]
    fn session_double_hello_refused_stays_ready() {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = VbSession::new();
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted)
        );
        // A second HELLO is refused bad-state whether its window
        // would negotiate or refuse: state is checked first, so it
        // can neither renegotiate nor close the Ready session.
        for (peer_min, peer_max, offered) in [(1u16, 1u16, u32::MAX), (0, 0, 0), (2, 1, 1)] {
            assert_eq!(
                session.on_hello(VbHello::new(peer_min, peer_max, offered)),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                },
                "second HELLO ({peer_min}, {peer_max})"
            );
            assert_eq!(
                session.state(),
                VbSessionState::Ready {
                    version: 1,
                    features: 0,
                }
            );
            assert_eq!(session.negotiated(), Some(granted));
        }
        // Non-HELLO traffic in Ready leaves the session Ready.
        assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(session.negotiated(), Some(granted));
    }

    #[test]
    fn session_close_is_terminal_from_any_state() {
        // From AwaitingHello: close before any HELLO; nothing reopens.
        let mut fresh = VbSession::new();
        assert_eq!(fresh.close(), VbSessionEvent::Closed);
        assert_eq!(fresh.state(), VbSessionState::Closed);
        assert_eq!(fresh.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
        assert_eq!(fresh.on_non_hello(), VbSessionEvent::Closed);
        // From Ready: close drops the grant with the state.
        let mut ready = VbSession::new();
        let _ = ready.on_hello(VbHello::new(1, 1, 0));
        assert!(ready.is_ready());
        assert_eq!(ready.close(), VbSessionEvent::Closed);
        assert_eq!(ready.state(), VbSessionState::Closed);
        assert_eq!(ready.negotiated(), None);
        assert_eq!(ready.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
        // Idempotent from Closed itself.
        assert_eq!(ready.close(), VbSessionEvent::Closed);
        assert_eq!(fresh.close(), VbSessionEvent::Closed);
        assert!(ready.is_closed() && fresh.is_closed());
    }

    #[test]
    fn session_hello_matrix_agrees_with_negotiate_hello() {
        // Full boundary cross-product through a fresh session each:
        // every (window, mask) must land exactly where
        // negotiate_hello lands — Ready carrying the atomic result
        // on success, terminal Closed with the §6 code on refusal.
        let bounds = [0u16, 1, 2, 65535];
        let masks = [0u32, VB_FEATURES_V1, 1, 0xDEAD_BEEF, u32::MAX];
        let mut accepted = 0u32;
        let mut refused = 0u32;
        for peer_min in bounds {
            for peer_max in bounds {
                for offered in masks {
                    let mut session = VbSession::new();
                    let event =
                        session.on_hello(VbHello::new(peer_min, peer_max, offered));
                    match negotiate_hello(peer_min, peer_max, offered) {
                        Ok(negotiated) => {
                            assert_eq!(
                                event,
                                VbSessionEvent::HelloAccepted(negotiated),
                                "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                            );
                            assert_eq!(session.negotiated(), Some(negotiated));
                            assert!(session.is_ready());
                            accepted += 1;
                        }
                        Err(error) => {
                            assert_eq!(
                                event,
                                VbSessionEvent::HelloRefused {
                                    error,
                                    code: VB_ERR_UNSUPPORTED_VERSION,
                                },
                                "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                            );
                            assert_eq!(session.state(), VbSessionState::Closed);
                            assert_eq!(session.negotiated(), None);
                            refused += 1;
                        }
                    }
                }
            }
        }
        // Same shape as the wave-6 matrix: 6 admitting windows × 5.
        assert_eq!(accepted, 30);
        assert_eq!(refused, 50);
    }

    // ── HELLO-negotiation matrix: independent oracle + sub-state pins ──
    //
    // Oracle derived by hand from the documented rule
    // (`negotiate_version_in` evaluation order over the frozen
    // [1,1] window, `negotiate_features` as mask intersection over
    // the empty v1 set), not by calling the functions under test.
    // Documented session outcomes pinned per cell: acceptance
    // enters `Ready` holding the atomic grant with `EMPTY`
    // sub-state and `export_id` 0; a version refusal is terminal
    // `Closed` (typed error + `VB_ERR_UNSUPPORTED_VERSION`, no
    // grant) with `EMPTY` sub-state and `export_id` 0; only a
    // bad-state refusal leaves the state unchanged (see the
    // wrong-state test below).

    #[test]
    fn hello_matrix_independent_oracle_and_session_substate() {
        // Pin the frozen constants the oracle is derived from.
        assert_eq!(VB_VERSION_MIN, 1);
        assert_eq!(VB_VERSION_MAX, 1);
        assert_eq!(VB_FEATURES_V1, 0);
        assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2);
        let oracle = |peer_min: u16,
                      peer_max: u16,
                      offered: u32|
         -> Result<VbHelloNegotiated, VbVersionError> {
            if peer_min > peer_max {
                Err(VbVersionError::InvertedWindow)
            } else if peer_max < VB_VERSION_MIN {
                Err(VbVersionError::PeerBelowMin)
            } else if peer_min > VB_VERSION_MAX {
                Err(VbVersionError::PeerAboveMax)
            } else {
                Ok(VbHelloNegotiated {
                    version: VB_VERSION_MAX,
                    features: offered & VB_FEATURES_V1,
                })
            }
        };
        // Explicit version-255 spots (also covered by the cross-product).
        let ok1 = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        assert_eq!(negotiate_hello(0, 255, 0), Ok(ok1));
        assert_eq!(negotiate_hello(1, 255, u32::MAX), Ok(ok1));
        assert_eq!(
            negotiate_hello(255, 255, u32::MAX),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_hello(2, 255, 1),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_hello(255, 65_535, 0),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_hello(255, 0, 0),
            Err(VbVersionError::InvertedWindow)
        );
        assert_eq!(negotiate_version(255, 255), Err(VbVersionError::PeerAboveMax));
        assert_eq!(negotiate_version(0, 255), Ok(1));
        let bounds = [0u16, 1, 2, 255, 65_535];
        let masks = [
            0u32,
            VB_FEATURES_V1,
            1,
            1 << 31,
            0xAAAA_AAAA,
            0x5555_5555,
            0xDEAD_BEEF,
            u32::MAX,
        ];
        let mut accepted = 0u32;
        let mut refused = 0u32;
        for peer_min in bounds {
            for peer_max in bounds {
                for offered in masks {
                    let expected = oracle(peer_min, peer_max, offered);
                    assert_eq!(
                        negotiate_hello(peer_min, peer_max, offered),
                        expected,
                        "pure window ({peer_min}, {peer_max}), offered {offered:#010x}"
                    );
                    let mut session = VbSession::new();
                    assert_eq!(session.state(), VbSessionState::AwaitingHello);
                    assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
                    assert_eq!(session.export_id(), 0);
                    assert_eq!(session.negotiated(), None);
                    let event =
                        session.on_hello(VbHello::new(peer_min, peer_max, offered));
                    match expected {
                        Ok(negotiated) => {
                            assert_eq!(negotiated.features, 0, "v1 grants no bits");
                            assert_eq!(
                                event,
                                VbSessionEvent::HelloAccepted(negotiated),
                                "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                            );
                            assert_eq!(
                                session.state(),
                                VbSessionState::Ready {
                                    version: negotiated.version,
                                    features: negotiated.features,
                                }
                            );
                            assert_eq!(session.negotiated(), Some(negotiated));
                            assert!(session.is_ready());
                            assert_eq!(
                                session.ready_sub_state(),
                                VbReadySubState::EMPTY
                            );
                            assert_eq!(session.export_id(), 0);
                            assert_eq!(
                                session.func_correlation(),
                                VbFuncCorrelation::EMPTY
                            );
                            assert_eq!(session.outstanding_ping(), None);
                            accepted += 1;
                        }
                        Err(error) => {
                            assert_eq!(
                                event,
                                VbSessionEvent::HelloRefused {
                                    error,
                                    code: VB_ERR_UNSUPPORTED_VERSION,
                                },
                                "window ({peer_min}, {peer_max}), offered {offered:#010x}"
                            );
                            assert_eq!(session.state(), VbSessionState::Closed);
                            assert!(session.is_closed());
                            assert_eq!(session.negotiated(), None);
                            assert_eq!(
                                session.ready_sub_state(),
                                VbReadySubState::EMPTY
                            );
                            assert_eq!(session.export_id(), 0);
                            assert_eq!(
                                session.func_correlation(),
                                VbFuncCorrelation::EMPTY
                            );
                            assert_eq!(session.outstanding_ping(), None);
                            // Terminal: no later arrival reopens it.
                            assert_eq!(
                                session.on_hello(VbHello::new(1, 1, 0)),
                                VbSessionEvent::Closed
                            );
                            assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
                            assert_eq!(session.close(), VbSessionEvent::Closed);
                            assert_eq!(session.state(), VbSessionState::Closed);
                            assert_eq!(
                                session.ready_sub_state(),
                                VbReadySubState::EMPTY
                            );
                            assert_eq!(session.export_id(), 0);
                            refused += 1;
                        }
                    }
                }
            }
        }
        // 25 windows × 8 masks; admitting windows are
        // peer_min in {0,1} × peer_max in {1,2,255,65535} = 8.
        assert_eq!(accepted, 64);
        assert_eq!(refused, 136);
    }

    #[test]
    fn hello_single_bit_masks_all_mask_to_empty_v1() {
        let hello = VbHello::new(2, 255, 0xDEAD_BEEF);
        assert_eq!(
            (hello.peer_min, hello.peer_max, hello.offered_features),
            (2, 255, 0xDEAD_BEEF)
        );
        let ok1 = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for bit in 0u32..32 {
            let mask = 1u32 << bit;
            assert_eq!(negotiate_features(mask), 0, "bit {bit}");
            assert_eq!(negotiate_hello(1, 1, mask), Ok(ok1), "bit {bit}");
            assert_eq!(
                negotiate_hello(0, 0, mask),
                Err(VbVersionError::PeerBelowMin),
                "bit {bit}"
            );
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, mask)),
                VbSessionEvent::HelloAccepted(ok1),
                "bit {bit}"
            );
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(session.export_id(), 0);
            let mut refused = VbSession::new();
            assert_eq!(
                refused.on_hello(VbHello::new(0, 0, mask)),
                VbSessionEvent::HelloRefused {
                    error: VbVersionError::PeerBelowMin,
                    code: VB_ERR_UNSUPPORTED_VERSION,
                },
                "bit {bit}"
            );
            assert_eq!(refused.state(), VbSessionState::Closed);
            assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(refused.export_id(), 0);
            assert_eq!(refused.negotiated(), None);
        }
    }

    #[test]
    fn hello_in_wrong_state_refused_without_renegotiation() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready_state = VbSessionState::Ready {
            version: 1,
            features: 0,
        };
        // Negotiating, below, above and inverted windows alike:
        // state is checked first, so none may renegotiate or close.
        let hellos = [
            VbHello::new(1, 1, 0),
            VbHello::new(1, 1, u32::MAX),
            VbHello::new(0, 255, 1),
            VbHello::new(0, 0, 0),
            VbHello::new(2, 2, 0),
            VbHello::new(255, 255, u32::MAX),
            VbHello::new(2, 1, 0),
            VbHello::new(255, 0, u32::MAX),
        ];
        let bad_state = VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE,
        };
        // Pristine Ready: second HELLO refused, grant intact.
        let mut ready = VbSession::new();
        assert_eq!(
            ready.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted)
        );
        for hello in hellos {
            assert_eq!(ready.on_hello(hello), bad_state, "Ready {hello:?}");
            assert_eq!(ready.state(), ready_state);
            assert_eq!(ready.negotiated(), Some(granted));
            assert_eq!(ready.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(ready.export_id(), 0);
        }
        assert_eq!(ready.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(ready.state(), ready_state);
        // Dirty Ready (export minted): refused HELLOs preserve the
        // held sub-state and minted id exactly — no reset, no remint.
        let mut dirty = ready_session();
        let _ = dispatch(&mut dirty, VbDispatchOp::Export);
        let held_sub = dirty.ready_sub_state();
        assert!(held_sub.exported);
        assert_eq!(held_sub.export_id, 1);
        assert_eq!(dirty.export_id(), 1);
        for hello in hellos {
            assert_eq!(dirty.on_hello(hello), bad_state, "dirty Ready {hello:?}");
            assert_eq!(dirty.state(), ready_state);
            assert_eq!(dirty.negotiated(), Some(granted));
            assert_eq!(dirty.ready_sub_state(), held_sub);
            assert_eq!(dirty.export_id(), 1);
        }
        // AwaitingByeAck: HELLO and non-HELLO refuse bad-state,
        // held negotiation intact, beside-states already cleared.
        let mut bye = ready_session();
        let _ = dispatch(&mut bye, VbDispatchOp::Export);
        assert_eq!(
            dispatch(&mut bye, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted
            })
        );
        let bye_state = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        assert_eq!(bye.state(), bye_state);
        assert!(bye.is_awaiting_bye_ack());
        assert_eq!(bye.negotiated(), Some(granted));
        assert_eq!(bye.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(bye.export_id(), 0);
        for hello in hellos {
            assert_eq!(bye.on_hello(hello), bad_state, "AwaitingByeAck {hello:?}");
            assert_eq!(bye.state(), bye_state);
            assert_eq!(bye.negotiated(), Some(granted));
            assert_eq!(bye.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(bye.export_id(), 0);
        }
        assert_eq!(bye.on_non_hello(), bad_state);
        assert_eq!(bye.state(), bye_state);
        // BYE_ACK confirm closes; HELLO there answers Closed.
        assert_eq!(
            dispatch(&mut bye, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted
            })
        );
        assert_eq!(bye.state(), VbSessionState::Closed);
        for hello in hellos {
            assert_eq!(bye.on_hello(hello), VbSessionEvent::Closed);
            assert_eq!(bye.state(), VbSessionState::Closed);
            assert_eq!(bye.negotiated(), None);
            assert_eq!(bye.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(bye.export_id(), 0);
        }
        // Closed by version refusal, by close from AwaitingHello,
        // and by close from dirty Ready: every HELLO answers Closed.
        let mut refused = VbSession::new();
        let _ = refused.on_hello(VbHello::new(0, 0, u32::MAX));
        let mut closed_fresh = VbSession::new();
        assert_eq!(closed_fresh.close(), VbSessionEvent::Closed);
        let mut closed_dirty = ready_session();
        let _ = dispatch(&mut closed_dirty, VbDispatchOp::Export);
        assert_eq!(closed_dirty.export_id(), 1);
        assert_eq!(closed_dirty.close(), VbSessionEvent::Closed);
        for (label, session) in [
            ("refused", &mut refused),
            ("closed-fresh", &mut closed_fresh),
            ("closed-dirty", &mut closed_dirty),
        ] {
            assert_eq!(session.state(), VbSessionState::Closed, "{label}");
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY, "{label}");
            assert_eq!(session.export_id(), 0, "{label}");
            assert_eq!(session.negotiated(), None, "{label}");
            for hello in hellos {
                assert_eq!(
                    session.on_hello(hello),
                    VbSessionEvent::Closed,
                    "{label} {hello:?}"
                );
                assert_eq!(session.state(), VbSessionState::Closed, "{label}");
                assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
                assert_eq!(session.export_id(), 0);
            }
            assert_eq!(session.on_non_hello(), VbSessionEvent::Closed, "{label}");
        }
        // Pre-HELLO bad-state refusal is the case that leaves the
        // session in AwaitingHello (EMPTY, export_id 0), still
        // admitting a later HELLO.
        let mut pre = VbSession::new();
        for _ in 0..3 {
            assert_eq!(pre.on_non_hello(), bad_state);
            assert_eq!(pre.state(), VbSessionState::AwaitingHello);
            assert_eq!(pre.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(pre.export_id(), 0);
            assert_eq!(pre.negotiated(), None);
        }
        assert_eq!(
            pre.on_hello(VbHello::new(0, 255, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert_eq!(pre.state(), ready_state);
        assert_eq!(pre.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(pre.export_id(), 0);
    }

    #[test]
    fn session_transitions_are_const_evaluable() {
        const READY: VbSessionState = {
            let mut session = VbSession::new();
            let _event = session.on_hello(VbHello::new(1, 1, u32::MAX));
            session.state()
        };
        const REFUSED_CLOSED: VbSessionState = {
            let mut session = VbSession::new();
            let _event = session.on_hello(VbHello::new(0, 0, 0));
            session.state()
        };
        const PRE_HELLO: VbSessionEvent = {
            let mut session = VbSession::new();
            session.on_non_hello()
        };
        const CLOSED_EVT: VbSessionEvent = {
            let mut session = VbSession::new();
            session.close()
        };
        assert_eq!(
            READY,
            VbSessionState::Ready {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(REFUSED_CLOSED, VbSessionState::Closed);
        assert_eq!(
            PRE_HELLO,
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(CLOSED_EVT, VbSessionEvent::Closed);
    }

    // ── Ready-state op dispatch (wave-9 skeleton) ──

    fn ready_session() -> VbSession {
        let mut session = VbSession::new();
        let _ = session.on_hello(VbHello::new(1, 1, u32::MAX));
        assert!(session.is_ready());
        session
    }

    /// Ready with the wave-14 acknowledgement in place: an
    /// export, then the `AttachAck` that alone sets
    /// `attach_acknowledged` — the legal prefix of every
    /// accepted `FuncReq` (the gate itself is pinned below).
    fn acked_ready_session() -> VbSession {
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert!(session.ready_sub_state().attach_acknowledged);
        session
    }

    #[test]
    fn dispatch_enumeration_is_exactly_the_non_hello_contract_ops() {
        // Independent oracle: the contract (class, op) table stated
        // by hand. ALL must equal it row for row, in order — the
        // twelve CTL kinds past HELLO, then the FUNC pair.
        let expected = [
            (VbDispatchOp::HelloAck, VB_CLASS_CTL, VB_OP_HELLO_ACK),
            (VbDispatchOp::Export, VB_CLASS_CTL, VB_OP_EXPORT),
            (VbDispatchOp::ExportAck, VB_CLASS_CTL, VB_OP_EXPORT_ACK),
            (VbDispatchOp::Attach, VB_CLASS_CTL, VB_OP_ATTACH),
            (VbDispatchOp::AttachAck, VB_CLASS_CTL, VB_OP_ATTACH_ACK),
            (VbDispatchOp::Detach, VB_CLASS_CTL, VB_OP_DETACH),
            (VbDispatchOp::DetachAck, VB_CLASS_CTL, VB_OP_DETACH_ACK),
            (VbDispatchOp::Bye, VB_CLASS_CTL, VB_OP_BYE),
            (VbDispatchOp::ByeAck, VB_CLASS_CTL, VB_OP_BYE_ACK),
            (VbDispatchOp::Err, VB_CLASS_CTL, VB_OP_ERR),
            (
                VbDispatchOp::Ping { tag: 1, nonce: 1 },
                VB_CLASS_CTL,
                VB_OP_PING,
            ),
            (
                VbDispatchOp::Pong { tag: 1, nonce: 1 },
                VB_CLASS_CTL,
                VB_OP_PONG,
            ),
            (
                VbDispatchOp::FuncReq { request_id: 1 },
                VB_CLASS_FUNC,
                VB_OP_FUNC_REQ,
            ),
            (
                VbDispatchOp::FuncResp { request_id: 1 },
                VB_CLASS_FUNC,
                VB_OP_FUNC_RESP,
            ),
        ];
        assert_eq!(VbDispatchOp::ALL.len(), 14);
        assert_eq!(VbDispatchOp::ALL.len(), expected.len());
        for (dispatch_op, (want_op, want_class, want_code)) in
            VbDispatchOp::ALL.iter().zip(expected.iter())
        {
            assert_eq!(dispatch_op, want_op);
            assert_eq!(dispatch_op.class(), *want_class);
            assert_eq!(dispatch_op.op(), *want_code);
            // Cross-check against the §5 validators: every enumerated
            // kind is a defined op with a minimum payload.
            assert!(op_known(*want_class, *want_code));
            assert!(op_min_payload(*want_class, *want_code).is_some());
            // HELLO is excluded: no CTL HELLO kind dispatches here
            // (FuncReq shares its numeric under FUNC, by design).
            assert!(!(*want_class == VB_CLASS_CTL && *want_code == VB_OP_HELLO));
        }
        // The enumeration covers HELLO_ACK..=PONG contiguously, and
        // the FUNC pair sits in its own class space.
        for code in 2..=0x000Du16 {
            assert!(
                VbDispatchOp::ALL
                    .iter()
                    .any(|k| k.class() == VB_CLASS_CTL && k.op() == code),
                "CTL {code:#06x} must be dispatchable"
            );
        }
        assert_eq!(VbDispatchOp::FuncReq { request_id: 1 }.op(), VB_OP_HELLO);
        assert_eq!(VbDispatchOp::FuncReq { request_id: 1 }.class(), VB_CLASS_FUNC);
        // Wave 11: the FUNC kinds carry their correlation id;
        // every CTL kind carries none. ALL's FUNC rows carry the
        // representative id 1 (enumeration only).
        assert_eq!(VbDispatchOp::FuncReq { request_id: 7 }.request_id(), Some(7));
        assert_eq!(VbDispatchOp::FuncResp { request_id: 9 }.request_id(), Some(9));
        assert_eq!(VbDispatchOp::FuncReq { request_id: 1 }.request_id(), Some(1));
        assert_eq!(VbDispatchOp::FuncResp { request_id: 1 }.request_id(), Some(1));
        // Wave 12: the liveness kinds carry the tag + nonce pair
        // (no FUNC request id); ALL's rows carry the
        // representative pair (1, 1).
        assert_eq!(
            VbDispatchOp::Ping { tag: 7, nonce: 9 }.ping_correlation(),
            Some((7, 9))
        );
        assert_eq!(
            VbDispatchOp::Pong { tag: 7, nonce: 9 }.ping_correlation(),
            Some((7, 9))
        );
        assert_eq!(VbDispatchOp::Ping { tag: 7, nonce: 9 }.request_id(), None);
        assert_eq!(VbDispatchOp::Pong { tag: 7, nonce: 9 }.request_id(), None);
        assert_eq!(
            VbDispatchOp::Ping { tag: 1, nonce: 1 }.ping_correlation(),
            Some((1, 1))
        );
        assert_eq!(VbDispatchOp::FuncReq { request_id: 1 }.ping_correlation(), None);
        assert_eq!(VbDispatchOp::Bye.ping_correlation(), None);
    }

    #[test]
    fn dispatch_awaiting_hello_refuses_every_op_bad_state() {
        // State first: every kind — BYE included — refuses bad-state
        // pre-HELLO and consumes nothing; HELLO is still admitted
        // afterwards on the same session.
        let mut session = VbSession::new();
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
            assert_eq!(session.negotiated(), None);
        }
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(VbHelloNegotiated {
                version: 1,
                features: 0,
            })
        );
        assert!(session.is_ready());
    }

    #[test]
    fn dispatch_ready_accepts_every_op_with_negotiated_context() {
        // Every kind accepts in Ready carrying the held negotiation
        // verbatim; only BYE moves state (to AwaitingByeAck, pinned
        // in the BYE test below) — here each kind gets a fresh
        // Ready session so the move cannot mask the other rows.
        // Wave-11 exception: the ALL representative `FuncResp{id:1}`
        // on a fresh session matches no outstanding entry, so it
        // refuses `UnknownRequest` (correlation lifecycle pinned
        // below); `FuncReq{id:1}` accepts and records id 1.
        // Wave-12 twin: the representative `Pong{1,1}` matches no
        // outstanding ping and refuses `UnknownRequest` likewise;
        // `Ping{1,1}` accepts and records the pair.
        // Wave-13 exception: the representative `Attach` /
        // `AttachAck` on a fresh session precede any export, so
        // they refuse `BadState` (ordering pinned below);
        // `Export`/`ExportAck` accept and set `exported`.
        // Wave-14 exception: the representative `FuncReq{id:1}`
        // on a fresh session precedes any `AttachAck`, so it
        // refuses `BadState` too (the gate pinned below); its
        // accepting cell needs the acknowledgement first.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for op in VbDispatchOp::ALL {
            let mut session = ready_session();
            assert_eq!(session.negotiated(), Some(granted));
            let result = dispatch(&mut session, op);
            if op == VbDispatchOp::Bye {
                assert_eq!(
                    result,
                    Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    })
                );
                assert_eq!(
                    session.state(),
                    VbSessionState::AwaitingByeAck {
                        version: 1,
                        features: 0,
                    }
                );
                // The grant is still held while the confirm is
                // outstanding; the sub-state flags are cleared.
                assert_eq!(session.negotiated(), Some(granted));
                assert!(!session.is_ready());
                assert!(session.is_awaiting_bye_ack());
                assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
                assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            } else if matches!(op, VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. }) {
                assert_eq!(
                    result,
                    Err(VbDispatchError::UnknownRequest {
                        request_id: 1,
                        code: VB_ERR_REQ_UNKNOWN,
                    }),
                    "{op:?} in fresh Ready"
                );
                assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
                assert!(session.is_ready());
                assert_eq!(session.negotiated(), Some(granted));
                assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
                assert_eq!(session.outstanding_ping(), None);
                assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            } else if matches!(
                op,
                VbDispatchOp::Attach | VbDispatchOp::AttachAck | VbDispatchOp::FuncReq { .. }
            ) {
                // Wave-13 ordering cells: fresh Ready has no
                // export yet, so the attach pair refuses
                // bad-state and sets nothing. Wave-14 gate
                // cell: fresh Ready has no acknowledgement
                // yet, so `FuncReq` refuses bad-state too.
                assert_eq!(
                    result,
                    Err(VbDispatchError::BadState {
                        code: VB_ERR_BAD_STATE,
                    }),
                    "{op:?} in fresh Ready before its gate op"
                );
                assert!(session.is_ready());
                assert_eq!(session.negotiated(), Some(granted));
                assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
                assert_eq!(session.outstanding_ping(), None);
                assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            } else {
                assert_eq!(
                    result,
                    Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                    "{op:?} in Ready"
                );
                assert_eq!(
                    session.state(),
                    VbSessionState::Ready {
                        version: 1,
                        features: 0,
                    }
                );
                assert_eq!(session.negotiated(), Some(granted));
                if matches!(op, VbDispatchOp::FuncReq { .. }) {
                    assert!(session.is_func_request_outstanding(1));
                    assert_eq!(session.func_correlation().len(), 1);
                }
                if matches!(op, VbDispatchOp::Ping { .. }) {
                    assert_eq!(
                        session.outstanding_ping(),
                        Some(VbPingOutstanding { tag: 1, nonce: 1 })
                    );
                }
            }
        }
    }

    #[test]
    fn dispatch_ready_context_is_the_held_negotiation_verbatim() {
        // White-box: a Ready state the frozen window can never
        // produce proves dispatch copies the held negotiation
        // instead of re-deriving or hardcoding the v1 result.
        let held = VbHelloNegotiated {
            version: 0x1234,
            features: 0xDEAD_BEEF,
        };
        let mut session = VbSession {
            state: VbSessionState::Ready {
                version: held.version,
                features: held.features,
            },
            sub_state: VbReadySubState::EMPTY,
            func_correlation: VbFuncCorrelation::EMPTY,
            ping_outstanding: None,
            next_export_id: 1,
        };
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: held,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted { negotiated: held })
        );
        assert_eq!(
            session.state(),
            VbSessionState::AwaitingByeAck {
                version: held.version,
                features: held.features,
            }
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted { negotiated: held })
        );
        assert_eq!(session.state(), VbSessionState::Closed);
    }

    fn awaiting_bye_ack_session() -> VbSession {
        let mut session = ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: VbHelloNegotiated {
                    version: 1,
                    features: 0,
                },
            })
        );
        assert!(session.is_awaiting_bye_ack());
        session
    }

    #[test]
    fn dispatch_bye_awaits_bye_ack_then_bye_ack_closes() {
        // Wave-10 ordering: BYE in Ready lands in AwaitingByeAck
        // holding the grant; every non-BYE_ACK dispatch there —
        // a duplicate BYE included — refuses bad-state unchanged;
        // BYE_ACK closes terminally, after which every kind
        // refuses terminally and neither HELLO nor close reopens.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), awaiting);
        assert!(!session.is_ready());
        assert!(session.is_awaiting_bye_ack());
        assert!(!session.is_closed());
        assert_eq!(session.negotiated(), Some(granted));
        let mut refused = 0u32;
        for op in VbDispatchOp::ALL {
            if op == VbDispatchOp::ByeAck {
                continue;
            }
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "awaiting-BYE_ACK {op:?} (duplicate BYE included)"
            );
            assert_eq!(session.state(), awaiting);
            assert_eq!(session.negotiated(), Some(granted));
            refused += 1;
        }
        assert_eq!(refused, 13);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert!(session.is_closed());
        assert_eq!(session.negotiated(), None);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "post-BYE_ACK {op:?}"
            );
            assert_eq!(session.state(), VbSessionState::Closed);
        }
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_eq!(session.close(), VbSessionEvent::Closed);
    }

    #[test]
    fn session_awaiting_bye_ack_unclassified_arrivals_refuse_bad_state() {
        // The session-machine twins of the dispatch rows: in
        // AwaitingByeAck an unclassified HELLO or non-HELLO arrival
        // refuses bad-state leaving the await intact (the BYE_ACK
        // confirm belongs to dispatch), and close() still closes
        // terminally from the awaiting state.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = awaiting_bye_ack_session();
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        // The refusals consumed nothing: the confirm still lands.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        // And close() from the awaiting state terminates directly.
        let mut direct = awaiting_bye_ack_session();
        assert_eq!(direct.close(), VbSessionEvent::Closed);
        assert_eq!(direct.state(), VbSessionState::Closed);
        assert_eq!(direct.negotiated(), None);
        assert_eq!(
            dispatch(&mut direct, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            })
        );
    }

    #[test]
    fn dispatch_closed_refuses_every_op_terminally() {
        // Closed entered both ways — explicit close from Ready and
        // a version refusal — refuses every kind identically and
        // stays Closed.
        let mut closed_by_close = ready_session();
        assert_eq!(closed_by_close.close(), VbSessionEvent::Closed);
        let mut closed_by_refusal = VbSession::new();
        let _ = closed_by_refusal.on_hello(VbHello::new(0, 0, u32::MAX));
        assert_eq!(closed_by_refusal.state(), VbSessionState::Closed);
        for mut session in [closed_by_close, closed_by_refusal] {
            for op in VbDispatchOp::ALL {
                assert_eq!(
                    dispatch(&mut session, op),
                    Err(VbDispatchError::TerminalClosed {
                        code: VB_ERR_BAD_STATE,
                    }),
                    "{op:?} in Closed"
                );
                assert_eq!(session.state(), VbSessionState::Closed);
                assert_eq!(session.negotiated(), None);
            }
        }
    }

    #[test]
    fn dispatch_matrix_every_op_every_state() {
        // Full cross-product: 14 kinds × 4 states = 56 cells, each
        // against a fresh session in that state, tallied by outcome
        // so a silently-misrouted cell cannot hide in the loops.
        // Wave 10 adds the AwaitingByeAck row: BYE_ACK accepts into
        // Closed (1), the other 13 kinds refuse bad-state.
        // Wave 11 correlation cell: in fresh Ready the ALL
        // representative `FuncResp{id:1}` matches no outstanding
        // entry, so that one Ready cell refuses `UnknownRequest`
        // instead of accepting (the completing cell, after a
        // recorded `FuncReq`, is pinned in the correlation tests).
        // Wave 12 liveness twin: the representative `Pong{1,1}`
        // likewise refuses `UnknownRequest` in fresh Ready (its
        // completing cell needs a recorded `Ping` first).
        // Wave 13 ordering cells: the representative `Attach` /
        // `AttachAck` in fresh Ready precede any export and
        // refuse `BadState` there (their accepting cells need
        // an exported flag first — pinned below).
        // Wave 14 gate cell: the representative `FuncReq{id:1}`
        // in fresh Ready precedes any `AttachAck` and refuses
        // `BadState` there (its accepting cell needs the
        // acknowledgement first — pinned below). `FuncResp`
        // carries no ack gate, so its cell stays
        // `UnknownRequest` above.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let (mut bad_state, mut accepted, mut bye_accepted, mut terminal) =
            (0u32, 0u32, 0u32, 0u32);
        let mut ready_bad_state = 0u32;
        let (mut awaiting_bad_state, mut bye_ack_accepted, mut unknown_request) =
            (0u32, 0u32, 0u32);
        for op in VbDispatchOp::ALL {
            let mut awaiting = VbSession::new();
            match dispatch(&mut awaiting, op) {
                Err(VbDispatchError::BadState { code }) => {
                    assert_eq!(code, VB_ERR_BAD_STATE);
                    bad_state += 1;
                }
                other => panic!("awaiting {op:?}: unexpected {other:?}"),
            }
            assert_eq!(awaiting.state(), VbSessionState::AwaitingHello);

            let mut ready = ready_session();
            match dispatch(&mut ready, op) {
                Ok(VbDispatchEvent::Accepted {
                    op: seen,
                    negotiated,
                }) => {
                    assert_eq!(seen, op);
                    assert_eq!(negotiated, granted);
                    accepted += 1;
                }
                Ok(VbDispatchEvent::ByeAccepted { negotiated }) => {
                    assert_eq!(op, VbDispatchOp::Bye);
                    assert_eq!(negotiated, granted);
                    assert_eq!(
                        ready.state(),
                        VbSessionState::AwaitingByeAck {
                            version: 1,
                            features: 0,
                        },
                        "ready {op:?} after BYE"
                    );
                    bye_accepted += 1;
                }
                Ok(VbDispatchEvent::ByeAckAccepted { .. }) => {
                    panic!("ready {op:?}: BYE_ACK confirm with no BYE outstanding")
                }
                Ok(VbDispatchEvent::FuncRespCompleted { .. }) => {
                    panic!("ready {op:?}: completion with nothing outstanding")
                }
                Ok(VbDispatchEvent::PongCompleted { .. }) => {
                    panic!("ready {op:?}: liveness completion with no ping outstanding")
                }
                Err(VbDispatchError::UnknownRequest {
                    request_id,
                    code,
                }) => {
                    // The two correlation cells in this
                    // fresh-session matrix: FuncResp{id:1} and
                    // Pong{1,1}, each with nothing outstanding.
                    assert!(
                        op == VbDispatchOp::FuncResp { request_id: 1 }
                            || op == VbDispatchOp::Pong { tag: 1, nonce: 1 },
                        "ready {op:?}: unexpected unknown-request cell"
                    );
                    assert_eq!(request_id, 1);
                    assert_eq!(code, VB_ERR_REQ_UNKNOWN);
                    assert!(ready.is_ready());
                    assert_eq!(ready.func_correlation(), VbFuncCorrelation::EMPTY);
                    assert_eq!(ready.outstanding_ping(), None);
                    unknown_request += 1;
                }
                Err(VbDispatchError::BadState { code }) => {
                    // The wave-13 ordering cells in this
                    // fresh-session matrix: Attach/AttachAck
                    // with nothing exported yet. The wave-14
                    // gate cell: FuncReq with no AttachAck yet.
                    assert!(
                        matches!(
                            op,
                            VbDispatchOp::Attach
                                | VbDispatchOp::AttachAck
                                | VbDispatchOp::FuncReq { .. }
                        ),
                        "ready {op:?}: unexpected bad-state cell"
                    );
                    assert_eq!(code, VB_ERR_BAD_STATE);
                    assert!(ready.is_ready());
                    assert_eq!(ready.ready_sub_state(), VbReadySubState::EMPTY);
                    ready_bad_state += 1;
                }
                Err(err) => panic!("ready {op:?}: unexpected refusal {err:?}"),
            }

            let mut awaiting_bye_ack = awaiting_bye_ack_session();
            match dispatch(&mut awaiting_bye_ack, op) {
                Ok(VbDispatchEvent::ByeAckAccepted { negotiated }) => {
                    assert_eq!(op, VbDispatchOp::ByeAck);
                    assert_eq!(negotiated, granted);
                    assert_eq!(
                        awaiting_bye_ack.state(),
                        VbSessionState::Closed,
                        "awaiting {op:?} after BYE_ACK"
                    );
                    bye_ack_accepted += 1;
                }
                Err(VbDispatchError::BadState { code }) => {
                    assert_eq!(code, VB_ERR_BAD_STATE);
                    assert_ne!(op, VbDispatchOp::ByeAck);
                    assert_eq!(
                        awaiting_bye_ack.state(),
                        VbSessionState::AwaitingByeAck {
                            version: 1,
                            features: 0,
                        },
                        "awaiting {op:?} after refusal"
                    );
                    awaiting_bad_state += 1;
                }
                other => panic!("awaiting-bye-ack {op:?}: unexpected {other:?}"),
            }

            let mut closed = ready_session();
            let _ = closed.close();
            match dispatch(&mut closed, op) {
                Err(VbDispatchError::TerminalClosed { code }) => {
                    assert_eq!(code, VB_ERR_BAD_STATE);
                    terminal += 1;
                }
                other => panic!("closed {op:?}: unexpected {other:?}"),
            }
            assert_eq!(closed.state(), VbSessionState::Closed);
        }
        assert_eq!(bad_state, 14);
        assert_eq!(accepted, 8);
        assert_eq!(bye_accepted, 1);
        assert_eq!(ready_bad_state, 3);
        assert_eq!(unknown_request, 2);
        assert_eq!(awaiting_bad_state, 13);
        assert_eq!(bye_ack_accepted, 1);
        assert_eq!(terminal, 14);
        assert_eq!(
            bad_state
                + accepted
                + bye_accepted
                + ready_bad_state
                + unknown_request
                + awaiting_bad_state
                + bye_ack_accepted
                + terminal,
            56
        );
    }

    #[test]
    fn dispatch_is_const_evaluable() {
        const ACCEPTED: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, u32::MAX));
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 8 })
        };
        const PONG_UNKNOWN: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, u32::MAX));
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 8 })
        };
        const PRE_HELLO: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 8 })
        };
        const BYE_STATE: VbSessionState = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            session.state()
        };
        const CONFIRMED_STATE: VbSessionState = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
            session.state()
        };
        const SUB_STATE: VbReadySubState = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            // Wave 13: the export must land before the attach
            // it enables (a bare Attach here would refuse).
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::Attach);
            session.ready_sub_state()
        };
        const ATTACH_BEFORE_EXPORT: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            dispatch(&mut session, VbDispatchOp::Attach)
        };
        const FUNC_RESP_COMPLETED: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            // Wave 14: the export + AttachAck prefix the
            // FuncReq gate requires (a bare FuncReq refuses).
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 })
        };
        const OUTSTANDING_AFTER_BYE: usize = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            session.func_correlation().len()
        };
        const FUNC_REQ_BEFORE_ATTACH_ACK: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 })
        };
        const PONG_COMPLETED: Result<VbDispatchEvent, VbDispatchError> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 8 });
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 8 })
        };
        const PING_AFTER_BYE: Option<VbPingOutstanding> = {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(1, 1, 0));
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 8 });
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            session.outstanding_ping()
        };
        assert_eq!(
            ACCEPTED,
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 7, nonce: 8 },
                negotiated: VbHelloNegotiated {
                    version: 1,
                    features: 0,
                },
            })
        );
        assert_eq!(
            PONG_UNKNOWN,
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(
            PRE_HELLO,
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            BYE_STATE,
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(CONFIRMED_STATE, VbSessionState::Closed);
        assert_eq!(
            SUB_STATE,
            VbReadySubState {
                attached: true,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            }
        );
        assert_eq!(
            FUNC_REQ_BEFORE_ATTACH_ACK,
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            ATTACH_BEFORE_EXPORT,
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            FUNC_RESP_COMPLETED,
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: VbHelloNegotiated {
                    version: 1,
                    features: 0,
                },
            })
        );
        assert_eq!(OUTSTANDING_AFTER_BYE, 0);
        assert_eq!(
            PONG_COMPLETED,
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 8,
                negotiated: VbHelloNegotiated {
                    version: 1,
                    features: 0,
                },
            })
        );
        assert_eq!(PING_AFTER_BYE, None);
    }

    // ── Attach/export/tag sub-state flags (wave 10) ──

    #[test]
    fn dispatch_sub_state_flags_set_only_by_their_ops_in_ready() {
        // Oracle table stated by hand: each Ready dispatch on a
        // fresh session leaves exactly its family's flag set (the
        // two ops that accept and set on a fresh session:
        // Export/ExportAck), leaves every flag clear for the
        // flag-free kinds, clears flags on BYE, and — waves
        // 11–14 — the fresh-session `FuncResp` and `Pong`
        // refuse unknown-request, the `Attach` pair refuses
        // bad-state (nothing exported yet) and `FuncReq`
        // refuses bad-state (no AttachAck yet), so those five
        // set nothing. The tally pins the partition:
        // 2 setting ops, 11 neutral rows (6 flag-free incl. the
        // accepted `Ping` + the refused `FuncResp`/`Pong`/
        // `Attach`/`AttachAck`/`FuncReq`), 1 BYE. The Detach
        // pair is neutral here only because a fresh session
        // has nothing attached to clear (its cells are below).
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let (mut setting, mut neutral, mut bye_rows) = (0u32, 0u32, 0u32);
        for op in VbDispatchOp::ALL {
            let mut session = ready_session();
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY, "{op:?} fresh");
            let result = dispatch(&mut session, op);
            let want = match op {
                VbDispatchOp::Attach | VbDispatchOp::AttachAck => {
                    // Wave 13: fresh session, nothing exported —
                    // the attach refuses and sets no flag.
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
                VbDispatchOp::Export | VbDispatchOp::ExportAck => {
                    setting += 1;
                    VbReadySubState {
                        attached: false,
                        attach_acknowledged: false,
                        exported: true,
                        tagged: false,
                        export_id: 1,
                    }
                }
                VbDispatchOp::FuncReq { .. } => {
                    // Wave 14: fresh session, no AttachAck
                    // yet — the gate refuses and sets nothing.
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
                VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => {
                    // Fresh session: nothing outstanding, so the
                    // response refuses and sets no flag.
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
                VbDispatchOp::Bye => {
                    bye_rows += 1;
                    VbReadySubState::EMPTY
                }
                _ => {
                    neutral += 1;
                    VbReadySubState::EMPTY
                }
            };
            assert_eq!(session.ready_sub_state(), want, "{op:?} flags after dispatch");
            if op == VbDispatchOp::Bye {
                assert_eq!(
                    result,
                    Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    })
                );
            } else if matches!(op, VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. }) {
                assert_eq!(
                    result,
                    Err(VbDispatchError::UnknownRequest {
                        request_id: 1,
                        code: VB_ERR_REQ_UNKNOWN,
                    }),
                    "{op:?} in fresh Ready"
                );
                assert!(session.is_ready(), "{op:?} stays Ready");
            } else if matches!(
                op,
                VbDispatchOp::Attach | VbDispatchOp::AttachAck | VbDispatchOp::FuncReq { .. }
            ) {
                assert_eq!(
                    result,
                    Err(VbDispatchError::BadState {
                        code: VB_ERR_BAD_STATE,
                    }),
                    "{op:?} in fresh Ready (its gate op not yet dispatched)"
                );
                assert!(session.is_ready(), "{op:?} stays Ready");
            } else {
                assert_eq!(
                    result,
                    Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                    "{op:?} in Ready"
                );
                assert!(session.is_ready(), "{op:?} stays Ready");
            }
        }
        assert_eq!(setting, 2);
        assert_eq!(neutral, 11);
        assert_eq!(bye_rows, 1);
        assert_eq!(setting + neutral + bye_rows, 14);
    }

    #[test]
    fn dispatch_sub_state_flags_accumulate_and_survive_refusals_in_ready() {
        // Flags accumulate across dispatches on one session (in
        // the wave-13 order: export before attach; wave 14:
        // AttachAck before FuncReq), are untouched by flag-free
        // kinds and by a refused second HELLO, and the detach
        // pair clears `attached` and `attach_acknowledged`
        // (waves 13–14 — see VbReadySubState), after which a
        // re-attach is legal on the standing export. An
        // `Attach` send alone never restores the ack.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        assert!(session.ready_sub_state().is_clear());
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            }
        );
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        // Wave 14: the send sets `attached` but not the ack.
        assert!(session.ready_sub_state().attached);
        assert!(!session.ready_sub_state().attach_acknowledged);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 3 });
        let all = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        assert_eq!(session.ready_sub_state(), all);
        // Flag-free kinds and the session-machine arrivals leave
        // the flags exactly as they are.
        for op in [
            VbDispatchOp::Ping { tag: 5, nonce: 6 },
            VbDispatchOp::ByeAck,
        ] {
            let _ = dispatch(&mut session, op);
            assert_eq!(session.ready_sub_state(), all, "{op:?} leaves flags");
        }
        // DETACH clears `attached` and the ack: exported and
        // tagged stand, and the export still enables a
        // re-attach (whose send alone does not restore the ack).
        let detached = VbReadySubState {
            attached: false,
            attach_acknowledged: false,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let attached_unacked = VbReadySubState {
            attached: true,
            attach_acknowledged: false,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(
            session.ready_sub_state(),
            detached,
            "Detach clears attached and the ack"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "re-attach on the standing export, no new Export"
        );
        assert_eq!(
            session.ready_sub_state(),
            attached_unacked,
            "re-Attach send alone does not restore the ack"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached, "DetachAck clears attached");
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_eq!(session.ready_sub_state(), all, "re-attach after DetachAck");
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(session.ready_sub_state(), all, "second HELLO leaves flags");
        assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(session.ready_sub_state(), all, "non-HELLO leaves flags");
    }

    #[test]
    fn dispatch_sub_state_flags_never_settable_pre_hello_or_closed() {
        // Every flag op dispatched pre-HELLO refuses bad-state and
        // sets nothing; the later HELLO still enters Ready with
        // clear flags. The same ops in Closed refuse terminally
        // and set nothing either.
        let flag_ops = [
            VbDispatchOp::Attach,
            VbDispatchOp::AttachAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
            VbDispatchOp::FuncReq { request_id: 1 },
            VbDispatchOp::FuncResp { request_id: 1 },
        ];
        let mut session = VbSession::new();
        for op in flag_ops {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
        }
        let _ = session.on_hello(VbHello::new(1, 1, 0));
        assert!(session.is_ready());
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert!(session.ready_sub_state().is_clear());
        // Closed the same way: set every flag (export before
        // attach, wave 13; AttachAck before FuncReq, wave 14),
        // close, then no dispatch can set anything again.
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 1 });
        assert!(!session.ready_sub_state().is_clear());
        assert_eq!(session.close(), VbSessionEvent::Closed);
        for op in flag_ops {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} in Closed"
            );
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        }
    }

    #[test]
    fn dispatch_sub_state_flags_cleared_on_bye_and_on_close() {
        // Leaving Ready by either close path clears the flags:
        // BYE clears them into AwaitingByeAck (and the confirm
        // keeps them clear into Closed); close() from Ready with
        // flags set clears them at once. A version-refused HELLO
        // session likewise holds no flags.
        let all = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut session = ready_session();
        for op in [
            VbDispatchOp::ExportAck,
            VbDispatchOp::AttachAck,
            VbDispatchOp::FuncReq { request_id: 9 },
        ] {
            let _ = dispatch(&mut session, op);
        }
        assert_eq!(session.ready_sub_state(), all);
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
        assert!(session.is_closed());
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);

        let mut closed = ready_session();
        let _ = dispatch(&mut closed, VbDispatchOp::Export);
        let _ = dispatch(&mut closed, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut closed, VbDispatchOp::FuncReq { request_id: 9 });
        assert_eq!(closed.ready_sub_state(), all);
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_eq!(closed.ready_sub_state(), VbReadySubState::EMPTY);

        let mut refused = VbSession::new();
        let _ = refused.on_hello(VbHello::new(0, 0, u32::MAX));
        assert!(refused.is_closed());
        assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
    }

    // ── Attach/export ordering + detach clearing (wave 13) ──

    #[test]
    fn dispatch_attach_before_export_refused_bad_state() {
        // The ordering gate: in fresh Ready both attach kinds
        // refuse bad-state (the contract's legal-op/illegal-
        // state code) and set nothing; either export kind
        // satisfies the gate; the refusal disturbs neither
        // outstanding table. State is still checked first:
        // pre-HELLO the same refusal arrives on state alone.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        assert_eq!(VB_ERR_BAD_STATE, 5);
        for blocked in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let mut session = ready_session();
            // Wave 14: a FuncReq here would itself refuse the
            // gate (no AttachAck yet), so only the liveness
            // slot can be outstanding pre-export; the FUNC
            // table is asserted untouched-empty below.
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            assert_eq!(
                dispatch(&mut session, blocked),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{blocked:?} before any export"
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState::EMPTY,
                "refused attach sets no flag"
            );
            assert_eq!(
                session.func_correlation(),
                VbFuncCorrelation::EMPTY,
                "FUNC table untouched"
            );
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "liveness slot untouched"
            );
            // An Export dispatch opens the gate for both kinds.
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            assert_eq!(
                dispatch(&mut session, blocked),
                Ok(VbDispatchEvent::Accepted {
                    op: blocked,
                    negotiated: granted,
                }),
                "{blocked:?} after Export"
            );
            assert!(session.ready_sub_state().attached);
            // Wave 14: only the ACK kind sets the ack flag.
            assert_eq!(
                session.ready_sub_state().attach_acknowledged,
                blocked == VbDispatchOp::AttachAck,
                "{blocked:?} ack flag"
            );
        }
        // ExportAck alone also satisfies the gate (the flag is
        // what gates, whichever export kind set it).
        let mut ack_first = ready_session();
        let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
        assert_eq!(
            dispatch(&mut ack_first, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );
        assert_eq!(
            ack_first.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: false,
                export_id: 1,
            }
        );
        // Pre-HELLO the attach pair refuses on state alone,
        // same variant and code, and the later HELLO still
        // enters Ready unexported (the refusal set nothing).
        let mut pre = VbSession::new();
        for blocked in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            assert_eq!(
                dispatch(&mut pre, blocked),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                })
            );
        }
        let _ = pre.on_hello(VbHello::new(1, 1, 0));
        assert!(pre.is_ready());
        assert_eq!(pre.ready_sub_state(), VbReadySubState::EMPTY);
    }

    #[test]
    fn dispatch_detach_clears_attached_and_forgets_correlation() {
        // Detach clearing: accepted Detach/DetachAck clear
        // `attached` and (wave 14) `attach_acknowledged` —
        // `exported` stands (no un-export op exists), `tagged`
        // stands, and (wave 23) outstanding FuncReq/Ping
        // entries are forgotten; a re-attach needs no new
        // export. A
        // detach with nothing attached (never attached, or
        // exported-but-unattached) is an idempotent accepted
        // clear, never a refusal.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let exported_only = VbReadySubState {
            attached: false,
            attach_acknowledged: false,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), exported_only);
        assert!(
            !session.is_func_request_outstanding(7),
            "detach forgets the FUNC table (wave 23)"
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None, "detach forgets the ping");
        // Second detach in a row: still accepted, still clear.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), exported_only);
        // Fresh session: detach before any attach/export at all.
        let mut fresh = ready_session();
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut fresh, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} with nothing attached"
            );
            assert_eq!(fresh.ready_sub_state(), VbReadySubState::EMPTY);
            assert!(fresh.is_ready());
        }
        // And the gate still holds after a detach cycle on a
        // never-exported session: clearing attached does not
        // fabricate an export.
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Attach),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
    }

    // ── FUNC_REQ before ATTACH_ACK gate (wave 14) ──

    #[test]
    fn dispatch_func_req_before_attach_ack_refused_bad_state() {
        // The §6 gate: in Ready a `FuncReq` requires the
        // attach-acknowledged flag, set ONLY by an accepted
        // `AttachAck` (not by an `Attach` send, not by either
        // export) and cleared by the detach pair. Before it,
        // `FuncReq` refuses `BadState{VB_ERR_BAD_STATE}` (the
        // wave-13 attach gate's refusal) with state, flags,
        // FUNC table and ping slot untouched — checked before
        // the correlation identity, so even the reserved tag
        // and a duplicate id refuse plain bad-state pre-ACK.
        // `FuncResp` carries no ack gate (§6 names only
        // `FUNC_REQ`): unmatched it refuses unknown-request,
        // and (wave 23) a response to a request recorded while
        // acked refuses unknown-request after a detach, which
        // forgets the outstanding entry.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_OP_FUNC_REQ, 0x0001);
        assert_eq!(VB_OP_ATTACH_ACK, 0x0006);
        let refused = Err(VbDispatchError::BadState {
            code: VB_ERR_BAD_STATE,
        });

        // Fresh Ready (ping outstanding): refused, nothing moves.
        // The symmetric FuncResp cell: unknown-request, no gate.
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "FuncResp has no ack gate: correlation decides"
        );
        for request_id in [7u32, VB_TAG_NONE] {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id }),
                refused,
                "FuncReq{{request_id: {request_id}}} before any AttachAck"
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "ping slot untouched by the gate refusal"
            );
        }
        // Export alone, then Attach alone: still unacknowledged.
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            refused,
            "Export does not set the ack"
        );
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert!(session.ready_sub_state().attached);
        assert!(!session.ready_sub_state().attach_acknowledged);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            refused,
            "Attach send does not set the ack"
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        // AttachAck alone (of the attach pair) opens the gate.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );
        assert!(session.ready_sub_state().attach_acknowledged);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "FuncReq after AttachAck"
        );
        assert!(session.is_func_request_outstanding(7));

        // Detach clears the ack (exported/tagged stand, the
        // outstanding entry and ping are forgotten — wave 23):
        // new requests refuse the gate again, the late
        // in-flight response refuses unknown-request, and a
        // fresh AttachAck on the standing export re-opens the
        // gate with the same id fresh.
        let _ = dispatch(&mut session, VbDispatchOp::Detach);
        assert!(!session.ready_sub_state().attach_acknowledged);
        assert!(!session.ready_sub_state().attached);
        for request_id in [9u32, 7] {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id }),
                refused,
                "FuncReq{{request_id: {request_id}}} after Detach"
            );
            assert!(
                !session.is_func_request_outstanding(7),
                "table forgotten at Detach, gate refusal records nothing"
            );
            assert_eq!(session.outstanding_ping(), None);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "late response after Detach forgot the entry"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            refused,
            "still unacknowledged after the late response"
        );
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "re-acknowledged on the standing export"
        );
        // Pre-HELLO the same refusal arrives on state alone.
        let mut pre = VbSession::new();
        assert_eq!(
            dispatch(&mut pre, VbDispatchOp::FuncReq { request_id: 7 }),
            refused
        );
        assert_eq!(pre.func_correlation(), VbFuncCorrelation::EMPTY);
    }

    // ── FUNC correlation pairing (wave 11) ──

    #[test]
    fn dispatch_func_correlation_req_resp_completes_and_clears_slot() {
        // Accepted FuncReq records its id; the matching FuncResp
        // completes it (event carries the id) and frees the slot.
        // A second FuncResp for the same id is a duplicate and
        // refuses unknown-request, as does a never-recorded id;
        // neither refusal disturbs the table or the flags.
        // Wave 14: the session is acknowledged first (the
        // gate's own cells are pinned in the next section).
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!session.is_func_request_outstanding(7));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(session.func_correlation().len(), 1);
        assert!(!session.func_correlation().is_empty());
        assert_eq!(
            session.state(),
            VbSessionState::Ready {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 99 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 99,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            })
        );
        assert!(!session.is_func_request_outstanding(7));
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(session.is_ready());
        assert!(session.ready_sub_state().tagged);
        // Duplicate response: the completed id matches nothing now.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        // The freed slot is reusable under the same id.
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        assert!(session.is_func_request_outstanding(7));
    }

    #[test]
    fn dispatch_func_correlation_duplicate_and_invalid_ids_refused() {
        // Reusing an outstanding id on FuncReq is the contract's
        // tag-reuse case: refused bad-state, original entry intact.
        // The reserved tag value on FuncReq refuses bad-state too;
        // on FuncResp it matches nothing and refuses
        // unknown-request. Refusals record nothing.
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(session.func_correlation().len(), 1);
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 0 }),
            Err(VbDispatchError::InvalidRequestId {
                request_id: VB_TAG_NONE,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(VB_TAG_NONE, 0);
        assert_eq!(session.func_correlation().len(), 1);
        assert!(!session.is_func_request_outstanding(0));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 0 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 0,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert!(session.is_func_request_outstanding(7));
        assert!(session.is_ready());
    }

    #[test]
    fn dispatch_func_correlation_table_full_fails_closed_without_eviction() {
        // The cap is 8: the ninth distinct id refuses
        // inflight-full and the oldest entry is still there —
        // fail-closed, never a silent eviction. Precedence on a
        // full table: a duplicate id refuses duplicate (checked
        // before fullness). Completing one entry frees room for
        // the previously refused id.
        assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        for id in 1..=8u32 {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::FuncReq { request_id: id },
                    negotiated: granted,
                }),
                "fill id {id}"
            );
        }
        assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 }),
            Err(VbDispatchError::InflightFull {
                request_id: 9,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(session.func_correlation().len(), 8);
        for id in 1..=8u32 {
            assert!(session.is_func_request_outstanding(id), "id {id} survived");
        }
        assert!(!session.is_func_request_outstanding(9));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 1 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 1,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 1 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 1,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 9 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(9));
        assert_eq!(session.func_correlation().len(), 8);
    }

    #[test]
    fn dispatch_func_correlation_cleared_on_bye_and_close() {
        // Pre-HELLO FuncReq records nothing (state checked
        // first). BYE clears the table as it lands in
        // AwaitingByeAck; there a FuncResp refuses bad-state on
        // state alone, not unknown-request. The BYE_ACK confirm
        // and close() alike leave the table empty in Closed.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut pre = VbSession::new();
        assert_eq!(
            dispatch(&mut pre, VbDispatchOp::FuncReq { request_id: 5 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(pre.func_correlation(), VbFuncCorrelation::EMPTY);
        let _ = pre.on_hello(VbHello::new(1, 1, 0));
        assert!(pre.is_ready());
        assert_eq!(pre.func_correlation(), VbFuncCorrelation::EMPTY);

        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 1 });
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 2 });
        assert_eq!(session.func_correlation().len(), 2);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!session.is_func_request_outstanding(1));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 1 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);

        let mut closed = acked_ready_session();
        let _ = dispatch(&mut closed, VbDispatchOp::FuncReq { request_id: 3 });
        assert_eq!(closed.func_correlation().len(), 1);
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_eq!(closed.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!closed.is_func_request_outstanding(3));
    }

    // ── PING/PONG liveness pairing (wave 12) ──

    #[test]
    fn dispatch_ping_pong_pairing_completes_and_clears_slot() {
        // Accepted Ping records the tag + nonce pair; a Pong
        // matching both halves completes it (event carries the
        // pair) and frees the slot. Each half mismatched alone,
        // and a duplicate Pong after completion, refuse
        // unknown-request without disturbing the slot. Nonce 0
        // is admissible (the contract reserves no nonce value).
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 0 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 7, nonce: 0 },
                negotiated: granted,
            })
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 0 })
        );
        assert!(session.is_ready());
        assert!(session.ready_sub_state().is_clear(), "liveness sets no flag");
        // Wrong nonce, right tag: no match, slot intact.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 9 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        // Right nonce, wrong tag: no match, slot intact; the
        // refusal carries the Pong's own tag.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 8, nonce: 0 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 8,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 0 })
        );
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        // Both halves right: completes, slot freed.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 0 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 0,
                negotiated: granted,
            })
        );
        assert_eq!(session.outstanding_ping(), None);
        assert!(session.is_ready());
        assert!(session.ready_sub_state().is_clear());
        // Duplicate Pong: the completed pair matches nothing now.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 0 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        // The freed slot is reusable, also under the same tag.
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 });
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 42 })
        );
    }

    #[test]
    fn dispatch_ping_second_before_pong_refused_typed() {
        // Single slot: a second Ping before the Pong refuses
        // typed and never replaces the outstanding ping.
        // Precedence mirrors FuncReq — reserved tag first, then
        // outstanding tag, then slot-full: reusing the
        // outstanding tag refuses duplicate (the contract's
        // tag-reuse case under VB_ERR_BAD_STATE) whatever the
        // nonce; a fresh tag on the filled slot refuses
        // inflight-full; the reserved tag refuses invalid-id.
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 1 });
        let original = Some(VbPingOutstanding { tag: 7, nonce: 1 });
        assert_eq!(session.outstanding_ping(), original);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 1 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 2 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            }),
            "tag identity alone decides the duplicate refusal"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 8, nonce: 1 }),
            Err(VbDispatchError::InflightFull {
                request_id: 8,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 0, nonce: 1 }),
            Err(VbDispatchError::InvalidRequestId {
                request_id: VB_TAG_NONE,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_TAG_NONE, 0);
        // Nothing recorded, nothing replaced: the original ping
        // is still the one a matching Pong completes.
        assert_eq!(session.outstanding_ping(), original);
        assert!(session.is_ready());
        assert!(session.ready_sub_state().is_clear());
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 1 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 1,
                negotiated: VbHelloNegotiated {
                    version: 1,
                    features: 0,
                },
            })
        );
        // Reserved-tag Pong matches nothing (never outstanding).
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 0, nonce: 1 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 0,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
    }

    #[test]
    fn dispatch_ping_cleared_on_bye_and_close() {
        // Pre-HELLO Ping records nothing (state checked first).
        // BYE with a ping outstanding still lands in
        // AwaitingByeAck; the slot is cleared with the move, so
        // a Pong there refuses bad-state on state alone, not
        // unknown-request. The BYE_ACK confirm and close()
        // alike leave no ping outstanding in Closed.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut pre = VbSession::new();
        assert_eq!(
            dispatch(&mut pre, VbDispatchOp::Ping { tag: 5, nonce: 6 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(pre.outstanding_ping(), None);
        let _ = pre.on_hello(VbHello::new(1, 1, 0));
        assert!(pre.is_ready());
        assert_eq!(pre.outstanding_ping(), None);

        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 5, nonce: 6 });
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 6 })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 5, nonce: 6 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "state-first in AwaitingByeAck, not unknown-request"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 5, nonce: 6 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.outstanding_ping(), None);

        let mut closed = ready_session();
        let _ = dispatch(&mut closed, VbDispatchOp::Ping { tag: 9, nonce: 9 });
        assert!(closed.outstanding_ping().is_some());
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_eq!(closed.outstanding_ping(), None);
    }

    // ── Sub-state clearing completeness (wave 15 audit) ──

    /// Ready with every beside-state dirty (wave-15 audit
    /// fixture): all four presence flags set, two FUNC ids
    /// outstanding, one ping outstanding — the exact state
    /// every Ready exit must erase.
    fn dirty_ready_session() -> VbSession {
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 8 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_dirty_beside_states(&session);
        session
    }

    /// All three beside-states erased: the held value in every
    /// non-`Ready` state and on entering `Ready`.
    fn assert_beside_states_empty(session: &VbSession) {
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
    }

    /// The dirty fixture's exact beside-state triple.
    fn assert_dirty_beside_states(session: &VbSession) {
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        assert!(session.is_func_request_outstanding(7));
        assert!(session.is_func_request_outstanding(8));
        assert_eq!(session.func_correlation().len(), 2);
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );
    }

    #[test]
    fn ready_exits_clear_every_beside_state_and_closed_never_reenters() {
        // Wave-15 audit, exit side: a session carrying every
        // flag, two outstanding FUNC ids and an outstanding
        // ping must hold all three beside-states erased after
        // BYE, after the BYE_ACK confirm, and after close()
        // from either state — and `Closed` must never re-enter
        // `Ready` by HELLO, non-HELLO, dispatch or close
        // (session reuse after BYE_ACK/close revives nothing).
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };

        // BYE exit into AwaitingByeAck, refused re-entry
        // attempts there, then the BYE_ACK confirm to Closed.
        let mut session = dirty_ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        for hello in [VbHello::new(1, 1, 0), VbHello::new(0, 0, 0)] {
            // State is checked first even here: a refusing
            // window in AwaitingByeAck is bad-state, never a
            // version refusal into Closed.
            assert_eq!(
                session.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                }
            );
            assert_eq!(session.state(), awaiting);
            assert_beside_states_empty(&session);
        }
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(session.state(), awaiting);
        assert_beside_states_empty(&session);
        let mut refused = 0u32;
        for op in VbDispatchOp::ALL {
            if op == VbDispatchOp::ByeAck {
                continue;
            }
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} while awaiting BYE_ACK (duplicate BYE included)"
            );
            assert_eq!(session.state(), awaiting);
            assert_eq!(session.negotiated(), Some(granted));
            assert_beside_states_empty(&session);
            refused += 1;
        }
        assert_eq!(refused, 13);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert!(session.is_closed());
        assert_beside_states_empty(&session);
        // BYE_ACK -> Closed -> new HELLO: reuse revives
        // neither Ready nor any beside-state.
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} in Closed after BYE_ACK"
            );
            assert_eq!(session.state(), VbSessionState::Closed);
            assert_beside_states_empty(&session);
        }
        assert_eq!(session.close(), VbSessionEvent::Closed);
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_beside_states_empty(&session);

        // close() exit directly from Ready: same erasure,
        // same terminal reuse refusal.
        let mut closed = dirty_ready_session();
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_eq!(closed.state(), VbSessionState::Closed);
        assert_eq!(closed.negotiated(), None);
        assert_beside_states_empty(&closed);
        assert_eq!(
            closed.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_eq!(closed.on_non_hello(), VbSessionEvent::Closed);
        assert_beside_states_empty(&closed);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} in Closed after close() from Ready"
            );
            assert_beside_states_empty(&closed);
        }
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert_beside_states_empty(&closed);

        // close() exit from AwaitingByeAck: BYE already
        // erased; close keeps the erasure and the late
        // confirm refuses terminally, never accepting.
        let mut awaiting_close = dirty_ready_session();
        let _ = dispatch(&mut awaiting_close, VbDispatchOp::Bye);
        assert_eq!(awaiting_close.state(), awaiting);
        assert_beside_states_empty(&awaiting_close);
        assert_eq!(awaiting_close.close(), VbSessionEvent::Closed);
        assert_eq!(awaiting_close.state(), VbSessionState::Closed);
        assert_eq!(awaiting_close.negotiated(), None);
        assert_beside_states_empty(&awaiting_close);
        assert_eq!(
            dispatch(&mut awaiting_close, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            awaiting_close.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_beside_states_empty(&awaiting_close);
    }

    #[test]
    fn every_ready_entry_starts_fresh_and_refused_arrivals_preserve_ready() {
        // Wave-15 audit, entry side: the only Ready entry (an
        // accepted first HELLO) starts with all three
        // beside-states fresh however the session got there,
        // and the arrivals that do NOT leave Ready — a refused
        // second HELLO, unclassified non-HELLO traffic, a
        // stray BYE_ACK — preserve a dirty Ready exactly. The
        // detach pair's ack clearing (waves 13–14, pinned
        // above) is the one in-Ready erasure and stands apart.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };

        // Public entry: pre-HELLO attempts (every dispatch
        // kind, unclassified traffic) dirty nothing, and the
        // first accepted HELLO enters Ready erased.
        let mut session = VbSession::new();
        assert_beside_states_empty(&session);
        for op in VbDispatchOp::ALL {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
            assert_beside_states_empty(&session);
        }
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_beside_states_empty(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert!(session.is_ready());
        assert_beside_states_empty(&session);

        // White-box entry arms: even a forged dirty
        // AwaitingHello (unreachable through the public API,
        // where `new()` is the only constructor and starts
        // erased) enters Ready — or refuses into Closed —
        // erased: the reset lives in the `on_hello` arms, not
        // only in `new()`.
        let mut forged_ok = dirty_ready_session();
        forged_ok.state = VbSessionState::AwaitingHello;
        assert_eq!(
            forged_ok.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert!(forged_ok.is_ready());
        assert_beside_states_empty(&forged_ok);

        let mut forged_err = dirty_ready_session();
        forged_err.state = VbSessionState::AwaitingHello;
        assert_eq!(
            forged_err.on_hello(VbHello::new(0, 0, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerBelowMin,
                code: VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(forged_err.is_closed());
        assert_beside_states_empty(&forged_err);

        // White-box confirm arm: a forged dirty
        // AwaitingByeAck (the public BYE row erases before
        // landing there) still closes erased on BYE_ACK — the
        // confirm arm resets independently of the BYE row.
        let mut forged_awaiting = dirty_ready_session();
        forged_awaiting.state = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        assert_eq!(
            dispatch(&mut forged_awaiting, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(forged_awaiting.is_closed());
        assert_beside_states_empty(&forged_awaiting);

        // Contrast — non-exits preserve: a refused second
        // HELLO (negotiating and refusing windows alike:
        // state first, no renegotiation), non-HELLO traffic,
        // a stray BYE_ACK with no BYE outstanding, and the
        // flag-free Err/HELLO_ACK kinds leave a dirty Ready
        // exactly dirty.
        let mut ready = dirty_ready_session();
        for hello in [VbHello::new(1, 1, u32::MAX), VbHello::new(0, 0, 0)] {
            assert_eq!(
                ready.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                }
            );
            assert!(ready.is_ready());
            assert_eq!(ready.negotiated(), Some(granted));
            assert_dirty_beside_states(&ready);
        }
        assert_eq!(ready.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_dirty_beside_states(&ready);
        for op in [
            VbDispatchOp::ByeAck,
            VbDispatchOp::Err,
            VbDispatchOp::HelloAck,
        ] {
            assert_eq!(
                dispatch(&mut ready, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} stray in Ready is no exit"
            );
            assert!(ready.is_ready());
            assert_dirty_beside_states(&ready);
        }

        // Version-refused entry: Closed holding nothing, and
        // a later perfect HELLO cannot reopen it into a
        // revived Ready.
        let mut refused = VbSession::new();
        assert_eq!(
            refused.on_hello(VbHello::new(2, 2, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerAboveMax,
                code: VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(refused.is_closed());
        assert_eq!(refused.negotiated(), None);
        assert_beside_states_empty(&refused);
        assert_eq!(
            refused.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_beside_states_empty(&refused);
    }

    // ── export_id mint (wave 16) ──

    #[test]
    fn dispatch_export_id_mints_once_stable_through_detach_and_clears_on_exit() {
        // Wave-16 value skeleton: `export_id` starts at `0`
        // (none), the first accepted Export OR ExportAck
        // mints the session-local counter's first value (`1`),
        // re-export while already exported does NOT remint
        // (id stable), the detach pair leaves the minted id
        // standing with `exported` (wave-13 decision mirrored),
        // and every Ready exit — BYE, the BYE_ACK confirm,
        // close(), and the version-refusal entry into Closed —
        // resets it to `0` with EMPTY (wave-15 paths). The
        // value is skeleton-local: no payload or event carries
        // it, so only the held sub-state is asserted.
        assert_eq!(VbReadySubState::EMPTY.export_id, 0);
        assert!(VbReadySubState::EMPTY.is_clear());

        // Mint-once via Export, stability across the other
        // export kind and repeated re-export.
        let mut session = ready_session();
        assert_eq!(session.ready_sub_state().export_id, 0);
        assert!(!session.ready_sub_state().exported);
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(session.ready_sub_state().export_id, 1, "first Export mints 1");
        assert!(session.ready_sub_state().exported);
        assert!(!session.ready_sub_state().is_clear());
        for op in [
            VbDispatchOp::ExportAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
        ] {
            let _ = dispatch(&mut session, op);
            assert_eq!(
                session.ready_sub_state().export_id, 1,
                "{op:?} while already exported does not remint"
            );
        }
        // Detach pair leaves the minted id standing.
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert_eq!(session.ready_sub_state().export_id, 1);
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let _ = dispatch(&mut session, op);
            assert_eq!(
                session.ready_sub_state().export_id, 1,
                "{op:?} leaves the minted id standing"
            );
            assert!(session.ready_sub_state().exported);
            assert!(!session.ready_sub_state().attached);
        }
        // Non-exit arrivals preserve the minted id exactly.
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_eq!(session.ready_sub_state().export_id, 1, "second HELLO preserves");
        assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(session.ready_sub_state().export_id, 1, "non-HELLO preserves");
        // BYE exit clears to 0 with EMPTY; the confirm keeps 0.
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(session.ready_sub_state().export_id, 0, "BYE clears the id");
        let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
        assert!(session.is_closed());
        assert_eq!(session.ready_sub_state().export_id, 0, "BYE_ACK keeps 0");

        // Mint-once via ExportAck first (either kind mints).
        let mut ack_first = ready_session();
        let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
        assert_eq!(ack_first.ready_sub_state().export_id, 1, "first ExportAck mints 1");
        let _ = dispatch(&mut ack_first, VbDispatchOp::Export);
        assert_eq!(ack_first.ready_sub_state().export_id, 1, "then Export does not remint");
        // close() exit from Ready clears to 0.
        assert_eq!(ack_first.close(), VbSessionEvent::Closed);
        assert_eq!(ack_first.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(ack_first.ready_sub_state().export_id, 0, "close clears the id");

        // Nothing mints pre-HELLO, on a refused attach, or on
        // a detach with nothing exported; the refused attach
        // still refuses after such a detach.
        let mut pre = VbSession::new();
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut pre, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} pre-HELLO"
            );
            assert_eq!(pre.ready_sub_state().export_id, 0, "pre-HELLO mints nothing");
        }
        let _ = pre.on_hello(VbHello::new(1, 1, 0));
        assert!(pre.is_ready());
        assert_eq!(pre.ready_sub_state().export_id, 0, "Ready entry starts at 0");
        assert_eq!(
            dispatch(&mut pre, VbDispatchOp::Attach),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(pre.ready_sub_state().export_id, 0, "refused attach mints nothing");
        let _ = dispatch(&mut pre, VbDispatchOp::Detach);
        assert_eq!(pre.ready_sub_state().export_id, 0, "bare detach fabricates no id");

        // Version-refusal entry holds no id, and a later
        // perfect HELLO cannot reopen it into a minted Ready.
        let mut refused = VbSession::new();
        assert_eq!(
            refused.on_hello(VbHello::new(0, 0, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerBelowMin,
                code: VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(refused.is_closed());
        assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(refused.ready_sub_state().export_id, 0);
    }

    // ── export_id accessor (wave 17) ──

    #[test]
    fn session_export_id_accessor_reports_minted_value_only_in_ready() {
        // Wave-17 accessor surface over the wave-16 mint:
        // `VbSession::export_id` reports the held sub-state
        // value in `Ready` (`0` pre-export, the minted `1`
        // after the first accepted `Export` or `ExportAck`,
        // stable through re-export and detach/re-attach) and
        // `0` in every other state (`AwaitingHello`,
        // `AwaitingByeAck` after BYE, and `Closed` by BYE_ACK,
        // close or version refusal). No sub-state literal
        // changes: the accessor only reads the wave-16 value.
        let mut fresh = VbSession::new();
        assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
        assert_eq!(fresh.export_id(), 0, "AwaitingHello reports 0");
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Export),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            fresh.export_id(),
            0,
            "refused pre-HELLO Export: accessor still 0"
        );

        let mut session = ready_session();
        assert!(session.is_ready());
        assert_eq!(session.export_id(), 0, "Ready pre-export reports 0");
        assert_eq!(session.export_id(), session.ready_sub_state().export_id);
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(session.export_id(), 1, "first Export mints 1 via accessor");
        assert_eq!(session.export_id(), session.ready_sub_state().export_id);
        let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
        assert_eq!(session.export_id(), 1, "re-export does not remint via accessor");
        // Stable through detach and re-attach.
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert_eq!(session.export_id(), 1, "Attach preserves the accessor value");
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let _ = dispatch(&mut session, op);
            assert_eq!(
                session.export_id(),
                1,
                "{op:?} leaves the accessor value standing"
            );
            assert!(session.ready_sub_state().exported);
            assert!(!session.ready_sub_state().attached);
        }
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert!(session.ready_sub_state().attached);
        assert_eq!(session.export_id(), 1, "re-Attach preserves the accessor value");
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_eq!(session.export_id(), 1, "re-AttachAck preserves the accessor value");
        // Borrowed read (the `&self` receiver) agrees.
        let borrowed: &VbSession = &session;
        assert_eq!(borrowed.export_id(), 1, "borrowed accessor read agrees");
        // BYE leaves Ready: AwaitingByeAck reports 0; the
        // BYE_ACK confirm closes at 0.
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.export_id(), 0, "AwaitingByeAck after BYE reports 0");
        let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
        assert!(session.is_closed());
        assert_eq!(session.export_id(), 0, "Closed after BYE_ACK reports 0");

        // ExportAck first also mints 1 via the accessor;
        // close() from Ready clears it to 0.
        let mut ack_first = ready_session();
        let _ = dispatch(&mut ack_first, VbDispatchOp::ExportAck);
        assert_eq!(ack_first.export_id(), 1, "first ExportAck mints 1 via accessor");
        let _ = dispatch(&mut ack_first, VbDispatchOp::Export);
        assert_eq!(ack_first.export_id(), 1, "then Export does not remint via accessor");
        assert_eq!(ack_first.close(), VbSessionEvent::Closed);
        assert!(ack_first.is_closed());
        assert_eq!(ack_first.export_id(), 0, "Closed after close reports 0");

        // Version-refusal entry is Closed at 0, and a later
        // perfect HELLO cannot reopen it into a minted Ready.
        let mut refused = VbSession::new();
        assert_eq!(
            refused.on_hello(VbHello::new(0, 0, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerBelowMin,
                code: VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert!(refused.is_closed());
        assert_eq!(refused.export_id(), 0, "version-refused Closed reports 0");
        assert_eq!(refused.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::Closed);
        assert_eq!(refused.export_id(), 0, "Closed never reopens into a minted id");
    }

    // ── export_id accessor transition grid (wave 18) ──

    /// Grid invariant (wave 18): the accessor reports the held
    /// sub-state `export_id` in `Ready` and `0` outside it. The
    /// outside-`Ready` leg also pins the held sub-state at
    /// [`VbReadySubState::EMPTY`], so a stale held value cannot
    /// hide behind the accessor's `0` gate.
    fn assert_export_grid_invariant(session: &VbSession, state: &str, op: &str, step: usize) {
        if session.is_ready() {
            assert_eq!(
                session.export_id(),
                session.ready_sub_state().export_id,
                "{state} after {op} step {step}: Ready accessor must equal held export_id"
            );
        } else {
            assert_eq!(
                session.export_id(),
                0,
                "{state} after {op} step {step}: non-Ready accessor must be 0"
            );
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState::EMPTY,
                "{state} after {op} step {step}: non-Ready sub-state must be EMPTY"
            );
        }
    }

    fn grid_awaiting_hello() -> VbSession {
        VbSession::new()
    }

    fn grid_ready_empty() -> VbSession {
        ready_session()
    }

    fn grid_ready_exported() -> VbSession {
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        session
    }

    fn grid_ready_acked() -> VbSession {
        acked_ready_session()
    }

    /// Strongest `AwaitingByeAck` origin: BYE dispatched after a
    /// mint, so the pre-exit held id was `1`.
    fn grid_awaiting_bye_ack() -> VbSession {
        let mut session = grid_ready_exported();
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        session
    }

    /// Strongest `Closed` origin: `close()` after a mint, so the
    /// pre-exit held id was `1`.
    fn grid_closed() -> VbSession {
        let mut session = grid_ready_exported();
        let _ = session.close();
        session
    }

    fn grid_op_hello_good(session: &mut VbSession) {
        let _ = session.on_hello(VbHello::new(1, 1, 0));
    }

    fn grid_op_hello_refused(session: &mut VbSession) {
        let _ = session.on_hello(VbHello::new(0, 0, 0));
    }

    fn grid_op_non_hello(session: &mut VbSession) {
        let _ = session.on_non_hello();
    }

    fn grid_op_close(session: &mut VbSession) {
        let _ = session.close();
    }

    /// The four non-dispatch transitions of the grid.
    const GRID_TRANSITIONS: [(&str, fn(&mut VbSession)); 4] = [
        ("hello-good", grid_op_hello_good),
        ("hello-refused", grid_op_hello_refused),
        ("non-hello", grid_op_non_hello),
        ("close", grid_op_close),
    ];

    #[test]
    fn export_id_accessor_transition_grid_agrees_with_substate() {
        // Wave-18 exhaustive grid for the wave-17 accessor: from
        // each reachable state, apply every transition op and
        // every dispatch op (plus multi-step dispatch sequences)
        // on a fresh copy and assert the grid invariant after
        // every single application. Reachable states: awaiting
        // HELLO, `Ready` empty, `Ready` exported, `Ready`
        // attach-acknowledged, awaiting the BYE confirm, and
        // `Closed` (strongest origins for the last two: exited
        // from a minted `Ready`, held id `1` before the exit).
        let states: [(&str, fn() -> VbSession, u64); 6] = [
            ("AwaitingHello", grid_awaiting_hello, 0),
            ("ReadyEmpty", grid_ready_empty, 0),
            ("ReadyExported", grid_ready_exported, 1),
            ("ReadyAcked", grid_ready_acked, 1),
            ("AwaitingByeAck", grid_awaiting_bye_ack, 0),
            ("Closed", grid_closed, 0),
        ];
        // Multi-step dispatch sequences, checked after each step:
        // the export family (mint-once stability), detach then
        // re-attach on both ACK flavours, a completing liveness
        // pair and a completing FUNC pair (the latter two accept
        // only from the states whose gates they satisfy; the
        // invariant must hold on the refused cells too).
        let sequences: [(&str, &[VbDispatchOp]); 5] = [
            (
                "export-family",
                &[
                    VbDispatchOp::Export,
                    VbDispatchOp::ExportAck,
                    VbDispatchOp::Export,
                ],
            ),
            (
                "detach-reattach",
                &[VbDispatchOp::Detach, VbDispatchOp::Attach],
            ),
            (
                "detachack-reattachack",
                &[VbDispatchOp::DetachAck, VbDispatchOp::AttachAck],
            ),
            (
                "ping-pong",
                &[
                    VbDispatchOp::Ping { tag: 7, nonce: 42 },
                    VbDispatchOp::Pong { tag: 7, nonce: 42 },
                ],
            ),
            (
                "func-req-resp",
                &[
                    VbDispatchOp::FuncReq { request_id: 7 },
                    VbDispatchOp::FuncResp { request_id: 7 },
                ],
            ),
        ];

        let mut cells = 0u64;
        for (state_name, build, want_pre) in states {
            // Pre-op pin: builder state and accessor agree exactly.
            let pre = build();
            assert_export_grid_invariant(&pre, state_name, "pre-op", 0);
            assert_eq!(pre.export_id(), want_pre, "{state_name} pre-op accessor");

            // Non-dispatch transitions on a fresh copy each.
            for (op_name, apply) in GRID_TRANSITIONS {
                let mut session = build();
                apply(&mut session);
                assert_export_grid_invariant(&session, state_name, op_name, 0);
                cells += 1;
            }

            // Every dispatchable op kind on a fresh copy each.
            for (index, op) in VbDispatchOp::ALL.iter().enumerate() {
                let mut session = build();
                let _ = dispatch(&mut session, *op);
                assert_export_grid_invariant(&session, state_name, "dispatch", index);
                cells += 1;
            }

            // Multi-step sequences, invariant after every step.
            for (seq_name, steps) in sequences {
                let mut session = build();
                for (step, op) in steps.iter().enumerate() {
                    let _ = dispatch(&mut session, *op);
                    assert_export_grid_invariant(&session, state_name, seq_name, step);
                }
                cells += 1;
            }
        }
        // 6 states x (4 transitions + 14 dispatch ops + 5 sequences).
        assert_eq!(cells, 6 * (4 + 14 + 5));

        // Exact-value spot pins (independent of the invariant: a
        // remint or fabrication would move both readings together
        // and pass the invariant, so the minted cells pin `1`).
        let mut session = grid_ready_empty();
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(
            session.export_id(),
            1,
            "ReadyEmpty + Export mints exactly 1"
        );
        assert_eq!(session.ready_sub_state().export_id, 1);
        let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
        assert_eq!(session.export_id(), 1, "re-export mints nothing new");

        let mut session = grid_ready_empty();
        let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
        assert_eq!(
            session.export_id(),
            1,
            "ReadyEmpty + ExportAck mints exactly 1"
        );

        let mut session = grid_ready_exported();
        let _ = dispatch(&mut session, VbDispatchOp::Detach);
        assert_eq!(
            session.export_id(),
            1,
            "detach leaves the minted id standing"
        );
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert_eq!(
            session.export_id(),
            1,
            "re-attach leaves the minted id standing"
        );

        let mut session = grid_ready_acked();
        assert!(dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }).is_ok());
        assert_eq!(
            session.export_id(),
            1,
            "accepted FuncReq preserves the minted id"
        );

        let mut session = grid_ready_exported();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 });
        assert_eq!(session.export_id(), 1, "Ping preserves the minted id");
        let _ = dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 });
        assert_eq!(session.export_id(), 1, "Pong preserves the minted id");

        let mut session = grid_awaiting_hello();
        grid_op_hello_good(&mut session);
        assert!(session.is_ready());
        assert_eq!(session.export_id(), 0, "entering Ready starts at 0");

        let mut session = grid_ready_exported();
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.export_id(), 0, "BYE exit drops the accessor to 0");
    }

    #[test]
    fn export_id_grid_covers_every_non_ready_entry_origin() {
        // The canonical grid exits `Ready` only via BYE (from a
        // minted session) and `close()` (from a minted session).
        // This companion grid runs the same op set from the
        // remaining non-`Ready` entry origins — BYE from an empty
        // `Ready`, and `Closed` by version refusal, by the BYE_ACK
        // confirm, by `close()` from `AwaitingHello`, and by
        // `close()` from `AwaitingByeAck` — so no entry path can
        // resurrect or retain an id the accessor would report.
        fn awaiting_bye_ack_from_empty() -> VbSession {
            let mut session = ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            session
        }
        fn closed_by_refusal() -> VbSession {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(0, 0, 0));
            session
        }
        fn closed_by_bye_ack() -> VbSession {
            let mut session = grid_ready_exported();
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
            session
        }
        fn closed_by_close_from_awaiting() -> VbSession {
            let mut session = VbSession::new();
            let _ = session.close();
            session
        }
        fn closed_by_close_from_bye_ack() -> VbSession {
            let mut session = grid_awaiting_bye_ack();
            let _ = session.close();
            session
        }

        let origins: [(&str, fn() -> VbSession); 5] = [
            ("AwaitingByeAckFromEmpty", awaiting_bye_ack_from_empty),
            ("ClosedByRefusal", closed_by_refusal),
            ("ClosedByByeAck", closed_by_bye_ack),
            ("ClosedByCloseFromAwaiting", closed_by_close_from_awaiting),
            ("ClosedByCloseFromByeAck", closed_by_close_from_bye_ack),
        ];

        let mut cells = 0u64;
        for (origin_name, build) in origins {
            let pre = build();
            assert!(!pre.is_ready(), "{origin_name} builder must be non-Ready");
            assert_export_grid_invariant(&pre, origin_name, "pre-op", 0);
            assert_eq!(pre.export_id(), 0, "{origin_name} pre-op accessor");
            for (op_name, apply) in GRID_TRANSITIONS {
                let mut session = build();
                apply(&mut session);
                assert_export_grid_invariant(&session, origin_name, op_name, 0);
                cells += 1;
            }
            for (index, op) in VbDispatchOp::ALL.iter().enumerate() {
                let mut session = build();
                let _ = dispatch(&mut session, *op);
                assert_export_grid_invariant(&session, origin_name, "dispatch", index);
                cells += 1;
            }
        }
        // 5 origins x (4 transitions + 14 dispatch ops).
        assert_eq!(cells, 5 * (4 + 14));
    }

    // ── Sub-state accessor agreement grid (wave 19) ──

    /// Grid invariant (wave 19): every beside-state accessor
    /// equals the held machine state, white-box. The three
    /// ungated accessors ([`VbSession::ready_sub_state`],
    /// [`VbSession::func_correlation`] /
    /// [`VbSession::is_func_request_outstanding`],
    /// [`VbSession::outstanding_ping`]) must return the held
    /// fields verbatim in every state; the gated
    /// [`VbSession::export_id`] must equal the held
    /// `export_id` in `Ready` and `0` outside it. The
    /// non-`Ready` leg also pins the held fields themselves
    /// at their empty values, so this helper is valid only
    /// for publicly reached states (forged dirty states are
    /// covered separately below).
    fn assert_substate_agreement(session: &VbSession, state: &str, op: &str, step: usize) {
        let held_sub = session.sub_state;
        let exposed_sub = session.ready_sub_state();
        assert_eq!(
            exposed_sub, held_sub,
            "{state} after {op} step {step}: ready_sub_state() must equal held sub_state"
        );
        assert_eq!(
            exposed_sub.attached, held_sub.attached,
            "{state} after {op} step {step}: attached field agreement"
        );
        assert_eq!(
            exposed_sub.attach_acknowledged, held_sub.attach_acknowledged,
            "{state} after {op} step {step}: attach_acknowledged field agreement"
        );
        assert_eq!(
            exposed_sub.exported, held_sub.exported,
            "{state} after {op} step {step}: exported field agreement"
        );
        assert_eq!(
            exposed_sub.tagged, held_sub.tagged,
            "{state} after {op} step {step}: tagged field agreement"
        );
        assert_eq!(
            exposed_sub.export_id, held_sub.export_id,
            "{state} after {op} step {step}: export_id field agreement"
        );
        let held_func = session.func_correlation;
        let exposed_func = session.func_correlation();
        assert_eq!(
            exposed_func, held_func,
            "{state} after {op} step {step}: func_correlation() must equal held table"
        );
        assert_eq!(
            exposed_func.len(),
            held_func.len(),
            "{state} after {op} step {step}: func table length agreement"
        );
        assert_eq!(
            exposed_func.is_empty(),
            held_func.is_empty(),
            "{state} after {op} step {step}: func table emptiness agreement"
        );
        for probe in [VB_TAG_NONE, 1, 3, 5, 7, 8, 9, 10, 20, 999] {
            assert_eq!(
                exposed_func.contains(probe),
                held_func.contains(probe),
                "{state} after {op} step {step}: contains({probe}) agreement"
            );
            assert_eq!(
                session.is_func_request_outstanding(probe),
                held_func.contains(probe),
                "{state} after {op} step {step}: is_func_request_outstanding({probe}) agreement"
            );
        }
        assert_eq!(
            session.outstanding_ping(),
            session.ping_outstanding,
            "{state} after {op} step {step}: outstanding_ping() must equal held slot"
        );
        if session.is_ready() {
            assert_eq!(
                session.export_id(),
                held_sub.export_id,
                "{state} after {op} step {step}: Ready export_id() must equal held export_id"
            );
        } else {
            assert_eq!(
                session.export_id(),
                0,
                "{state} after {op} step {step}: non-Ready export_id() must be 0"
            );
            assert_eq!(
                held_sub,
                VbReadySubState::EMPTY,
                "{state} after {op} step {step}: non-Ready held sub_state must be EMPTY"
            );
            assert_eq!(
                held_func,
                VbFuncCorrelation::EMPTY,
                "{state} after {op} step {step}: non-Ready held func table must be EMPTY"
            );
            assert_eq!(
                session.ping_outstanding, None,
                "{state} after {op} step {step}: non-Ready held ping slot must be None"
            );
        }
    }

    fn subgrid_ready_attached() -> VbSession {
        let mut session = grid_ready_exported();
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        session
    }

    fn subgrid_ready_acked_func() -> VbSession {
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        session
    }

    /// `tagged` set with no outstanding entry: the request
    /// completed, the flag stands.
    fn subgrid_ready_tagged_done() -> VbSession {
        let mut session = subgrid_ready_acked_func();
        let _ = dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 });
        session
    }

    /// Detach cleared the attachment and its acknowledgement;
    /// the outstanding FUNC entry is forgotten by the detach
    /// (wave 23: flags clear, exported/tagged stand).
    fn subgrid_ready_detached() -> VbSession {
        let mut session = subgrid_ready_acked_func();
        let _ = dispatch(&mut session, VbDispatchOp::Detach);
        session
    }

    /// Ping outstanding with a clear sub-state: the liveness
    /// pair sets no presence flag.
    fn subgrid_ready_ping_only() -> VbSession {
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 5, nonce: 6 });
        session
    }

    /// Strongest `AwaitingByeAck` origin: BYE from the dirty
    /// session, so every held field was non-empty pre-exit.
    fn subgrid_awaiting_bye_ack() -> VbSession {
        let mut session = dirty_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        session
    }

    /// Strongest `Closed` origin: `close()` from the dirty
    /// session, so every held field was non-empty pre-exit.
    fn subgrid_closed() -> VbSession {
        let mut session = dirty_ready_session();
        let _ = session.close();
        session
    }

    #[test]
    fn substate_accessor_grid_agrees_with_held_fields() {
        // Wave-19 exhaustive grid: from each reachable
        // sub-state, apply every transition op and every
        // dispatch op (plus multi-step dispatch sequences)
        // on a fresh copy and assert accessor-vs-held
        // agreement after every single application. Reachable
        // sub-states: awaiting HELLO; `Ready` empty, exported,
        // attached-not-acked, attach-acknowledged, acked with
        // a FUNC outstanding, acked with the FUNC completed
        // (`tagged` standing, table empty), detached with the
        // FUNC entry forgotten at detach, ping-only, and fully dirty;
        // awaiting the BYE confirm and `Closed` from the
        // dirty session (strongest origins).
        let states: [(&str, fn() -> VbSession); 12] = [
            ("AwaitingHello", grid_awaiting_hello),
            ("ReadyEmpty", grid_ready_empty),
            ("ReadyExported", grid_ready_exported),
            ("ReadyAttached", subgrid_ready_attached),
            ("ReadyAcked", grid_ready_acked),
            ("ReadyAckedFunc", subgrid_ready_acked_func),
            ("ReadyTaggedDone", subgrid_ready_tagged_done),
            ("ReadyDetached", subgrid_ready_detached),
            ("ReadyPingOnly", subgrid_ready_ping_only),
            ("ReadyDirty", dirty_ready_session),
            ("AwaitingByeAck", subgrid_awaiting_bye_ack),
            ("Closed", subgrid_closed),
        ];
        // Multi-step dispatch sequences, checked after each
        // step (accepted and refused steps alike): the export
        // family, the attach pair, detach cycles on both
        // flavours, FUNC and ping pairs with their refusal
        // steps (duplicate, wrong nonce, full slot, unknown
        // completion), the teardown ordering, and a full
        // lifecycle across every beside-state.
        let sequences: [(&str, &[VbDispatchOp]); 7] = [
            (
                "export-family",
                &[
                    VbDispatchOp::Export,
                    VbDispatchOp::ExportAck,
                    VbDispatchOp::Export,
                ],
            ),
            (
                "attach-ack",
                &[VbDispatchOp::Attach, VbDispatchOp::AttachAck],
            ),
            (
                "detach-cycle",
                &[
                    VbDispatchOp::Detach,
                    VbDispatchOp::Attach,
                    VbDispatchOp::DetachAck,
                    VbDispatchOp::AttachAck,
                ],
            ),
            (
                "func-pair-refusals",
                &[
                    VbDispatchOp::FuncReq { request_id: 7 },
                    VbDispatchOp::FuncReq { request_id: 7 },
                    VbDispatchOp::FuncResp { request_id: 7 },
                    VbDispatchOp::FuncResp { request_id: 7 },
                ],
            ),
            (
                "ping-pair-refusals",
                &[
                    VbDispatchOp::Ping { tag: 7, nonce: 42 },
                    VbDispatchOp::Ping { tag: 7, nonce: 99 },
                    VbDispatchOp::Ping { tag: 8, nonce: 42 },
                    VbDispatchOp::Pong { tag: 7, nonce: 99 },
                    VbDispatchOp::Pong { tag: 7, nonce: 42 },
                    VbDispatchOp::Pong { tag: 7, nonce: 42 },
                ],
            ),
            (
                "teardown",
                &[
                    VbDispatchOp::Bye,
                    VbDispatchOp::Export,
                    VbDispatchOp::ByeAck,
                ],
            ),
            (
                "lifecycle",
                &[
                    VbDispatchOp::ExportAck,
                    VbDispatchOp::AttachAck,
                    VbDispatchOp::FuncReq { request_id: 9 },
                    VbDispatchOp::Ping { tag: 9, nonce: 9 },
                    VbDispatchOp::FuncResp { request_id: 9 },
                    VbDispatchOp::Pong { tag: 9, nonce: 9 },
                    VbDispatchOp::Detach,
                    VbDispatchOp::FuncReq { request_id: 10 },
                    VbDispatchOp::AttachAck,
                    VbDispatchOp::FuncReq { request_id: 10 },
                    VbDispatchOp::Bye,
                    VbDispatchOp::ByeAck,
                ],
            ),
        ];
        // Sequence steps: 3 + 2 + 4 + 4 + 6 + 3 + 12 = 34.

        let mut cells = 0u64;
        for (state_name, build) in states {
            let pre = build();
            assert_substate_agreement(&pre, state_name, "pre-op", 0);

            for (op_name, apply) in GRID_TRANSITIONS {
                let mut session = build();
                apply(&mut session);
                assert_substate_agreement(&session, state_name, op_name, 0);
                cells += 1;
            }
            for (index, op) in VbDispatchOp::ALL.iter().enumerate() {
                let mut session = build();
                let _ = dispatch(&mut session, *op);
                assert_substate_agreement(&session, state_name, "dispatch", index);
                cells += 1;
            }
            for (seq_name, steps) in sequences {
                let mut session = build();
                for (step, op) in steps.iter().enumerate() {
                    let _ = dispatch(&mut session, *op);
                    assert_substate_agreement(&session, state_name, seq_name, step);
                    cells += 1;
                }
            }
        }
        // 12 states x (4 transitions + 14 dispatch ops + 34
        // sequence steps), every step asserted.
        assert_eq!(cells, 12 * (4 + 14 + 34));
    }

    #[test]
    fn substate_grid_covers_every_non_ready_entry_origin() {
        // Companion grid (wave 19): the canonical grid exits
        // `Ready` via BYE and `close()` from the dirty
        // session. This companion runs the same op set from
        // the remaining non-`Ready` entry origins — BYE from
        // an empty `Ready`, and `Closed` by version refusal,
        // by the BYE_ACK confirm from dirty, by `close()`
        // from `AwaitingHello`, and by `close()` from
        // `AwaitingByeAck` — so no entry path can retain a
        // held field an accessor would report.
        fn awaiting_bye_ack_from_empty() -> VbSession {
            let mut session = ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            session
        }
        fn closed_by_refusal() -> VbSession {
            let mut session = VbSession::new();
            let _ = session.on_hello(VbHello::new(0, 0, 0));
            session
        }
        fn closed_by_bye_ack_dirty() -> VbSession {
            let mut session = dirty_ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::Bye);
            let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
            session
        }
        fn closed_by_close_from_awaiting() -> VbSession {
            let mut session = VbSession::new();
            let _ = session.close();
            session
        }
        fn closed_by_close_from_bye_ack() -> VbSession {
            let mut session = subgrid_awaiting_bye_ack();
            let _ = session.close();
            session
        }

        let origins: [(&str, fn() -> VbSession); 5] = [
            ("AwaitingByeAckFromEmpty", awaiting_bye_ack_from_empty),
            ("ClosedByRefusal", closed_by_refusal),
            ("ClosedByByeAck", closed_by_bye_ack_dirty),
            ("ClosedByCloseFromAwaiting", closed_by_close_from_awaiting),
            ("ClosedByCloseFromByeAck", closed_by_close_from_bye_ack),
        ];

        let mut cells = 0u64;
        for (origin_name, build) in origins {
            let pre = build();
            assert!(!pre.is_ready(), "{origin_name} builder must be non-Ready");
            assert_substate_agreement(&pre, origin_name, "pre-op", 0);
            for (op_name, apply) in GRID_TRANSITIONS {
                let mut session = build();
                apply(&mut session);
                assert_substate_agreement(&session, origin_name, op_name, 0);
                cells += 1;
            }
            for (index, op) in VbDispatchOp::ALL.iter().enumerate() {
                let mut session = build();
                let _ = dispatch(&mut session, *op);
                assert_substate_agreement(&session, origin_name, "dispatch", index);
                cells += 1;
            }
        }
        // 5 origins x (4 transitions + 14 dispatch ops).
        assert_eq!(cells, 5 * (4 + 14));
    }

    #[test]
    fn substate_forged_dirty_sessions_agree_until_reset() {
        // White-box agreement on forged dirty non-`Ready`
        // states (unreachable through the public API, where
        // every entry erases): the ungated accessors return
        // the held fields verbatim, so accessor-vs-held
        // agreement must hold even there; the gated
        // `export_id()` still reports `0`. Each resetting
        // transition (accepted/refused HELLO entry, the
        // BYE_ACK confirm, `close()`) must then land on the
        // publicly pinned empty values.
        fn assert_identity_agreement(session: &VbSession, label: &str) {
            assert_eq!(
                session.ready_sub_state(),
                session.sub_state,
                "{label}: ready_sub_state() must equal held sub_state"
            );
            assert_eq!(
                session.func_correlation(),
                session.func_correlation,
                "{label}: func_correlation() must equal held table"
            );
            assert_eq!(
                session.outstanding_ping(),
                session.ping_outstanding,
                "{label}: outstanding_ping() must equal held slot"
            );
            assert_eq!(
                session.export_id(),
                0,
                "{label}: non-Ready export_id() must be gated to 0"
            );
        }
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };

        let mut forged_awaiting = dirty_ready_session();
        forged_awaiting.state = VbSessionState::AwaitingHello;
        assert_identity_agreement(&forged_awaiting, "forged AwaitingHello");
        assert_eq!(
            forged_awaiting.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert_substate_agreement(&forged_awaiting, "forged AwaitingHello", "hello-good", 0);

        let mut forged_refused = dirty_ready_session();
        forged_refused.state = VbSessionState::AwaitingHello;
        assert_identity_agreement(&forged_refused, "forged AwaitingHello (refusal arm)");
        assert_eq!(
            forged_refused.on_hello(VbHello::new(0, 0, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerBelowMin,
                code: VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert_substate_agreement(&forged_refused, "forged AwaitingHello", "hello-refused", 0);

        let mut forged_bye_ack = dirty_ready_session();
        forged_bye_ack.state = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        assert_identity_agreement(&forged_bye_ack, "forged AwaitingByeAck");
        assert_eq!(
            dispatch(&mut forged_bye_ack, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert_substate_agreement(&forged_bye_ack, "forged AwaitingByeAck", "bye-ack", 0);

        let mut forged_closed = dirty_ready_session();
        forged_closed.state = VbSessionState::Closed;
        assert_identity_agreement(&forged_closed, "forged Closed");
        assert_eq!(
            forged_closed.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed
        );
        assert_identity_agreement(&forged_closed, "forged Closed after HELLO");
        assert_eq!(forged_closed.close(), VbSessionEvent::Closed);
        assert_substate_agreement(&forged_closed, "forged Closed", "close", 0);
    }

    #[test]
    fn substate_accessor_exact_value_spots() {
        // Independent oracle spots (wave 19): the grid
        // invariant alone would pass if a fabrication moved
        // the held fields and the accessors together, so the
        // builder triples and the key transitions pin exact
        // held values field by field.
        fn want(
            attached: bool,
            attach_acknowledged: bool,
            exported: bool,
            tagged: bool,
            export_id: u64,
        ) -> VbReadySubState {
            VbReadySubState {
                attached,
                attach_acknowledged,
                exported,
                tagged,
                export_id,
            }
        }

        // Builder triples.
        let exported = grid_ready_exported();
        assert_eq!(
            exported.ready_sub_state(),
            want(false, false, true, false, 1)
        );
        assert_eq!(exported.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(exported.outstanding_ping(), None);

        let attached = subgrid_ready_attached();
        assert_eq!(
            attached.ready_sub_state(),
            want(true, false, true, false, 1)
        );

        let acked = acked_ready_session();
        assert_eq!(acked.ready_sub_state(), want(true, true, true, false, 1));
        assert_eq!(acked.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(acked.outstanding_ping(), None);

        let acked_func = subgrid_ready_acked_func();
        assert_eq!(
            acked_func.ready_sub_state(),
            want(true, true, true, true, 1)
        );
        assert_eq!(acked_func.func_correlation().len(), 1);
        assert!(acked_func.is_func_request_outstanding(7));
        assert!(!acked_func.is_func_request_outstanding(8));

        let tagged_done = subgrid_ready_tagged_done();
        assert_eq!(
            tagged_done.ready_sub_state(),
            want(true, true, true, true, 1)
        );
        assert_eq!(tagged_done.func_correlation(), VbFuncCorrelation::EMPTY);

        let detached = subgrid_ready_detached();
        assert_eq!(
            detached.ready_sub_state(),
            want(false, false, true, true, 1)
        );
        assert_eq!(detached.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!detached.is_func_request_outstanding(7));

        let ping_only = subgrid_ready_ping_only();
        assert_eq!(ping_only.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(
            ping_only.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 6 })
        );
        assert_eq!(ping_only.func_correlation(), VbFuncCorrelation::EMPTY);

        assert_dirty_beside_states(&dirty_ready_session());

        // Refusals from ReadyEmpty fabricate nothing.
        let mut refused = ready_session();
        assert_eq!(
            dispatch(&mut refused, VbDispatchOp::Attach),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(
            dispatch(&mut refused, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(refused.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(refused.func_correlation(), VbFuncCorrelation::EMPTY);

        // AttachAck completes the attached pair exactly.
        let mut completing = subgrid_ready_attached();
        let _ = dispatch(&mut completing, VbDispatchOp::AttachAck);
        assert_eq!(
            completing.ready_sub_state(),
            want(true, true, true, false, 1)
        );

        // FuncResp refuses unknown-request after detach forgot
        // the entry (wave 23; no ack gate on the response, the
        // correlation itself is gone); a post-detach FuncReq
        // still refuses the ack gate untouched.
        let mut detached_resp = subgrid_ready_detached();
        assert_eq!(
            dispatch(&mut detached_resp, VbDispatchOp::FuncReq { request_id: 10 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            detached_resp.ready_sub_state(),
            want(false, false, true, true, 1)
        );
        assert_eq!(detached_resp.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            dispatch(&mut detached_resp, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(
            detached_resp.ready_sub_state(),
            want(false, false, true, true, 1)
        );
        assert_eq!(detached_resp.func_correlation(), VbFuncCorrelation::EMPTY);

        // Ping refusals leave the outstanding pair and the
        // clear sub-state exactly as recorded.
        let mut ping_refusals = subgrid_ready_ping_only();
        assert_eq!(
            dispatch(&mut ping_refusals, VbDispatchOp::Ping { tag: 5, nonce: 99 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 5,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut ping_refusals, VbDispatchOp::Ping { tag: 6, nonce: 6 }),
            Err(VbDispatchError::InflightFull {
                request_id: 6,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_eq!(
            ping_refusals.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 6 })
        );
        assert_eq!(ping_refusals.ready_sub_state(), VbReadySubState::EMPTY);

        // BYE from a FUNC-outstanding Ready erases all three
        // beside-states in held fields and accessors alike.
        let mut bye = subgrid_ready_acked_func();
        let _ = dispatch(&mut bye, VbDispatchOp::Bye);
        assert!(bye.is_awaiting_bye_ack());
        assert_beside_states_empty(&bye);
        assert_substate_agreement(&bye, "ReadyAckedFunc", "dispatch-bye", 0);

        // Full FUNC table: refusal records nothing, the
        // held set is exactly the eight recorded ids.
        let mut full = acked_ready_session();
        for id in 20..28u32 {
            let _ = dispatch(&mut full, VbDispatchOp::FuncReq { request_id: id });
        }
        assert_eq!(full.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        assert_eq!(
            dispatch(&mut full, VbDispatchOp::FuncReq { request_id: 28 }),
            Err(VbDispatchError::InflightFull {
                request_id: 28,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_eq!(full.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        for id in 20..28u32 {
            assert!(full.is_func_request_outstanding(id), "held id {id}");
        }
        assert!(!full.is_func_request_outstanding(28));
        let _ = dispatch(&mut full, VbDispatchOp::FuncResp { request_id: 20 });
        assert_eq!(full.func_correlation().len(), 7);
        let _ = dispatch(&mut full, VbDispatchOp::FuncReq { request_id: 28 });
        assert_eq!(full.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        assert!(full.is_func_request_outstanding(28));
        assert_substate_agreement(&full, "ReadyFuncFull", "full-table", 0);

        // Full lifecycle from ReadyEmpty, exact sub-state
        // after every step.
        let mut life = ready_session();
        let steps: [(VbDispatchOp, VbReadySubState); 9] = [
            (VbDispatchOp::ExportAck, want(false, false, true, false, 1)),
            (VbDispatchOp::AttachAck, want(true, true, true, false, 1)),
            (
                VbDispatchOp::FuncReq { request_id: 9 },
                want(true, true, true, true, 1),
            ),
            (
                VbDispatchOp::Ping { tag: 9, nonce: 9 },
                want(true, true, true, true, 1),
            ),
            (
                VbDispatchOp::FuncResp { request_id: 9 },
                want(true, true, true, true, 1),
            ),
            (
                VbDispatchOp::Pong { tag: 9, nonce: 9 },
                want(true, true, true, true, 1),
            ),
            (VbDispatchOp::Detach, want(false, false, true, true, 1)),
            (VbDispatchOp::AttachAck, want(true, true, true, true, 1)),
            (
                VbDispatchOp::FuncReq { request_id: 10 },
                want(true, true, true, true, 1),
            ),
        ];
        for (index, (op, expected)) in steps.iter().enumerate() {
            let outcome = dispatch(&mut life, *op);
            assert!(outcome.is_ok(), "lifecycle step {index} {op:?} accepted");
            assert_eq!(
                life.ready_sub_state(),
                *expected,
                "lifecycle step {index} {op:?} exact sub-state"
            );
            assert_substate_agreement(&life, "Lifecycle", "step", index);
        }
        assert_eq!(life.func_correlation().len(), 1);
        assert!(life.is_func_request_outstanding(10));
        assert_eq!(life.outstanding_ping(), None);
        let _ = dispatch(&mut life, VbDispatchOp::Bye);
        assert_substate_agreement(&life, "Lifecycle", "bye", 0);
        assert_beside_states_empty(&life);
        let _ = dispatch(&mut life, VbDispatchOp::ByeAck);
        assert!(life.is_closed());
        assert_substate_agreement(&life, "Lifecycle", "bye-ack", 0);
        assert_beside_states_empty(&life);
    }

    // ── Refusal error-code exhaustive pin (wave 20) ──
    //
    // Independent oracle over the §6 taxonomy in
    // `crate::vbridge_contract` (`VB_ERR_MALFORMED`=1 ..
    // `VB_ERR_FAULT`=11): every refusal reachable through
    // [`dispatch`] carries exactly its documented code —
    // `VB_ERR_BAD_STATE`=5 for the state/gate/tag refusals,
    // `VB_ERR_REQ_UNKNOWN`=9 for unmatched responses,
    // `VB_ERR_INFLIGHT_FULL`=10 for the capacity refusals —
    // and every session refusal carries `VB_ERR_BAD_STATE`=5
    // except a version-refused HELLO, which carries
    // `VB_ERR_UNSUPPORTED_VERSION`=2. No dispatch refusal ever
    // carries any other §6 code. Accepted outcomes are `Ok`
    // events (the event types have no code field at all), so
    // exact `Ok` equality pins "success carries no error".
    // Every refused dispatch must mutate nothing: state,
    // negotiation, sub-state (incl. the held `export_id`),
    // the FUNC table, the ping slot and the mint counter are
    // snapshot-compared across the refusal. The one refusal
    // that is documented to mutate is the version-refused
    // HELLO (`HelloRefused`): the contract answers it with
    // ERR + close, so it lands in `Closed` erased — pinned
    // as that sole exception below, never as a dispatch.

    struct RefusalSnapshot {
        state: VbSessionState,
        negotiated: Option<VbHelloNegotiated>,
        sub_state: VbReadySubState,
        export_id: u64,
        func: VbFuncCorrelation,
        ping: Option<VbPingOutstanding>,
        next_export_id: u64,
    }

    fn refusal_snapshot(session: &VbSession) -> RefusalSnapshot {
        RefusalSnapshot {
            state: session.state(),
            negotiated: session.negotiated(),
            sub_state: session.ready_sub_state(),
            export_id: session.export_id(),
            func: session.func_correlation(),
            ping: session.outstanding_ping(),
            next_export_id: session.next_export_id,
        }
    }

    fn assert_refusal_mutated_nothing(
        before: &RefusalSnapshot,
        session: &VbSession,
        context: core::fmt::Arguments<'_>,
    ) {
        assert_eq!(session.state(), before.state, "{context}: state mutated");
        assert_eq!(
            session.negotiated(), before.negotiated,
            "{context}: negotiation mutated"
        );
        assert_eq!(
            session.ready_sub_state(), before.sub_state,
            "{context}: ready_sub_state mutated"
        );
        assert_eq!(
            session.export_id(), before.export_id,
            "{context}: export_id() mutated"
        );
        assert_eq!(
            session.func_correlation(), before.func,
            "{context}: func_correlation mutated"
        );
        assert_eq!(
            session.func_correlation().len(),
            before.func.len(),
            "{context}: func table length mutated"
        );
        for probe in [VB_TAG_NONE, 1, 5, 6, 7, 8, 9, 20, 28, 99] {
            assert_eq!(
                session.is_func_request_outstanding(probe),
                before.func.contains(probe),
                "{context}: func contains({probe}) mutated"
            );
        }
        assert_eq!(
            session.outstanding_ping(), before.ping,
            "{context}: outstanding_ping mutated"
        );
        assert_eq!(
            session.next_export_id, before.next_export_id,
            "{context}: next_export_id mutated"
        );
    }

    fn dispatch_refusal_code(error: &VbDispatchError) -> u32 {
        match error {
            VbDispatchError::BadState { code }
            | VbDispatchError::TerminalClosed { code }
            | VbDispatchError::UnknownRequest { code, .. }
            | VbDispatchError::DuplicateRequest { code, .. }
            | VbDispatchError::InvalidRequestId { code, .. }
            | VbDispatchError::InflightFull { code, .. } => *code,
        }
    }

    #[test]
    fn refusal_codes_dispatch_grid_state_by_op_exhaustive() {
        // Wave-20 exhaustive (state x op) pin over the `ALL`
        // representatives: 8 builder states x 14 kinds = 112
        // cells. The oracle below is stated by hand from the §6
        // taxonomy and the documented dispatch table (not derived
        // from the dispatch match arms): state first, then the
        // wave-13 export gate, the wave-14 ack gate, then
        // correlation. Exact `Err` equality pins variant + carried
        // `request_id` + `code` together; exact `Ok` equality pins
        // the code-free accepted event with the held negotiation.
        // Every `Err` cell snapshot-compared for zero mutation.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        fn bad_state() -> Result<VbDispatchEvent, VbDispatchError> {
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        }
        fn unknown(id: u32) -> Result<VbDispatchEvent, VbDispatchError> {
            Err(VbDispatchError::UnknownRequest {
                request_id: id,
                code: VB_ERR_REQ_UNKNOWN,
            })
        }
        fn expected(
            state: &str,
            op: VbDispatchOp,
            granted: VbHelloNegotiated,
        ) -> Result<VbDispatchEvent, VbDispatchError> {
            match state {
                "AwaitingHello" => bad_state(),
                "Closed" => Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "AwaitingByeAck" => {
                    if op == VbDispatchOp::ByeAck {
                        Ok(VbDispatchEvent::ByeAckAccepted {
                            negotiated: granted,
                        })
                    } else {
                        bad_state()
                    }
                }
                "ReadyEmpty" => match op {
                    VbDispatchOp::Attach
                    | VbDispatchOp::AttachAck
                    | VbDispatchOp::FuncReq { .. } => bad_state(),
                    VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => unknown(1),
                    VbDispatchOp::Bye => Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    }),
                    _ => Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                },
                "ReadyExported" => match op {
                    VbDispatchOp::FuncReq { .. } => bad_state(),
                    VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => unknown(1),
                    VbDispatchOp::Bye => Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    }),
                    _ => Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                },
                "ReadyAcked" => match op {
                    VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => unknown(1),
                    VbDispatchOp::Bye => Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    }),
                    _ => Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                },
                "ReadyPingOnly" => match op {
                    VbDispatchOp::Attach
                    | VbDispatchOp::AttachAck
                    | VbDispatchOp::FuncReq { .. } => bad_state(),
                    VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => unknown(1),
                    VbDispatchOp::Ping { .. } => {
                        Err(VbDispatchError::InflightFull {
                            request_id: 1,
                            code: VB_ERR_INFLIGHT_FULL,
                        })
                    }
                    VbDispatchOp::Bye => Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    }),
                    _ => Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                },
                "ReadyDirty" => match op {
                    VbDispatchOp::FuncResp { .. } | VbDispatchOp::Pong { .. } => unknown(1),
                    VbDispatchOp::Ping { .. } => {
                        Err(VbDispatchError::InflightFull {
                            request_id: 1,
                            code: VB_ERR_INFLIGHT_FULL,
                        })
                    }
                    VbDispatchOp::Bye => Ok(VbDispatchEvent::ByeAccepted {
                        negotiated: granted,
                    }),
                    _ => Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                },
                _ => unreachable!("unknown grid state"),
            }
        }
        let states: [(&str, fn() -> VbSession); 8] = [
            ("AwaitingHello", grid_awaiting_hello),
            ("ReadyEmpty", grid_ready_empty),
            ("ReadyExported", grid_ready_exported),
            ("ReadyAcked", grid_ready_acked),
            ("ReadyPingOnly", subgrid_ready_ping_only),
            ("ReadyDirty", dirty_ready_session),
            ("AwaitingByeAck", subgrid_awaiting_bye_ack),
            ("Closed", subgrid_closed),
        ];
        let (mut cells, mut ok_cells) = (0u64, 0u64);
        let (mut n_bad_state, mut n_terminal, mut n_unknown) = (0u64, 0u64, 0u64);
        let (mut n_dup, mut n_invalid, mut n_full) = (0u64, 0u64, 0u64);
        let (mut code5, mut code9, mut code10) = (0u64, 0u64, 0u64);
        for (state_name, build) in states {
            for op in VbDispatchOp::ALL {
                let mut session = build();
                let want_negotiated = match state_name {
                    "AwaitingHello" | "Closed" => None,
                    _ => Some(granted),
                };
                assert_eq!(session.negotiated(), want_negotiated, "{state_name} builder negotiation");
                let before = refusal_snapshot(&session);
                let want = expected(state_name, op, granted);
                let got = dispatch(&mut session, op);
                assert_eq!(got, want, "{state_name} x {op:?}");
                cells += 1;
                match &got {
                    Ok(_) => ok_cells += 1,
                    Err(e) => {
                        assert_refusal_mutated_nothing(&before, &session, format_args!("{state_name} x {op:?}"));
                        match dispatch_refusal_code(e) {
                            5 => code5 += 1,
                            9 => code9 += 1,
                            10 => code10 += 1,
                            other => panic!("{state_name} x {op:?}: non-table dispatch code {other}"),
                        }
                        match e {
                            VbDispatchError::BadState { .. } => n_bad_state += 1,
                            VbDispatchError::TerminalClosed { .. } => n_terminal += 1,
                            VbDispatchError::UnknownRequest { .. } => n_unknown += 1,
                            VbDispatchError::DuplicateRequest { .. } => n_dup += 1,
                            VbDispatchError::InvalidRequestId { .. } => n_invalid += 1,
                            VbDispatchError::InflightFull { .. } => n_full += 1,
                        }
                    }
                }
            }
        }
        assert_eq!(cells, 112);
        assert_eq!(ok_cells, 52);
        assert_eq!(code5, 48);
        assert_eq!(code9, 10);
        assert_eq!(code10, 2);
        assert_eq!(n_bad_state, 34);
        assert_eq!(n_terminal, 14);
        assert_eq!(n_unknown, 10);
        assert_eq!(n_dup, 0);
        assert_eq!(n_invalid, 0);
        assert_eq!(n_full, 2);
        assert_eq!(code5 + code9 + code10 + ok_cells, 112);
    }

    #[test]
    fn refusal_codes_dispatch_specialized_cells_exhaustive() {
        // Wave-20 specialized dispatch cells the `ALL`
        // representatives cannot reach: reserved tags, duplicate
        // ids, the full FUNC table, slot-full pings and mismatched
        // pongs. Each cell pins the exact `Err` value (variant +
        // carried id + §6 code) and snapshot-proves zero mutation
        // of sub-state/export_id/FUNC table/ping slot. Hand tally:
        // 16 refusals — code 5 x9 (Invalid x4, Duplicate x3,
        // BadState x2), code 9 x5 (Unknown), code 10 x2 (Full) —
        // plus the two completing successes, which are `Ok`
        // completions carrying no code.
        fn full_ready_session() -> VbSession {
            let mut session = acked_ready_session();
            for id in 20..28u32 {
                let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id });
            }
            assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
            session
        }
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let (mut code5, mut code9, mut code10) = (0u64, 0u64, 0u64);
        macro_rules! refused_cell {
            ($session:expr, $op:expr, $want:expr, $label:expr) => {{
                let mut s = $session;
                let before = refusal_snapshot(&s);
                let got = dispatch(&mut s, $op);
                assert_eq!(got, $want, "{}", $label);
                let err = got.unwrap_err();
                match dispatch_refusal_code(&err) {
                    5 => code5 += 1,
                    9 => code9 += 1,
                    10 => code10 += 1,
                    other => panic!("{}: non-table dispatch code {other}", $label),
                }
                assert_refusal_mutated_nothing(&before, &s, format_args!("{}", $label));
            }};
        }
        // Reserved FUNC tag, acknowledged: Invalid (code 5).
        refused_cell!(acked_ready_session(), VbDispatchOp::FuncReq { request_id: 0 },
            Err(VbDispatchError::InvalidRequestId { request_id: 0, code: VB_ERR_BAD_STATE }),
            "acked FuncReq{0}");
        // Duplicate FUNC id, acknowledged: Duplicate (code 5).
        {
            let mut s = acked_ready_session();
            let _ = dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 });
            refused_cell!(s, VbDispatchOp::FuncReq { request_id: 7 },
                Err(VbDispatchError::DuplicateRequest { request_id: 7, code: VB_ERR_BAD_STATE }),
                "acked FuncReq{7} duplicate");
        }
        // Full table: fresh id refuses Full (code 10); a duplicate
        // on the full table still refuses Duplicate (precedence);
        // the reserved tag still refuses Invalid (checked first).
        refused_cell!(full_ready_session(), VbDispatchOp::FuncReq { request_id: 28 },
            Err(VbDispatchError::InflightFull { request_id: 28, code: VB_ERR_INFLIGHT_FULL }),
            "full FuncReq{28}");
        refused_cell!(full_ready_session(), VbDispatchOp::FuncReq { request_id: 20 },
            Err(VbDispatchError::DuplicateRequest { request_id: 20, code: VB_ERR_BAD_STATE }),
            "full FuncReq{20} duplicate beats full");
        refused_cell!(full_ready_session(), VbDispatchOp::FuncReq { request_id: 0 },
            Err(VbDispatchError::InvalidRequestId { request_id: 0, code: VB_ERR_BAD_STATE }),
            "full FuncReq{0} invalid beats full");
        // Reserved ping tag: Invalid (code 5).
        refused_cell!(ready_session(), VbDispatchOp::Ping { tag: 0, nonce: 1 },
            Err(VbDispatchError::InvalidRequestId { request_id: 0, code: VB_ERR_BAD_STATE }),
            "Ping{0,1}");
        // Slot filled by {5,6}: same tag is Duplicate whatever the
        // nonce; a fresh tag is Full; the reserved tag is Invalid
        // even on the filled slot.
        refused_cell!(subgrid_ready_ping_only(), VbDispatchOp::Ping { tag: 5, nonce: 99 },
            Err(VbDispatchError::DuplicateRequest { request_id: 5, code: VB_ERR_BAD_STATE }),
            "Ping{5,99} duplicate tag");
        refused_cell!(subgrid_ready_ping_only(), VbDispatchOp::Ping { tag: 6, nonce: 6 },
            Err(VbDispatchError::InflightFull { request_id: 6, code: VB_ERR_INFLIGHT_FULL }),
            "Ping{6,6} slot full");
        refused_cell!(subgrid_ready_ping_only(), VbDispatchOp::Ping { tag: 0, nonce: 6 },
            Err(VbDispatchError::InvalidRequestId { request_id: 0, code: VB_ERR_BAD_STATE }),
            "Ping{0,6} invalid beats full");
        // Pong mismatches and the empty slot: Unknown (code 9),
        // carrying the Pong's own tag.
        refused_cell!(subgrid_ready_ping_only(), VbDispatchOp::Pong { tag: 5, nonce: 99 },
            Err(VbDispatchError::UnknownRequest { request_id: 5, code: VB_ERR_REQ_UNKNOWN }),
            "Pong{5,99} wrong nonce");
        refused_cell!(subgrid_ready_ping_only(), VbDispatchOp::Pong { tag: 6, nonce: 6 },
            Err(VbDispatchError::UnknownRequest { request_id: 6, code: VB_ERR_REQ_UNKNOWN }),
            "Pong{6,6} wrong tag");
        refused_cell!(ready_session(), VbDispatchOp::Pong { tag: 7, nonce: 7 },
            Err(VbDispatchError::UnknownRequest { request_id: 7, code: VB_ERR_REQ_UNKNOWN }),
            "Pong{7,7} empty slot");
        // Reserved FUNC response id matches nothing: Unknown (9),
        // never Invalid — responses have no reserved-tag refusal.
        refused_cell!(acked_ready_session(), VbDispatchOp::FuncResp { request_id: 0 },
            Err(VbDispatchError::UnknownRequest { request_id: 0, code: VB_ERR_REQ_UNKNOWN }),
            "acked FuncResp{0}");
        // Unknown FUNC response id leaves the recorded entry standing.
        {
            let mut s = acked_ready_session();
            let _ = dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 });
            refused_cell!(s, VbDispatchOp::FuncResp { request_id: 99 },
                Err(VbDispatchError::UnknownRequest { request_id: 99, code: VB_ERR_REQ_UNKNOWN }),
                "FuncResp{99} unknown");
        }
        // Pre-ACK gate beats correlation identity: even the
        // reserved tag refuses plain BadState (code 5), so the
        // variant stays BadState, never InvalidRequestId.
        refused_cell!(ready_session(), VbDispatchOp::FuncReq { request_id: 0 },
            Err(VbDispatchError::BadState { code: VB_ERR_BAD_STATE }),
            "fresh FuncReq{0} gate beats invalid");
        // Post-detach gate refusal preserves the forgotten (empty) tables.
        refused_cell!(subgrid_ready_detached(), VbDispatchOp::FuncReq { request_id: 10 },
            Err(VbDispatchError::BadState { code: VB_ERR_BAD_STATE }),
            "detached FuncReq{10} gate");
        assert_eq!(code5, 9);
        assert_eq!(code9, 5);
        assert_eq!(code10, 2);
        assert_eq!(code5 + code9 + code10, 16);
        // Completing successes carry no error: exact `Ok`
        // completion events (no code field exists to carry one).
        let mut s = acked_ready_session();
        let _ = dispatch(&mut s, VbDispatchOp::FuncReq { request_id: 7 });
        assert_eq!(
            dispatch(&mut s, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted { request_id: 7, negotiated: granted })
        );
        let mut s = ready_session();
        let _ = dispatch(&mut s, VbDispatchOp::Ping { tag: 7, nonce: 42 });
        assert_eq!(
            dispatch(&mut s, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::PongCompleted { tag: 7, nonce: 42, negotiated: granted })
        );
    }

    #[test]
    fn refusal_codes_session_grid_hello_and_non_hello() {
        // Wave-20 session-level pin: `on_hello` / `on_non_hello`
        // refusal codes across every state. Oracle from §6 + the
        // HELLO contract text: a version refusal in
        // `AwaitingHello` is the ONLY `VB_ERR_UNSUPPORTED_VERSION`
        // (code 2) refusal and the only mutating refusal (ERR then
        // close, beside-states erased); every other session
        // refusal is `VB_ERR_BAD_STATE` (code 5) with zero
        // mutation — state is checked first, so even a
        // version-refusing second HELLO in `Ready` /
        // `AwaitingByeAck` is code 5, never code 2. Successes
        // (`HelloAccepted`, `NonHelloAccepted`) and the terminal
        // `Closed` answer carry no code at all.
        assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2);
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let bad = VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE,
        };
        let mut cells = 0u64;
        let (mut code2, mut code5, mut no_code) = (0u64, 0u64, 0u64);

        // AwaitingHello: good HELLO succeeds code-free into a
        // fresh Ready; each version-refused window is code 2
        // into erased Closed; non-HELLO is code 5 untouched and
        // the later HELLO is still admitted.
        for (label, hello, error) in [
            ("below", VbHello::new(0, 0, 0), VbVersionError::PeerBelowMin),
            ("above", VbHello::new(2, 2, 0), VbVersionError::PeerAboveMax),
            ("inverted", VbHello::new(5, 3, 0), VbVersionError::InvertedWindow),
        ] {
            let mut s = VbSession::new();
            assert_eq!(
                s.on_hello(hello),
                VbSessionEvent::HelloRefused {
                    error,
                    code: VB_ERR_UNSUPPORTED_VERSION,
                },
                "AwaitingHello refused {label}"
            );
            code2 += 1;
            cells += 1;
            assert_eq!(s.state(), VbSessionState::Closed);
            assert_eq!(s.negotiated(), None);
            assert_beside_states_empty(&s);
        }
        {
            let mut s = VbSession::new();
            assert_eq!(s.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::HelloAccepted(granted));
            no_code += 1;
            cells += 1;
            assert!(s.is_ready());
            assert_beside_states_empty(&s);
            let mut s = VbSession::new();
            let before = refusal_snapshot(&s);
            assert_eq!(s.on_non_hello(), bad, "AwaitingHello non-HELLO");
            code5 += 1;
            cells += 1;
            assert_refusal_mutated_nothing(&before, &s, format_args!("AwaitingHello non-HELLO"));
            assert_eq!(s.on_hello(VbHello::new(1, 1, 0)), VbSessionEvent::HelloAccepted(granted));
            assert!(s.is_ready());
        }
        // Ready (empty and fully dirty) + AwaitingByeAck: any
        // HELLO — negotiating or version-refusing alike — is
        // code 5 untouched (no renegotiation, no close); the
        // non-HELLO answer codes only outside Ready.
        for (label, build) in [
            ("ReadyEmpty", grid_ready_empty as fn() -> VbSession),
            ("ReadyDirty", dirty_ready_session as fn() -> VbSession),
            ("AwaitingByeAck", subgrid_awaiting_bye_ack as fn() -> VbSession),
        ] {
            for (hl, hello) in [
                ("good", VbHello::new(1, 1, 0)),
                ("refused-window", VbHello::new(0, 0, 0)),
            ] {
                let mut s = build();
                let before = refusal_snapshot(&s);
                assert_eq!(s.on_hello(hello), bad, "{label} HELLO {hl}");
                code5 += 1;
                cells += 1;
                assert_refusal_mutated_nothing(&before, &s, format_args!("{label} HELLO {hl}"));
            }
            let mut s = build();
            let before = refusal_snapshot(&s);
            if label == "AwaitingByeAck" {
                assert_eq!(s.on_non_hello(), bad, "{label} non-HELLO");
                code5 += 1;
            } else {
                assert_eq!(s.on_non_hello(), VbSessionEvent::NonHelloAccepted, "{label} non-HELLO");
                no_code += 1;
            }
            cells += 1;
            assert_refusal_mutated_nothing(&before, &s, format_args!("{label} non-HELLO"));
        }
        // The awaiting confirm survives its code-5 refusals.
        {
            let mut s = subgrid_awaiting_bye_ack();
            assert_eq!(s.on_hello(VbHello::new(1, 1, 0)), bad);
            assert_eq!(
                dispatch(&mut s, VbDispatchOp::ByeAck),
                Ok(VbDispatchEvent::ByeAckAccepted { negotiated: granted })
            );
            assert!(s.is_closed());
        }
        // Closed: HELLO (either window) and non-HELLO are all
        // the code-free terminal `Closed` answer, untouched.
        for (label, build) in [
            ("ClosedDirtyExit", subgrid_closed as fn() -> VbSession),
            ("ClosedByClose", grid_closed as fn() -> VbSession),
        ] {
            for hello in [VbHello::new(1, 1, 0), VbHello::new(0, 0, 0)] {
                let mut s = build();
                let before = refusal_snapshot(&s);
                assert_eq!(s.on_hello(hello), VbSessionEvent::Closed, "{label} HELLO");
                no_code += 1;
                cells += 1;
                assert_refusal_mutated_nothing(&before, &s, format_args!("{label} HELLO"));
            }
            let mut s = build();
            let before = refusal_snapshot(&s);
            assert_eq!(s.on_non_hello(), VbSessionEvent::Closed, "{label} non-HELLO");
            no_code += 1;
            cells += 1;
            assert_refusal_mutated_nothing(&before, &s, format_args!("{label} non-HELLO"));
        }
        // Sole mutating refusal, forged-dirty origin: a
        // version-refused HELLO into Closed erases every
        // beside-state (the ERR-then-close exception above).
        {
            let mut forged = dirty_ready_session();
            forged.state = VbSessionState::AwaitingHello;
            assert_eq!(
                forged.on_hello(VbHello::new(0, 0, 0)),
                VbSessionEvent::HelloRefused {
                    error: VbVersionError::PeerBelowMin,
                    code: VB_ERR_UNSUPPORTED_VERSION,
                }
            );
            code2 += 1;
            cells += 1;
            assert!(forged.is_closed());
            assert_beside_states_empty(&forged);
            assert_eq!(forged.export_id(), 0);
        }
        // Hand tally: code 2 x4 (below/above/inverted/forged),
        // code 5 x8 (pre-HELLO non-HELLO + 3 states x 2 HELLOs +
        // awaiting non-HELLO), code-free x9 (accepted HELLO +
        // 2 Ready non-HELLOs + 2 Closed x 3 arrivals).
        assert_eq!(code2, 4);
        assert_eq!(code5, 8);
        assert_eq!(no_code, 9);
        assert_eq!(cells, 21);
        assert_eq!(code2 + code5 + no_code, cells);
    }

    // ── FUNC correlation lifecycle pins (wave 21) ──
    //
    // Lifecycle complement to the wave-20 refusal-code grids:
    // multi-slot issue/complete sequences through the public
    // probes (`is_func_request_outstanding`, `len`/`contains`),
    // exact-slot completion, completed-slot reuse, code-9
    // refusals for unknown/completed responses in a populated
    // table, exact one-slot freeing at the full table, and
    // independence of the ping slot from the FUNC table in
    // both directions (including numeric collisions).

    #[test]
    fn func_lifecycle_issue_contains_and_exact_slot_completion() {
        // Issue -> outstanding contains at every step; a
        // FuncResp completes exactly its matching slot and
        // leaves every other entry untouched, in any order.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.func_correlation().len(), 0);
        for (step, id) in [11u32, 12, 13].iter().enumerate() {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id: *id }),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::FuncReq { request_id: *id },
                    negotiated: granted,
                }),
                "issue id {id}"
            );
            assert!(
                session.is_func_request_outstanding(*id),
                "issued id {id} outstanding"
            );
            assert_eq!(
                session.func_correlation().len(),
                step + 1,
                "len after issuing {id}"
            );
            for later in [11u32, 12, 13] {
                if later > *id {
                    assert!(
                        !session.is_func_request_outstanding(later),
                        "id {later} not yet issued"
                    );
                }
            }
        }
        // Complete the middle entry first: exactly it leaves.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 12 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 12,
                negotiated: granted,
            })
        );
        assert!(!session.is_func_request_outstanding(12));
        assert!(session.is_func_request_outstanding(11), "neighbour 11 survives");
        assert!(session.is_func_request_outstanding(13), "neighbour 13 survives");
        assert_eq!(session.func_correlation().len(), 2);
        // Complete out of order (13 before 11).
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 13 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 13,
                negotiated: granted,
            })
        );
        assert!(!session.is_func_request_outstanding(13));
        assert!(session.is_func_request_outstanding(11));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 11 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 11,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(session.func_correlation().is_empty());
        assert!(session.is_ready());
    }

    #[test]
    fn func_lifecycle_completed_slot_reusable_and_stale_resp_unknown9() {
        // After completion the same id issues again (exact
        // Accepted) alongside the survivors; a response for a
        // completed, never-issued or reserved id refuses exact
        // UnknownRequest code 9 and mutates nothing.
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        for id in [21u32, 22, 23] {
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id });
        }
        assert_eq!(session.func_correlation().len(), 3);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 22 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 22,
                negotiated: granted,
            })
        );
        // Stale (completed) response: code 9, survivors untouched.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 22 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 22,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("stale FuncResp{{22}}"),
        );
        assert!(session.is_func_request_outstanding(21));
        assert!(session.is_func_request_outstanding(23));
        assert_eq!(session.func_correlation().len(), 2);
        // Never-issued and reserved responses: same code-9 refusal.
        for id in [99u32, VB_TAG_NONE] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncResp { request_id: id }),
                Err(VbDispatchError::UnknownRequest {
                    request_id: id,
                    code: VB_ERR_REQ_UNKNOWN,
                }),
                "unknown FuncResp{{{id}}}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("unknown FuncResp{{{id}}}"),
            );
        }
        assert!(!session.is_func_request_outstanding(VB_TAG_NONE));
        // The completed slot is reusable under the same id...
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 22 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 22 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(22));
        assert!(session.is_func_request_outstanding(21));
        assert!(session.is_func_request_outstanding(23));
        assert_eq!(session.func_correlation().len(), 3);
        // ...and completes again, after which it is stale once more.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 22 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 22,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 22 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 22,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(session.func_correlation().len(), 2);
    }

    #[test]
    fn func_lifecycle_full_table_frees_exactly_one_slot_on_completion() {
        // At the cap (8) a ninth fresh issue refuses exact
        // InflightFull code 10 and records nothing; completing
        // one (middle) entry frees exactly one slot — the
        // refused id then issues, the next fresh id refuses
        // code 10 again, and a second completion frees one more.
        assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8);
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        for id in 31..=38u32 {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::FuncReq { request_id: id },
                    negotiated: granted,
                }),
                "fill id {id}"
            );
        }
        assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 39 }),
            Err(VbDispatchError::InflightFull {
                request_id: 39,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("full-table FuncReq{{39}}"),
        );
        assert!(!session.is_func_request_outstanding(39));
        assert_eq!(session.func_correlation().len(), 8);
        for id in 31..=38u32 {
            assert!(session.is_func_request_outstanding(id), "held id {id}");
        }
        // Completing a middle entry frees exactly its slot.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 35 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 35,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation().len(), 7);
        assert!(!session.is_func_request_outstanding(35));
        assert!(!session.is_func_request_outstanding(39), "39 not yet reissued");
        for id in 31..=38u32 {
            if id != 35 {
                assert!(session.is_func_request_outstanding(id), "survivor {id}");
            }
        }
        // The previously refused id fills the freed slot...
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 39 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 39 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(39));
        assert_eq!(session.func_correlation().len(), 8);
        // ...and the table is full again: the next fresh id
        // refuses code 10 (exactly one slot had freed).
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 40 }),
            Err(VbDispatchError::InflightFull {
                request_id: 40,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("refilled FuncReq{{40}}"),
        );
        assert!(!session.is_func_request_outstanding(40));
        // A second completion frees exactly one more slot.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 32 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 32,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation().len(), 7);
        assert!(!session.is_func_request_outstanding(32));
        assert!(session.is_func_request_outstanding(39));
        assert!(session.is_func_request_outstanding(31));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 40 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 40 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(40));
        assert_eq!(session.func_correlation().len(), 8);
    }

    #[test]
    fn func_ping_outstanding_independent_both_directions() {
        // The ping slot and the FUNC table never complete each
        // other — in either direction, and even when the ping
        // tag numerically equals an outstanding FUNC id. Cross
        // refusals (a FuncResp naming the ping nonce, a Pong
        // naming a FUNC id) refuse code 9 and mutate nothing.
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Direction A: a Pong completion leaves FUNC untouched.
        let mut a = acked_ready_session();
        assert_eq!(
            dispatch(&mut a, VbDispatchOp::Ping { tag: 5, nonce: 50 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 5, nonce: 50 },
                negotiated: granted,
            })
        );
        assert_eq!(
            a.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 50 })
        );
        assert!(
            !a.is_func_request_outstanding(5),
            "recording a ping records no FUNC entry"
        );
        assert_eq!(a.func_correlation().len(), 0);
        for id in [5u32, 6] {
            let _ = dispatch(&mut a, VbDispatchOp::FuncReq { request_id: id });
        }
        assert_eq!(
            a.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 50 }),
            "issuing FUNC leaves the ping exactly as recorded"
        );
        assert_eq!(
            dispatch(&mut a, VbDispatchOp::Pong { tag: 5, nonce: 50 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 5,
                nonce: 50,
                negotiated: granted,
            })
        );
        assert_eq!(a.outstanding_ping(), None);
        assert!(a.is_func_request_outstanding(5), "Pong must not clear FUNC 5");
        assert!(a.is_func_request_outstanding(6), "Pong must not clear FUNC 6");
        assert_eq!(a.func_correlation().len(), 2);

        // Direction B: a FuncResp completion leaves ping untouched.
        let mut b = acked_ready_session();
        for id in [5u32, 6] {
            let _ = dispatch(&mut b, VbDispatchOp::FuncReq { request_id: id });
        }
        let _ = dispatch(&mut b, VbDispatchOp::Ping { tag: 5, nonce: 50 });
        assert_eq!(
            b.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 50 })
        );
        // Cross refusal: FuncResp naming the ping's nonce (never
        // issued as a FUNC id) refuses code 9; ping stands.
        let before = refusal_snapshot(&b);
        assert_eq!(
            dispatch(&mut b, VbDispatchOp::FuncResp { request_id: 50 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 50,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &b,
            format_args!("cross FuncResp{{50}}"),
        );
        // Cross refusal: Pong naming a FUNC id as tag (ping nonce
        // right, tag wrong) refuses code 9; FUNC stands.
        let before = refusal_snapshot(&b);
        assert_eq!(
            dispatch(&mut b, VbDispatchOp::Pong { tag: 6, nonce: 50 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 6,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_refusal_mutated_nothing(&before, &b, format_args!("cross Pong{{6,50}}"));
        // Completing FUNC 5 (same number as the ping tag) leaves
        // the ping exactly as recorded; FUNC 6 survives.
        assert_eq!(
            dispatch(&mut b, VbDispatchOp::FuncResp { request_id: 5 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 5,
                negotiated: granted,
            })
        );
        assert!(!b.is_func_request_outstanding(5));
        assert!(b.is_func_request_outstanding(6));
        assert_eq!(b.func_correlation().len(), 1);
        assert_eq!(
            b.outstanding_ping(),
            Some(VbPingOutstanding { tag: 5, nonce: 50 }),
            "FuncResp must not clear the ping"
        );
        // The ping still completes on its own pair, and FUNC 6
        // survives that completion too.
        assert_eq!(
            dispatch(&mut b, VbDispatchOp::Pong { tag: 5, nonce: 50 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 5,
                nonce: 50,
                negotiated: granted,
            })
        );
        assert_eq!(b.outstanding_ping(), None);
        assert!(b.is_func_request_outstanding(6));
        assert_eq!(b.func_correlation().len(), 1);
    }

    // ── Session-lifecycle corners after Detach (wave 23) ──

    #[test]
    fn detach_then_func_resp_is_unknown_request_zero_mutation() {
        // Pin (1): an id outstanding at Detach is forgotten by
        // the detach pair (both flavours), so its late FuncResp
        // refuses `UnknownRequest{VB_ERR_REQ_UNKNOWN}` (exact
        // code 9) and the post-detach snapshot is untouched.
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for detach_op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let mut session = acked_ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            assert!(session.is_func_request_outstanding(7));
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
            assert_eq!(
                dispatch(&mut session, detach_op),
                Ok(VbDispatchEvent::Accepted {
                    op: detach_op,
                    negotiated: granted,
                })
            );
            assert_eq!(
                session.func_correlation(),
                VbFuncCorrelation::EMPTY,
                "{detach_op:?} forgets the outstanding FUNC table"
            );
            assert!(!session.is_func_request_outstanding(7));
            assert_eq!(
                session.outstanding_ping(),
                None,
                "{detach_op:?} forgets the outstanding ping"
            );
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState {
                    attached: false,
                    attach_acknowledged: false,
                    exported: true,
                    tagged: true,
                    export_id: 1,
                }
            );
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
                Err(VbDispatchError::UnknownRequest {
                    request_id: 7,
                    code: VB_ERR_REQ_UNKNOWN,
                }),
                "late FuncResp{{7}} after {detach_op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("FuncResp{{7}} after {detach_op:?}"),
            );
        }
    }

    #[test]
    fn replayed_pong_after_completion_is_unknown_request_zero_mutation() {
        // Pin (2): replaying the exact tag + nonce of an already
        // completed Pong matches nothing (the slot was freed by
        // the completion) and refuses
        // `UnknownRequest{VB_ERR_REQ_UNKNOWN}` (exact code 9)
        // with the post-completion snapshot untouched.
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 11, nonce: 77 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 11, nonce: 77 },
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 11, nonce: 77 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 11,
                nonce: 77,
                negotiated: granted,
            })
        );
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 11, nonce: 77 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 11,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "replayed Pong{{11,77}}"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("replayed Pong{{11,77}}"),
        );
    }

    #[test]
    fn pong_after_detach_is_unknown_request_zero_mutation() {
        // Pin (3): a ping outstanding at Detach is forgotten by
        // the detach pair (both flavours), so its late Pong —
        // tag and nonce both as recorded — refuses
        // `UnknownRequest{VB_ERR_REQ_UNKNOWN}` (exact code 9,
        // the refusal carrying the Pong's tag) with the
        // post-detach snapshot untouched.
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for detach_op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let mut session = acked_ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
            assert_eq!(
                dispatch(&mut session, detach_op),
                Ok(VbDispatchEvent::Accepted {
                    op: detach_op,
                    negotiated: granted,
                })
            );
            assert_eq!(session.outstanding_ping(), None);
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
                Err(VbDispatchError::UnknownRequest {
                    request_id: 3,
                    code: VB_ERR_REQ_UNKNOWN,
                }),
                "late Pong{{3,4}} after {detach_op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("Pong{{3,4}} after {detach_op:?}"),
            );
        }
    }

    #[test]
    fn detach_then_reattach_same_func_id_issues_fresh_accepted() {
        // Pin (4): Detach forgets the FUNC correlation, so no
        // stale entry survives into the next attachment: a
        // second HELLO refuses bad-state untouched, an Attach
        // send alone does not re-open the FuncReq gate, and
        // after the fresh AttachAck the same id issues a fresh
        // `Accepted` (never `DuplicateRequest`).
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
        // A second HELLO in Ready refuses bad-state (exact code
        // 5), snapshot untouched: it neither reopens nor
        // renegotiates the detached session.
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            }
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second HELLO after Detach"),
        );
        // Attach send alone does not set the acknowledgement:
        // the same id still refuses the gate, untouched.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            })
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("FuncReq{{7}} after Attach only"),
        );
        // The fresh AttachAck re-opens the gate and the same id
        // is fresh: Accepted, recorded, exactly once.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "same id after Detach + re-AttachAck is fresh, not duplicate"
        );
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        assert_eq!(session.outstanding_ping(), None);
    }

    // ── VB1 purity corners around re-entry (wave 24) ──

    #[test]
    fn second_hello_in_ready_preserves_dirty_triple_snapshot() {
        // Pin (1): a refused second HELLO in `Ready` (negotiating
        // and refusing windows alike — state checked first, no
        // renegotiation) preserves the dirty triple exactly: the
        // FUNC table, the outstanding ping and the sub-state,
        // counter included, are snapshot-untouched (code 5).
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        for hello in [
            VbHello::new(1, 1, u32::MAX),
            VbHello::new(0, 0, 0),
            VbHello::new(2, 2, 0),
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                session.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                },
                "second HELLO {hello:?} in Ready"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("second HELLO {hello:?} in Ready"),
            );
            assert_eq!(session.negotiated(), Some(granted));
            assert_dirty_beside_states(&session);
            assert_eq!(session.export_id(), 1);
            assert_eq!(session.next_export_id, 2, "second HELLO never re-arms");
        }
    }

    #[test]
    fn bye_then_hello_reentry_starts_erased_and_reexport_mints_one_again() {
        // Pin (2): BYE erases every beside-state on the way into
        // `AwaitingByeAck` (func table empty, ping `None`, held
        // `export_id` cleared to `0`) but does NOT re-arm the
        // mint counter — only entering `Ready` does. The public
        // HELLO after BYE refuses bad-state there and, after the
        // `BYE_ACK` confirm, `Closed` answers `Closed`: neither
        // re-enters `Ready` nor revives a dirty table. The one
        // Ready entry (white-box forged `AwaitingHello`, as in
        // wave 15 — the public API's `AwaitingHello` is only
        // `new()`) starts erased with the counter re-armed at
        // `1`, so a re-`Export` mints `1` again, never `2`.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };

        // Public leg: dirty -> BYE -> refused HELLO -> confirm.
        let mut session = dirty_ready_session();
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(session.export_id(), 0, "BYE clears the held id");
        assert_eq!(
            session.next_export_id, 2,
            "BYE erases beside-states but never re-arms the counter"
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            },
            "HELLO after BYE, confirm still outstanding"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HELLO after BYE in AwaitingByeAck"),
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_beside_states_empty(&session);
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "Closed never re-enters Ready"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HELLO in Closed after BYE/BYE_ACK"),
        );
        assert_beside_states_empty(&session);

        // Entry leg: the erased post-BYE session, forged back to
        // `AwaitingHello`, re-enters `Ready` erased and re-armed;
        // the re-Export mints `1` again (actual counter behavior).
        let mut reentry = dirty_ready_session();
        assert_eq!(
            dispatch(&mut reentry, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(reentry.next_export_id, 2, "BYE alone leaves the counter at 2");
        reentry.state = VbSessionState::AwaitingHello;
        assert_eq!(
            reentry.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert!(reentry.is_ready());
        assert_beside_states_empty(&reentry);
        assert_eq!(reentry.export_id(), 0, "Ready entry clears the held id");
        assert_eq!(reentry.next_export_id, 1, "Ready entry re-arms the counter at 1");
        assert_eq!(
            dispatch(&mut reentry, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            })
        );
        assert_eq!(
            reentry.export_id(),
            1,
            "re-Export after re-entry mints 1 again, not 2"
        );
        assert_eq!(reentry.next_export_id, 2);
        assert_eq!(
            dispatch(&mut reentry, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            })
        );
        assert_eq!(reentry.export_id(), 1, "re-export while exported never remints");
        assert_eq!(
            reentry.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            }
        );
        assert_eq!(reentry.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(reentry.outstanding_ping(), None);
    }

    #[test]
    fn stray_bye_ack_in_ready_preserves_outstanding_func_and_ping_snapshot() {
        // Pin (3): a stray `BYE_ACK` in `Ready` (no BYE
        // outstanding) is the skeleton `Accepted` row, not the
        // confirm: with a FUNC table and a ping outstanding it
        // preserves both — and the whole dirty triple — exactly,
        // snapshot-untouched, on the first and the second stray.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        for stray in 1..=2 {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::ByeAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::ByeAck,
                    negotiated: granted,
                }),
                "stray BYE_ACK #{stray} in Ready"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("stray BYE_ACK #{stray} in Ready"),
            );
            assert!(session.is_ready());
            assert_dirty_beside_states(&session);
            assert!(session.is_func_request_outstanding(7));
            assert!(session.is_func_request_outstanding(8));
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
            assert_eq!(session.export_id(), 1);
        }
    }

    #[test]
    fn detach_ack_twice_after_detach_is_idempotent_accepted_snapshot() {
        // Pin (4): `DetachAck` twice in a row after an accepted
        // `Detach` (which already forgot the FUNC table and the
        // ping): each is an idempotent `Accepted` and mutates
        // nothing further — the post-detach snapshot stands
        // exact through both confirms.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        for confirm in 1..=2 {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::DetachAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::DetachAck,
                    negotiated: granted,
                }),
                "DetachAck confirm #{confirm} after Detach"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("DetachAck confirm #{confirm} after Detach"),
            );
            assert!(session.is_ready());
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            assert!(!session.is_func_request_outstanding(7));
            assert_eq!(session.outstanding_ping(), None);
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState {
                    attached: false,
                    attach_acknowledged: false,
                    exported: true,
                    tagged: true,
                    export_id: 1,
                },
                "DetachAck #{confirm} leaves exported/tagged/export_id standing"
            );
            assert_eq!(session.export_id(), 1);
        }
    }

    // ── VB1 AwaitingByeAck op grid from a dirty state (wave 25) ──
    //
    // The `AwaitingByeAck` dispatch arm is state-first: it matches
    // only `ByeAck` (the confirm into `Closed`, erasing every
    // beside-state) and refuses every other kind `BadState` with
    // `VB_ERR_BAD_STATE`, whatever the op would have meant in
    // `Ready`. The public `Bye` entry already erases the
    // beside-states (pinned in the wave-15/24 legs above), so a
    // dirty `AwaitingByeAck` is not reachable through the public
    // API; the fixture below forges it white-box (the wave-15/24
    // forged-state technique) to prove refusal purity — dirty
    // triple, counter included, snapshot-untouched — and the
    // confirm's erasure on dirty input. There is no `Close`
    // dispatch variant (`ALL` is the 14 non-HELLO kinds, pinned by
    // the enumeration test): `close()` is the close row, pinned
    // in the confirm test.

    fn forged_dirty_awaiting_bye_ack_session() -> VbSession {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        assert_eq!(session.negotiated(), Some(granted));
        session.state = VbSessionState::AwaitingByeAck {
            version: granted.version,
            features: granted.features,
        };
        assert_eq!(
            session.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(session.negotiated(), Some(granted));
        assert_dirty_beside_states(&session);
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        // The wave-17 accessor masks outside `Ready` (0) even
        // though the held field still reads the minted 1.
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.ready_sub_state().export_id, 1);
        session
    }

    #[test]
    fn awaiting_bye_ack_dirty_grid_refuses_every_op_except_bye_ack_zero_mutation() {
        // Every `VbDispatchOp::ALL` kind except `ByeAck`, driven
        // from a dirty `AwaitingByeAck` (attached + acked +
        // exported + tagged, FUNC ids 7/8 outstanding, ping
        // {3, 4} outstanding), each on a fresh fixture: exact
        // `Err(BadState)` + §6 code 5, and a zero-mutation
        // snapshot — state, negotiation, dirty triple and mint
        // counter all stand. Identities are chosen against the
        // fixture so a `Ready` reading would accept or complete:
        // fresh `FuncReq` 9, outstanding `FuncResp` 7, fresh
        // `Ping` (5, 6), matching `Pong` (3, 4). `ByeAck` — the
        // sole transitioning op — is pinned in the next test.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let grid = [
            VbDispatchOp::HelloAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
            VbDispatchOp::Attach,
            VbDispatchOp::AttachAck,
            VbDispatchOp::Detach,
            VbDispatchOp::DetachAck,
            VbDispatchOp::Bye,
            VbDispatchOp::Err,
            VbDispatchOp::Ping { tag: 5, nonce: 6 },
            VbDispatchOp::Pong { tag: 3, nonce: 4 },
            VbDispatchOp::FuncReq { request_id: 9 },
            VbDispatchOp::FuncResp { request_id: 7 },
        ];
        assert_eq!(grid.len(), 13, "ALL minus the ByeAck confirm");
        let mut refused = 0u32;
        for op in grid {
            let mut session = forged_dirty_awaiting_bye_ack_session();
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "AwaitingByeAck dirty {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("AwaitingByeAck dirty {op:?}"),
            );
            assert_eq!(session.state(), awaiting, "{op:?}");
            assert_eq!(session.negotiated(), Some(granted), "{op:?}");
            assert_dirty_beside_states(&session);
            assert_eq!(session.next_export_id, 2, "{op:?}");
            // State is checked before the op kind, so no `Ready`
            // semantics fire: detach forgetfulness (wave 23) does
            // not forget, a fresh FuncReq records nothing, an
            // outstanding FuncResp completes nothing, a fresh Ping
            // replaces nothing, a matching Pong completes nothing.
            match op {
                VbDispatchOp::Detach | VbDispatchOp::DetachAck => {
                    assert!(
                        session.is_func_request_outstanding(7),
                        "{op:?}: refused detach must not forget FUNC ids"
                    );
                    assert_eq!(
                        session.outstanding_ping(),
                        Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                        "{op:?}: refused detach must not forget the ping"
                    );
                }
                VbDispatchOp::FuncReq { .. } => {
                    assert!(!session.is_func_request_outstanding(9), "{op:?}");
                }
                VbDispatchOp::FuncResp { .. } => {
                    assert!(session.is_func_request_outstanding(7), "{op:?}");
                }
                VbDispatchOp::Ping { .. } | VbDispatchOp::Pong { .. } => {
                    assert_eq!(
                        session.outstanding_ping(),
                        Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                        "{op:?}"
                    );
                }
                _ => {}
            }
            refused += 1;
        }
        assert_eq!(refused, 13);
    }

    #[test]
    fn awaiting_bye_ack_dirty_hello_windows_preserve_snapshot_then_confirm_lands() {
        // HELLO is not a dispatch op, but it is a legal arrival
        // shape to drive here: negotiating and refusing windows
        // alike refuse bad-state in `AwaitingByeAck` (state first,
        // the window never runs), as does the unclassified
        // non-HELLO twin — each snapshot-untouched on the dirty
        // fixture, sequentially on one session, and the refusals
        // consume nothing: the `ByeAck` confirm still lands.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = forged_dirty_awaiting_bye_ack_session();
        for hello in [
            VbHello::new(1, 1, u32::MAX),
            VbHello::new(1, 1, 0),
            VbHello::new(0, 0, 0),
            VbHello::new(2, 2, 0),
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                session.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                },
                "HELLO {hello:?} in dirty AwaitingByeAck"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("HELLO {hello:?} in dirty AwaitingByeAck"),
            );
            assert_eq!(session.state(), awaiting, "HELLO {hello:?}");
            assert_eq!(session.negotiated(), Some(granted), "HELLO {hello:?}");
            assert_dirty_beside_states(&session);
        }
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            },
            "unclassified non-HELLO in dirty AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("unclassified non-HELLO in dirty AwaitingByeAck"),
        );
        assert_eq!(session.state(), awaiting);
        assert_dirty_beside_states(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refusals consumed nothing: the confirm still lands"
        );
        assert!(session.is_closed());
        assert_beside_states_empty(&session);
    }

    #[test]
    fn awaiting_bye_ack_bye_ack_confirm_erases_dirty_state_and_close_row() {
        // The sole transitioning op: `ByeAck` in dirty
        // `AwaitingByeAck` accepts with the held negotiation
        // verbatim and erases every beside-state into `Closed`
        // (FUNC table forgotten, ping slot cleared, held
        // `export_id` 0) — but never re-arms the mint counter,
        // which only entering `Ready` does. Terminal afterwards.
        // The `close()` row (no `Close` dispatch variant exists)
        // erases identically from the same dirty fixture.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VbDispatchOp::ALL.len(), 14);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = forged_dirty_awaiting_bye_ack_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert!(session.is_closed());
        assert!(!session.is_awaiting_bye_ack());
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!session.is_func_request_outstanding(7));
        assert!(!session.is_func_request_outstanding(8));
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(session.export_id(), 0);
        assert_eq!(
            session.next_export_id, 2,
            "the confirm never re-arms the mint counter"
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "second BYE_ACK after the confirm"
        );
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "HELLO after the confirm never reopens"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("post-confirm terminal refusals"),
        );

        let mut direct = forged_dirty_awaiting_bye_ack_session();
        assert_eq!(direct.close(), VbSessionEvent::Closed);
        assert_eq!(direct.state(), VbSessionState::Closed);
        assert_eq!(direct.negotiated(), None);
        assert_beside_states_empty(&direct);
        assert_eq!(direct.next_export_id, 2, "close() never re-arms either");
        assert_eq!(
            dispatch(&mut direct, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE_ACK after close() from AwaitingByeAck"
        );
    }

    // ── Export-family refusal purity (wave 26) ──
    //
    // Bodies first: in Ready the Export/ExportAck arm accepts
    // and mints only when the exported flag is clear; while
    // already exported it accepts without reminting and
    // without advancing the mint counter. Attach/AttachAck
    // gate on the exported flag alone. The grids below pin
    // accepted-no-remint zero mutation where the arm accepts,
    // and the exact BadState refusal only where the gate or
    // the state actually refuses. No defect was demonstrated
    // against these bodies, so this section is pins only.

    #[test]
    fn second_export_while_exported_accepted_no_remint_snapshot_grid() {
        // Wave-26 pin (1): a second Export (and, by the same
        // arm, a second ExportAck, and either kind after the
        // other kind minted) while already exported in Ready
        // accepts with the held negotiation verbatim and
        // mutates nothing at all — export_id stays 1 and the
        // mint counter stays at 2 — whether attached or not:
        // exported-only, exported after an Attach send,
        // exported after ExportAck-first, exported after a
        // detach (exported stands), and the fully dirty
        // fixture (acked, tagged, FUNC 7/8 out, ping out).
        fn exported_only() -> VbSession {
            let mut session = ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            session
        }
        fn exported_attached_send() -> VbSession {
            let mut session = ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::Attach);
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            session
        }
        fn exported_ack_first_only() -> VbSession {
            let mut session = ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::ExportAck);
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            session
        }
        fn exported_detached() -> VbSession {
            let mut session = ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
            let _ = dispatch(&mut session, VbDispatchOp::Detach);
            let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
            session
        }
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let builders: [(&str, fn() -> VbSession); 5] = [
            ("exported-only", exported_only),
            ("exported-attached-send", exported_attached_send),
            ("exported-ack-first-only", exported_ack_first_only),
            ("exported-detached", exported_detached),
            ("exported-dirty", dirty_ready_session),
        ];
        let mut accepted = 0u32;
        for (label, build) in builders {
            for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
                let mut session = build();
                assert!(session.is_ready(), "{label}");
                assert!(session.ready_sub_state().exported, "{label}");
                assert_eq!(session.ready_sub_state().export_id, 1, "{label}");
                assert_eq!(session.export_id(), 1, "{label}");
                assert_eq!(session.next_export_id, 2, "{label}: one mint consumed");
                assert_eq!(
                    session.outstanding_ping(),
                    Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                    "{label}"
                );
                let before = refusal_snapshot(&session);
                assert_eq!(
                    dispatch(&mut session, op),
                    Ok(VbDispatchEvent::Accepted {
                        op,
                        negotiated: granted,
                    }),
                    "{label} second {op:?}: accepted, not refused"
                );
                assert_refusal_mutated_nothing(
                    &before,
                    &session,
                    format_args!("{label} second {op:?}"),
                );
                assert_eq!(session.export_id(), 1, "{label} {op:?}: no remint");
                assert_eq!(session.next_export_id, 2, "{label} {op:?}: counter unmoved");
                accepted += 1;
            }
        }
        assert_eq!(accepted, 10, "5 exported builders x 2 export kinds");
    }

    #[test]
    fn export_ack_before_any_export_mints_in_ready_refuses_outside_ready() {
        // Wave-26 pin (2), per the bodies: ExportAck before
        // any Export is NOT a refusal in Ready — the export
        // arm treats either kind as the first mint, so it
        // accepts, sets exported, mints 1 and advances the
        // counter to 2, and mutates nothing else (a ping
        // outstanding stands, FUNC stays empty, attached /
        // ack / tagged stay clear). The exact refusal with no
        // mint is the state-first reading outside Ready:
        // BadState in AwaitingHello and AwaitingByeAck,
        // TerminalClosed in Closed, each carrying code 5
        // (VB_ERR_BAD_STATE) and snapshot-untouched.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "first ExportAck in Ready mints; it needs no prior Export"
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            },
            "only exported and export_id moved"
        );
        assert_eq!(session.export_id(), 1);
        assert_eq!(session.next_export_id, 2, "one mint consumed");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 }),
            "the mint disturbs no outstanding ping"
        );

        let mut awaiting_hello = VbSession::new();
        let before = refusal_snapshot(&awaiting_hello);
        assert_eq!(
            dispatch(&mut awaiting_hello, VbDispatchOp::ExportAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "ExportAck before HELLO"
        );
        assert_refusal_mutated_nothing(
            &before,
            &awaiting_hello,
            format_args!("ExportAck in AwaitingHello"),
        );
        assert_eq!(awaiting_hello.export_id(), 0, "no mint pre-HELLO");
        assert_eq!(awaiting_hello.next_export_id, 1, "no mint pre-HELLO");

        let mut awaiting_bye_ack = ready_session();
        let _ = dispatch(&mut awaiting_bye_ack, VbDispatchOp::Bye);
        assert!(awaiting_bye_ack.is_awaiting_bye_ack());
        let before = refusal_snapshot(&awaiting_bye_ack);
        assert_eq!(
            dispatch(&mut awaiting_bye_ack, VbDispatchOp::ExportAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "ExportAck in AwaitingByeAck before any Export minted"
        );
        assert_refusal_mutated_nothing(
            &before,
            &awaiting_bye_ack,
            format_args!("ExportAck in AwaitingByeAck"),
        );
        assert_eq!(awaiting_bye_ack.next_export_id, 1, "no mint awaiting BYE_ACK");

        let mut closed = ready_session();
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        let before = refusal_snapshot(&closed);
        assert_eq!(
            dispatch(&mut closed, VbDispatchOp::ExportAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "ExportAck in Closed before any Export minted"
        );
        assert_refusal_mutated_nothing(
            &before,
            &closed,
            format_args!("ExportAck in Closed"),
        );
        assert_eq!(closed.next_export_id, 1, "no mint in Closed");
    }

    #[test]
    fn double_export_ack_second_accepted_id_unchanged_snapshot() {
        // Wave-26 pin (3): the second ExportAck in Ready
        // accepts exactly like the first kind-repeat does —
        // Ok Accepted with the held negotiation — and is
        // snapshot-untouched: export_id stays 1, the counter
        // stays at 2, a third ExportAck does the same, and
        // the sequence on an already-dirty exported session
        // (first mint via the Export path) is untouched too.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "first ExportAck mints 1"
        );
        assert_eq!(session.export_id(), 1);
        for repeat in 1..=2u32 {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::ExportAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::ExportAck,
                    negotiated: granted,
                }),
                "repeat ExportAck number {repeat}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("repeat ExportAck number {repeat}"),
            );
            assert_eq!(session.export_id(), 1, "repeat {repeat}: id unchanged");
            assert_eq!(session.next_export_id, 2, "repeat {repeat}: no remint");
        }

        let mut dirty = dirty_ready_session();
        for repeat in 1..=2u32 {
            let before = refusal_snapshot(&dirty);
            assert_eq!(
                dispatch(&mut dirty, VbDispatchOp::ExportAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::ExportAck,
                    negotiated: granted,
                }),
                "dirty repeat ExportAck number {repeat}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &dirty,
                format_args!("dirty repeat ExportAck number {repeat}"),
            );
            assert_dirty_beside_states(&dirty);
            assert_eq!(dirty.next_export_id, 2, "dirty repeat {repeat}: no remint");
        }
    }

    #[test]
    fn attach_before_export_refuses_snapshot_attach_ack_gate_is_exported() {
        // Wave-26 pin (4), per the bodies: in Ready the
        // Attach and AttachAck arms gate on the exported
        // flag alone, checked before anything is set. Before
        // any Export/ExportAck both refuse BadState carrying
        // code 5, snapshot-untouched — FUNC table, ping slot
        // and export state (flag, held id, counter) all
        // stand. Two fixtures: the publicly reachable fresh
        // Ready with a ping outstanding (FUNC necessarily
        // empty there, since FuncReq needs the ack that needs
        // the export), and a forged dirty Ready with the
        // export cleared white-box — not publicly reachable,
        // stated honestly — so the refusal is also proved
        // against FUNC ids 7/8 outstanding. After an Export,
        // by contrast, AttachAck before any Attach send
        // accepts (the gate is exported, not a prior send),
        // which the last leg pins so the two readings cannot
        // be confused.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        fn forged_dirty_not_exported() -> VbSession {
            let mut session = dirty_ready_session();
            session.sub_state.exported = false;
            session.sub_state.export_id = 0;
            session.next_export_id = 1;
            session
        }
        let forged_sub_state = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: false,
            tagged: true,
            export_id: 0,
        };

        // Public leg: fresh Ready, ping outstanding, nothing
        // exported; both attach kinds refuse in sequence on
        // one session and consume nothing.
        let mut fresh = ready_session();
        let _ = dispatch(&mut fresh, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let before = refusal_snapshot(&fresh);
            assert_eq!(
                dispatch(&mut fresh, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "fresh Ready {op:?} before any Export"
            );
            assert_refusal_mutated_nothing(
                &before,
                &fresh,
                format_args!("fresh Ready {op:?} before Export"),
            );
            assert_eq!(fresh.ready_sub_state(), VbReadySubState::EMPTY, "{op:?}");
            assert_eq!(fresh.export_id(), 0, "{op:?}");
            assert_eq!(fresh.next_export_id, 1, "{op:?}");
            assert_eq!(fresh.func_correlation(), VbFuncCorrelation::EMPTY, "{op:?}");
            assert_eq!(
                fresh.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "{op:?}: refused attach leaves the ping standing"
            );
        }
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "the refusals consumed nothing: Export still mints first"
        );
        assert_eq!(fresh.export_id(), 1);
        assert_eq!(
            fresh.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );

        // Forged dirty leg: FUNC 7/8 and the ping outstanding
        // with exported cleared; each attach kind refuses on
        // a fresh fixture, snapshot-untouched across the
        // whole triple including the counter.
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let mut forged = forged_dirty_not_exported();
            assert_eq!(forged.ready_sub_state(), forged_sub_state, "{op:?} fixture");
            assert!(forged.is_func_request_outstanding(7), "{op:?} fixture");
            assert!(forged.is_func_request_outstanding(8), "{op:?} fixture");
            let before = refusal_snapshot(&forged);
            assert_eq!(
                dispatch(&mut forged, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty not-exported {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &forged,
                format_args!("forged dirty not-exported {op:?}"),
            );
            assert_eq!(forged.ready_sub_state(), forged_sub_state, "{op:?}");
            assert_eq!(forged.export_id(), 0, "{op:?}: refusal mints nothing");
            assert_eq!(forged.next_export_id, 1, "{op:?}: refusal moves no counter");
            assert!(forged.is_func_request_outstanding(7), "{op:?}: FUNC stands");
            assert!(forged.is_func_request_outstanding(8), "{op:?}: FUNC stands");
            assert_eq!(forged.func_correlation().len(), 2, "{op:?}");
            assert_eq!(
                forged.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "{op:?}: ping stands"
            );
        }

        // Post-export leg: the gate is the exported flag, so
        // AttachAck with no prior Attach send accepts and
        // sets attached plus ack, leaving id, counter, FUNC
        // and ping untouched; Attach alone sets attached
        // only and never the ack.
        let mut ack_first = ready_session();
        let _ = dispatch(&mut ack_first, VbDispatchOp::Export);
        let _ = dispatch(&mut ack_first, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            dispatch(&mut ack_first, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "AttachAck before any Attach send, after Export"
        );
        assert_eq!(
            ack_first.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: false,
                export_id: 1,
            }
        );
        assert_eq!(ack_first.next_export_id, 2);
        assert_eq!(ack_first.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            ack_first.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );

        let mut send_first = ready_session();
        let _ = dispatch(&mut send_first, VbDispatchOp::Export);
        let _ = dispatch(&mut send_first, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            dispatch(&mut send_first, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "Attach after Export"
        );
        assert_eq!(
            send_first.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            },
            "the send alone never sets the ack"
        );
        assert_eq!(send_first.next_export_id, 2);
        assert_eq!(
            send_first.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );
    }

    // -- Err and HelloAck purity pins (wave 27) --
    //
    // Dedicated snapshot pins for the two flag-free CTL kinds
    // that have no dedicated dispatch arm: in Ready both fall
    // through the catch-all Accepted row, and in every other
    // state the state-first arms refuse or confirm before the
    // op kind is examined. Outcomes below are stated from
    // those bodies, with exact variant and code equality plus
    // a full snapshot comparison (state, negotiation,
    // sub-state, FUNC table, ping slot, mint counter) across
    // each call. Fixtures are labeled by reachability: public
    // legs are built only through on_hello, dispatch and
    // close; the dirty AwaitingByeAck and dirty Closed legs
    // are forged white-box, because every public entry into
    // those states erases the beside-states first.

    #[test]
    fn err_op_purity_across_every_state_snapshot() {
        // Pin (1): the Err op in AwaitingHello, Ready clean,
        // Ready dirty with FUNC and ping outstanding,
        // AwaitingByeAck dirty, and Closed. Exact outcome per
        // state: BadState refusal pre-HELLO and awaiting the
        // confirm, Accepted with the held negotiation in
        // Ready, TerminalClosed once closed -- each with zero
        // mutation, so no leg consumes or disturbs anything.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };

        // AwaitingHello (public fresh session): refused
        // bad-state, snapshot untouched, and the refusal
        // consumes nothing -- a later HELLO still accepts.
        let mut fresh = VbSession::new();
        let before = refusal_snapshot(&fresh);
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Err),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in AwaitingHello"
        );
        assert_refusal_mutated_nothing(
            &before,
            &fresh,
            format_args!("Err in AwaitingHello"),
        );
        assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
        assert_eq!(fresh.negotiated(), None);
        assert_beside_states_empty(&fresh);
        assert_eq!(
            fresh.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted),
            "Err pre-HELLO consumed nothing: HELLO still accepts"
        );
        assert!(fresh.is_ready());

        // Ready clean (public): the catch-all Accepted row
        // carries the op and the held negotiation verbatim
        // and mutates nothing at all.
        let mut clean = ready_session();
        assert_beside_states_empty(&clean);
        let before = refusal_snapshot(&clean);
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::Err),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Err,
                negotiated: granted,
            }),
            "Err in Ready clean"
        );
        assert_refusal_mutated_nothing(
            &before,
            &clean,
            format_args!("Err in Ready clean"),
        );
        assert!(clean.is_ready());
        assert_eq!(clean.negotiated(), Some(granted));
        assert_beside_states_empty(&clean);
        assert_eq!(clean.export_id(), 0);
        assert_eq!(clean.next_export_id, 1);

        // Ready dirty (public dispatch chain: attached and
        // acked and exported and tagged, FUNC ids 7 and 8
        // outstanding, ping tag 3 nonce 4 outstanding): Err
        // accepts in place and the whole dirty triple stands.
        let mut dirty = dirty_ready_session();
        let before = refusal_snapshot(&dirty);
        assert_eq!(
            dispatch(&mut dirty, VbDispatchOp::Err),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Err,
                negotiated: granted,
            }),
            "Err in Ready dirty"
        );
        assert_refusal_mutated_nothing(
            &before,
            &dirty,
            format_args!("Err in Ready dirty"),
        );
        assert!(dirty.is_ready());
        assert_eq!(dirty.negotiated(), Some(granted));
        assert_dirty_beside_states(&dirty);
        assert_eq!(dirty.export_id(), 1);
        assert_eq!(dirty.next_export_id, 2);

        // AwaitingByeAck dirty (forged white-box; the public
        // Bye row erases before landing there): state first,
        // so Err refuses bad-state and the dirty triple, held
        // negotiation and mint counter all stand untouched.
        let mut forged_awaiting = forged_dirty_awaiting_bye_ack_session();
        let before = refusal_snapshot(&forged_awaiting);
        assert_eq!(
            dispatch(&mut forged_awaiting, VbDispatchOp::Err),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in AwaitingByeAck dirty"
        );
        assert_refusal_mutated_nothing(
            &before,
            &forged_awaiting,
            format_args!("Err in AwaitingByeAck dirty"),
        );
        assert_eq!(
            forged_awaiting.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(forged_awaiting.negotiated(), Some(granted));
        assert_dirty_beside_states(&forged_awaiting);
        assert_eq!(forged_awaiting.next_export_id, 2);

        // AwaitingByeAck public leg: dispatch Bye from Ready,
        // then Err refuses bad-state snapshot-untouched and
        // consumes nothing -- the ByeAck confirm still lands.
        let mut awaiting = ready_session();
        assert_eq!(
            dispatch(&mut awaiting, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(awaiting.is_awaiting_bye_ack());
        assert_beside_states_empty(&awaiting);
        let before = refusal_snapshot(&awaiting);
        assert_eq!(
            dispatch(&mut awaiting, VbDispatchOp::Err),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in AwaitingByeAck public"
        );
        assert_refusal_mutated_nothing(
            &before,
            &awaiting,
            format_args!("Err in AwaitingByeAck public"),
        );
        assert_eq!(
            dispatch(&mut awaiting, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "Err consumed nothing: the confirm still lands"
        );
        assert!(awaiting.is_closed());
        assert_beside_states_empty(&awaiting);

        // Closed (public: close() from a dirty Ready, which
        // erases on entry): Err refuses terminal-closed with
        // the same bad-state code, snapshot untouched.
        let mut closed = dirty_ready_session();
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert!(closed.is_closed());
        assert_beside_states_empty(&closed);
        let before = refusal_snapshot(&closed);
        assert_eq!(
            dispatch(&mut closed, VbDispatchOp::Err),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in Closed public"
        );
        assert_refusal_mutated_nothing(
            &before,
            &closed,
            format_args!("Err in Closed public"),
        );
        assert_eq!(closed.state(), VbSessionState::Closed);
        assert_eq!(closed.negotiated(), None);
        assert_beside_states_empty(&closed);

        // Closed dirty (forged white-box: unreachable through
        // the public API, where every Closed entry erases):
        // Err still refuses terminal-closed and the held
        // dirty fields are not cleared by the refusal itself.
        let mut forged_closed = dirty_ready_session();
        forged_closed.state = VbSessionState::Closed;
        assert_eq!(forged_closed.state(), VbSessionState::Closed);
        assert_dirty_beside_states(&forged_closed);
        let before = refusal_snapshot(&forged_closed);
        assert_eq!(
            dispatch(&mut forged_closed, VbDispatchOp::Err),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in Closed forged dirty"
        );
        assert_refusal_mutated_nothing(
            &before,
            &forged_closed,
            format_args!("Err in Closed forged dirty"),
        );
        assert_eq!(forged_closed.state(), VbSessionState::Closed);
        assert_eq!(forged_closed.negotiated(), None);
        assert_dirty_beside_states(&forged_closed);
        assert_eq!(forged_closed.next_export_id, 2);
    }

    #[test]
    fn hello_ack_first_op_in_awaiting_hello_refuses_bad_state_snapshot() {
        // Pin (2): HelloAck as the very first dispatch on a
        // fresh session. HelloAck is a dispatch op, not the
        // HELLO arrival itself, so the state-first arm refuses
        // it bad-state before any negotiation could run:
        // exact Err variant and code, zero mutation, and the
        // session still admits its first HELLO afterwards.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = VbSession::new();
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::HelloAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "HelloAck as first op in AwaitingHello"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HelloAck as first op in AwaitingHello"),
        );
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted),
            "the first-op refusal consumed nothing: HELLO still accepts"
        );
        assert!(session.is_ready());
        assert_beside_states_empty(&session);
    }

    #[test]
    fn hello_ack_repeated_in_ready_after_ack_granted_is_idempotent_accepted() {
        // Pin (3): HelloAck repeated in Ready after the ack
        // grant. Both readings of the grant are pinned, each
        // with two sequential dispatches on one session: the
        // HELLO grant that entered Ready, and the AttachAck
        // grant on top of it. Each dispatch is the catch-all
        // Accepted row carrying the op and the held
        // negotiation verbatim, and the snapshot stands exact
        // through both repeats -- no re-ack, no flag change,
        // no counter movement.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };

        // After the HELLO grant (public clean Ready): two
        // HelloAck dispatches accept idempotently and leave
        // the empty beside-states untouched.
        let mut clean = ready_session();
        for repeat in 1..=2 {
            let before = refusal_snapshot(&clean);
            assert_eq!(
                dispatch(&mut clean, VbDispatchOp::HelloAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::HelloAck,
                    negotiated: granted,
                }),
                "HelloAck repeat #{repeat} in Ready clean"
            );
            assert_refusal_mutated_nothing(
                &before,
                &clean,
                format_args!("HelloAck repeat #{repeat} in Ready clean"),
            );
            assert!(clean.is_ready());
            assert_eq!(clean.negotiated(), Some(granted));
            assert_beside_states_empty(&clean);
            assert_eq!(clean.export_id(), 0);
            assert_eq!(clean.next_export_id, 1);
        }

        // After the AttachAck grant (public acked Ready:
        // exported, attached and attach-acknowledged, mint
        // spent): the ack flag and the held export id stand
        // exact through both repeats.
        let mut acked = acked_ready_session();
        assert!(acked.ready_sub_state().attach_acknowledged);
        for repeat in 1..=2 {
            let before = refusal_snapshot(&acked);
            assert_eq!(
                dispatch(&mut acked, VbDispatchOp::HelloAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::HelloAck,
                    negotiated: granted,
                }),
                "HelloAck repeat #{repeat} in Ready after AttachAck"
            );
            assert_refusal_mutated_nothing(
                &before,
                &acked,
                format_args!("HelloAck repeat #{repeat} after AttachAck grant"),
            );
            assert!(acked.is_ready());
            assert_eq!(acked.negotiated(), Some(granted));
            assert_eq!(
                acked.ready_sub_state(),
                VbReadySubState {
                    attached: true,
                    attach_acknowledged: true,
                    exported: true,
                    tagged: false,
                    export_id: 1,
                },
                "HelloAck repeat #{repeat} leaves the ack grant standing"
            );
            assert_eq!(acked.export_id(), 1);
            assert_eq!(acked.next_export_id, 2);
            assert_eq!(acked.func_correlation(), VbFuncCorrelation::EMPTY);
            assert_eq!(acked.outstanding_ping(), None);
        }
    }

    // ── Wave-28 HELLO grid: literal cells, state and purity ──
    //
    // Fresh-session pin over (peer_min, peer_max, offered_features)
    // with literal per-cell expectations derived by hand from the
    // documented rule before running: first match wins in the
    // order inverted window, peer below our floor, peer above our
    // ceiling, else the greatest common version. The frozen our
    // window is [1, 1] and the v1 feature set is empty, so every
    // accepted cell grants version 1 with features 0 whatever the
    // offer, and every refused cell grants nothing at all. The
    // companion second-HELLO and Closed legs pin the state-first
    // arms of on_hello (negotiation is never re-run there).

    fn assert_fresh_hello_cell(
        peer_min: u16,
        peer_max: u16,
        offered: u32,
        expected: Result<VbHelloNegotiated, VbVersionError>,
    ) {
        assert_eq!(
            negotiate_hello(peer_min, peer_max, offered),
            expected,
            "pure ({peer_min}, {peer_max}, {offered})"
        );
        let mut session = VbSession::new();
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1);
        let event = session.on_hello(VbHello::new(peer_min, peer_max, offered));
        match expected {
            Ok(negotiated) => {
                assert_eq!(
                    event,
                    VbSessionEvent::HelloAccepted(negotiated),
                    "accept ({peer_min}, {peer_max}, {offered})"
                );
                assert_eq!(
                    session.state(),
                    VbSessionState::Ready {
                        version: negotiated.version,
                        features: negotiated.features,
                    },
                    "accept ({peer_min}, {peer_max}, {offered})"
                );
                assert_eq!(session.negotiated(), Some(negotiated));
                assert!(session.is_ready());
                assert!(!session.is_closed());
                assert_beside_states_empty(&session);
                assert_eq!(session.export_id(), 0);
                assert_eq!(session.next_export_id, 1);
            }
            Err(error) => {
                assert_eq!(
                    event,
                    VbSessionEvent::HelloRefused {
                        error,
                        code: VB_ERR_UNSUPPORTED_VERSION,
                    },
                    "refuse ({peer_min}, {peer_max}, {offered})"
                );
                assert_eq!(session.state(), VbSessionState::Closed);
                assert!(session.is_closed());
                // Snapshot purity: no grant escapes and every
                // beside-state is erased on the refusal.
                assert_eq!(session.negotiated(), None);
                assert_beside_states_empty(&session);
                assert_eq!(session.export_id(), 0);
                assert_eq!(session.next_export_id, 1);
                // Terminal purity: later arrivals answer Closed
                // and mutate nothing at all.
                let erased = refusal_snapshot(&session);
                assert_eq!(
                    session.on_hello(VbHello::new(1, 1, 0)),
                    VbSessionEvent::Closed
                );
                assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
                assert_refusal_mutated_nothing(
                    &erased,
                    &session,
                    format_args!("refused ({peer_min}, {peer_max}, {offered})"),
                );
            }
        }
    }

    #[test]
    fn hello_grid_27_cells_literal_outcomes_state_and_refusal_purity() {
        // Constants the hand derivation rests on.
        assert_eq!(VB_VERSION_MIN, 1);
        assert_eq!(VB_VERSION_MAX, 1);
        assert_eq!(VB_FEATURES_V1, 0);
        assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2);
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let below = VbVersionError::PeerBelowMin;
        let inverted = VbVersionError::InvertedWindow;
        let above = VbVersionError::PeerAboveMax;
        // All 27 cells of (peer_min, peer_max, offered) over
        // {0, 1, 2}. Precedence cases worth naming: (2, 0) and
        // (2, 1) report inverted, not above or below, because the
        // inverted check runs first; (2, 2) is the only above cell
        // and (0, 0) the only below cell. NoOverlap is unreachable
        // here: the frozen our window is never inverted.
        let cells: [(u16, u16, u32, Result<VbHelloNegotiated, VbVersionError>); 27] = [
            (0, 0, 0, Err(below)),
            (0, 0, 1, Err(below)),
            (0, 0, 2, Err(below)),
            (0, 1, 0, Ok(granted)),
            (0, 1, 1, Ok(granted)),
            (0, 1, 2, Ok(granted)),
            (0, 2, 0, Ok(granted)),
            (0, 2, 1, Ok(granted)),
            (0, 2, 2, Ok(granted)),
            (1, 0, 0, Err(inverted)),
            (1, 0, 1, Err(inverted)),
            (1, 0, 2, Err(inverted)),
            (1, 1, 0, Ok(granted)),
            (1, 1, 1, Ok(granted)),
            (1, 1, 2, Ok(granted)),
            (1, 2, 0, Ok(granted)),
            (1, 2, 1, Ok(granted)),
            (1, 2, 2, Ok(granted)),
            (2, 0, 0, Err(inverted)),
            (2, 0, 1, Err(inverted)),
            (2, 0, 2, Err(inverted)),
            (2, 1, 0, Err(inverted)),
            (2, 1, 1, Err(inverted)),
            (2, 1, 2, Err(inverted)),
            (2, 2, 0, Err(above)),
            (2, 2, 1, Err(above)),
            (2, 2, 2, Err(above)),
        ];
        let mut accepted = 0u32;
        let mut refused = 0u32;
        for (peer_min, peer_max, offered, expected) in cells {
            if expected.is_ok() {
                accepted += 1;
            } else {
                refused += 1;
            }
            assert_fresh_hello_cell(peer_min, peer_max, offered, expected);
        }
        // Admitting windows are (0, 1), (0, 2), (1, 1), (1, 2).
        assert_eq!(accepted, 12);
        assert_eq!(refused, 15);
    }

    #[test]
    fn hello_boundary_type_max_legs_literal_outcomes() {
        // Boundary legs at each field's own type maximum: the peer
        // version fields are u16, so their maximum is u16::MAX,
        // and the offered-features field is u32, so its maximum is
        // u32::MAX. Expectations are the same hand rule as the
        // 27-cell grid: inverted first, then below floor 1, then
        // above ceiling 1, else grant version 1 with features 0.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let below = VbVersionError::PeerBelowMin;
        let inverted = VbVersionError::InvertedWindow;
        let above = VbVersionError::PeerAboveMax;
        let legs: [(u16, u16, u32, Result<VbHelloNegotiated, VbVersionError>); 11] = [
            // Offered at u32 maximum: masked to the empty v1 set.
            (1, 1, u32::MAX, Ok(granted)),
            (0, 1, u32::MAX, Ok(granted)),
            // Peer max at u16 maximum: still straddles [1, 1].
            (0, u16::MAX, u32::MAX, Ok(granted)),
            (1, u16::MAX, 2, Ok(granted)),
            // Peer min at u16 maximum: entirely above our ceiling.
            (u16::MAX, u16::MAX, u32::MAX, Err(above)),
            (u16::MAX, u16::MAX, 0, Err(above)),
            (2, u16::MAX, 1, Err(above)),
            // Below floor: the u32 maximum offer is never consulted.
            (0, 0, u32::MAX, Err(below)),
            // Inverted beats above and below, even at the maxima.
            (u16::MAX, 0, u32::MAX, Err(inverted)),
            (u16::MAX, 1, 0, Err(inverted)),
            (2, 1, u32::MAX, Err(inverted)),
        ];
        let mut accepted = 0u32;
        let mut refused = 0u32;
        for (peer_min, peer_max, offered, expected) in legs {
            if expected.is_ok() {
                accepted += 1;
            } else {
                refused += 1;
            }
            assert_fresh_hello_cell(peer_min, peer_max, offered, expected);
        }
        assert_eq!(accepted, 4);
        assert_eq!(refused, 7);
    }

    #[test]
    fn hello_second_hello_grid_bad_state_pure_and_closed_terminal() {
        // State-first arms of on_hello: in Ready the state match
        // runs before any negotiation, so every second HELLO over
        // the grid (plus the type-max legs) refuses bad-state with
        // zero mutation — windows that would negotiate fresh
        // cannot renegotiate, and windows that would refuse fresh
        // cannot close the Ready session. In Closed every arrival
        // answers Closed, likewise untouched.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready_state = VbSessionState::Ready {
            version: 1,
            features: 0,
        };
        let bad_state = VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE,
        };
        let mut second_checked = 0u32;
        let mut check_second = |hello: VbHello, second_checked: &mut u32| {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, 0)),
                VbSessionEvent::HelloAccepted(granted),
                "second {hello:?} setup"
            );
            let before = refusal_snapshot(&session);
            assert_eq!(session.on_hello(hello), bad_state, "second {hello:?}");
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("second {hello:?}"),
            );
            assert_eq!(session.state(), ready_state, "second {hello:?}");
            assert_eq!(session.negotiated(), Some(granted));
            *second_checked += 1;
        };
        for peer_min in [0u16, 1, 2] {
            for peer_max in [0u16, 1, 2] {
                for offered in [0u32, 1, 2] {
                    check_second(
                        VbHello::new(peer_min, peer_max, offered),
                        &mut second_checked,
                    );
                }
            }
        }
        for hello in [
            VbHello::new(u16::MAX, u16::MAX, u32::MAX),
            VbHello::new(0, u16::MAX, u32::MAX),
            VbHello::new(0, 0, u32::MAX),
        ] {
            check_second(hello, &mut second_checked);
        }
        assert_eq!(second_checked, 30);
        // Closed leg: a version-refused session stays erased and
        // terminal under further HELLO and non-HELLO arrivals.
        let mut closed_session = VbSession::new();
        assert_eq!(
            closed_session.on_hello(VbHello::new(0, 0, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerBelowMin,
                code: VB_ERR_UNSUPPORTED_VERSION,
            }
        );
        assert_eq!(closed_session.negotiated(), None);
        assert_beside_states_empty(&closed_session);
        let erased = refusal_snapshot(&closed_session);
        for hello in [
            VbHello::new(1, 1, 0),
            VbHello::new(0, 0, u32::MAX),
            VbHello::new(2, 2, 1),
            VbHello::new(u16::MAX, u16::MAX, u32::MAX),
        ] {
            assert_eq!(
                closed_session.on_hello(hello),
                VbSessionEvent::Closed,
                "closed {hello:?}"
            );
            assert_refusal_mutated_nothing(
                &erased,
                &closed_session,
                format_args!("closed {hello:?}"),
            );
        }
        assert_eq!(closed_session.on_non_hello(), VbSessionEvent::Closed);
        assert_refusal_mutated_nothing(
            &erased,
            &closed_session,
            format_args!("closed non-hello"),
        );
        assert_eq!(closed_session.negotiated(), None);
        assert_beside_states_empty(&closed_session);
    }

    // -- Op-by-state dispatch purity grid (wave 29) --
    //
    // Bodies first. dispatch matches session.state before the op
    // kind: AwaitingHello refuses BadState for every kind, Closed
    // refuses TerminalClosed for every kind, and AwaitingByeAck
    // accepts only ByeAck and refuses every other kind BadState.
    // The correlation identities (reserved tag 0, duplicate tag,
    // unmatched pair) are consulted only inside Ready, so a
    // specialized payload outside Ready still refuses on state
    // alone and records nothing. on_hello and on_non_hello match
    // state first too: Ready and AwaitingByeAck refuse HELLO
    // bad-state (the window never runs), AwaitingHello refuses
    // non-HELLO bad-state, Closed answers Closed to both, and
    // every such refusal mutates nothing, counter included. A
    // version refusal in AwaitingHello is the sole mutating
    // refusal: HelloRefused with the unsupported-version code
    // into erased Closed, the mint counter untouched (only a
    // Ready entry re-arms it). close from any state lands in
    // erased Closed and likewise never touches the counter.
    // Inside Ready only the reserved tag 0x0 refuses identity
    // checks: the type-max FUNC id and ping pair issue, refuse
    // duplicate, and complete exactly like small identities.
    // The grids below pin the cells the representative-ALL grids
    // cannot reach: specialized payloads in the three
    // non-Ready states, type-max identities in Ready, and
    // two-step chains where refusals leave the following valid
    // handler behaving exactly as from the refused state.

    #[test]
    fn dispatch_specialized_payloads_state_first_outside_ready_pure() {
        // Cell class (1): reserved-tag and type-max correlation
        // payloads dispatched outside Ready. Hand oracle from
        // the state-first match: AwaitingHello and both
        // AwaitingByeAck origins refuse BadState code 5, Closed
        // refuses TerminalClosed code 5, and no cell refuses
        // Invalid, Duplicate, Unknown or Full, because the op
        // kind is never examined there. Every cell is
        // snapshot-pure: state, held negotiation, sub-state,
        // export accessor, FUNC table probes, ping slot and
        // mint counter all stand.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_TAG_NONE, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let ops = [
            VbDispatchOp::FuncReq { request_id: 0 },
            VbDispatchOp::FuncReq { request_id: u32::MAX },
            VbDispatchOp::FuncResp { request_id: 0 },
            VbDispatchOp::FuncResp { request_id: u32::MAX },
            VbDispatchOp::Ping { tag: 0, nonce: 0 },
            VbDispatchOp::Ping { tag: 0, nonce: u64::MAX },
            VbDispatchOp::Ping { tag: u32::MAX, nonce: u64::MAX },
            VbDispatchOp::Pong { tag: 0, nonce: 0 },
            VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX },
        ];
        assert_eq!(ops.len(), 9);
        let builders: [(&str, fn() -> VbSession); 4] = [
            ("AwaitingHello", grid_awaiting_hello),
            ("AwaitingByeAckPublic", subgrid_awaiting_bye_ack),
            (
                "AwaitingByeAckForgedDirty",
                forged_dirty_awaiting_bye_ack_session,
            ),
            ("Closed", subgrid_closed),
        ];
        let mut cells = 0u32;
        for (label, build) in builders {
            let want: Result<VbDispatchEvent, VbDispatchError> = if label == "Closed" {
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                })
            } else {
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                })
            };
            let want_state = match label {
                "AwaitingHello" => VbSessionState::AwaitingHello,
                "Closed" => VbSessionState::Closed,
                _ => awaiting,
            };
            let want_negotiated = match label {
                "AwaitingHello" | "Closed" => None,
                _ => Some(granted),
            };
            for op in ops {
                let mut session = build();
                assert_eq!(session.state(), want_state, "{label} builder state");
                assert_eq!(
                    session.negotiated(), want_negotiated,
                    "{label} builder negotiation"
                );
                let before = refusal_snapshot(&session);
                assert_eq!(dispatch(&mut session, op), want, "{label} x {op:?}");
                assert_refusal_mutated_nothing(
                    &before,
                    &session,
                    format_args!("{label} x {op:?}"),
                );
                assert_eq!(session.state(), want_state, "{label} x {op:?} entered");
                assert_eq!(
                    session.negotiated(), want_negotiated,
                    "{label} x {op:?} negotiation"
                );
                cells += 1;
            }
        }
        assert_eq!(cells, 36, "4 state origins x 9 specialized payloads");
    }

    #[test]
    fn dispatch_ready_type_max_correlation_identities_literal() {
        // Cell class (2): type-max correlation identities in
        // Ready. Hand oracle from the Ready arms: only tag 0
        // refuses identity checks, so FuncReq at u32::MAX issues
        // on an acknowledged session and records the max id,
        // its repeat refuses Duplicate, its response completes
        // it, and a second response refuses Unknown. The ping
        // pair at (u32::MAX, u64::MAX) records on an empty slot,
        // a wrong-nonce pong refuses Unknown, the same tag under
        // any nonce refuses Duplicate, the exact pair completes,
        // and a repeated pong refuses Unknown.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: u32::MAX }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: u32::MAX },
                negotiated: granted,
            }),
            "acked FuncReq at type max issues"
        );
        assert!(session.is_func_request_outstanding(u32::MAX));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        assert_eq!(session.export_id(), 1);
        assert_eq!(session.next_export_id, 2);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: u32::MAX }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: u32::MAX,
                code: VB_ERR_BAD_STATE,
            }),
            "FuncReq at type max repeats duplicate"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("duplicate FuncReq at type max"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: u32::MAX }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: u32::MAX,
                negotiated: granted,
            }),
            "FuncResp at type max completes"
        );
        assert!(!session.is_func_request_outstanding(u32::MAX));
        assert_eq!(session.func_correlation().len(), 0);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: u32::MAX }),
            Err(VbDispatchError::UnknownRequest {
                request_id: u32::MAX,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "second FuncResp at type max unknown"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second FuncResp at type max"),
        );

        let mut session = ready_session();
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::Ping { tag: u32::MAX, nonce: u64::MAX }
            ),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: u32::MAX, nonce: u64::MAX },
                negotiated: granted,
            }),
            "Ping at type max records"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: u32::MAX, nonce: u64::MAX })
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState::EMPTY,
            "the liveness pair sets no presence flag"
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX - 1 }
            ),
            Err(VbDispatchError::UnknownRequest {
                request_id: u32::MAX,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "Pong at type max with wrong nonce unknown"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("wrong-nonce Pong at type max"),
        );
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::Ping { tag: u32::MAX, nonce: 0 }
            ),
            Err(VbDispatchError::DuplicateRequest {
                request_id: u32::MAX,
                code: VB_ERR_BAD_STATE,
            }),
            "Ping tag at type max repeats duplicate whatever the nonce"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("duplicate Ping at type max"),
        );
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX }
            ),
            Ok(VbDispatchEvent::PongCompleted {
                tag: u32::MAX,
                nonce: u64::MAX,
                negotiated: granted,
            }),
            "exact Pong at type max completes"
        );
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX }
            ),
            Err(VbDispatchError::UnknownRequest {
                request_id: u32::MAX,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "repeated Pong at type max unknown"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("repeated Pong at type max"),
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
    }

    #[test]
    fn awaiting_hello_refusal_chain_then_refused_hello_closes_terminal() {
        // Two-step chain in AwaitingHello: refusals are not
        // sticky and do not consume the state. Hand oracle: the
        // unclassified non-HELLO and both specialized dispatches
        // refuse BadState code 5 snapshot-untouched (state
        // first, so the reserved tag never reaches the Invalid
        // arm), and the following version-refusing HELLO still
        // closes terminally with HelloRefused carrying
        // PeerAboveMax and code 2 into erased Closed, the fresh
        // mint counter standing at 1 because only a Ready entry
        // re-arms it. The terminal sweep on the same session
        // then answers Closed or TerminalClosed, pure throughout.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2);
        let mut session = VbSession::new();
        assert_eq!(session.next_export_id, 1);
        let bad = VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE,
        };
        let before = refusal_snapshot(&session);
        assert_eq!(session.on_non_hello(), bad, "pre-HELLO non-HELLO");
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("pre-HELLO non-HELLO"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 0 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "pre-HELLO FuncReq reserved tag refuses on state alone"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("pre-HELLO FuncReq reserved tag"),
        );
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::Ping { tag: 0, nonce: u64::MAX }
            ),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "pre-HELLO Ping reserved tag refuses on state alone"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("pre-HELLO Ping reserved tag"),
        );
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_eq!(
            session.on_hello(VbHello::new(2, 2, u32::MAX)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerAboveMax,
                code: VB_ERR_UNSUPPORTED_VERSION,
            },
            "refusals consumed nothing: the refusing HELLO still closes"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1, "entry into Closed never re-arms");
        let erased = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE_ACK in Closed after refusal chain"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 0 }),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "reserved FuncReq in Closed after refusal chain"
        );
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "good HELLO in Closed never reopens"
        );
        assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
        assert_eq!(session.close(), VbSessionEvent::Closed);
        assert_refusal_mutated_nothing(
            &erased,
            &session,
            format_args!("terminal sweep after refusal chain"),
        );
        assert_eq!(session.next_export_id, 1);
    }

    #[test]
    fn ready_dirty_session_refusals_then_completions_land() {
        // Two-step chain in a dirty Ready (attached and acked
        // and exported and tagged, FUNC ids 7 and 8 out, ping
        // 3/4 out, export_id 1, counter 2). Hand oracle: second
        // HELLOs refuse BadState (state first, negotiating and
        // refusing windows alike), the unclassified non-HELLO
        // accepts in place, and the unknown response, the
        // wrong-nonce pong and the duplicate request refuse
        // typed -- every step snapshot-untouched. The refusals
        // consume nothing, so the original FuncResp and Pong
        // still complete on the same session afterwards, with
        // id 8, the flags and the counter standing.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        for hello in [VbHello::new(1, 1, u32::MAX), VbHello::new(0, 0, 0)] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                session.on_hello(hello),
                VbSessionEvent::RefusedBadState {
                    code: VB_ERR_BAD_STATE,
                },
                "second HELLO {hello:?} in dirty Ready"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("second HELLO {hello:?} in dirty Ready"),
            );
        }
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::NonHelloAccepted,
            "unclassified non-HELLO in dirty Ready"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("unclassified non-HELLO in dirty Ready"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 99 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 99,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "unknown FuncResp in dirty Ready"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("unknown FuncResp in dirty Ready"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 99 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 3,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "wrong-nonce Pong in dirty Ready"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("wrong-nonce Pong in dirty Ready"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            }),
            "duplicate FuncReq in dirty Ready"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("duplicate FuncReq in dirty Ready"),
        );
        assert_dirty_beside_states(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            }),
            "refusals consumed nothing: the original response completes"
        );
        assert!(!session.is_func_request_outstanding(7));
        assert!(session.is_func_request_outstanding(8));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 3,
                nonce: 4,
                negotiated: granted,
            }),
            "refusals consumed nothing: the original pong completes"
        );
        assert_eq!(session.state(), VbSessionState::Ready { version: 1, features: 0 });
        assert_eq!(session.negotiated(), Some(granted));
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        assert!(session.is_func_request_outstanding(8));
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(session.export_id(), 1);
        assert_eq!(session.next_export_id, 2);
    }

    #[test]
    fn awaiting_bye_ack_specialized_refusals_then_confirm_lands() {
        // Two-step chain in the public AwaitingByeAck (BYE
        // dispatched from a dirty Ready, so the beside-states
        // are erased and the mint counter stands at 2). Hand
        // oracle: specialized payloads refuse BadState code 5
        // on state alone -- the reserved FUNC tag never reaches
        // Invalid, the type-max pong never reaches Unknown --
        // each step snapshot-untouched, sequentially on one
        // session, duplicate BYE included. The refusals consume
        // nothing: the ByeAck confirm still lands in erased
        // Closed with the counter standing at 2.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = subgrid_awaiting_bye_ack();
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        for op in [
            VbDispatchOp::FuncReq { request_id: 0 },
            VbDispatchOp::Ping { tag: 0, nonce: 0 },
            VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX },
            VbDispatchOp::FuncResp { request_id: 0 },
            VbDispatchOp::Bye,
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "awaiting-confirm {op:?} refuses on state alone"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("awaiting-confirm {op:?}"),
            );
            assert_eq!(session.state(), awaiting, "{op:?}");
            assert_eq!(session.negotiated(), Some(granted), "{op:?}");
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refusals consumed nothing: the confirm still lands"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 2, "the confirm never re-arms");
    }

    #[test]
    fn close_row_counter_literal_from_every_state() {
        // The close handler across every state, with the mint
        // counter asserted literally per origin. Hand oracle
        // from the close body: event Closed, state Closed,
        // beside-states erased, held negotiation dropped -- and
        // the counter is never re-armed and never reset (only
        // entering Ready re-arms it), so a fresh session closes
        // at counter 1, a session that minted closes at 2, and
        // a second close from Closed preserves whichever stands.
        let mut fresh = VbSession::new();
        assert_eq!(fresh.next_export_id, 1);
        assert_eq!(fresh.close(), VbSessionEvent::Closed, "close from AwaitingHello");
        assert_eq!(fresh.state(), VbSessionState::Closed);
        assert_eq!(fresh.negotiated(), None);
        assert_beside_states_empty(&fresh);
        assert_eq!(fresh.export_id(), 0);
        assert_eq!(fresh.next_export_id, 1, "close from AwaitingHello keeps counter 1");
        let erased = refusal_snapshot(&fresh);
        assert_eq!(fresh.close(), VbSessionEvent::Closed, "second close from Closed");
        assert_refusal_mutated_nothing(
            &erased,
            &fresh,
            format_args!("second close from Closed"),
        );

        let mut ready = ready_session();
        assert_eq!(ready.next_export_id, 1);
        assert_eq!(ready.close(), VbSessionEvent::Closed, "close from Ready empty");
        assert_eq!(ready.state(), VbSessionState::Closed);
        assert_eq!(ready.negotiated(), None);
        assert_beside_states_empty(&ready);
        assert_eq!(ready.next_export_id, 1, "close from Ready empty keeps counter 1");

        let mut dirty = dirty_ready_session();
        assert_eq!(dirty.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(dirty.close(), VbSessionEvent::Closed, "close from Ready dirty");
        assert_eq!(dirty.state(), VbSessionState::Closed);
        assert_eq!(dirty.negotiated(), None);
        assert_beside_states_empty(&dirty);
        assert_eq!(dirty.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!dirty.is_func_request_outstanding(7));
        assert_eq!(dirty.outstanding_ping(), None);
        assert_eq!(dirty.export_id(), 0);
        assert_eq!(dirty.next_export_id, 2, "close from dirty Ready keeps counter 2");
        let erased = refusal_snapshot(&dirty);
        assert_eq!(
            dispatch(&mut dirty, VbDispatchOp::Ping { tag: 0, nonce: 0 }),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "reserved Ping after close from dirty Ready refuses terminally"
        );
        assert_refusal_mutated_nothing(
            &erased,
            &dirty,
            format_args!("reserved Ping after dirty close"),
        );

        let mut awaiting = subgrid_awaiting_bye_ack();
        assert_eq!(awaiting.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(
            awaiting.close(),
            VbSessionEvent::Closed,
            "close from AwaitingByeAck"
        );
        assert_eq!(awaiting.state(), VbSessionState::Closed);
        assert_eq!(awaiting.negotiated(), None);
        assert_beside_states_empty(&awaiting);
        assert_eq!(
            awaiting.next_export_id, 2,
            "close from AwaitingByeAck keeps counter 2"
        );
        let erased = refusal_snapshot(&awaiting);
        assert_eq!(
            awaiting.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "HELLO after close from AwaitingByeAck never reopens"
        );
        assert_refusal_mutated_nothing(
            &erased,
            &awaiting,
            format_args!("HELLO after awaiting close"),
        );
    }

    // ── Detach forget-semantics matrix (wave 30) ──
    //
    // Hand oracle from the dispatch body, stated before running:
    // state is matched first, so outside Ready a Detach or
    // DetachAck never reaches the Ready arm (AwaitingHello and
    // AwaitingByeAck refuse BadState code 5, Closed refuses
    // TerminalClosed code 5, all untouched). Inside Ready the
    // detach pair is unconditional Accepted: it clears attached
    // and attach_acknowledged, clears the whole FUNC table and
    // sets the ping slot to None, while exported, export_id,
    // tagged, the mint counter and the negotiation stand. A
    // late FuncResp then matches no entry and a late Pong
    // matches no pair, so both refuse UnknownRequest code 9.
    // After a fresh AttachAck the forgotten ids and the ping
    // tag are admissible again, exactly once each.

    #[test]
    fn detach_forgets_multiple_func_ids_and_ping_late_unknown9() {
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        for detach_op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let mut session = dirty_ready_session();
            assert_eq!(session.func_correlation().len(), 2);
            assert_eq!(
                dispatch(&mut session, detach_op),
                Ok(VbDispatchEvent::Accepted {
                    op: detach_op,
                    negotiated: granted,
                }),
                "detach {detach_op:?} from dirty Ready"
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
            assert_eq!(session.func_correlation().len(), 0);
            assert!(!session.is_func_request_outstanding(7));
            assert!(!session.is_func_request_outstanding(8));
            assert_eq!(session.outstanding_ping(), None);
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState {
                    attached: false,
                    attach_acknowledged: false,
                    exported: true,
                    tagged: true,
                    export_id: 1,
                },
                "detach {detach_op:?} clears only attached and ack"
            );
            assert_eq!(session.export_id(), 1);
            assert_eq!(session.next_export_id, 2, "detach never remints");
            let before = refusal_snapshot(&session);
            for request_id in [7u32, 8] {
                assert_eq!(
                    dispatch(&mut session, VbDispatchOp::FuncResp { request_id }),
                    Err(VbDispatchError::UnknownRequest {
                        request_id,
                        code: VB_ERR_REQ_UNKNOWN,
                    }),
                    "late FuncResp after {detach_op:?}"
                );
                assert_refusal_mutated_nothing(
                    &before,
                    &session,
                    format_args!("late FuncResp {request_id} after detach"),
                );
            }
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
                Err(VbDispatchError::UnknownRequest {
                    request_id: 3,
                    code: VB_ERR_REQ_UNKNOWN,
                }),
                "late Pong after {detach_op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("late Pong after {detach_op:?}"),
            );
        }
    }

    #[test]
    fn detach_ack_then_reattach_same_ids_and_ping_tag_are_fresh() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "FuncReq before re-AttachAck still gated after DetachAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("gated FuncReq after DetachAck"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            })
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Attach send alone does not reopen the gate"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("gated FuncReq after Attach only post DetachAck"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: granted,
            }),
            "forgotten ping tag and nonce issue fresh, not duplicate or full"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );
        for request_id in [7u32, 8] {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id }),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::FuncReq { request_id },
                    negotiated: granted,
                }),
                "same id {request_id} after DetachAck and re-AttachAck is fresh"
            );
        }
        assert_eq!(session.func_correlation().len(), 2);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            }),
            "freshly recorded id 7 is now the outstanding one"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("duplicate FuncReq 7 after fresh recording"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 3,
                nonce: 4,
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(8));
        assert!(!session.is_func_request_outstanding(7));
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
    }

    #[test]
    fn detach_pair_outside_ready_refuses_pure_by_state_rule() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            let mut fresh = VbSession::new();
            let before = refusal_snapshot(&fresh);
            assert_eq!(
                dispatch(&mut fresh, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "AwaitingHello {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &fresh,
                format_args!("AwaitingHello {op:?}"),
            );
            assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
            assert_eq!(fresh.negotiated(), None);
            assert_eq!(fresh.next_export_id, 1);

            let mut public_awaiting = subgrid_awaiting_bye_ack();
            let before = refusal_snapshot(&public_awaiting);
            assert_eq!(
                dispatch(&mut public_awaiting, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "public AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &public_awaiting,
                format_args!("public AwaitingByeAck {op:?}"),
            );
            assert_eq!(public_awaiting.state(), awaiting);
            assert_eq!(public_awaiting.negotiated(), Some(granted));
            assert_beside_states_empty(&public_awaiting);
            assert_eq!(public_awaiting.next_export_id, 2);

            let mut dirty_awaiting = forged_dirty_awaiting_bye_ack_session();
            let before = refusal_snapshot(&dirty_awaiting);
            assert_eq!(
                dispatch(&mut dirty_awaiting, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &dirty_awaiting,
                format_args!("forged dirty AwaitingByeAck {op:?}"),
            );
            assert_eq!(dirty_awaiting.state(), awaiting);
            assert_dirty_beside_states(&dirty_awaiting);
            assert_eq!(dirty_awaiting.next_export_id, 2);

            let mut closed = subgrid_closed();
            let before = refusal_snapshot(&closed);
            assert_eq!(
                dispatch(&mut closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "public Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &closed,
                format_args!("public Closed {op:?}"),
            );
            assert_eq!(closed.state(), VbSessionState::Closed);
            assert_eq!(closed.negotiated(), None);
            assert_beside_states_empty(&closed);
            assert_eq!(closed.next_export_id, 2);

            let mut forged_closed = dirty_ready_session();
            forged_closed.state = VbSessionState::Closed;
            let before = refusal_snapshot(&forged_closed);
            assert_eq!(
                dispatch(&mut forged_closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &forged_closed,
                format_args!("forged dirty Closed {op:?}"),
            );
            assert_dirty_beside_states(&forged_closed);
            assert_eq!(forged_closed.next_export_id, 2);
        }
        let mut admitted = VbSession::new();
        assert_eq!(
            dispatch(&mut admitted, VbDispatchOp::Detach),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut admitted, VbDispatchOp::DetachAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            admitted.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted),
            "refused detach pair pre-HELLO still admits a later HELLO"
        );
        assert!(admitted.is_ready());
        let mut confirm = subgrid_awaiting_bye_ack();
        assert_eq!(
            dispatch(&mut confirm, VbDispatchOp::DetachAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_eq!(
            dispatch(&mut confirm, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refused DetachAck still admits the ByeAck confirm"
        );
        assert!(confirm.is_closed());
        assert_beside_states_empty(&confirm);
    }

    // -- BYE/ByeAck lifecycle grid (wave 31) --
    //
    // Hand oracle from the bodies, stated before running. The
    // dispatch body matches state first: in Ready the Bye arm
    // moves to AwaitingByeAck holding version/features verbatim,
    // erases sub-state, FUNC table and ping slot, and returns
    // ByeAccepted; neither Ready exit (Bye, or the ByeAck confirm
    // in AwaitingByeAck) touches the mint counter, which only
    // entering Ready re-arms. In AwaitingHello every dispatch
    // refuses BadState code 5; in AwaitingByeAck only ByeAck
    // accepts (ByeAckAccepted into erased Closed) and every other
    // kind, a duplicate Bye and the detach pair included, refuses
    // BadState code 5 untouched; in Closed every dispatch refuses
    // TerminalClosed code 5. A ByeAck dispatched in Ready is the
    // documented stray-confirm row: plain Accepted, dirty
    // beside-states standing. The session arrivals match state
    // first too: HELLO or non-HELLO in AwaitingByeAck refuses
    // RefusedBadState code 5 without running negotiation, and
    // close() from AwaitingByeAck lands in erased Closed keeping
    // whatever counter stands (2 after one mint, 1 with none).

    #[test]
    fn bye_from_dirty_ready_erases_beside_states_holds_negotiation_and_counter() {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        assert_dirty_beside_states(&session);
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(session.export_id(), 1, "held export id in Ready");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "BYE from dirty Ready"
        );
        assert_eq!(session.state(), awaiting);
        assert!(session.is_awaiting_bye_ack());
        assert!(!session.is_ready());
        assert!(!session.is_closed());
        assert_eq!(
            session.negotiated(),
            Some(granted),
            "negotiation stands while the confirm is outstanding"
        );
        assert_beside_states_empty(&session);
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.func_correlation().len(), 0);
        assert!(!session.is_func_request_outstanding(7), "func 7 erased by BYE");
        assert!(!session.is_func_request_outstanding(8), "func 8 erased by BYE");
        assert_eq!(session.outstanding_ping(), None, "ping erased by BYE");
        assert_eq!(session.export_id(), 0, "held export id erased by BYE");
        assert_eq!(
            session.next_export_id, 2,
            "BYE never re-arms or resets the mint counter"
        );

        let mut clean = ready_session();
        assert_eq!(clean.next_export_id, 1, "no mint on a clean Ready");
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "BYE from clean Ready"
        );
        assert_eq!(clean.state(), awaiting);
        assert_eq!(clean.negotiated(), Some(granted));
        assert_beside_states_empty(&clean);
        assert_eq!(
            clean.next_export_id, 1,
            "clean BYE keeps counter 1: nothing minted, nothing re-armed"
        );
    }

    #[test]
    fn bye_ack_confirm_lands_closed_exact_counter_per_origin() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut minted = subgrid_awaiting_bye_ack();
        assert_eq!(minted.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(
            dispatch(&mut minted, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "confirm from dirty-origin AwaitingByeAck"
        );
        assert_eq!(minted.state(), VbSessionState::Closed);
        assert!(minted.is_closed());
        assert!(!minted.is_awaiting_bye_ack());
        assert_eq!(minted.negotiated(), None);
        assert_beside_states_empty(&minted);
        assert_eq!(minted.export_id(), 0);
        assert_eq!(
            minted.next_export_id, 2,
            "confirm never re-arms: wave-29 close-row literal 2 after one mint"
        );

        let mut clean = ready_session();
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(clean.next_export_id, 1, "no mint ever consumed the counter");
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "confirm from clean-origin AwaitingByeAck"
        );
        assert_eq!(clean.state(), VbSessionState::Closed);
        assert_eq!(clean.negotiated(), None);
        assert_beside_states_empty(&clean);
        assert_eq!(
            clean.next_export_id, 1,
            "confirm keeps counter 1 when nothing was ever minted"
        );

        let mut forged = forged_dirty_awaiting_bye_ack_session();
        assert_eq!(
            dispatch(&mut forged, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "confirm erases even forged-dirty beside-states"
        );
        assert_eq!(forged.state(), VbSessionState::Closed);
        assert_beside_states_empty(&forged);
        assert_eq!(forged.next_export_id, 2, "the confirm never re-arms");
    }

    #[test]
    fn bye_dispatch_outside_ready_pure_by_state_rule() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };

        let mut fresh = VbSession::new();
        let before = refusal_snapshot(&fresh);
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE in AwaitingHello cannot move the session"
        );
        assert_refusal_mutated_nothing(
            &before,
            &fresh,
            format_args!("BYE in AwaitingHello"),
        );
        assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
        assert_eq!(fresh.negotiated(), None);
        assert_eq!(fresh.next_export_id, 1);
        assert_eq!(
            fresh.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted),
            "refused pre-HELLO BYE still admits a later HELLO"
        );
        assert!(fresh.is_ready());

        let mut double = subgrid_awaiting_bye_ack();
        let before = refusal_snapshot(&double);
        assert_eq!(
            dispatch(&mut double, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "duplicate BYE in AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &double,
            format_args!("duplicate BYE in AwaitingByeAck"),
        );
        assert_eq!(double.state(), awaiting);
        assert_eq!(double.negotiated(), Some(granted));
        assert_beside_states_empty(&double);
        assert_eq!(double.next_export_id, 2);
        assert_eq!(
            dispatch(&mut double, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refused duplicate BYE still admits the confirm"
        );
        assert!(double.is_closed());

        let mut forged = forged_dirty_awaiting_bye_ack_session();
        let before = refusal_snapshot(&forged);
        assert_eq!(
            dispatch(&mut forged, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "duplicate BYE on forged-dirty AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &forged,
            format_args!("duplicate BYE forged dirty"),
        );
        assert_eq!(forged.state(), awaiting);
        assert_dirty_beside_states(&forged);
        assert_eq!(forged.next_export_id, 2);

        let mut closed = subgrid_closed();
        let before = refusal_snapshot(&closed);
        assert_eq!(
            dispatch(&mut closed, VbDispatchOp::Bye),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE in Closed refuses terminally, not BadState"
        );
        assert_refusal_mutated_nothing(&before, &closed, format_args!("BYE in Closed"));
        assert_eq!(closed.state(), VbSessionState::Closed);
        assert_eq!(closed.negotiated(), None);
        assert_beside_states_empty(&closed);
        assert_eq!(closed.next_export_id, 2);
    }

    #[test]
    fn bye_ack_dispatch_wrong_state_cells() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let ready = VbSessionState::Ready {
            version: 1,
            features: 0,
        };

        // Stray-confirm row, not a refusal: in Ready the ByeAck
        // kind falls to the plain Accepted arm and dirty
        // beside-states stand exactly (documented row).
        let mut dirty = dirty_ready_session();
        assert_eq!(
            dispatch(&mut dirty, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ByeAck,
                negotiated: granted,
            }),
            "stray BYE_ACK in dirty Ready accepts"
        );
        assert_eq!(dirty.state(), ready);
        assert!(dirty.is_ready());
        assert_eq!(dirty.negotiated(), Some(granted));
        assert_dirty_beside_states(&dirty);
        assert_eq!(dirty.next_export_id, 2, "stray BYE_ACK moves no counter");

        let mut clean = ready_session();
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ByeAck,
                negotiated: granted,
            }),
            "stray BYE_ACK in clean Ready accepts"
        );
        assert_eq!(clean.state(), ready);
        assert_beside_states_empty(&clean);
        assert_eq!(clean.next_export_id, 1);

        let mut fresh = VbSession::new();
        let before = refusal_snapshot(&fresh);
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::ByeAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE_ACK in AwaitingHello refuses BadState purely"
        );
        assert_refusal_mutated_nothing(
            &before,
            &fresh,
            format_args!("BYE_ACK in AwaitingHello"),
        );
        assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
        assert_eq!(fresh.next_export_id, 1);
        assert_eq!(
            fresh.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted),
            "refused pre-HELLO BYE_ACK still admits a later HELLO"
        );

        let mut closed = subgrid_closed();
        let before = refusal_snapshot(&closed);
        assert_eq!(
            dispatch(&mut closed, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE_ACK in Closed refuses terminally"
        );
        assert_refusal_mutated_nothing(
            &before,
            &closed,
            format_args!("BYE_ACK in Closed"),
        );
        assert_eq!(closed.state(), VbSessionState::Closed);
        assert_eq!(closed.next_export_id, 2);

        let mut forged_closed = dirty_ready_session();
        forged_closed.state = VbSessionState::Closed;
        let before = refusal_snapshot(&forged_closed);
        assert_eq!(
            dispatch(&mut forged_closed, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE_ACK on forged-dirty Closed refuses terminally"
        );
        assert_refusal_mutated_nothing(
            &before,
            &forged_closed,
            format_args!("BYE_ACK forged dirty Closed"),
        );
        assert_dirty_beside_states(&forged_closed);
        assert_eq!(forged_closed.next_export_id, 2);
    }

    #[test]
    fn hello_racing_bye_refused_bad_state_pure() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let refused = VbSessionEvent::RefusedBadState {
            code: VB_ERR_BAD_STATE,
        };

        let mut session = subgrid_awaiting_bye_ack();
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            refused,
            "HELLO racing BYE in AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HELLO racing BYE"),
        );
        assert_eq!(
            session.on_non_hello(),
            refused,
            "unclassified arrival in AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("non-HELLO in AwaitingByeAck"),
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        assert_eq!(session.next_export_id, 2);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refused racing HELLO still admits the confirm"
        );
        assert!(session.is_closed());

        // State is checked before negotiation: even a window that
        // would refuse in AwaitingHello answers BadState here,
        // never HelloRefused into Closed.
        let mut racing_refused = subgrid_awaiting_bye_ack();
        let before = refusal_snapshot(&racing_refused);
        assert_eq!(
            racing_refused.on_hello(VbHello::new(2, 2, 0)),
            refused,
            "refusing-window HELLO racing BYE still answers BadState"
        );
        assert_refusal_mutated_nothing(
            &before,
            &racing_refused,
            format_args!("refusing HELLO racing BYE"),
        );
        assert_eq!(racing_refused.state(), awaiting);
        assert!(!racing_refused.is_closed());

        let mut forged = forged_dirty_awaiting_bye_ack_session();
        let before = refusal_snapshot(&forged);
        assert_eq!(
            forged.on_hello(VbHello::new(1, 1, 0)),
            refused,
            "HELLO racing BYE on forged-dirty AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &forged,
            format_args!("HELLO racing BYE forged dirty"),
        );
        assert_eq!(forged.state(), awaiting);
        assert_dirty_beside_states(&forged);
        assert_eq!(forged.next_export_id, 2);
    }

    #[test]
    fn close_during_awaiting_bye_ack_counter_literals() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };

        let mut minted = subgrid_awaiting_bye_ack();
        assert_eq!(minted.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(
            minted.close(),
            VbSessionEvent::Closed,
            "close during AwaitingByeAck"
        );
        assert_eq!(minted.state(), VbSessionState::Closed);
        assert_eq!(minted.negotiated(), None);
        assert_beside_states_empty(&minted);
        assert_eq!(minted.export_id(), 0);
        assert_eq!(
            minted.next_export_id, 2,
            "close from AwaitingByeAck keeps counter 2, wave-29 literal"
        );
        let erased = refusal_snapshot(&minted);
        assert_eq!(
            dispatch(&mut minted, VbDispatchOp::ByeAck),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE_ACK after close from AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &erased,
            &minted,
            format_args!("BYE_ACK after awaiting close"),
        );

        let mut clean = ready_session();
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(clean.next_export_id, 1, "no mint ever");
        assert_eq!(clean.close(), VbSessionEvent::Closed);
        assert_eq!(clean.state(), VbSessionState::Closed);
        assert_eq!(clean.negotiated(), None);
        assert_beside_states_empty(&clean);
        assert_eq!(
            clean.next_export_id, 1,
            "close from clean AwaitingByeAck keeps counter 1"
        );

        let mut forged = forged_dirty_awaiting_bye_ack_session();
        assert_eq!(forged.close(), VbSessionEvent::Closed);
        assert_eq!(forged.state(), VbSessionState::Closed);
        assert_beside_states_empty(&forged);
        assert_eq!(
            forged.next_export_id, 2,
            "close erases forged-dirty beside-states, counter stands at 2"
        );
    }

    #[test]
    fn bye_then_detach_pair_pure_then_confirm_sequence() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "BYE opens the teardown"
        );
        assert_eq!(session.state(), awaiting);
        assert_beside_states_empty(&session);
        let before = refusal_snapshot(&session);
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "detach pair after BYE: {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("detach after BYE {op:?}"),
            );
            assert_eq!(session.state(), awaiting);
            assert_eq!(session.negotiated(), Some(granted));
            assert_beside_states_empty(&session);
            assert_eq!(session.next_export_id, 2);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refused detach pair still admits the confirm"
        );
        assert!(session.is_closed());
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 2, "the confirm never re-arms");
    }

    // -- Attach and AttachAck lifecycle grid (wave 32) --
    //
    // Hand oracle from the dispatch body, stated before running:
    // the state match runs first, so in AwaitingHello both attach
    // kinds refuse BadState code 5, in AwaitingByeAck both refuse
    // BadState code 5 (only ByeAck leaves that state), and in
    // Closed both refuse TerminalClosed code 5, with no assignment
    // on any of those arms. In Ready, Attach accepts only when
    // exported stands and then sets attached alone, never the ack;
    // AttachAck accepts only when exported stands and then sets
    // attached and attach_acknowledged. Neither arm touches
    // exported, tagged, export_id, the mint counter, the FUNC
    // table or the ping slot. The first Export or ExportAck mints
    // export_id 1 and advances the counter to 2; a re-export while
    // exported stands does not remint. The detach pair clears
    // attached and the ack and forgets FUNC and ping, while
    // exported, export_id 1, tagged and counter 2 all stand, so a
    // re-AttachAck needs no new export and mints nothing.

    #[test]
    fn attach_pair_state_first_outside_ready_pure_incl_counter() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let mut fresh = VbSession::new();
            let before = refusal_snapshot(&fresh);
            assert_eq!(
                dispatch(&mut fresh, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "AwaitingHello {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &fresh,
                format_args!("AwaitingHello {op:?}"),
            );
            assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
            assert_eq!(fresh.negotiated(), None);
            assert_beside_states_empty(&fresh);
            assert_eq!(fresh.export_id(), 0);
            assert_eq!(fresh.next_export_id, 1, "no mint pre-HELLO");

            let mut public_awaiting = subgrid_awaiting_bye_ack();
            let before = refusal_snapshot(&public_awaiting);
            assert_eq!(
                dispatch(&mut public_awaiting, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "public AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &public_awaiting,
                format_args!("public AwaitingByeAck {op:?}"),
            );
            assert_eq!(public_awaiting.state(), awaiting);
            assert_eq!(public_awaiting.negotiated(), Some(granted));
            assert_beside_states_empty(&public_awaiting);
            assert_eq!(public_awaiting.export_id(), 0);
            assert_eq!(public_awaiting.next_export_id, 2, "one mint consumed id 1");

            let mut forged_awaiting = forged_dirty_awaiting_bye_ack_session();
            let before = refusal_snapshot(&forged_awaiting);
            assert_eq!(
                dispatch(&mut forged_awaiting, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &forged_awaiting,
                format_args!("forged dirty AwaitingByeAck {op:?}"),
            );
            assert_eq!(forged_awaiting.state(), awaiting);
            assert_dirty_beside_states(&forged_awaiting);
            assert_eq!(forged_awaiting.export_id(), 0, "accessor masks outside Ready");
            assert_eq!(forged_awaiting.ready_sub_state().export_id, 1);
            assert_eq!(forged_awaiting.next_export_id, 2);

            let mut closed = subgrid_closed();
            let before = refusal_snapshot(&closed);
            assert_eq!(
                dispatch(&mut closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "public Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &closed,
                format_args!("public Closed {op:?}"),
            );
            assert_eq!(closed.state(), VbSessionState::Closed);
            assert_eq!(closed.negotiated(), None);
            assert_beside_states_empty(&closed);
            assert_eq!(closed.next_export_id, 2);

            let mut forged_closed = dirty_ready_session();
            forged_closed.state = VbSessionState::Closed;
            let before = refusal_snapshot(&forged_closed);
            assert_eq!(
                dispatch(&mut forged_closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &forged_closed,
                format_args!("forged dirty Closed {op:?}"),
            );
            assert_dirty_beside_states(&forged_closed);
            assert_eq!(forged_closed.next_export_id, 2);
        }
        let mut admitted = VbSession::new();
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            assert_eq!(
                dispatch(&mut admitted, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                })
            );
        }
        assert_eq!(
            admitted.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted),
            "refused attach pair pre-HELLO still admits a later HELLO"
        );
        assert!(admitted.is_ready());
        assert_eq!(admitted.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(admitted.next_export_id, 1);
        let mut confirm = subgrid_awaiting_bye_ack();
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            assert_eq!(
                dispatch(&mut confirm, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                })
            );
        }
        assert_eq!(
            dispatch(&mut confirm, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refused attach pair still admits the BYE confirm"
        );
        assert!(confirm.is_closed());
        assert_eq!(confirm.next_export_id, 2, "the confirm never re-arms");
    }

    #[test]
    fn attach_ack_cells_unattached_attached_unacked_acked_and_double() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Ready, not exported: both kinds refuse BadState pure,
        // counter 1, ping stands; Export then mints id 1.
        let mut unexported = ready_session();
        let _ = dispatch(&mut unexported, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let before = refusal_snapshot(&unexported);
            assert_eq!(
                dispatch(&mut unexported, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "Ready unexported {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &unexported,
                format_args!("Ready unexported {op:?}"),
            );
            assert_eq!(unexported.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(unexported.export_id(), 0);
            assert_eq!(unexported.next_export_id, 1);
            assert_eq!(
                unexported.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
        }
        assert_eq!(
            dispatch(&mut unexported, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            })
        );
        assert_eq!(unexported.export_id(), 1, "refusals consumed no mint");
        assert_eq!(unexported.next_export_id, 2);

        // Ready, exported but unattached: AttachAck with no prior
        // Attach send accepts, sets attached and ack, leaves
        // exported and tagged standing as they were, and records
        // nothing in FUNC or ping. A second and third AttachAck
        // accept again with the identical sub-state and counter.
        let acked_literal = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: false,
            export_id: 1,
        };
        let mut unattached = ready_session();
        let _ = dispatch(&mut unattached, VbDispatchOp::Export);
        let _ = dispatch(&mut unattached, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            unattached.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            },
            "exported unattached cell"
        );
        assert_eq!(unattached.next_export_id, 2);
        for repeat in 1..=3u32 {
            assert_eq!(
                dispatch(&mut unattached, VbDispatchOp::AttachAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::AttachAck,
                    negotiated: granted,
                }),
                "AttachAck repeat {repeat} from unattached then acked"
            );
            assert_eq!(unattached.ready_sub_state(), acked_literal, "repeat {repeat}");
            assert_eq!(unattached.export_id(), 1, "repeat {repeat}");
            assert_eq!(unattached.next_export_id, 2, "repeat {repeat}: no remint");
            assert_eq!(unattached.func_correlation(), VbFuncCorrelation::EMPTY);
            assert_eq!(
                unattached.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "repeat {repeat}: ping untouched"
            );
            assert!(unattached.is_ready());
            assert_eq!(unattached.negotiated(), Some(granted));
        }

        // Ready, attached-unacked: Attach sets attached alone,
        // a repeat Attach accepts with the ack still clear, then
        // AttachAck supplies the ack. Counter 2 at every step.
        let mut send_first = ready_session();
        let _ = dispatch(&mut send_first, VbDispatchOp::Export);
        for repeat in 1..=2u32 {
            assert_eq!(
                dispatch(&mut send_first, VbDispatchOp::Attach),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::Attach,
                    negotiated: granted,
                }),
                "Attach repeat {repeat}"
            );
            assert_eq!(
                send_first.ready_sub_state(),
                VbReadySubState {
                    attached: true,
                    attach_acknowledged: false,
                    exported: true,
                    tagged: false,
                    export_id: 1,
                },
                "Attach repeat {repeat} never sets the ack"
            );
            assert_eq!(send_first.next_export_id, 2, "Attach repeat {repeat}");
        }
        assert_eq!(
            dispatch(&mut send_first, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "AttachAck after Attach send"
        );
        assert_eq!(send_first.ready_sub_state(), acked_literal);
        assert_eq!(send_first.next_export_id, 2);
        // Ready, already acked: a redundant Attach send accepts
        // and sets attached alone in its arm, so the ack stands.
        assert_eq!(
            dispatch(&mut send_first, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "Attach after AttachAck"
        );
        assert_eq!(
            send_first.ready_sub_state(),
            acked_literal,
            "Attach send never clears the ack"
        );
        assert_eq!(send_first.export_id(), 1);
        assert_eq!(send_first.next_export_id, 2);
    }

    #[test]
    fn attach_ack_after_detach_cycles_counter_exported_tagged_literals() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let detached_tagged = VbReadySubState {
            attached: false,
            attach_acknowledged: false,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let acked_tagged = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut session = ready_session();
        assert_eq!(session.next_export_id, 1, "cycle 0 entry counter 1");
        assert_eq!(session.export_id(), 0);
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(session.export_id(), 1, "cycle 0 mint literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 0 counter after mint 2");
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 0 acked tagged");
        assert_eq!(session.next_export_id, 2, "cycle 0 counter 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached_tagged, "after Detach cycle 0");
        assert_eq!(session.export_id(), 1, "exported standing keeps id 1");
        assert_eq!(session.next_export_id, 2, "detach moves no counter");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "FuncReq gated again until re-AttachAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("gated FuncReq after Detach"),
        );

        // Cycle 1: send first, then ack, then a re-export while
        // exported stands. No step remints: id 1, counter 2.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "cycle 1 Attach on standing export"
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            },
            "cycle 1 send alone"
        );
        assert_eq!(session.export_id(), 1, "cycle 1 id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 1 counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "cycle 1 AttachAck after Detach"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 1 acked");
        assert_eq!(session.next_export_id, 2, "cycle 1 ack mints nothing");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "cycle 1 re-export while exported stands"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "re-export changes nothing");
        assert_eq!(session.export_id(), 1, "re-export does not remint");
        assert_eq!(session.next_export_id, 2, "re-export moves no counter");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "cycle 1 forgotten id 7 is fresh"
        );
        assert!(session.is_func_request_outstanding(7));

        // Cycle 2: DetachAck, then AttachAck with no prior send.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached_tagged, "after DetachAck cycle 1");
        assert_eq!(session.export_id(), 1, "cycle 2 entry id 1");
        assert_eq!(session.next_export_id, 2, "cycle 2 entry counter 2");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "cycle 2 AttachAck first after DetachAck"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 2 acked tagged");
        assert_eq!(session.export_id(), 1, "cycle 2 id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 2 counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: granted,
            }),
            "cycle 2 ping after DetachAck forget"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "cycle 2 id 7 fresh again"
        );

        // Cycle 3: Detach forgets FUNC and ping once more, then
        // AttachAck re-acks on the same standing export.
        let _ = dispatch(&mut session, VbDispatchOp::Detach);
        assert_eq!(session.ready_sub_state(), detached_tagged, "after Detach cycle 2");
        assert_eq!(session.outstanding_ping(), None, "cycle 3 entry ping forgotten");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.next_export_id, 2, "cycle 3 entry counter 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "cycle 3 AttachAck after second Detach"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 3 acked tagged");
        assert_eq!(session.export_id(), 1, "cycle 3 id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 3 counter literal 2");
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
    }

    #[test]
    fn attach_while_exported_standing_leaves_exported_and_tagged() {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Untagged leg: export, detach with nothing attached,
        // then Attach and AttachAck on the standing export.
        // AttachAck sets attached and ack only, so tagged stays
        // false and exported stays true at id 1, counter 2.
        let mut untagged = ready_session();
        let _ = dispatch(&mut untagged, VbDispatchOp::Export);
        assert_eq!(
            dispatch(&mut untagged, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            }),
            "detach with nothing attached is an accepted clear"
        );
        assert_eq!(
            untagged.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            },
            "exported stands after detach, untagged"
        );
        assert_eq!(untagged.next_export_id, 2);
        assert_eq!(
            dispatch(&mut untagged, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "Attach while exported stands, never attached yet"
        );
        assert_eq!(
            untagged.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 1,
            },
            "send alone leaves exported and tagged"
        );
        assert_eq!(
            dispatch(&mut untagged, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            })
        );
        assert_eq!(
            untagged.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: false,
                export_id: 1,
            },
            "AttachAck does not set tagged"
        );
        assert_eq!(untagged.export_id(), 1);
        assert_eq!(untagged.next_export_id, 2);
        assert_eq!(untagged.func_correlation(), VbFuncCorrelation::EMPTY);

        // Tagged leg via ExportAck: ack, FuncReq sets tagged,
        // DetachAck leaves tagged and exported standing, then
        // AttachAck restores attached and ack while tagged
        // stands true and no FUNC entry is recorded by the ack.
        let mut tagged = ready_session();
        let _ = dispatch(&mut tagged, VbDispatchOp::ExportAck);
        assert_eq!(tagged.export_id(), 1, "ExportAck mints the same literal 1");
        assert_eq!(tagged.next_export_id, 2);
        let _ = dispatch(&mut tagged, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut tagged, VbDispatchOp::FuncReq { request_id: 7 });
        assert!(tagged.ready_sub_state().tagged);
        assert_eq!(
            dispatch(&mut tagged, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(
            tagged.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            },
            "exported and tagged stand after DetachAck"
        );
        assert_eq!(tagged.next_export_id, 2);
        assert_eq!(
            dispatch(&mut tagged, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "AttachAck while exported stands post-detach"
        );
        assert_eq!(
            tagged.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            },
            "AttachAck leaves exported true and tagged true"
        );
        assert_eq!(tagged.export_id(), 1);
        assert_eq!(tagged.next_export_id, 2, "AttachAck mints nothing");
        assert_eq!(
            tagged.func_correlation(),
            VbFuncCorrelation::EMPTY,
            "AttachAck records no FUNC entry"
        );
        assert!(!tagged.is_func_request_outstanding(7));
        assert_eq!(tagged.outstanding_ping(), None);
    }

    // -- Export and ExportAck lifecycle grid (wave 33) --
    //
    // Hand oracle from the dispatch body, stated before running:
    // Export and ExportAck share one Ready arm. Neither variant
    // carries an id, and the arm never reads a held id except to
    // leave it standing, so there is no matching or mismatching
    // comparison to refuse on. In Ready the arm requires nothing
    // beyond the state gate (wave 13): when exported is clear it
    // sets exported, mints the counter value into export_id (1 on
    // a fresh epoch) and advances the counter (to 2); when
    // exported already stands it changes nothing, so a re-export
    // never remints. It always returns Accepted carrying the op
    // kind as dispatched and the held negotiation, and it never
    // sets attached, attach_acknowledged or tagged, and never
    // touches the FUNC table or the ping slot. Outside Ready the
    // state match runs first: AwaitingHello and AwaitingByeAck
    // refuse BadState code 5 and Closed refuses TerminalClosed
    // code 5, with no assignment on those arms, so the mint
    // counter stands at its per-origin literal (1 fresh, 2 once
    // one mint has consumed id 1). The detach pair leaves
    // exported, export_id, tagged and the counter standing, so
    // an export dispatch after a detach and re-AttachAck cycle
    // is a standing re-export, never a fresh mint.

    #[test]
    fn export_pair_state_first_outside_ready_pure_incl_counter() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            let mut fresh = VbSession::new();
            let before = refusal_snapshot(&fresh);
            assert_eq!(
                dispatch(&mut fresh, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "AwaitingHello {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &fresh,
                format_args!("AwaitingHello {op:?}"),
            );
            assert_eq!(fresh.state(), VbSessionState::AwaitingHello);
            assert_eq!(fresh.negotiated(), None);
            assert_beside_states_empty(&fresh);
            assert_eq!(fresh.export_id(), 0);
            assert_eq!(fresh.next_export_id, 1, "no mint pre-HELLO");

            let mut public_awaiting = subgrid_awaiting_bye_ack();
            let before = refusal_snapshot(&public_awaiting);
            assert_eq!(
                dispatch(&mut public_awaiting, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "public AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &public_awaiting,
                format_args!("public AwaitingByeAck {op:?}"),
            );
            assert_eq!(public_awaiting.state(), awaiting);
            assert_eq!(public_awaiting.negotiated(), Some(granted));
            assert_beside_states_empty(&public_awaiting);
            assert_eq!(public_awaiting.export_id(), 0);
            assert_eq!(public_awaiting.next_export_id, 2, "one mint consumed id 1");

            let mut forged_awaiting = forged_dirty_awaiting_bye_ack_session();
            let before = refusal_snapshot(&forged_awaiting);
            assert_eq!(
                dispatch(&mut forged_awaiting, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &forged_awaiting,
                format_args!("forged dirty AwaitingByeAck {op:?}"),
            );
            assert_eq!(forged_awaiting.state(), awaiting);
            assert_dirty_beside_states(&forged_awaiting);
            assert_eq!(forged_awaiting.export_id(), 0, "accessor masks outside Ready");
            assert_eq!(forged_awaiting.ready_sub_state().export_id, 1);
            assert_eq!(forged_awaiting.next_export_id, 2);

            let mut closed = subgrid_closed();
            let before = refusal_snapshot(&closed);
            assert_eq!(
                dispatch(&mut closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "public Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &closed,
                format_args!("public Closed {op:?}"),
            );
            assert_eq!(closed.state(), VbSessionState::Closed);
            assert_eq!(closed.negotiated(), None);
            assert_beside_states_empty(&closed);
            assert_eq!(closed.next_export_id, 2);

            let mut forged_closed = dirty_ready_session();
            forged_closed.state = VbSessionState::Closed;
            let before = refusal_snapshot(&forged_closed);
            assert_eq!(
                dispatch(&mut forged_closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &forged_closed,
                format_args!("forged dirty Closed {op:?}"),
            );
            assert_dirty_beside_states(&forged_closed);
            assert_eq!(forged_closed.next_export_id, 2);

            let mut fresh_closed = VbSession::new();
            let _ = fresh_closed.close();
            assert_eq!(fresh_closed.next_export_id, 1, "fresh Closed: no mint ever");
            let before = refusal_snapshot(&fresh_closed);
            assert_eq!(
                dispatch(&mut fresh_closed, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "fresh Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &fresh_closed,
                format_args!("fresh Closed {op:?}"),
            );
            assert_eq!(fresh_closed.state(), VbSessionState::Closed);
            assert_beside_states_empty(&fresh_closed);
            assert_eq!(fresh_closed.export_id(), 0);
            assert_eq!(fresh_closed.next_export_id, 1, "fresh Closed counter literal 1");
        }
        let mut admitted = VbSession::new();
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut admitted, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                })
            );
        }
        assert_eq!(
            admitted.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted),
            "refused export pair pre-HELLO still admits a later HELLO"
        );
        assert!(admitted.is_ready());
        assert_eq!(admitted.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(admitted.next_export_id, 1);
        let mut confirm = subgrid_awaiting_bye_ack();
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut confirm, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                })
            );
        }
        assert_eq!(
            dispatch(&mut confirm, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "refused export pair still admits the BYE confirm"
        );
        assert!(confirm.is_closed());
        assert_eq!(confirm.next_export_id, 2, "the confirm never re-arms");
    }

    #[test]
    fn export_exportack_first_repeat_and_without_prior_export_cells() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let exported_only = VbReadySubState {
            attached: false,
            attach_acknowledged: false,
            exported: true,
            tagged: false,
            export_id: 1,
        };

        // First mint per kind, each on a fresh Ready session that
        // is unattached and never exported: the Export leg is the
        // gate-opening dispatch the wave-13 Attach and AttachAck
        // arms require (both refused pure with counter 1 before
        // it, ping standing), and the ExportAck leg is the same
        // cell with no prior Export at all. Both kinds accept,
        // set exported alone, mint id 1, advance the counter to
        // 2, set no tagged flag and leave the ping standing.
        let mut by_export = ready_session();
        let _ = dispatch(&mut by_export, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(by_export.next_export_id, 1, "fresh Ready counter 1");
        assert_eq!(by_export.export_id(), 0);
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let before = refusal_snapshot(&by_export);
            assert_eq!(
                dispatch(&mut by_export, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "Ready unexported gate {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &by_export,
                format_args!("Ready unexported gate {op:?}"),
            );
            assert_eq!(by_export.ready_sub_state(), VbReadySubState::EMPTY);
            assert_eq!(by_export.next_export_id, 1, "gate refusal mints nothing");
            assert_eq!(
                by_export.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 })
            );
        }
        assert_eq!(
            dispatch(&mut by_export, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "Export from Ready unattached, never exported"
        );
        assert_eq!(by_export.ready_sub_state(), exported_only, "Export sets exported alone");
        assert_eq!(by_export.export_id(), 1, "Export mint literal 1");
        assert_eq!(by_export.next_export_id, 2, "Export advances counter to 2");
        assert_eq!(by_export.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            by_export.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 }),
            "Export leaves the ping standing"
        );
        assert!(by_export.is_ready());
        assert_eq!(by_export.negotiated(), Some(granted));
        assert_eq!(
            dispatch(&mut by_export, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "the mint opens the AttachAck gate"
        );
        assert_eq!(by_export.next_export_id, 2, "AttachAck mints nothing");

        let mut by_ack_alone = ready_session();
        let _ = dispatch(&mut by_ack_alone, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            dispatch(&mut by_ack_alone, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "ExportAck without any prior Export mints exactly as Export"
        );
        assert_eq!(by_ack_alone.ready_sub_state(), exported_only, "ExportAck sets exported alone");
        assert_eq!(by_ack_alone.export_id(), 1, "ExportAck mint literal 1");
        assert_eq!(by_ack_alone.next_export_id, 2);
        assert!(!by_ack_alone.ready_sub_state().tagged, "neither export kind sets tagged");
        assert_eq!(
            by_ack_alone.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 })
        );

        // Matching-id cell and cross-kind repeats: after Export
        // minted id 1, an ExportAck has no id payload to match
        // against the held 1, and the shared arm accepts it as a
        // standing re-export. Alternating both kinds three times
        // leaves the sub-state, the id and the counter untouched.
        let mut repeats = ready_session();
        let _ = dispatch(&mut repeats, VbDispatchOp::Export);
        for (repeat, op) in [
            VbDispatchOp::ExportAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                dispatch(&mut repeats, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "re-export repeat {repeat} {op:?} while exported stands"
            );
            assert_eq!(repeats.ready_sub_state(), exported_only, "repeat {repeat}");
            assert_eq!(repeats.export_id(), 1, "repeat {repeat}: no remint");
            assert_eq!(repeats.next_export_id, 2, "repeat {repeat}: counter unmoved");
        }

        // Tagged leg: with attached, ack, tagged, one outstanding
        // FUNC id and a ping all standing, both export kinds
        // accept as standing re-exports and leave every one of
        // those cells exactly as they were. The body does not
        // distinguish the kinds, and neither kind reads or
        // writes tagged.
        let acked_tagged = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut tagged = ready_session();
        let _ = dispatch(&mut tagged, VbDispatchOp::ExportAck);
        let _ = dispatch(&mut tagged, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut tagged, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut tagged, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(tagged.ready_sub_state(), acked_tagged, "tagged leg entry");
        assert_eq!(tagged.next_export_id, 2);
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut tagged, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "re-export {op:?} on tagged acked session"
            );
            assert_eq!(tagged.ready_sub_state(), acked_tagged, "{op:?} leaves tagged standing");
            assert_eq!(tagged.export_id(), 1);
            assert_eq!(tagged.next_export_id, 2, "{op:?} moves no counter");
            assert!(tagged.is_func_request_outstanding(7), "{op:?} leaves FUNC entry");
            assert_eq!(tagged.func_correlation().len(), 1);
            assert_eq!(
                tagged.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "{op:?} leaves ping standing"
            );
        }

        // Mismatched-id cell, forged only (no public path can
        // present one): exported stands with a held id of 99 and
        // counter 2. The arm never compares a payload id (there
        // is none) and never reads the held id on the re-export
        // path, so both kinds accept leaving 99 standing. The
        // companion forged cell (exported clear, held 99,
        // counter 2) shows the mint source is the counter: the
        // first accepted Export overwrites the held value with
        // counter literal 2 and advances the counter to 3.
        let mut forged_mismatch = ready_session();
        forged_mismatch.sub_state.exported = true;
        forged_mismatch.sub_state.export_id = 99;
        forged_mismatch.next_export_id = 2;
        for op in [VbDispatchOp::ExportAck, VbDispatchOp::Export] {
            assert_eq!(
                dispatch(&mut forged_mismatch, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "forged mismatched held id, {op:?} cannot refuse on mismatch"
            );
            assert_eq!(forged_mismatch.export_id(), 99, "{op:?} leaves forged id standing");
            assert_eq!(forged_mismatch.ready_sub_state().export_id, 99);
            assert_eq!(forged_mismatch.next_export_id, 2, "{op:?} moves no counter");
            assert!(forged_mismatch.ready_sub_state().exported);
            assert!(!forged_mismatch.ready_sub_state().tagged);
        }
        let mut forged_unexported = ready_session();
        forged_unexported.sub_state.export_id = 99;
        forged_unexported.next_export_id = 2;
        assert_eq!(
            dispatch(&mut forged_unexported, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            })
        );
        assert_eq!(forged_unexported.export_id(), 2, "mint reads the counter, not the held value");
        assert_eq!(forged_unexported.next_export_id, 3, "counter literal 3 after second mint");
        assert_eq!(
            forged_unexported.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 2,
            }
        );
    }

    #[test]
    fn export_exportack_after_detach_reattach_cycles_literals() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let detached_tagged = VbReadySubState {
            attached: false,
            attach_acknowledged: false,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let acked_tagged = VbReadySubState {
            attached: true,
            attach_acknowledged: true,
            exported: true,
            tagged: true,
            export_id: 1,
        };
        let mut session = ready_session();
        assert_eq!(session.next_export_id, 1, "cycle 0 entry counter 1");
        assert_eq!(session.export_id(), 0);
        let _ = dispatch(&mut session, VbDispatchOp::Export);
        assert_eq!(session.export_id(), 1, "cycle 0 mint literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 0 counter after mint 2");
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 0 acked tagged");
        assert_eq!(session.next_export_id, 2, "cycle 0 counter 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached_tagged, "after Detach cycle 0");
        assert_eq!(session.export_id(), 1, "standing export keeps pre-detach id 1");
        assert_eq!(session.next_export_id, 2, "detach moves no counter");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);

        // Cycle 1: the stale-id cell in public form. An
        // ExportAck dispatched now conceptually names the
        // pre-detach export (id 1), but the variant carries no
        // id and the detach left that same 1 standing, so the
        // arm accepts it as a standing re-export: id 1 and
        // counter 2, never a fresh mint.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            }),
            "cycle 1 Attach on standing export, no new Export needed"
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            },
            "cycle 1 send alone"
        );
        assert_eq!(session.next_export_id, 2, "cycle 1 counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "cycle 1 ExportAck naming the pre-detach export"
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            },
            "cycle 1 re-export changes nothing"
        );
        assert_eq!(session.export_id(), 1, "cycle 1 re-export does not remint");
        assert_eq!(session.next_export_id, 2, "cycle 1 re-export moves no counter");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "cycle 1 AttachAck after Detach"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 1 acked");
        assert_eq!(session.next_export_id, 2, "cycle 1 ack mints nothing");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "cycle 1 forgotten id 7 is fresh"
        );
        assert!(session.is_func_request_outstanding(7));

        // Cycle 2: DetachAck, then Export before any re-attach.
        // Exported still stands, so Export is again a standing
        // re-export at id 1, counter 2, tagged standing.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), detached_tagged, "after DetachAck cycle 1");
        assert_eq!(session.export_id(), 1, "cycle 2 entry id 1");
        assert_eq!(session.next_export_id, 2, "cycle 2 entry counter 2");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "cycle 2 Export while detached on standing export"
        );
        assert_eq!(session.ready_sub_state(), detached_tagged, "cycle 2 re-export changes nothing");
        assert_eq!(session.export_id(), 1, "cycle 2 id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 2 counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "cycle 2 AttachAck first after DetachAck"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 2 acked tagged");
        assert_eq!(session.export_id(), 1, "cycle 2 acked id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 2 acked counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: granted,
            }),
            "cycle 2 ping after DetachAck forget"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "cycle 2 id 7 fresh again"
        );

        // Cycle 3: Detach once more, ExportAck on the standing
        // export, then AttachAck. Still id 1 and counter 2 at
        // every step: the counter has advanced exactly once in
        // this Ready epoch, at the cycle 0 mint.
        let _ = dispatch(&mut session, VbDispatchOp::Detach);
        assert_eq!(session.ready_sub_state(), detached_tagged, "after Detach cycle 2");
        assert_eq!(session.outstanding_ping(), None, "cycle 3 entry ping forgotten");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.next_export_id, 2, "cycle 3 entry counter 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "cycle 3 ExportAck after second Detach"
        );
        assert_eq!(session.ready_sub_state(), detached_tagged, "cycle 3 re-export changes nothing");
        assert_eq!(session.export_id(), 1, "cycle 3 id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 3 counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "cycle 3 AttachAck after second Detach"
        );
        assert_eq!(session.ready_sub_state(), acked_tagged, "cycle 3 acked tagged");
        assert_eq!(session.export_id(), 1, "cycle 3 acked id literal 1");
        assert_eq!(session.next_export_id, 2, "cycle 3 acked counter literal 2");
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));

        // A fresh session is a fresh epoch: the counter re-arms
        // at 1 on Ready entry, so its first ExportAck mints id 1
        // again rather than continuing the old numbering.
        let mut fresh_epoch = ready_session();
        assert_eq!(fresh_epoch.next_export_id, 1, "fresh epoch counter re-armed at 1");
        let _ = dispatch(&mut fresh_epoch, VbDispatchOp::ExportAck);
        assert_eq!(fresh_epoch.export_id(), 1, "fresh epoch mint literal 1");
        assert_eq!(fresh_epoch.next_export_id, 2, "fresh epoch counter 2");
    }

    #[test]
    fn func_capacity_boundary_grid_precedence_ping_and_slot_reuse() {
        // Wave-34 boundary grid on the wave-11 FUNC table.
        // Body order in dispatch for FuncReq in Ready: ack gate,
        // reserved tag, duplicate id, table full. Cap is 8, so
        // the ninth fresh id refuses InflightFull code 10, a
        // duplicate id on the full table refuses DuplicateRequest
        // code 5 (duplicate before full), and the reserved tag
        // refuses InvalidRequestId code 5 before both. The ping
        // slot is separate (cap one), so a Ping still issues at a
        // full FUNC table. Completions after a refusal land
        // normally (non-sticky), and completing one entry frees
        // exactly one slot for the previously refused id. The
        // export mint literals stay at id 1 and counter 2
        // throughout: no FUNC or ping dispatch touches them.
        assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8);
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(VB_TAG_NONE, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        assert_eq!(session.export_id(), 1, "acked prefix mint literal 1");
        assert_eq!(session.next_export_id, 2, "acked prefix counter literal 2");
        for id in 101..=108u32 {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::FuncReq { request_id: id },
                    negotiated: granted,
                }),
                "fill to cap id {id}"
            );
        }
        assert_eq!(session.func_correlation().len(), 8);
        assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        for id in 101..=108u32 {
            assert!(session.is_func_request_outstanding(id), "held id {id}");
        }
        assert_eq!(session.export_id(), 1, "at cap mint literal 1");
        assert_eq!(session.next_export_id, 2, "at cap counter literal 2");
        // Next fresh id at the full table: exact InflightFull.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 109 }),
            Err(VbDispatchError::InflightFull {
                request_id: 109,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("full table FuncReq 109"),
        );
        assert!(!session.is_func_request_outstanding(109));
        assert_eq!(session.func_correlation().len(), 8);
        // Duplicate id on the full table: duplicate wins.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 103 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 103,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("full table duplicate FuncReq 103"),
        );
        assert_eq!(session.func_correlation().len(), 8);
        // Reserved tag on the full table: invalid wins over both.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(
                &mut session,
                VbDispatchOp::FuncReq {
                    request_id: VB_TAG_NONE
                }
            ),
            Err(VbDispatchError::InvalidRequestId {
                request_id: VB_TAG_NONE,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("full table reserved FuncReq"),
        );
        // Ping is independent of FUNC capacity: it issues at a
        // full FUNC table and leaves the table at length 8.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 77, nonce: 777 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 77, nonce: 777 },
                negotiated: granted,
            }),
            "ping issues at full FUNC table"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 77, nonce: 777 })
        );
        assert_eq!(session.func_correlation().len(), 8);
        // The ping slot itself fills at one: a fresh tag refuses
        // InflightFull, the outstanding tag refuses Duplicate.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 78, nonce: 778 }),
            Err(VbDispatchError::InflightFull {
                request_id: 78,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second ping fresh tag 78"),
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 77, nonce: 999 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 77,
                code: VB_ERR_BAD_STATE,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second ping outstanding tag 77"),
        );
        // An outstanding ping consumes no FUNC slot: a fresh
        // FUNC id still refuses InflightFull at the full table.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 110 }),
            Err(VbDispatchError::InflightFull {
                request_id: 110,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        // Non-sticky: after those refusals a completion lands.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 105 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 105,
                negotiated: granted,
            }),
            "completion lands after InflightFull refusal"
        );
        assert_eq!(session.func_correlation().len(), 7);
        assert!(!session.is_func_request_outstanding(105));
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 77, nonce: 777 }),
            "ping survives FUNC completion"
        );
        for id in 101..=108u32 {
            if id != 105 {
                assert!(session.is_func_request_outstanding(id), "survivor {id}");
            }
        }
        // The freed slot takes the previously refused id, and
        // the export literals are untouched by all of it.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 109 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 109 },
                negotiated: granted,
            }),
            "refused id issues in freed slot"
        );
        assert!(session.is_func_request_outstanding(109));
        assert_eq!(session.func_correlation().len(), 8);
        assert_eq!(session.export_id(), 1, "after reuse mint literal 1");
        assert_eq!(session.next_export_id, 2, "after reuse counter literal 2");
        // The matching Pong also lands and leaves FUNC standing.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 77, nonce: 777 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 77,
                nonce: 777,
                negotiated: granted,
            }),
            "pong lands after InflightFull refusals"
        );
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(session.func_correlation().len(), 8);
        // Exactly one slot had freed: the next fresh id refuses
        // InflightFull again now that 109 refilled the table.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 110 }),
            Err(VbDispatchError::InflightFull {
                request_id: 110,
                code: VB_ERR_INFLIGHT_FULL,
            })
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("refilled table FuncReq 110"),
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
    }

    #[test]
    fn func_capacity_boundary_detach_at_full_forgets_then_reissues_fresh() {
        // Wave-34 detach cell: an accepted Detach at a full FUNC
        // table forgets every outstanding id and the ping slot
        // (wave-23 body), clears attached and acked, and leaves
        // exported, tagged and the export literals standing. A
        // late FuncResp or Pong for a forgotten id then refuses
        // UnknownRequest code 9, a FuncReq before re-ack refuses
        // BadState code 5 on the ack gate, and after a fresh
        // AttachAck both a forgotten id and the id refused at
        // the full table issue again as fresh.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        for id in 201..=208u32 {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id: id }),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::FuncReq { request_id: id },
                    negotiated: granted,
                }),
                "fill to cap id {id}"
            );
        }
        assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 209 }),
            Err(VbDispatchError::InflightFull {
                request_id: 209,
                code: VB_ERR_INFLIGHT_FULL,
            }),
            "setup: ninth id refuses at cap"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 88, nonce: 888 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 88, nonce: 888 },
                negotiated: granted,
            }),
            "setup: ping outstanding at full FUNC table"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            }),
            "detach at full table"
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.func_correlation().len(), 0);
        assert!(session.func_correlation().is_empty());
        for id in 201..=209u32 {
            assert!(!session.is_func_request_outstanding(id), "forgotten {id}");
        }
        assert_eq!(session.outstanding_ping(), None, "ping forgotten by detach");
        let sub = session.ready_sub_state();
        assert!(!sub.attached, "detach clears attached");
        assert!(!sub.attach_acknowledged, "detach clears acked");
        assert!(sub.exported, "detach leaves exported standing");
        assert!(sub.tagged, "detach leaves tagged standing");
        assert_eq!(session.export_id(), 1, "detach mint literal 1 stands");
        assert_eq!(session.next_export_id, 2, "detach counter literal 2 stands");
        assert!(session.is_ready());
        // Late completions for forgotten ids refuse unknown.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 201 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 201,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 88, nonce: 888 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 88,
                code: VB_ERR_REQ_UNKNOWN,
            })
        );
        // The ack gate applies again until a fresh AttachAck.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 201 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "pre-reack FuncReq refuses on ack gate"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("pre-reack FuncReq 201 after detach"),
        );
        assert_eq!(session.func_correlation().len(), 0);
        // Re-ack on the standing export, then both ids are fresh.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "re-AttachAck after detach at full table"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 201 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 201 },
                negotiated: granted,
            }),
            "forgotten id 201 reissues fresh"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 209 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 209 },
                negotiated: granted,
            }),
            "cap-refused id 209 fresh after detach forget"
        );
        assert!(session.is_func_request_outstanding(201));
        assert!(session.is_func_request_outstanding(209));
        assert_eq!(session.func_correlation().len(), 2);
        assert_eq!(session.export_id(), 1, "reissue mint literal 1");
        assert_eq!(session.next_export_id, 2, "reissue counter literal 2");
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
    }

    #[test]
    fn wave35_pong_mismatch_cells_and_double_pong_after_reissue() {
        // Wave-35 cells (1), (2) and (6). Hand oracle from the
        // dispatch bodies (Ready arms): a Pong matches only when
        // tag AND nonce both equal the recorded pair; every
        // other Pong — no slot filled, wrong tag alone, wrong
        // nonce alone, both halves wrong, reserved tag — refuses
        // UnknownRequest{code VB_ERR_REQ_UNKNOWN=9} carrying the
        // Pong's own tag, mutating nothing. After a completion
        // frees the slot the same tag reissues under a fresh
        // nonce; the completed pair's replay (immediate
        // double-Pong, and the old nonce against the reissued
        // ping) refuses UnknownRequest likewise and never
        // disturbs the standing ping.
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(VB_TAG_NONE, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Cell (1a): no outstanding ping — an unmatched Pong
        // refuses UnknownRequest on an empty slot, pure.
        let mut session = ready_session();
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 9, nonce: 42 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 9,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "empty-slot Pong{{9,42}}"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("empty-slot Pong{{9,42}}"),
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 0, nonce: 0 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 0,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "empty-slot reserved-tag Pong{{0,0}}"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("empty-slot Pong{{0,0}}"),
        );
        // Cell (1b): one outstanding pair (7,42); each mismatch
        // flavour refuses separately carrying its own tag, and
        // the recorded pair stands through all four.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 7, nonce: 42 },
                negotiated: granted,
            })
        );
        let standing = Some(VbPingOutstanding { tag: 7, nonce: 42 });
        assert_eq!(session.outstanding_ping(), standing);
        for (tag, nonce, label) in [
            (8u32, 42u64, "wrong tag, right nonce Pong{8,42}"),
            (7u32, 99u64, "right tag, wrong nonce Pong{7,99}"),
            (8u32, 99u64, "both halves wrong Pong{8,99}"),
            (0u32, 42u64, "reserved tag Pong{0,42}"),
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::Pong { tag, nonce }),
                Err(VbDispatchError::UnknownRequest {
                    request_id: tag,
                    code: VB_ERR_REQ_UNKNOWN,
                }),
                "{label}"
            );
            assert_refusal_mutated_nothing(&before, &session, format_args!("{label}"));
            assert_eq!(session.outstanding_ping(), standing, "{label}: pair stands");
        }
        // The exact pair still completes after the mismatch run.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 42,
                negotiated: granted,
            })
        );
        assert_eq!(session.outstanding_ping(), None);
        // Cells (6) then (2): the immediate double-Pong refuses
        // UnknownRequest pure; the freed slot then reissues
        // under the same tag with a fresh nonce, against which
        // the completed pair's replay refuses pure while the
        // new pair stands and completes.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "double-Pong second arrival Pong{{7,42}}"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("double-Pong second Pong{{7,42}}"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 999 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 7, nonce: 999 },
                negotiated: granted,
            }),
            "same tag reissues fresh after completion"
        );
        let reissued = Some(VbPingOutstanding { tag: 7, nonce: 999 });
        assert_eq!(session.outstanding_ping(), reissued);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "completed pair replayed against reissued ping"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("old-pair Pong{{7,42}} after reissue"),
        );
        assert_eq!(session.outstanding_ping(), reissued);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 999 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 999,
                negotiated: granted,
            })
        );
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 999 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "replayed Pong{{7,999}} after its completion"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("replayed Pong{{7,999}}"),
        );
        // Neither refusal wedged the slot: a fresh tag issues.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 8, nonce: 42 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 8, nonce: 42 },
                negotiated: granted,
            }),
            "fresh ping after double-Pong refusals"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 8, nonce: 42 })
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
    }

    #[test]
    fn wave35_ping_while_single_func_outstanding_independent_slot_counters() {
        // Wave-35 cell (3), extending the wave-34 full-table
        // evidence down to a single outstanding FUNC entry.
        // Hand oracle from the bodies: the Ping arm reads only
        // the reserved tag, the ping slot's tag and occupancy —
        // never the FUNC table — so with FuncReq 41 outstanding
        // (table length 1, far below the cap of 8) a Ping still
        // records Accepted, sets no Ready flag, consumes no
        // FUNC slot and touches no mint counter (export literal
        // 1, next literal 2 throughout). The ping slot's own
        // cap-one refuses a second fresh tag InflightFull code
        // 10 even at FUNC length 1. The matching Pong completes
        // leaving FUNC 41 outstanding, and the FUNC completion
        // then lands on its own.
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        assert_eq!(VB_FUNC_OUTSTANDING_CAP, 8);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        assert_eq!(session.export_id(), 1, "acked prefix mint literal 1");
        assert_eq!(session.next_export_id, 2, "acked prefix counter literal 2");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 41 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 41 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(41));
        assert_eq!(session.func_correlation().len(), 1);
        let sub_before = session.ready_sub_state();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 42, nonce: 4242 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 42, nonce: 4242 },
                negotiated: granted,
            }),
            "ping issues while one FUNC id is outstanding"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 42, nonce: 4242 })
        );
        assert!(session.is_func_request_outstanding(41), "FUNC id stands");
        assert_eq!(session.func_correlation().len(), 1, "ping consumes no FUNC slot");
        assert_eq!(session.ready_sub_state(), sub_before, "ping sets no flag");
        assert_eq!(session.export_id(), 1, "ping leaves mint literal 1");
        assert_eq!(session.next_export_id, 2, "ping leaves counter literal 2");
        // The ping cap is its own one slot, not the FUNC cap.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 43, nonce: 4343 }),
            Err(VbDispatchError::InflightFull {
                request_id: 43,
                code: VB_ERR_INFLIGHT_FULL,
            }),
            "second ping at FUNC length 1 refuses slot-full"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second ping{{43,4343}} at FUNC length 1"),
        );
        // Pong completion leaves the FUNC entry exactly standing.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 42, nonce: 4242 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 42,
                nonce: 4242,
                negotiated: granted,
            })
        );
        assert_eq!(session.outstanding_ping(), None);
        assert!(session.is_func_request_outstanding(41), "Pong frees no FUNC id");
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(session.ready_sub_state(), sub_before, "pong sets no flag");
        assert_eq!(session.export_id(), 1, "pong leaves mint literal 1");
        assert_eq!(session.next_export_id, 2, "pong leaves counter literal 2");
        // And the FUNC completion lands independently.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 41 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 41,
                negotiated: granted,
            })
        );
        assert!(!session.is_func_request_outstanding(41));
        assert_eq!(session.func_correlation().len(), 0);
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(session.export_id(), 1, "completion leaves mint literal 1");
        assert_eq!(session.next_export_id, 2, "completion leaves counter literal 2");
        assert!(session.is_ready());
    }

    #[test]
    fn wave35_ping_across_bye_erasure_state_refusals_and_tag_edges() {
        // Wave-35 cells (5) and (4), then (7). Hand oracle from
        // the bodies: state is matched before the op kind, so
        // after BYE erases the ping slot (and the FUNC table)
        // the late exact Pong meets AwaitingByeAck's any-other
        // arm and refuses BadState{code VB_ERR_BAD_STATE=5} —
        // state-first, NOT UnknownRequest, because no path
        // re-enters Ready from AwaitingByeAck or Closed for an
        // UnknownRequest cell to arise in. In Closed the same
        // late pair refuses TerminalClosed code 5. Every such
        // refusal is snapshot-pure. Cell (7) then pins the Ready
        // tag edges from the Ping body order (reserved tag
        // first): tag 0 refuses InvalidRequestId code 5 on an
        // empty slot at any nonce, and the type-max tag with
        // nonce 0 records, duplicates under any other nonce,
        // completes exactly, and reissues fresh at nonce
        // u64::MAX after completion.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(VB_TAG_NONE, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Cell (5): FUNC 7 and ping (7,42) both outstanding —
        // the same number in the two independent slots — then
        // BYE erases both beside-states as it awaits the
        // confirm.
        let mut session = acked_ready_session();
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 7, nonce: 42 },
                negotiated: granted,
            })
        );
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 42 })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_awaiting_bye_ack());
        assert_eq!(session.outstanding_ping(), None, "BYE erases the ping slot");
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert!(!session.is_func_request_outstanding(7), "BYE erases FUNC 7");
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        // Cell (4) in AwaitingByeAck: the late exact Pong and a
        // fresh Ping refuse on state alone, BadState code 5,
        // snapshot-pure — never UnknownRequest.
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "late Pong{{7,42}} in AwaitingByeAck refuses on state alone"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("late Pong{{7,42}} in AwaitingByeAck"),
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Ping{{7,42}} in AwaitingByeAck refuses on state alone"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Ping{{7,42}} in AwaitingByeAck"),
        );
        // The confirm lands in Closed; the same late pair now
        // refuses TerminalClosed code 5, pure both kinds.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.outstanding_ping(), None);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "late Pong{{7,42}} in Closed refuses terminally, not unknown"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("late Pong{{7,42}} in Closed"),
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 }),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "Ping{{7,42}} in Closed refuses terminally"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Ping{{7,42}} in Closed"),
        );
        // Cell (4) in AwaitingHello with valid-looking small
        // payloads (the earlier grids used reserved, type-max
        // and representative payloads): state first, BadState
        // code 5, pure, and nothing recorded.
        let mut pre = VbSession::new();
        assert_eq!(pre.state(), VbSessionState::AwaitingHello);
        for op in [
            VbDispatchOp::Ping { tag: 7, nonce: 42 },
            VbDispatchOp::Pong { tag: 7, nonce: 42 },
            VbDispatchOp::Ping { tag: 7, nonce: u64::MAX },
        ] {
            let before = refusal_snapshot(&pre);
            assert_eq!(
                dispatch(&mut pre, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "pre-HELLO {op:?}"
            );
            assert_refusal_mutated_nothing(&before, &pre, format_args!("pre-HELLO {op:?}"));
            assert_eq!(pre.outstanding_ping(), None, "pre-HELLO {op:?} records nothing");
        }
        // Cell (7) in Ready: reserved tag on an empty slot at
        // ordinary and type-max nonces refuses InvalidRequestId
        // code 5, pure, recording nothing.
        let mut edges = ready_session();
        for nonce in [42u64, u64::MAX] {
            let before = refusal_snapshot(&edges);
            assert_eq!(
                dispatch(&mut edges, VbDispatchOp::Ping { tag: 0, nonce }),
                Err(VbDispatchError::InvalidRequestId {
                    request_id: VB_TAG_NONE,
                    code: VB_ERR_BAD_STATE,
                }),
                "empty-slot reserved Ping{{0,{nonce}}}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &edges,
                format_args!("empty-slot reserved Ping{{0,{nonce}}}"),
            );
            assert_eq!(edges.outstanding_ping(), None);
        }
        // Type-max tag under nonce 0 records like any identity.
        assert_eq!(
            dispatch(
                &mut edges,
                VbDispatchOp::Ping { tag: u32::MAX, nonce: 0 }
            ),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: u32::MAX, nonce: 0 },
                negotiated: granted,
            }),
            "Ping at type-max tag, nonce 0 records"
        );
        assert_eq!(
            edges.outstanding_ping(),
            Some(VbPingOutstanding { tag: u32::MAX, nonce: 0 })
        );
        assert_eq!(edges.ready_sub_state(), VbReadySubState::EMPTY);
        let before = refusal_snapshot(&edges);
        assert_eq!(
            dispatch(
                &mut edges,
                VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX }
            ),
            Err(VbDispatchError::UnknownRequest {
                request_id: u32::MAX,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "type-max Pong with maximally wrong nonce"
        );
        assert_refusal_mutated_nothing(
            &before,
            &edges,
            format_args!("type-max wrong-nonce Pong"),
        );
        let before = refusal_snapshot(&edges);
        assert_eq!(
            dispatch(
                &mut edges,
                VbDispatchOp::Ping { tag: u32::MAX, nonce: 42 }
            ),
            Err(VbDispatchError::DuplicateRequest {
                request_id: u32::MAX,
                code: VB_ERR_BAD_STATE,
            }),
            "type-max tag repeats duplicate whatever the nonce"
        );
        assert_refusal_mutated_nothing(
            &before,
            &edges,
            format_args!("type-max duplicate Ping"),
        );
        assert_eq!(
            dispatch(
                &mut edges,
                VbDispatchOp::Pong { tag: u32::MAX, nonce: 0 }
            ),
            Ok(VbDispatchEvent::PongCompleted {
                tag: u32::MAX,
                nonce: 0,
                negotiated: granted,
            })
        );
        assert_eq!(edges.outstanding_ping(), None);
        // Fresh reuse at the type-max tag after completion,
        // under the maximal nonce, completing exactly.
        assert_eq!(
            dispatch(
                &mut edges,
                VbDispatchOp::Ping { tag: u32::MAX, nonce: u64::MAX }
            ),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: u32::MAX, nonce: u64::MAX },
                negotiated: granted,
            }),
            "type-max tag reissues fresh after completion"
        );
        assert_eq!(
            dispatch(
                &mut edges,
                VbDispatchOp::Pong { tag: u32::MAX, nonce: u64::MAX }
            ),
            Ok(VbDispatchEvent::PongCompleted {
                tag: u32::MAX,
                nonce: u64::MAX,
                negotiated: granted,
            })
        );
        assert_eq!(edges.outstanding_ping(), None);
        assert!(edges.is_ready());
        assert_eq!(edges.negotiated(), Some(granted));
    }

    // -- Fresh-epoch re-entry grid from Closed (wave 36) --
    //
    // Hand oracle from the bodies, stated before running.
    // VbSession on_hello matches state first: the Closed arm
    // answers VbSessionEvent Closed and touches nothing, so no
    // negotiation runs there for any window or feature offer.
    // The only mint-counter re-arm sits in the AwaitingHello
    // success arm, unreachable from Closed: after one mint the
    // counter stands at 2 through BYE, the ByeAck confirm and
    // every later HELLO (monotonic, never reset), and at 1 when
    // nothing minted. dispatch matches Closed first too: every
    // kind, Bye and ByeAck included, refuses TerminalClosed
    // with code 5 untouched. Feature offers mask through
    // VB_FEATURES_V1 = 0, so even in AwaitingHello every offer
    // negotiates to features 0; in Closed the offer is never
    // consulted at all. Closed therefore never re-enters Ready
    // and no fresh epoch starts from it.

    #[test]
    fn closed_hello_after_dirty_bye_cycle_pure_counter_stays_two() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_FEATURES_V1, 0);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Dirty epoch: export minted (id 1, counter 2), FUNC ids
        // 7 and 8 outstanding, ping {3,4} outstanding.
        let mut session = dirty_ready_session();
        assert_dirty_beside_states(&session);
        assert_eq!(session.export_id(), 1, "held id before BYE");
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "BYE from dirty Ready"
        );
        assert_eq!(
            session.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_beside_states_empty(&session);
        assert!(!session.is_func_request_outstanding(7), "FUNC 7 erased at BYE");
        assert!(!session.is_func_request_outstanding(8), "FUNC 8 erased at BYE");
        assert_eq!(session.outstanding_ping(), None, "ping erased at BYE");
        assert_eq!(session.export_id(), 0, "BYE erased the held id");
        assert_eq!(session.next_export_id, 2, "BYE never re-arms the counter");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "confirm closes the dirty epoch"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert!(session.is_closed());
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 2, "confirm never re-arms");

        // Pin (1): a good HELLO from Closed answers Closed and
        // mutates nothing. The counter stays monotonic at 2:
        // the re-arm to 1 happens only on AwaitingHello entry
        // to Ready, which Closed cannot reach.
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "good HELLO in Closed after dirty BYE cycle"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("dirty-closed good HELLO"),
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(
            session.next_export_id, 2,
            "counter monotonic at 2, never reset from Closed"
        );

        // Pin (3): wrong-version HELLOs in Closed stay Closed
        // and pure. The negotiate oracle proves each window
        // would refuse in AwaitingHello; in Closed negotiation
        // never runs, so the answer is Closed, not HelloRefused.
        assert_eq!(
            negotiate_hello(2, 2, 0),
            Err(VbVersionError::PeerAboveMax)
        );
        assert_eq!(
            negotiate_hello(0, 0, u32::MAX),
            Err(VbVersionError::PeerBelowMin)
        );
        assert_eq!(
            negotiate_hello(5, 3, 0),
            Err(VbVersionError::InvertedWindow)
        );
        for (peer_min, peer_max, offered, label) in [
            (2u16, 2u16, 0u32, "above-max"),
            (0, 0, u32::MAX, "below-min"),
            (5, 3, 0, "inverted"),
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                session.on_hello(VbHello::new(peer_min, peer_max, offered)),
                VbSessionEvent::Closed,
                "wrong-version HELLO {label} in Closed answers Closed"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("dirty-closed wrong-version HELLO {label}"),
            );
            assert_eq!(session.next_export_id, 2, "{label}: counter untouched");
        }

        // Pin (6): feature-offer variants in Closed. At v1 the
        // mask is empty, so every offer negotiates to granted
        // features 0 in AwaitingHello; in Closed no variant
        // reopens or alters anything.
        assert_eq!(negotiate_features(u32::MAX), 0);
        assert_eq!(
            negotiate_hello(1, 1, u32::MAX),
            Ok(granted),
            "v1 masks every feature offer to 0"
        );
        for offered in [0u32, 1, u32::MAX, 0xDEAD_BEEF] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, offered)),
                VbSessionEvent::Closed,
                "feature offer {offered:#x} in Closed answers Closed"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("dirty-closed HELLO offer {offered:#x}"),
            );
            assert_eq!(session.negotiated(), None, "offer {offered:#x} grants nothing");
            assert_eq!(session.next_export_id, 2, "offer {offered:#x} re-arms nothing");
        }
    }

    #[test]
    fn closed_hello_after_clean_cycle_and_second_cycle_repeat_identical() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };

        // Pin (2): clean cycle. Nothing minted, so the counter
        // stands at 1 in Closed and a good HELLO there answers
        // Closed pure, leaving it at 1.
        let mut clean = ready_session();
        assert_eq!(clean.next_export_id, 1, "no mint on a clean Ready");
        assert_eq!(clean.ready_sub_state(), VbReadySubState::EMPTY);
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "BYE from clean Ready"
        );
        assert_eq!(
            clean.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(clean.next_export_id, 1, "clean BYE keeps counter 1");
        assert_eq!(
            dispatch(&mut clean, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "confirm closes the clean epoch"
        );
        assert_eq!(clean.state(), VbSessionState::Closed);
        assert_eq!(clean.negotiated(), None);
        assert_beside_states_empty(&clean);
        assert_eq!(clean.export_id(), 0);
        assert_eq!(clean.next_export_id, 1, "clean confirm keeps counter 1");
        let clean_before = refusal_snapshot(&clean);
        assert_eq!(
            clean.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::Closed,
            "good HELLO in Closed after clean cycle"
        );
        assert_refusal_mutated_nothing(
            &clean_before,
            &clean,
            format_args!("clean-closed good HELLO"),
        );
        assert_eq!(clean.state(), VbSessionState::Closed);
        assert_eq!(clean.next_export_id, 1, "clean-closed HELLO re-arms nothing");
        let clean_before = refusal_snapshot(&clean);
        assert_eq!(
            clean.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "zero-offer HELLO in clean Closed answers Closed"
        );
        assert_refusal_mutated_nothing(
            &clean_before,
            &clean,
            format_args!("clean-closed zero-offer HELLO"),
        );

        // Pins (4) and (5): a second Closed to HELLO to BYE to
        // ByeAck attempt on the dirty origin repeats the exact
        // post-confirm literals. Between attempts, spot
        // non-HELLO arrivals that would act in Ready (mint an
        // export, record the formerly outstanding FUNC id 7,
        // record the formerly outstanding ping) refuse
        // TerminalClosed pure and revive nothing.
        let mut session = dirty_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Bye);
        let _ = dispatch(&mut session, VbDispatchOp::ByeAck);
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.next_export_id, 2, "one mint consumed id 1");
        let epoch_snapshot = refusal_snapshot(&session);

        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "second-cycle HELLO in Closed"
        );
        assert_refusal_mutated_nothing(
            &epoch_snapshot,
            &session,
            format_args!("second-cycle HELLO"),
        );

        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_non_hello(),
            VbSessionEvent::Closed,
            "unclassified non-HELLO in Closed between cycles"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("non-HELLO in Closed between cycles"),
        );

        for op in [
            VbDispatchOp::Export,
            VbDispatchOp::FuncReq { request_id: 7 },
            VbDispatchOp::Ping { tag: 3, nonce: 4 },
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "spot op {op:?} in Closed between cycles"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("spot {op:?} in Closed between cycles"),
            );
        }
        assert_eq!(
            session.next_export_id, 2,
            "spot Export in Closed minted nothing"
        );
        assert!(
            !session.is_func_request_outstanding(7),
            "erased FUNC id 7 does not revive"
        );
        assert_eq!(
            session.outstanding_ping(), None,
            "erased ping 3/4 does not revive"
        );

        for op in [VbDispatchOp::Bye, VbDispatchOp::ByeAck] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "second-cycle {op:?} in Closed refuses terminally"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("second-cycle {op:?} in Closed"),
            );
        }

        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "repeated HELLO attempt answers Closed again"
        );
        assert_refusal_mutated_nothing(
            &epoch_snapshot,
            &session,
            format_args!("second cycle repeats first-cycle literals"),
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(
            session.next_export_id, 2,
            "second cycle identical: counter still monotonic at 2"
        );
    }

    // -- Entry-point agreement grid (wave 37) --
    //
    // The session has exactly four mutating public entries
    // (whole-body read): on_hello, on_non_hello, close and the
    // free function dispatch. This grid twins the two op-facing
    // entries against each other: for every kind in
    // VbDispatchOp::ALL (14 kinds, HELLO absent by construction),
    // one prepared dirty Ready twin is fed through dispatch and
    // an identical twin through on_non_hello, and the outcome
    // pair plus the post-state snapshot pair are pinned. The
    // two entries return different event types by design
    // (VbDispatchEvent vs VbSessionEvent), so agreement is
    // judged on the translated outcome (Ok accept vs Err
    // refusal) and on snapshot equality, never on raw equality.
    // on_non_hello is documented unclassified in Ready (it
    // accepts and changes nothing; judging the arrival belongs
    // to dispatch), so divergence rows below are documented
    // asymmetry, not defect: no row contradicts the dispatch
    // doc table, and no production code changes.

    #[test]
    fn entry_point_grid_ready_dirty_dispatch_vs_on_non_hello() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_REQ_UNKNOWN, 9);
        assert_eq!(VB_ERR_INFLIGHT_FULL, 10);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut rows = 0u64;
        let mut agree_accept = 0u64;
        let mut refuse_vs_accept = 0u64;
        let mut mutate_vs_accept = 0u64;
        for op in VbDispatchOp::ALL {
            rows += 1;
            let mut via_dispatch = dirty_ready_session();
            let mut via_plain = dirty_ready_session();
            let before = refusal_snapshot(&via_dispatch);
            assert_refusal_mutated_nothing(
                &before,
                &via_plain,
                format_args!("{op:?} twins start snapshot-equal"),
            );
            assert_eq!(
                via_plain.on_non_hello(),
                VbSessionEvent::NonHelloAccepted,
                "{op:?} on_non_hello in Ready dirty"
            );
            assert_refusal_mutated_nothing(
                &before,
                &via_plain,
                format_args!("{op:?} on_non_hello leaves dirty snapshot"),
            );
            let plain_snap = refusal_snapshot(&via_plain);
            let result = dispatch(&mut via_dispatch, op);
            let disp_snap = refusal_snapshot(&via_dispatch);
            let same_snapshot = disp_snap.state == plain_snap.state
                && disp_snap.negotiated == plain_snap.negotiated
                && disp_snap.sub_state == plain_snap.sub_state
                && disp_snap.export_id == plain_snap.export_id
                && disp_snap.func == plain_snap.func
                && disp_snap.ping == plain_snap.ping
                && disp_snap.next_export_id == plain_snap.next_export_id;
            match op {
                VbDispatchOp::HelloAck
                | VbDispatchOp::Export
                | VbDispatchOp::ExportAck
                | VbDispatchOp::Attach
                | VbDispatchOp::AttachAck
                | VbDispatchOp::ByeAck
                | VbDispatchOp::Err => {
                    // Agreement rows: dispatch accepts through
                    // its catch-all, no-remint, already-set or
                    // already-acked arm and mutates nothing on
                    // the dirty fixture, exactly like the
                    // unclassified twin. HelloAck here is the
                    // twin cell only; its standalone dirty pin
                    // already exists in
                    // every_ready_entry_starts_fresh_and_refused_arrivals_preserve_ready.
                    assert_eq!(
                        result,
                        Ok(VbDispatchEvent::Accepted {
                            op,
                            negotiated: granted,
                        }),
                        "{op:?} dispatch in Ready dirty"
                    );
                    assert!(
                        same_snapshot,
                        "{op:?} dispatch snapshot agrees with on_non_hello twin"
                    );
                    agree_accept += 1;
                }
                VbDispatchOp::Ping { .. } => {
                    // Asymmetry: slot filled by ping 3/4, so the
                    // representative fresh tag refuses full;
                    // the unclassified twin accepts blind.
                    assert_eq!(
                        result,
                        Err(VbDispatchError::InflightFull {
                            request_id: 1,
                            code: VB_ERR_INFLIGHT_FULL,
                        }),
                        "{op:?} dispatch in Ready dirty"
                    );
                    assert!(
                        same_snapshot,
                        "{op:?} refusal leaves snapshot identical to twin"
                    );
                    refuse_vs_accept += 1;
                }
                VbDispatchOp::Pong { .. } | VbDispatchOp::FuncResp { .. } => {
                    // Asymmetry: representative pair and id match
                    // nothing outstanding (ping is 3/4, FUNC ids
                    // are 7 and 8), so dispatch refuses unknown;
                    // the unclassified twin accepts blind.
                    assert_eq!(
                        result,
                        Err(VbDispatchError::UnknownRequest {
                            request_id: 1,
                            code: VB_ERR_REQ_UNKNOWN,
                        }),
                        "{op:?} dispatch in Ready dirty"
                    );
                    assert!(
                        same_snapshot,
                        "{op:?} refusal leaves snapshot identical to twin"
                    );
                    refuse_vs_accept += 1;
                }
                VbDispatchOp::Detach | VbDispatchOp::DetachAck => {
                    // Asymmetry: both accept, but dispatch
                    // clears attach flags and both correlation
                    // slots; the twin accepts and clears nothing.
                    assert_eq!(
                        result,
                        Ok(VbDispatchEvent::Accepted {
                            op,
                            negotiated: granted,
                        }),
                        "{op:?} dispatch in Ready dirty"
                    );
                    assert!(
                        !same_snapshot,
                        "{op:?} dispatch snapshot diverges from twin"
                    );
                    assert_eq!(
                        via_dispatch.state(),
                        VbSessionState::Ready {
                            version: 1,
                            features: 0,
                        }
                    );
                    assert_eq!(via_dispatch.negotiated(), Some(granted));
                    assert_eq!(
                        via_dispatch.ready_sub_state(),
                        VbReadySubState {
                            attached: false,
                            attach_acknowledged: false,
                            exported: true,
                            tagged: true,
                            export_id: 1,
                        }
                    );
                    assert_eq!(via_dispatch.func_correlation(), VbFuncCorrelation::EMPTY);
                    assert_eq!(via_dispatch.outstanding_ping(), None);
                    assert_eq!(via_dispatch.export_id(), 1);
                    assert_eq!(via_dispatch.next_export_id, 2);
                    mutate_vs_accept += 1;
                }
                VbDispatchOp::Bye => {
                    // Asymmetry: both accept, but dispatch moves
                    // to AwaitingByeAck and erases beside-states;
                    // the twin stays Ready dirty. The mint
                    // counter is not rewound by either entry.
                    assert_eq!(
                        result,
                        Ok(VbDispatchEvent::ByeAccepted {
                            negotiated: granted,
                        }),
                        "{op:?} dispatch in Ready dirty"
                    );
                    assert!(
                        !same_snapshot,
                        "{op:?} dispatch snapshot diverges from twin"
                    );
                    assert_eq!(
                        via_dispatch.state(),
                        VbSessionState::AwaitingByeAck {
                            version: 1,
                            features: 0,
                        }
                    );
                    assert_eq!(via_dispatch.negotiated(), Some(granted));
                    assert_beside_states_empty(&via_dispatch);
                    assert_eq!(via_dispatch.export_id(), 0);
                    assert_eq!(via_dispatch.next_export_id, 2);
                    mutate_vs_accept += 1;
                }
                VbDispatchOp::FuncReq { .. } => {
                    // Asymmetry: ack gate already satisfied, so
                    // dispatch accepts and records representative
                    // id 1 beside 7 and 8; the twin records nothing.
                    assert_eq!(
                        result,
                        Ok(VbDispatchEvent::Accepted {
                            op,
                            negotiated: granted,
                        }),
                        "{op:?} dispatch in Ready dirty"
                    );
                    assert!(
                        !same_snapshot,
                        "{op:?} dispatch snapshot diverges from twin"
                    );
                    assert!(via_dispatch.is_ready());
                    assert_eq!(via_dispatch.negotiated(), Some(granted));
                    assert_eq!(
                        via_dispatch.ready_sub_state(),
                        VbReadySubState {
                            attached: true,
                            attach_acknowledged: true,
                            exported: true,
                            tagged: true,
                            export_id: 1,
                        }
                    );
                    assert!(via_dispatch.is_func_request_outstanding(1));
                    assert!(via_dispatch.is_func_request_outstanding(7));
                    assert!(via_dispatch.is_func_request_outstanding(8));
                    assert_eq!(via_dispatch.func_correlation().len(), 3);
                    assert_eq!(
                        via_dispatch.outstanding_ping(),
                        Some(VbPingOutstanding { tag: 3, nonce: 4 })
                    );
                    assert_eq!(via_dispatch.export_id(), 1);
                    assert_eq!(via_dispatch.next_export_id, 2);
                    mutate_vs_accept += 1;
                }
            }
        }
        assert_eq!(rows, 14, "grid covers every ALL kind exactly once");
        assert_eq!(
            agree_accept, 7,
            "HelloAck Export ExportAck Attach AttachAck ByeAck Err"
        );
        assert_eq!(
            refuse_vs_accept, 3,
            "Ping Pong FuncResp refuse dispatch yet accept unclassified, snapshot-equal"
        );
        assert_eq!(
            mutate_vs_accept, 4,
            "Detach DetachAck Bye FuncReq accept both entries, snapshot-divergent"
        );

        // Remaining public entries have no per-op twin and are
        // pinned by name instead. HELLO itself: no dispatch
        // variant exists (ALL excludes it by construction), so
        // on_hello is its only entry; its dirty Ready refusal
        // (bad-state, snapshot untouched, no renegotiation) is
        // already pinned in
        // every_ready_entry_starts_fresh_and_refused_arrivals_preserve_ready
        // and in second_hello_in_ready_preserves_dirty_triple_snapshot,
        // so it is not re-pinned here. close(): no dispatch op
        // is its twin; from the same dirty fixture it lands in
        // Closed with beside-states erased and the counter held
        // at 2, where the grid Bye row above lands in
        // AwaitingByeAck still holding the negotiation.
        let mut via_close = dirty_ready_session();
        assert_eq!(via_close.close(), VbSessionEvent::Closed);
        assert_eq!(via_close.state(), VbSessionState::Closed);
        assert_eq!(via_close.negotiated(), None);
        assert_beside_states_empty(&via_close);
        assert_eq!(via_close.export_id(), 0);
        assert_eq!(via_close.next_export_id, 2);
        let mut via_bye = dirty_ready_session();
        assert_eq!(
            dispatch(&mut via_bye, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(
            via_bye.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(via_bye.negotiated(), Some(granted));
        assert_beside_states_empty(&via_bye);
        assert_eq!(via_bye.next_export_id, 2);
    }

    // -- AwaitingByeAck correlation cells with confirm leg (wave 38) --
    //
    // Bodies first: the AwaitingByeAck dispatch arm matches state
    // before the op kind, accepts only ByeAck, and refuses every
    // other kind BadState with VB_ERR_BAD_STATE, recording
    // nothing. That matches the dispatch table row for
    // AwaitingByeAck, so these are pins only, no fix.
    // Already pinned and skipped here: the wave-25 dirty grid
    // (fresh Ping, matching Pong, fresh FuncReq, outstanding
    // FuncResp, snapshot pure, no confirm leg), the wave-29
    // specialized reserved and type-max payloads on both origins
    // (snapshot pure, no confirm leg) and its sequential public
    // chain at reserved and type-max identities with one confirm
    // at the end, and the wave-31 Bye and ByeAck lifecycle rows.
    // The cells below pin the correlation identities whose Ready
    // outcome differs from BadState (duplicate tag, wrong-nonce
    // pong, duplicate FuncReq, completing FuncResp) on the forged
    // dirty origin, and the representative identities on the
    // clean public origin, each on a fresh session with a
    // snapshot check and a ByeAck confirmation leg on the same
    // session, so every refused cell proves the session still
    // confirms clean into erased Closed.

    #[test]
    fn awaiting_bye_ack_forged_dirty_correlation_cells_pure_then_confirm_each() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        // Identities against the dirty fixture (FUNC 7 and 8
        // outstanding, ping tag 3 nonce 4 outstanding): a Ping
        // repeating the outstanding tag under a fresh nonce, a
        // Pong for the outstanding tag under a wrong nonce, a
        // FuncReq repeating outstanding id 7, and a FuncResp for
        // outstanding id 8. In Ready these refuse Duplicate,
        // refuse Unknown, refuse Duplicate and complete
        // respectively; here state first refuses all four
        // BadState and records or completes nothing.
        let ops = [
            VbDispatchOp::Ping { tag: 3, nonce: 99 },
            VbDispatchOp::Pong { tag: 3, nonce: 99 },
            VbDispatchOp::FuncReq { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 8 },
        ];
        assert_eq!(ops.len(), 4);
        for op in ops {
            let mut session = forged_dirty_awaiting_bye_ack_session();
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("forged dirty AwaitingByeAck {op:?}"),
            );
            assert_eq!(session.state(), awaiting, "{op:?}");
            assert_eq!(session.negotiated(), Some(granted), "{op:?}");
            assert_dirty_beside_states(&session);
            assert_eq!(session.next_export_id, 2, "{op:?}");
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::ByeAck),
                Ok(VbDispatchEvent::ByeAckAccepted {
                    negotiated: granted,
                }),
                "refused {op:?} still admits the confirm"
            );
            assert_eq!(session.state(), VbSessionState::Closed, "{op:?}");
            assert!(session.is_closed(), "{op:?}");
            assert!(!session.is_awaiting_bye_ack(), "{op:?}");
            assert_eq!(session.negotiated(), None, "{op:?}");
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "{op:?}");
            assert_eq!(
                session.next_export_id, 2,
                "confirm never re-arms after refused {op:?}"
            );
        }
    }

    #[test]
    fn awaiting_bye_ack_public_correlation_cells_pure_then_confirm_each() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        // Clean public origin: BYE dispatched from a fresh Ready,
        // so the beside-states are erased and no mint was ever
        // consumed (counter stands at 1). Representative
        // identities: a fresh Ping and a fresh FuncReq (both
        // accept on an acknowledged Ready), an unmatched Pong
        // and an unmatched FuncResp (both refuse Unknown on
        // Ready). State first refuses all four BadState here.
        let ops = [
            VbDispatchOp::Ping { tag: 1, nonce: 1 },
            VbDispatchOp::Pong { tag: 1, nonce: 1 },
            VbDispatchOp::FuncReq { request_id: 1 },
            VbDispatchOp::FuncResp { request_id: 1 },
        ];
        assert_eq!(ops.len(), 4);
        for op in ops {
            let mut session = awaiting_bye_ack_session();
            assert_eq!(session.state(), awaiting, "{op:?} origin");
            assert_eq!(session.negotiated(), Some(granted), "{op:?} origin");
            assert_beside_states_empty(&session);
            assert_eq!(session.next_export_id, 1, "{op:?} origin");
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "public AwaitingByeAck {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("public AwaitingByeAck {op:?}"),
            );
            assert_eq!(session.state(), awaiting, "{op:?}");
            assert_eq!(session.negotiated(), Some(granted), "{op:?}");
            assert_beside_states_empty(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::ByeAck),
                Ok(VbDispatchEvent::ByeAckAccepted {
                    negotiated: granted,
                }),
                "refused {op:?} still admits the confirm"
            );
            assert_eq!(session.state(), VbSessionState::Closed, "{op:?}");
            assert!(session.is_closed(), "{op:?}");
            assert!(!session.is_awaiting_bye_ack(), "{op:?}");
            assert_eq!(session.negotiated(), None, "{op:?}");
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "{op:?}");
            assert_eq!(
                session.next_export_id, 1,
                "confirm never re-arms after refused {op:?}"
            );
        }
    }

    // -- HelloAck cells: wrong-version HELLO, forged-dirty
    // AwaitingHello, and Ready dirty (wave 39) --
    //
    // Bodies first: dispatch matches state before the op kind.
    // In AwaitingHello every kind, HelloAck included, refuses
    // BadState with VB_ERR_BAD_STATE and mutates nothing. In
    // Closed every kind refuses TerminalClosed with the same
    // code and mutates nothing. In Ready HelloAck has no
    // dedicated arm, so it falls through the catch-all Accepted
    // row carrying the held negotiation verbatim and mutates
    // nothing. That matches the dispatch table rows for
    // AwaitingHello, Ready and Closed, so these are pins only,
    // no fix. The HELLO side delegates atomically to
    // negotiate_hello: version first (inverted, then below our
    // floor, then above our ceiling), features never consulted
    // on refusal, refusal lands in Closed erased.
    //
    // Already pinned and skipped here: the fresh-session
    // HelloAck-before-HELLO cell (wave 27 pin plus the generic
    // awaiting-hello refusal grid), the wrong-version HELLO
    // refusals themselves (the 27-cell grid and the boundary
    // legs, whose terminal purity covers on_hello and
    // on_non_hello arrivals only), the below-min refusal origin
    // in the closed-dispatch grid (state and negotiation only,
    // no snapshot), HelloAck in clean and acked Ready (wave 27
    // dedicated pin), and HelloAck in dirty Ready as an
    // agree-accept row of the wave-37 entry-point grid. The
    // cells below add, per cell with a full snapshot check:
    // each wrong-version kind followed by a HelloAck dispatch,
    // the forged-dirty AwaitingHello origin, and the dedicated
    // dirty-Ready repeat closed out by a Bye and ByeAck confirm
    // leg on the same session.

    #[test]
    fn hello_ack_after_wrong_version_hello_refuses_terminal_closed_snapshot() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        assert_eq!(VB_ERR_UNSUPPORTED_VERSION, 2);
        // One representative window per directed negotiate
        // refusal, each offering u32::MAX features to prove the
        // refusal never consults them: peer window entirely
        // above our ceiling, entirely below our floor, and
        // inverted (peer_min above peer_max, checked first).
        let cells: [(u16, u16, u32, VbVersionError); 3] = [
            (2, 9, u32::MAX, VbVersionError::PeerAboveMax),
            (0, 0, u32::MAX, VbVersionError::PeerBelowMin),
            (5, 3, u32::MAX, VbVersionError::InvertedWindow),
        ];
        assert_eq!(cells.len(), 3);
        for (peer_min, peer_max, offered, error) in cells {
            let label = format_args!("wrong-version ({peer_min}, {peer_max}, {offered:#x})");
            assert_eq!(
                negotiate_hello(peer_min, peer_max, offered),
                Err(error),
                "{label}: pure negotiate body"
            );
            let mut session = VbSession::new();
            assert_eq!(session.state(), VbSessionState::AwaitingHello, "{label}");
            assert_eq!(session.negotiated(), None, "{label}");
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "{label}");
            assert_eq!(session.next_export_id, 1, "{label}");
            assert_eq!(
                session.on_hello(VbHello::new(peer_min, peer_max, offered)),
                VbSessionEvent::HelloRefused {
                    error,
                    code: VB_ERR_UNSUPPORTED_VERSION,
                },
                "{label}: HELLO refusal"
            );
            assert_eq!(session.state(), VbSessionState::Closed, "{label}");
            assert!(session.is_closed(), "{label}");
            assert_eq!(session.negotiated(), None, "{label}");
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "{label}");
            assert_eq!(session.next_export_id, 1, "{label}");
            // The HelloAck cell: state first now reads Closed,
            // so the ack that a successful HELLO would have
            // earned refuses terminal-closed, snapshot pure.
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::HelloAck),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "{label}: HelloAck after refusal"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{label}: HelloAck after refusal"),
            );
            assert_eq!(session.state(), VbSessionState::Closed, "{label}");
            assert_eq!(session.negotiated(), None, "{label}");
            assert_beside_states_empty(&session);
            // Terminal stays terminal: a good HELLO afterwards
            // answers Closed and still mutates nothing.
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, 0)),
                VbSessionEvent::Closed,
                "{label}: good HELLO after refusal"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{label}: good HELLO after refusal"),
            );
        }
    }

    #[test]
    fn hello_ack_before_hello_forged_dirty_awaiting_hello_snapshot_pure_then_accepts() {
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Forged white-box origin: the public API enters
        // AwaitingHello only from new() with erased
        // beside-states, so a dirty AwaitingHello (all flags,
        // export_id held at 1, FUNC ids 7 and 8, ping pair
        // outstanding, counter spent to 2) is unreachable
        // publicly. The fresh origin is already pinned; this
        // origin proves the state-first refusal preserves held
        // beside-state fields exactly instead of clearing them,
        // and that the later successful HELLO entry is the
        // only step that resets and re-arms.
        let mut session = dirty_ready_session();
        session.state = VbSessionState::AwaitingHello;
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_dirty_beside_states(&session);
        assert_eq!(session.export_id(), 0, "accessor masks outside Ready");
        assert_eq!(session.ready_sub_state().export_id, 1);
        assert_eq!(session.next_export_id, 2);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::HelloAck),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "HelloAck before HELLO on forged dirty AwaitingHello"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HelloAck before HELLO forged dirty"),
        );
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_dirty_beside_states(&session);
        assert_eq!(session.next_export_id, 2);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted),
            "refusal consumed nothing: HELLO still accepts"
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1, "Ready entry re-arms the counter");
    }

    #[test]
    fn hello_ack_in_ready_dirty_pure_accepted_then_bye_confirms() {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // Public dirty origin: attached and acked and exported
        // and tagged, FUNC ids 7 and 8 outstanding, ping tag 3
        // nonce 4 outstanding, one mint consumed. Each HelloAck
        // repeat is the catch-all Accepted row with the held
        // negotiation verbatim and zero mutation, then the same
        // session confirms out through Bye and ByeAck.
        let mut session = dirty_ready_session();
        assert_dirty_beside_states(&session);
        assert_eq!(session.next_export_id, 2);
        for repeat in 1..=2 {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::HelloAck),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::HelloAck,
                    negotiated: granted,
                }),
                "HelloAck repeat #{repeat} in Ready dirty"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("HelloAck repeat #{repeat} in Ready dirty"),
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_dirty_beside_states(&session);
            assert_eq!(session.export_id(), 1);
            assert_eq!(session.next_export_id, 2);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "Bye confirm leg after dirty HelloAck repeats"
        );
        assert_eq!(
            session.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 2, "BYE never re-arms the counter");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "ByeAck confirm leg after dirty HelloAck repeats"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert!(session.is_closed());
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 2);
    }

    // ── Err-kind cells across states (wave-40 lane 5) ──
    //
    // The wave-20 grid and the purity pin already cover the
    // public Err cells: fresh AwaitingHello, clean and dirty
    // Ready, public AwaitingByeAck with its confirm leg, and
    // Closed from close plus the forged dirty Closed. The
    // cells below are the ones neither reaches: a forged
    // dirty AwaitingHello, Err repeats in dirty Ready with
    // completion legs after them, the full dirty chain
    // Ready to AwaitingByeAck to Closed with an Err cell at
    // every stop, Closed entered by a version refusal, and
    // the confirm landing after an Err refusal on the forged
    // dirty AwaitingByeAck.

    #[test]
    fn err_op_in_forged_dirty_awaiting_hello_refuses_then_hello_accepts_fresh() {
        // Forged white-box: every public AwaitingHello is
        // clean, so no public leg can show dirty beside-state
        // fields standing here. State is checked first, so
        // Err refuses bad-state and the held dirty fields,
        // counter included, stand untouched; the refusal
        // consumes nothing, so the HELLO that follows still
        // accepts and enters Ready fresh.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        session.state = VbSessionState::AwaitingHello;
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_dirty_beside_states(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.ready_sub_state().export_id, 1);
        assert_eq!(session.next_export_id, 2);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in forged dirty AwaitingHello"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err in forged dirty AwaitingHello"),
        );
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_dirty_beside_states(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted),
            "Err refusal consumed nothing: HELLO still accepts"
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1, "Ready entry re-arms the mint");
    }

    #[test]
    fn err_op_repeated_in_dirty_ready_consumes_nothing_so_completions_land() {
        // Two sequential Err dispatches on the dirty fixture
        // each take the catch-all Accepted row with the held
        // negotiation verbatim and zero mutation; the
        // confirm legs after them prove nothing was consumed:
        // the outstanding FuncResp and the matching Pong
        // still complete, and a third Err still accepts.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        for repeat in 1..=2 {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::Err),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::Err,
                    negotiated: granted,
                }),
                "Err repeat #{repeat} in Ready dirty"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("Err repeat #{repeat} in Ready dirty"),
            );
            assert!(session.is_ready());
            assert_dirty_beside_states(&session);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            }),
            "FuncResp leg after Err repeats"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 3,
                nonce: 4,
                negotiated: granted,
            }),
            "Pong leg after Err repeats"
        );
        assert!(!session.is_func_request_outstanding(7));
        assert!(session.is_func_request_outstanding(8));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: true,
                attach_acknowledged: true,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Err,
                negotiated: granted,
            }),
            "Err again after completions in Ready dirty"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err again after completions in Ready dirty"),
        );
    }

    #[test]
    fn err_op_chains_dirty_ready_awaiting_bye_ack_closed_with_confirm_legs() {
        // One dirty session walked through every state with
        // an Err cell at each stop: Accepted untouched in
        // Ready, Bye lands the confirm state erased, Err
        // refuses bad-state there untouched, the ByeAck
        // confirm still lands to Closed, and Err in that
        // Closed refuses terminal-closed untouched.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Err,
                negotiated: granted,
            }),
            "Err in Ready dirty (chain head)"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err in Ready dirty (chain head)"),
        );
        assert_dirty_beside_states(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "Bye leg after Ready Err"
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 2, "BYE never re-arms the counter");
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in AwaitingByeAck (chain middle)"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err in AwaitingByeAck (chain middle)"),
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "ByeAck confirm leg after AwaitingByeAck Err"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert!(session.is_closed());
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in Closed via the confirm (chain tail)"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err in Closed via the confirm (chain tail)"),
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.next_export_id, 2);
    }

    #[test]
    fn err_op_in_closed_via_version_refusal_refuses_terminal_closed() {
        // The version-refusal entry into Closed is a
        // distinct origin from close and from the BYE_ACK
        // confirm: Err there refuses terminal-closed with
        // the bad-state code, snapshot untouched, and the
        // terminal state holds -- a perfect HELLO cannot
        // reopen it and a second Err refuses identically.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let mut session = VbSession::new();
        assert_eq!(
            session.on_hello(VbHello::new(2, 2, 0)),
            VbSessionEvent::HelloRefused {
                error: VbVersionError::PeerAboveMax,
                code: VB_ERR_UNSUPPORTED_VERSION,
            },
            "version refusal is the Closed entry under test"
        );
        assert!(session.is_closed());
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in Closed via version refusal"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err in Closed via version refusal"),
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "Closed via refusal never reopens"
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Err(VbDispatchError::TerminalClosed {
                code: VB_ERR_BAD_STATE,
            }),
            "Err again in Closed via version refusal"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err again in Closed via version refusal"),
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_beside_states_empty(&session);
    }

    #[test]
    fn err_op_in_forged_dirty_awaiting_bye_ack_then_confirm_erases() {
        // The forged dirty AwaitingByeAck purity leg stops
        // at the refusal; here the confirm leg follows it on
        // the same session: Err refuses bad-state with the
        // dirty triple and counter standing, then the ByeAck
        // dispatch still lands, closing terminally and
        // erasing every beside-state it found dirty.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = forged_dirty_awaiting_bye_ack_session();
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Err),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Err in forged dirty AwaitingByeAck"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("Err in forged dirty AwaitingByeAck"),
        );
        assert_eq!(
            session.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(session.negotiated(), Some(granted));
        assert_dirty_beside_states(&session);
        assert_eq!(session.next_export_id, 2);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "ByeAck confirm leg after forged dirty Err"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert!(session.is_closed());
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 2);
    }

    #[test]
    fn export_mint_at_counter_ceiling_saturates_without_wrapping() {
        // Forged white-box: no public leg raises the mint
        // counter past 2 in an epoch (the first export mints
        // once, Ready entry re-arms at 1), so the saturation
        // arm of the mint's `saturating_add` advance is only
        // reachable with the counter forged to its ceiling.
        // The first accepted Export there mints the ceiling
        // value itself and leaves the counter at the ceiling:
        // it never wraps to 0, which would read back as "none
        // minted" while `exported` stands.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        assert_eq!(session.next_export_id, 1, "Ready entry armed the mint");
        assert_eq!(session.export_id(), 0);
        session.next_export_id = u64::MAX;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "first Export mints at the ceiling"
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: u64::MAX,
            }
        );
        assert_eq!(session.export_id(), u64::MAX, "ceiling mint never wraps");
        assert_eq!(
            session.next_export_id, u64::MAX,
            "advance saturates at the ceiling"
        );
        // Re-export while exported stands accepts without
        // reminting: the held ceiling id and the saturated
        // counter both hold, on either export kind.
        for op in [VbDispatchOp::ExportAck, VbDispatchOp::Export] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} while exported at the ceiling"
            );
            assert_eq!(session.export_id(), u64::MAX, "{op:?} does not remint");
            assert_eq!(
                session.next_export_id, u64::MAX,
                "{op:?} leaves the counter saturated"
            );
        }
        // Non-exit arrivals preserve the ceiling mint exactly.
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            },
            "second HELLO at the ceiling"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second HELLO at the ceiling"),
        );
        assert_eq!(session.on_non_hello(), VbSessionEvent::NonHelloAccepted);
        assert_eq!(session.export_id(), u64::MAX, "non-HELLO preserves");
        assert_eq!(session.next_export_id, u64::MAX);
    }

    #[test]
    fn export_mint_ceiling_survives_detach_and_clears_on_ready_exits() {
        // The ceiling mint through the ordinary detach and
        // Ready-exit legs: an ExportAck-first ceiling mint
        // (either kind mints), the detach pair leaves the
        // held ceiling id standing with `exported` while
        // forgetting attachment and correlation, and every
        // Ready exit clears the held id to 0 with EMPTY —
        // the counter itself rides at the ceiling untouched,
        // because no exit re-arms it (only Ready entry does).
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.next_export_id = u64::MAX;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "first ExportAck mints at the ceiling"
        );
        assert_eq!(session.export_id(), u64::MAX);
        assert_eq!(session.next_export_id, u64::MAX);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 });
        assert!(session.is_func_request_outstanding(9));
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} at the ceiling"
            );
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState {
                    attached: false,
                    attach_acknowledged: false,
                    exported: true,
                    tagged: true,
                    export_id: u64::MAX,
                },
                "{op:?} leaves the ceiling id standing with exported"
            );
            assert_eq!(session.export_id(), u64::MAX);
            assert_eq!(session.next_export_id, u64::MAX);
            assert!(!session.is_func_request_outstanding(9), "{op:?} forgets FUNC");
            assert_eq!(session.func_correlation().len(), 0);
        }
        // BYE exit clears the held ceiling id with EMPTY; the
        // confirming BYE_ACK keeps it cleared; neither exit
        // re-arms or advances the saturated counter.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(
            session.state(),
            VbSessionState::AwaitingByeAck {
                version: 1,
                features: 0,
            }
        );
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0, "BYE clears the ceiling id");
        assert_eq!(
            session.next_export_id, u64::MAX,
            "BYE never re-arms the counter"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0, "BYE_ACK keeps 0");
        assert_eq!(session.next_export_id, u64::MAX);
        // The close() exit from Ready clears the same way.
        let mut closed = ready_session();
        closed.next_export_id = u64::MAX;
        let _ = dispatch(&mut closed, VbDispatchOp::Export);
        assert_eq!(closed.export_id(), u64::MAX);
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert!(closed.is_closed());
        assert_beside_states_empty(&closed);
        assert_eq!(closed.export_id(), 0, "close clears the ceiling id");
        assert_eq!(
            closed.next_export_id, u64::MAX,
            "close never re-arms the counter"
        );
    }

    #[test]
    fn func_req_ack_gate_dominates_correlation_on_forged_full_table() {
        // The wave-14 gate checked before the whole wave-11
        // correlation precedence (reserved, duplicate, full):
        // the public legs can only present the gate with a
        // fresh or forgotten id (an outstanding id implies
        // the ack that recorded it, and the detach that
        // clears the ack forgets the table), so a duplicate
        // or full-table cell under the closed gate needs the
        // ack forged off a full acked table. There every
        // FuncReq identity refuses plain BadState — never
        // InvalidRequestId, DuplicateRequest or
        // InflightFull — with the full table, the ping slot
        // and the counter untouched; restoring the ack on
        // the same forged table re-exposes exactly the
        // wave-11 precedence below the gate.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        for id in 10..10 + VB_FUNC_OUTSTANDING_CAP as u32 {
            assert!(session.func_correlation.insert(id), "fill id {id}");
        }
        assert_eq!(
            session.func_correlation().len(),
            VB_FUNC_OUTSTANDING_CAP,
            "forged table is full"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: granted,
            })
        );
        session.sub_state.attach_acknowledged = false;
        let refused = Err(VbDispatchError::BadState {
            code: VB_ERR_BAD_STATE,
        });
        for request_id in [10u32, 99, VB_TAG_NONE] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id }),
                refused,
                "FuncReq{{request_id: {request_id}}} under the closed gate on a full table"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("gate refusal for FuncReq {request_id}"),
            );
        }
        assert_eq!(session.func_correlation().len(), VB_FUNC_OUTSTANDING_CAP);
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 }),
            "ping slot survives every gate refusal"
        );
        // Ack restored: the wave-11 order below the gate is
        // reserved, then duplicate, then full — each refusal
        // still pure on the same forged table.
        session.sub_state.attach_acknowledged = true;
        for (request_id, want) in [
            (
                VB_TAG_NONE,
                Err(VbDispatchError::InvalidRequestId {
                    request_id: VB_TAG_NONE,
                    code: VB_ERR_BAD_STATE,
                }),
            ),
            (
                10,
                Err(VbDispatchError::DuplicateRequest {
                    request_id: 10,
                    code: VB_ERR_BAD_STATE,
                }),
            ),
            (
                99,
                Err(VbDispatchError::InflightFull {
                    request_id: 99,
                    code: VB_ERR_INFLIGHT_FULL,
                }),
            ),
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncReq { request_id }),
                want,
                "acked FuncReq{{request_id: {request_id}}} on the forged full table"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("acked refusal for FuncReq {request_id}"),
            );
        }
    }

    #[test]
    fn export_mint_at_counter_floor_mints_zero_and_advances() {
        // The floor twin of the ceiling saturation pins: no
        // public leg forges the mint counter to 0 (Ready
        // entry arms it at 1), so the mint there is only
        // reachable white-box. The first accepted Export
        // mints the counter value itself — 0, the value that
        // reads back as "none minted" — yet sets `exported`
        // and advances the counter to 1 by the same
        // saturating_add. The mint-once gate reads the
        // `exported` flag, never the held id, so a re-export
        // does not remint, the attach pair opens on the
        // standing export, and the detach pair leaves the
        // exported flag (and the 0) standing.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.next_export_id = 0;
        assert_eq!(session.export_id(), 0);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "first Export mints at the floor"
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: false,
                export_id: 0,
            },
            "floor mint sets exported with a held 0"
        );
        assert_eq!(
            session.export_id(),
            0,
            "held floor id reads as none despite exported"
        );
        assert_eq!(session.next_export_id, 1, "advance off the floor");
        for op in [VbDispatchOp::ExportAck, VbDispatchOp::Export] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} while exported at the floor"
            );
            assert_eq!(session.export_id(), 0, "{op:?} does not remint");
            assert_eq!(
                session.next_export_id, 1,
                "{op:?} leaves the counter at 1"
            );
        }
        // The attach pair gates on `exported`, not on the
        // held id value, so it opens even with a 0 held.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "AttachAck opens on the floor-minted export"
        );
        assert!(session.ready_sub_state().attach_acknowledged);
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} after the floor mint"
            );
            assert_eq!(
                session.ready_sub_state(),
                VbReadySubState {
                    attached: false,
                    attach_acknowledged: false,
                    exported: true,
                    tagged: false,
                    export_id: 0,
                },
                "{op:?} leaves exported standing with the held 0"
            );
            assert_eq!(session.next_export_id, 1, "{op:?} moves no counter");
        }
    }

    #[test]
    fn export_mint_at_counter_max_minus_one_advances_exactly_to_ceiling() {
        // The exact-advance twin of the ceiling saturation and
        // floor pins: forged to `u64::MAX - 1`, the first mint
        // holds that value and `saturating_add(1)` lands the
        // counter exactly on the ceiling — no saturation, no
        // wrap. The mint-once gate then holds the MAX-1 id
        // (never the counter's new ceiling value) through
        // re-export and the detach pair, which leaves
        // `exported` and the held id standing.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.next_export_id = u64::MAX - 1;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "first Export mints at MAX-1"
        );
        assert!(session.ready_sub_state().exported);
        assert_eq!(session.export_id(), u64::MAX - 1);
        assert_eq!(
            session.next_export_id,
            u64::MAX,
            "advance lands exactly on the ceiling"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "re-export while exported at MAX-1"
        );
        assert_eq!(session.export_id(), u64::MAX - 1, "no remint to the ceiling");
        assert_eq!(session.next_export_id, u64::MAX);
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            },
            "second HELLO at MAX-1"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second HELLO at MAX-1"),
        );
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} after the MAX-1 mint"
            );
            assert!(session.ready_sub_state().exported, "{op:?} keeps exported");
            assert_eq!(session.export_id(), u64::MAX - 1, "{op:?} keeps held id");
            assert_eq!(session.next_export_id, u64::MAX, "{op:?} moves no counter");
        }
    }

    #[test]
    fn export_ack_mint_at_counter_max_minus_one_clears_on_ready_exits() {
        // The MAX-1 mint via ExportAck-first (either kind
        // mints) through both Ready exits: BYE clears the
        // held MAX-1 id to 0 via EMPTY and BYE_ACK keeps it
        // cleared, while the counter rides at the ceiling it
        // advanced to — no exit re-arms it (only Ready entry
        // does). The close() exit twin clears the same way.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.next_export_id = u64::MAX - 1;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "first ExportAck mints at MAX-1"
        );
        assert_eq!(session.export_id(), u64::MAX - 1);
        assert_eq!(session.next_export_id, u64::MAX);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.export_id(), 0, "BYE clears the held MAX-1 id");
        assert!(!session.ready_sub_state().exported);
        assert_beside_states_empty(&session);
        assert_eq!(
            session.next_export_id,
            u64::MAX,
            "BYE never re-arms the counter"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.export_id(), 0, "BYE_ACK keeps 0");
        assert_eq!(session.next_export_id, u64::MAX);
        let mut closed = ready_session();
        closed.next_export_id = u64::MAX - 1;
        let _ = dispatch(&mut closed, VbDispatchOp::ExportAck);
        assert_eq!(closed.export_id(), u64::MAX - 1);
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert!(closed.is_closed());
        assert_beside_states_empty(&closed);
        assert_eq!(closed.export_id(), 0, "close clears the held MAX-1 id");
        assert_eq!(
            closed.next_export_id,
            u64::MAX,
            "close never re-arms the counter"
        );
    }

    #[test]
    fn export_ack_mint_at_counter_floor_clears_on_ready_exits() {
        // The floor twin of the ceiling/MAX-1 exit pins: the
        // wave-42 floor leg minted via Export first and
        // walked re-export, attach and detach; the same mint
        // via ExportAck first (either kind mints, one arm)
        // holds the forged 0 with `exported` standing and
        // the counter advanced to 1, and both Ready exits
        // clear it the same way — BYE erases to EMPTY and
        // BYE_ACK keeps it cleared, while the counter rides
        // at 1 untouched (no exit re-arms it; only Ready
        // entry does). The close() exit twin clears alike.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.next_export_id = 0;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ExportAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::ExportAck,
                negotiated: granted,
            }),
            "first ExportAck mints at the floor"
        );
        assert!(session.ready_sub_state().exported);
        assert_eq!(session.export_id(), 0, "held floor id reads as none");
        assert_eq!(session.next_export_id, 1, "advance off the floor");
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "re-export while exported at the floor"
        );
        assert_eq!(session.export_id(), 0, "no remint off the floor");
        assert_eq!(session.next_export_id, 1);
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            },
            "second HELLO at the floor"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("second HELLO at the floor"),
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert_eq!(session.export_id(), 0, "BYE clears the floor mint");
        assert!(!session.ready_sub_state().exported);
        assert_beside_states_empty(&session);
        assert_eq!(
            session.next_export_id, 1,
            "BYE never re-arms the counter"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_closed());
        assert_eq!(session.export_id(), 0, "BYE_ACK keeps 0");
        assert_eq!(session.next_export_id, 1);
        let mut closed = ready_session();
        closed.next_export_id = 0;
        let _ = dispatch(&mut closed, VbDispatchOp::ExportAck);
        assert_eq!(closed.export_id(), 0);
        assert!(closed.ready_sub_state().exported);
        assert_eq!(closed.close(), VbSessionEvent::Closed);
        assert!(closed.is_closed());
        assert_beside_states_empty(&closed);
        assert_eq!(closed.export_id(), 0, "close clears the floor mint");
        assert_eq!(
            closed.next_export_id, 1,
            "close never re-arms the counter"
        );
    }

    #[test]
    fn export_mint_at_max_minus_one_stands_through_tagged_detach() {
        // The tagged twin of the wave-43 MAX-1 detach leg:
        // that leg detached an untagged, unattached mint;
        // here the MAX-1 mint stands attached and acked
        // with a FUNC id outstanding and a ping slot held
        // (tagged standing) when the detach pair runs. The
        // pair forgets attachment, the ack and both
        // correlation tables, yet leaves `exported`, the
        // held MAX-1 id, `tagged` and the ceiling counter
        // standing — the ceiling mint's tagged detach,
        // restated one below the ceiling where the mint
        // advanced exactly onto it.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.next_export_id = u64::MAX - 1;
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            }),
            "first Export mints at MAX-1"
        );
        assert_eq!(session.export_id(), u64::MAX - 1);
        assert_eq!(session.next_export_id, u64::MAX);
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert!(session.ready_sub_state().attached);
        assert!(session.ready_sub_state().attach_acknowledged);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 });
        assert!(session.is_func_request_outstanding(9));
        assert!(session.ready_sub_state().tagged);
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 3, nonce: 4 }),
            "ping slot held before detach"
        );
        for op in [VbDispatchOp::Detach, VbDispatchOp::DetachAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} with the tagged MAX-1 mint standing"
            );
            assert!(session.ready_sub_state().exported, "{op:?} keeps exported");
            assert_eq!(session.export_id(), u64::MAX - 1, "{op:?} keeps held id");
            assert_eq!(session.next_export_id, u64::MAX, "{op:?} moves no counter");
            assert!(session.ready_sub_state().tagged, "{op:?} keeps tagged");
            assert!(!session.ready_sub_state().attached, "{op:?} forgets attached");
            assert!(
                !session.ready_sub_state().attach_acknowledged,
                "{op:?} forgets the ack"
            );
            assert!(!session.is_func_request_outstanding(9), "{op:?} forgets FUNC");
            assert_eq!(session.func_correlation().len(), 0);
            assert_eq!(session.outstanding_ping(), None, "{op:?} forgets ping");
        }
    }

    #[test]
    fn correlation_ops_in_forged_dirty_awaiting_hello_refuse_then_hello_fresh() {
        // Wave-45 forged leg: the correlation kinds
        // (FuncReq/FuncResp/Ping/Pong) were grid-pinned clean
        // pre-HELLO and dirty in AwaitingByeAck, but not on a
        // forged dirty AwaitingHello. State is checked first,
        // so every kind refuses BadState before its correlation
        // identity is examined — identities below are chosen so
        // a Ready reading would accept, complete, or refuse
        // with a different typed code — and the held dirty
        // fields, counter included, stand untouched. The HELLO
        // after each refusal still accepts and enters Ready
        // fresh, proving nothing was consumed or recorded.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let grid = [
            VbDispatchOp::FuncReq { request_id: 9 },
            VbDispatchOp::FuncReq { request_id: VB_TAG_NONE },
            VbDispatchOp::FuncReq { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 99 },
            VbDispatchOp::Ping { tag: 5, nonce: 6 },
            VbDispatchOp::Ping {
                tag: VB_TAG_NONE,
                nonce: 6,
            },
            VbDispatchOp::Ping { tag: 3, nonce: 999 },
            VbDispatchOp::Pong { tag: 3, nonce: 4 },
            VbDispatchOp::Pong { tag: 3, nonce: 999 },
        ];
        assert_eq!(grid.len(), 10, "floor FUNC pair plus liveness twin");
        for op in grid {
            let mut session = dirty_ready_session();
            session.state = VbSessionState::AwaitingHello;
            assert_eq!(session.state(), VbSessionState::AwaitingHello);
            assert_eq!(session.negotiated(), None);
            assert_dirty_beside_states(&session);
            assert!(session.ready_sub_state().attach_acknowledged);
            assert_eq!(session.export_id(), 0, "masked outside Ready");
            assert_eq!(session.ready_sub_state().export_id, 1);
            assert_eq!(session.next_export_id, 2);
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty AwaitingHello {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("forged dirty AwaitingHello {op:?}"),
            );
            assert_dirty_beside_states(&session);
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::HelloAccepted(granted),
                "{op:?} refusal consumed nothing: HELLO still accepts"
            );
            assert!(session.is_ready());
            assert_eq!(session.negotiated(), Some(granted));
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0);
            assert_eq!(session.next_export_id, 1, "Ready entry re-arms mint");
        }
    }

    #[test]
    fn correlation_ops_in_forged_dirty_closed_refuse_terminal_then_close_erases() {
        // The Closed twin of the forged AwaitingHello leg:
        // state is checked first, so every correlation kind
        // refuses TerminalClosed (not its Ready
        // accept/complete/different-code outcome) and the
        // held dirty fields, counter included, stand
        // untouched. HELLO and non-HELLO arrivals in Closed
        // also answer Closed purely; only close() erases the
        // dirty triple, and it never re-arms the counter.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let grid = [
            VbDispatchOp::FuncReq { request_id: 9 },
            VbDispatchOp::FuncReq { request_id: VB_TAG_NONE },
            VbDispatchOp::FuncReq { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 99 },
            VbDispatchOp::Ping { tag: 5, nonce: 6 },
            VbDispatchOp::Ping {
                tag: VB_TAG_NONE,
                nonce: 6,
            },
            VbDispatchOp::Ping { tag: 3, nonce: 999 },
            VbDispatchOp::Pong { tag: 3, nonce: 4 },
            VbDispatchOp::Pong { tag: 3, nonce: 999 },
        ];
        assert_eq!(grid.len(), 10, "floor FUNC pair plus liveness twin");
        for op in grid {
            let mut session = dirty_ready_session();
            session.state = VbSessionState::Closed;
            assert!(session.is_closed());
            assert_eq!(session.negotiated(), None);
            assert_dirty_beside_states(&session);
            assert!(session.ready_sub_state().attach_acknowledged);
            assert_eq!(session.export_id(), 0, "masked outside Ready");
            assert_eq!(session.ready_sub_state().export_id, 1);
            assert_eq!(session.next_export_id, 2);
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "forged dirty Closed {op:?}"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("forged dirty Closed {op:?}"),
            );
            assert_dirty_beside_states(&session);
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::Closed,
                "{op:?} refusal consumed nothing: HELLO still Closed"
            );
            assert_eq!(session.on_non_hello(), VbSessionEvent::Closed);
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("forged dirty Closed arrivals after {op:?}"),
            );
            assert_eq!(session.close(), VbSessionEvent::Closed);
            assert!(session.is_closed());
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "close clears held id");
            assert_eq!(
                session.next_export_id, 2,
                "close erases beside-states, never re-arms counter"
            );
        }
    }

    // -- BYE-op cells across states (wave 46) --
    //
    // Hand oracle from the dispatch body, stated before
    // running. State is matched first, before the op kind:
    // in AwaitingHello every dispatch refuses BadState
    // (code 5) untouched, so BYE cannot move an awaiting
    // session; in Closed every dispatch refuses
    // TerminalClosed (code 5) untouched. In Ready the Bye
    // arm is unconditional — no exported, attached,
    // acknowledged or tagged flag gates it, and no
    // outstanding FUNC id or ping blocks it: it moves to
    // AwaitingByeAck holding version/features verbatim,
    // erases sub-state, the FUNC table and the ping slot,
    // leaves the mint counter standing, and returns
    // ByeAccepted with the held negotiation. In
    // AwaitingByeAck only ByeAck matches; a duplicate Bye
    // refuses BadState untouched. Bye is a unit variant:
    // it carries no request id and no liveness pair
    // (pinned in the first cell), so there is no
    // mismatched-id Bye cell distinct from the duplicate —
    // the forged-dirty leg below stands the outstanding
    // FUNC ids and ping in its place, and state-first
    // refusal must leave them standing. Refusal cells are
    // snapshot-compared for zero mutation; the Ready cells
    // snapshot-compare against the exact erased post-state
    // (negotiation and mint counter standing).

    #[test]
    fn bye_in_clean_awaiting_hello_refuses_bad_state_snapshot_then_hello_accepts() {
        // The unit-variant pin first: BYE carries no
        // correlation identity at all, which is why no
        // mismatched-id cell can exist for it below.
        assert_eq!(VbDispatchOp::Bye.request_id(), None);
        assert_eq!(VbDispatchOp::Bye.ping_correlation(), None);
        assert_eq!(VbDispatchOp::Bye.class(), VB_CLASS_CTL);
        assert_eq!(VbDispatchOp::Bye.op(), VB_OP_BYE);
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = VbSession::new();
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 1);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE in clean AwaitingHello"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("BYE in clean AwaitingHello"),
        );
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 1);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted),
            "refused pre-HELLO BYE consumed nothing: HELLO still accepts"
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 1, "Ready entry re-arms the mint");
    }

    #[test]
    fn bye_in_forged_dirty_awaiting_hello_refuses_bad_state_snapshot_then_hello_fresh() {
        // Forged white-box twin (the wave-40/45 technique):
        // no public AwaitingHello is dirty, so forge one
        // from the dirty fixture. State is checked first,
        // so BYE refuses BadState and the held dirty
        // triple, counter included, stands untouched; the
        // HELLO that follows still accepts and enters
        // Ready fresh, proving nothing was consumed.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = dirty_ready_session();
        session.state = VbSessionState::AwaitingHello;
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_eq!(session.negotiated(), None);
        assert_dirty_beside_states(&session);
        assert_eq!(session.export_id(), 0, "masked outside Ready");
        assert_eq!(session.ready_sub_state().export_id, 1);
        assert_eq!(session.next_export_id, 2);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "BYE in forged dirty AwaitingHello"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("BYE in forged dirty AwaitingHello"),
        );
        assert_eq!(session.state(), VbSessionState::AwaitingHello);
        assert_dirty_beside_states(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, u32::MAX)),
            VbSessionEvent::HelloAccepted(granted),
            "refused BYE consumed nothing: HELLO still accepts"
        );
        assert!(session.is_ready());
        assert_eq!(session.negotiated(), Some(granted));
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1, "Ready entry re-arms the mint");
    }

    #[test]
    fn bye_in_ready_clean_dirty_with_and_without_outstanding_erases_to_awaiting_bye_ack() {
        // The Ready arm per the body: unconditional. Six
        // fresh builders walk the gate/outstanding space —
        // clean (no flags, nothing outstanding), ping-only
        // (outstanding work, no flag set), exported-only
        // (flag + minted id, nothing outstanding),
        // acknowledged (flags set, nothing outstanding),
        // acknowledged with one FUNC id outstanding and no
        // ping, and the fully dirty fixture (every flag,
        // FUNC 7/8 out, ping {3, 4} out). Every builder
        // takes ByeAccepted with the held negotiation
        // verbatim into erased AwaitingByeAck; the mint
        // counter each builder stands at is the counter
        // BYE leaves standing.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        fn acked_func_outstanding() -> VbSession {
            let mut session = acked_ready_session();
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
            session
        }
        let builders: [(&str, fn() -> VbSession, u64); 6] = [
            ("clean", ready_session, 1),
            ("ping-only outstanding", subgrid_ready_ping_only, 1),
            ("exported-only", grid_ready_exported, 2),
            ("acked no outstanding", acked_ready_session, 2),
            ("acked FUNC outstanding", acked_func_outstanding, 2),
            ("dirty", dirty_ready_session, 2),
        ];
        assert_eq!(builders.len(), 6);
        for (label, build, counter) in builders {
            let mut session = build();
            assert!(session.is_ready(), "{label} builder is Ready");
            assert_eq!(session.negotiated(), Some(granted), "{label}");
            assert_eq!(session.next_export_id, counter, "{label} builder counter");
            match label {
                "ping-only outstanding" => {
                    assert_eq!(
                        session.outstanding_ping(),
                        Some(VbPingOutstanding { tag: 5, nonce: 6 }),
                        "{label}"
                    );
                    assert_eq!(session.func_correlation().len(), 0, "{label}");
                }
                "acked FUNC outstanding" => {
                    assert!(session.is_func_request_outstanding(7), "{label}");
                    assert_eq!(session.outstanding_ping(), None, "{label}");
                }
                "dirty" => assert_dirty_beside_states(&session),
                "clean" => assert_beside_states_empty(&session),
                _ => {}
            }
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::Bye),
                Ok(VbDispatchEvent::ByeAccepted {
                    negotiated: granted,
                }),
                "BYE in Ready {label}"
            );
            assert_eq!(session.state(), awaiting, "{label}");
            assert!(session.is_awaiting_bye_ack(), "{label}");
            assert!(!session.is_ready(), "{label}");
            assert!(!session.is_closed(), "{label}");
            assert_eq!(
                session.negotiated(), before.negotiated,
                "{label}: held negotiation stands while awaiting"
            );
            assert_eq!(session.negotiated(), Some(granted), "{label}");
            assert_beside_states_empty(&session);
            assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY, "{label}");
            assert_eq!(session.func_correlation().len(), 0, "{label}");
            assert!(!session.is_func_request_outstanding(7), "{label}: FUNC erased");
            assert!(!session.is_func_request_outstanding(8), "{label}: FUNC erased");
            assert_eq!(session.outstanding_ping(), None, "{label}: ping erased");
            assert_eq!(session.export_id(), 0, "{label}: held id erased");
            assert_eq!(
                session.ready_sub_state().export_id, 0,
                "{label}: held field erased"
            );
            assert_eq!(
                session.next_export_id, before.next_export_id,
                "{label}: BYE never re-arms or resets the counter"
            );
            assert_eq!(session.next_export_id, counter, "{label}");
        }
    }

    #[test]
    fn bye_duplicate_in_awaiting_bye_ack_clean_public_and_forged_dirty_pure_then_confirm() {
        // Every AwaitingByeAck origin refuses a duplicate
        // BYE BadState snapshot-pure, twice running, and
        // the refusals consume nothing: the ByeAck confirm
        // still lands on the same session. Origins: clean
        // (BYE from a clean Ready, counter 1 standing),
        // public dirty-origin (BYE from the dirty fixture,
        // already erased, counter 2), and forged dirty
        // (held flags, FUNC 7/8 and ping {3, 4} standing —
        // the mismatched-outstanding-identity leg, since
        // the unit Bye carries no id to mismatch).
        assert_eq!(VB_ERR_BAD_STATE, 5);
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        let origins: [(&str, VbSession, bool); 3] = [
            ("clean", awaiting_bye_ack_session(), false),
            ("public dirty-origin", subgrid_awaiting_bye_ack(), false),
            (
                "forged dirty",
                forged_dirty_awaiting_bye_ack_session(),
                true,
            ),
        ];
        assert_eq!(origins.len(), 3);
        for (label, mut session, dirty) in origins {
            assert_eq!(session.state(), awaiting, "{label} origin");
            assert_eq!(session.negotiated(), Some(granted), "{label} origin");
            if dirty {
                assert_dirty_beside_states(&session);
            } else {
                assert_beside_states_empty(&session);
            }
            let counter = session.next_export_id;
            for repeat in 1..=2 {
                let before = refusal_snapshot(&session);
                assert_eq!(
                    dispatch(&mut session, VbDispatchOp::Bye),
                    Err(VbDispatchError::BadState {
                        code: VB_ERR_BAD_STATE,
                    }),
                    "duplicate BYE #{repeat} in AwaitingByeAck {label}"
                );
                assert_refusal_mutated_nothing(
                    &before,
                    &session,
                    format_args!("duplicate BYE #{repeat} AwaitingByeAck {label}"),
                );
                assert_eq!(session.state(), awaiting, "{label}");
                assert_eq!(session.negotiated(), Some(granted), "{label}");
                assert_eq!(session.next_export_id, counter, "{label}");
                if dirty {
                    assert_dirty_beside_states(&session);
                } else {
                    assert_beside_states_empty(&session);
                }
            }
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::ByeAck),
                Ok(VbDispatchEvent::ByeAckAccepted {
                    negotiated: granted,
                }),
                "confirm after duplicate BYEs {label}"
            );
            assert_eq!(session.state(), VbSessionState::Closed, "{label}");
            assert!(session.is_closed(), "{label}");
            assert_eq!(session.negotiated(), None, "{label}");
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "{label}");
            assert_eq!(
                session.next_export_id, counter,
                "{label}: confirm never re-arms"
            );
        }
    }

    #[test]
    fn bye_in_closed_origins_refuses_terminal_closed_snapshot_then_close_erases() {
        // Closed is terminal for BYE from every origin:
        // version refusal (clean, counter 1), close() from
        // the dirty fixture (erased, counter 2), and the
        // forged dirty Closed (held triple standing,
        // counter 2). Each refuses TerminalClosed (not
        // BadState) snapshot-pure, twice running; HELLO
        // and non-HELLO arrivals answer Closed purely;
        // only close() erases, and it never re-arms.
        assert_eq!(VB_ERR_BAD_STATE, 5);
        fn closed_via_version_refusal() -> VbSession {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(VbHello::new(2, 2, 0)),
                VbSessionEvent::HelloRefused {
                    error: VbVersionError::PeerAboveMax,
                    code: VB_ERR_UNSUPPORTED_VERSION,
                },
                "version refusal is the Closed origin under test"
            );
            session
        }
        fn forged_dirty_closed() -> VbSession {
            let mut session = dirty_ready_session();
            session.state = VbSessionState::Closed;
            session
        }
        let origins: [(&str, fn() -> VbSession, bool); 3] = [
            ("version-refusal", closed_via_version_refusal, false),
            ("close from dirty", subgrid_closed, false),
            ("forged dirty", forged_dirty_closed, true),
        ];
        assert_eq!(origins.len(), 3);
        for (label, build, dirty) in origins {
            let mut session = build();
            assert!(session.is_closed(), "{label} origin");
            assert_eq!(session.negotiated(), None, "{label} origin");
            if dirty {
                assert_dirty_beside_states(&session);
                assert_eq!(session.export_id(), 0, "{label}: masked outside Ready");
                assert_eq!(session.ready_sub_state().export_id, 1, "{label}");
            } else {
                assert_beside_states_empty(&session);
            }
            let counter = session.next_export_id;
            for repeat in 1..=2 {
                let before = refusal_snapshot(&session);
                assert_eq!(
                    dispatch(&mut session, VbDispatchOp::Bye),
                    Err(VbDispatchError::TerminalClosed {
                        code: VB_ERR_BAD_STATE,
                    }),
                    "BYE #{repeat} in Closed {label}"
                );
                assert_refusal_mutated_nothing(
                    &before,
                    &session,
                    format_args!("BYE #{repeat} in Closed {label}"),
                );
                assert_eq!(session.state(), VbSessionState::Closed, "{label}");
                assert_eq!(session.negotiated(), None, "{label}");
                assert_eq!(session.next_export_id, counter, "{label}");
                if dirty {
                    assert_dirty_beside_states(&session);
                }
            }
            let before = refusal_snapshot(&session);
            assert_eq!(
                session.on_hello(VbHello::new(1, 1, u32::MAX)),
                VbSessionEvent::Closed,
                "HELLO never reopens Closed {label}"
            );
            assert_eq!(session.on_non_hello(), VbSessionEvent::Closed, "{label}");
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("Closed arrivals {label}"),
            );
            assert_eq!(session.close(), VbSessionEvent::Closed, "{label}");
            assert!(session.is_closed(), "{label}");
            assert_beside_states_empty(&session);
            assert_eq!(session.export_id(), 0, "{label}: close clears held id");
            assert_eq!(
                session.next_export_id, counter,
                "{label}: close erases, never re-arms"
            );
        }
    }

    // ── Wave 47: inconsistent-flag forged Ready family ──
    //
    // Every public path maintains flag implications the
    // dispatch gates never state: `attach_acknowledged`
    // implies `attached` and `exported`, `attached` implies
    // `exported`, and `exported` implies a minted nonzero
    // `export_id`. No earlier wave forged a Ready session
    // breaking those implications, so which single flag
    // each gate actually reads was unpinned. The cells
    // below forge one flag at a time (white-box, unreachable
    // publicly) and pin that each gate reads exactly its
    // own flag: the ack flag alone authorizes `FuncReq`,
    // `attached` alone authorizes nothing, `exported`
    // alone (id still `0`) opens attach and suppresses
    // the mint, and `tagged` alone gates nothing.

    #[test]
    fn forged_ack_only_ready_func_req_accepted_attach_refused() {
        // The wave-14 gate reads `attach_acknowledged`
        // alone: forged on with no export and no attach,
        // `FuncReq` is accepted and completes, while the
        // wave-13 attach gate still refuses on the clear
        // `exported` flag. Detach then clears the forged
        // ack and the gate closes again.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.sub_state.attach_acknowledged = true;
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: true,
                exported: false,
                tagged: false,
                export_id: 0,
            }
        );
        assert!(!session.ready_sub_state().is_clear());
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 1);
        for op in [VbDispatchOp::Attach, VbDispatchOp::AttachAck] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} under ack-only: exported gate still closed"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{op:?} under ack-only"),
            );
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "ack flag alone opens the FuncReq gate"
        );
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(session.func_correlation().len(), 1);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: true,
                exported: false,
                tagged: true,
                export_id: 0,
            },
            "FuncReq sets tagged, forges nothing else"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: false,
                tagged: true,
                export_id: 0,
            },
            "detach clears the forged ack, tagged stands"
        );
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "gate closed again once the ack is cleared"
        );
        assert_refusal_mutated_nothing(&before, &session, format_args!("post-detach FuncReq"));
    }

    #[test]
    fn forged_attached_only_ready_authorizes_nothing() {
        // `attached` is read by no gate: forged on alone it
        // opens neither attach (exported gate) nor FuncReq
        // (ack gate), and a detach clears it back to EMPTY,
        // after which the legal Export -> Attach order
        // works from the same session.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.sub_state.attached = true;
        assert!(!session.ready_sub_state().is_clear());
        for op in [
            VbDispatchOp::Attach,
            VbDispatchOp::AttachAck,
            VbDispatchOp::FuncReq { request_id: 7 },
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} under attached-only"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{op:?} under attached-only"),
            );
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::DetachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::DetachAck,
                negotiated: granted,
            })
        );
        assert_eq!(session.ready_sub_state(), VbReadySubState::EMPTY);
        assert!(session.ready_sub_state().is_clear());
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "detach forged no export"
        );
        assert_refusal_mutated_nothing(&before, &session, format_args!("attach after detach"));
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            })
        );
        assert_eq!(session.export_id(), 1);
        assert_eq!(session.next_export_id, 2);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Attach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Attach,
                negotiated: granted,
            })
        );
        assert!(session.ready_sub_state().attached);
        assert!(!session.ready_sub_state().attach_acknowledged);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "Attach send still sets no ack"
        );
        assert_refusal_mutated_nothing(&before, &session, format_args!("FuncReq after Attach"));
    }

    #[test]
    fn forged_exported_with_zero_id_suppresses_mint_opens_attach() {
        // The mint is keyed on the `exported` flag, not on
        // `export_id == 0`: forged exported with a zero id
        // and counter 5, both export kinds accept without
        // minting (id and counter unmoved), attach opens
        // on the flag, and the zero id blocks nothing
        // downstream. BYE still erases the whole sub-state.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.sub_state.exported = true;
        session.next_export_id = 5;
        assert_eq!(session.ready_sub_state().export_id, 0);
        assert_eq!(session.export_id(), 0, "zero id read back in Ready");
        assert!(!session.ready_sub_state().is_clear());
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "{op:?} on forged exported"
            );
            assert_eq!(
                session.ready_sub_state().export_id,
                0,
                "{op:?} mints nothing"
            );
            assert_eq!(session.next_export_id, 5, "{op:?} counter unmoved");
            assert!(session.ready_sub_state().exported);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::AttachAck),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::AttachAck,
                negotiated: granted,
            }),
            "exported flag alone opens attach"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "zero export_id blocks no FuncReq"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert!(session.ready_sub_state().exported, "exported stands");
        assert_eq!(session.ready_sub_state().export_id, 0);
        assert_eq!(session.next_export_id, 5);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            })
        );
        assert!(session.is_awaiting_bye_ack());
        assert_beside_states_empty(&session);
    }

    #[test]
    fn forged_tagged_only_ready_gates_nothing() {
        // `tagged` is presence only: forged on alone it
        // opens no attach, no FuncReq and no FuncResp
        // completion, survives detach and the liveness
        // pair, and stands through a later legal mint.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = ready_session();
        session.sub_state.tagged = true;
        assert!(!session.ready_sub_state().is_clear());
        for (op, want) in [
            (
                VbDispatchOp::Attach,
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
            ),
            (
                VbDispatchOp::FuncReq { request_id: 7 },
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
            ),
            (
                VbDispatchOp::FuncResp { request_id: 7 },
                Err(VbDispatchError::UnknownRequest {
                    request_id: 7,
                    code: VB_ERR_REQ_UNKNOWN,
                }),
            ),
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(dispatch(&mut session, op), want, "{op:?} under tagged-only");
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{op:?} under tagged-only"),
            );
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 3,
                nonce: 4,
                negotiated: granted,
            })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: false,
                tagged: true,
                export_id: 0,
            },
            "tagged stands through ping/pong and detach"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Export),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Export,
                negotiated: granted,
            })
        );
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            },
            "legal mint preserves forged tagged"
        );
        assert_eq!(session.next_export_id, 2);
    }

    #[test]
    fn forged_duplicate_correlation_slots_complete_one_copy_each() {
        // Duplicate outstanding ids are unreachable through
        // dispatch (the duplicate refusal), so the table's
        // own duplicate behaviour was unpinned: forged
        // slots count each copy in `len`, `remove` drops
        // exactly the first copy, the reserved tag is
        // never contained or removable, and `insert`
        // reuses the first hole. At dispatch level the
        // same forged pair refuses a third `FuncReq` as
        // duplicate, then completes one copy per
        // `FuncResp` — the second response is not unknown
        // until both copies are gone.
        let mut table = VbFuncCorrelation {
            slots: [
                7,
                7,
                VB_TAG_NONE,
                9,
                VB_TAG_NONE,
                VB_TAG_NONE,
                VB_TAG_NONE,
                VB_TAG_NONE,
            ],
        };
        assert_eq!(table.len(), 3, "each duplicate copy counts");
        assert!(!table.is_empty());
        assert!(table.contains(7));
        assert!(table.contains(9));
        assert!(!table.contains(8));
        assert!(!table.contains(VB_TAG_NONE), "reserved tag never contained");
        assert!(!table.remove(VB_TAG_NONE), "reserved tag never removable");
        assert_eq!(table.len(), 3);
        assert!(table.remove(7), "first copy removed");
        assert_eq!(table.len(), 2);
        assert!(table.contains(7), "second copy still outstanding");
        assert!(table.insert(11), "insert reuses the first hole");
        assert_eq!(table.len(), 3);
        assert!(table.contains(11));
        assert!(table.remove(7));
        assert!(!table.contains(7), "both copies now gone");
        assert!(!table.remove(7), "third remove finds nothing");
        assert_eq!(table.len(), 2);

        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        session.func_correlation = VbFuncCorrelation {
            slots: [
                7,
                7,
                VB_TAG_NONE,
                VB_TAG_NONE,
                VB_TAG_NONE,
                VB_TAG_NONE,
                VB_TAG_NONE,
                VB_TAG_NONE,
            ],
        };
        assert_eq!(session.func_correlation().len(), 2);
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            }),
            "third copy refused duplicate"
        );
        assert_refusal_mutated_nothing(&before, &session, format_args!("duplicate FuncReq"));
        for remaining in [1usize, 0] {
            assert_eq!(
                dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
                Ok(VbDispatchEvent::FuncRespCompleted {
                    request_id: 7,
                    negotiated: granted,
                }),
                "one copy completes per response"
            );
            assert_eq!(session.func_correlation().len(), remaining);
            assert_eq!(
                session.is_func_request_outstanding(7),
                remaining == 1,
                "outstanding until the last copy completes"
            );
        }
        let before = refusal_snapshot(&session);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 7,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "unknown only once both copies are gone"
        );
        assert_refusal_mutated_nothing(&before, &session, format_args!("third FuncResp"));
    }

    // -- HELLO version-refusal §6 mapping (wave 47) --

    #[test]
    fn version_error_code_table_is_exhaustive_unsupported_version() {
        // Every typed cause answers the same §6 code on the wire:
        // ERR(VB_ERR_UNSUPPORTED_VERSION) then close. The variant
        // is local diagnostics only.
        for error in [
            VbVersionError::NoOverlap,
            VbVersionError::InvertedWindow,
            VbVersionError::PeerBelowMin,
            VbVersionError::PeerAboveMax,
        ] {
            assert_eq!(vb_version_error_code(error), VB_ERR_UNSUPPORTED_VERSION);
            assert_eq!(vb_version_error_code(error), 2);
            assert!((1..=crate::vbridge_contract::VB_ERR_COUNT)
                .contains(&vb_version_error_code(error)));
        }
        const CODE: u32 = vb_version_error_code(VbVersionError::PeerAboveMax);
        assert_eq!(CODE, VB_ERR_UNSUPPORTED_VERSION);
    }

    #[test]
    fn hello_refusal_event_code_is_the_mapped_version_code() {
        // Each refusal reachable through the frozen [1,1] window:
        // the session event carries exactly the mapped code, the
        // session closes terminally, and no grant is readable.
        for (hello, want) in [
            (VbHello::new(2, 1, u32::MAX), VbVersionError::InvertedWindow),
            (VbHello::new(0, 0, u32::MAX), VbVersionError::PeerBelowMin),
            (VbHello::new(2, 2, u32::MAX), VbVersionError::PeerAboveMax),
        ] {
            let mut session = VbSession::new();
            assert_eq!(
                session.on_hello(hello),
                VbSessionEvent::HelloRefused {
                    error: want,
                    code: vb_version_error_code(want),
                }
            );
            assert_eq!(session.state(), VbSessionState::Closed);
            assert_eq!(session.negotiated(), None);
        }
        // NoOverlap is unreachable through the frozen window; it
        // still maps through the explicit-window entry.
        assert_eq!(
            negotiate_hello_in(1, 1, 2, 1, u32::MAX),
            Err(VbVersionError::NoOverlap)
        );
        assert_eq!(
            vb_version_error_code(VbVersionError::NoOverlap),
            VB_ERR_UNSUPPORTED_VERSION
        );
    }

    // -- FUNC correlation timeout/abandonment review (wave 47) --

    #[test]
    fn func_request_never_expires_across_unrelated_ops() {
        // Dispatch defines no timeout: an outstanding FuncReq
        // survives arbitrary unrelated accepted ops (liveness
        // cycles, export/attach repeats, Err, other FUNC
        // completions), keeps refusing its own duplicate, and
        // still completes normally at the end. Abandonment is
        // epoch end only (detach/BYE/close, pinned elsewhere);
        // nothing silently evicts or expires the entry.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        for cycle in 0..16u64 {
            assert_eq!(
                dispatch(
                    &mut session,
                    VbDispatchOp::Ping {
                        tag: 100,
                        nonce: cycle,
                    }
                ),
                Ok(VbDispatchEvent::Accepted {
                    op: VbDispatchOp::Ping {
                        tag: 100,
                        nonce: cycle,
                    },
                    negotiated: granted,
                })
            );
            assert_eq!(
                dispatch(
                    &mut session,
                    VbDispatchOp::Pong {
                        tag: 100,
                        nonce: cycle,
                    }
                ),
                Ok(VbDispatchEvent::PongCompleted {
                    tag: 100,
                    nonce: cycle,
                    negotiated: granted,
                })
            );
            let _ = dispatch(&mut session, VbDispatchOp::Export);
            let _ = dispatch(&mut session, VbDispatchOp::Attach);
            let _ = dispatch(&mut session, VbDispatchOp::Err);
            let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 8 });
            let _ = dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 8 });
            assert!(session.is_func_request_outstanding(7), "cycle {cycle}");
            assert_eq!(session.func_correlation().len(), 1);
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::DuplicateRequest {
                request_id: 7,
                code: VB_ERR_BAD_STATE,
            }),
            "still duplicate, never silently abandoned"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
    }

    #[test]
    fn same_tag_ping_and_func_request_complete_independently() {
        // Tag identity is per pair kind at dispatch level: the
        // same value outstanding as Ping and FuncReq does not
        // cross-complete. A FuncResp consumes only the FUNC
        // entry, a Pong only the liveness slot, in either
        // order; a response naming the other pair's tag alone
        // refuses unknown and disturbs nothing.
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        // FuncResp first, then Pong.
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 7, nonce: 42 });
        assert!(session.is_func_request_outstanding(7));
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 42 })
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            })
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 7, nonce: 42 }),
            "FuncResp left the ping standing"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 7, nonce: 42 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 7,
                nonce: 42,
                negotiated: granted,
            })
        );
        // Pong first, then FuncResp; cross-only responses refuse.
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 9 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 9, nonce: 1 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 9,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "Pong cannot complete a FuncReq"
        );
        assert!(session.is_func_request_outstanding(9));
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 9, nonce: 1 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Pong { tag: 9, nonce: 1 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 9,
                nonce: 1,
                negotiated: granted,
            })
        );
        assert!(
            session.is_func_request_outstanding(9),
            "Pong left the FuncReq standing"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 9 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 9,
                negotiated: granted,
            })
        );
        // FuncResp naming only a ping tag refuses unknown.
        let mut session = acked_ready_session();
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 11, nonce: 3 });
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncResp { request_id: 11 }),
            Err(VbDispatchError::UnknownRequest {
                request_id: 11,
                code: VB_ERR_REQ_UNKNOWN,
            }),
            "FuncResp cannot complete a Ping"
        );
        assert_eq!(
            session.outstanding_ping(),
            Some(VbPingOutstanding { tag: 11, nonce: 3 })
        );
    }

    // -- Export/attach lifecycle composition (wave 47) --
    //
    // Each leg is pinned alone elsewhere (detach forgetting
    // inflight, re-export id stability, attach repeats,
    // export while attached); this pins their composition in
    // one epoch: redundant lifecycle ops preserve inflight,
    // detach is the only forget, and re-export + re-attach
    // after detach reuse the standing id and fresh tags.

    #[test]
    fn export_attach_lifecycle_composition_preserves_then_forgets_inflight() {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let mut session = acked_ready_session();
        assert_eq!(session.export_id(), 1);
        assert_eq!(session.next_export_id, 2);
        let _ = dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 });
        let _ = dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 });
        // Attach twice, re-ack, export both kinds while
        // attached: all accepted, none disturbs inflight,
        // the ack, the ping, or the minted id/counter.
        for op in [
            VbDispatchOp::Attach,
            VbDispatchOp::Attach,
            VbDispatchOp::AttachAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
        ] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "redundant {op:?} while attached+inflight"
            );
            assert!(session.is_func_request_outstanding(7), "{op:?}");
            assert_eq!(
                session.outstanding_ping(),
                Some(VbPingOutstanding { tag: 3, nonce: 4 }),
                "{op:?}"
            );
            assert!(session.ready_sub_state().attach_acknowledged, "{op:?}");
            assert_eq!(session.export_id(), 1, "{op:?}: no remint");
            assert_eq!(session.next_export_id, 2, "{op:?}: counter unmoved");
        }
        // Detach while attached+inflight forgets both tables;
        // exported/id/tagged stand.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Detach),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Detach,
                negotiated: granted,
            })
        );
        assert_eq!(session.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(session.outstanding_ping(), None);
        assert_eq!(
            session.ready_sub_state(),
            VbReadySubState {
                attached: false,
                attach_acknowledged: false,
                exported: true,
                tagged: true,
                export_id: 1,
            }
        );
        // Late completions refuse unknown, zero mutation.
        for op in [
            VbDispatchOp::FuncResp { request_id: 7 },
            VbDispatchOp::Pong { tag: 3, nonce: 4 },
        ] {
            assert!(dispatch(&mut session, op).is_err(), "late {op:?}");
        }
        assert_eq!(session.export_id(), 1);
        // Re-export while detached: standing id, no remint,
        // still unattached so FuncReq stays gated.
        for op in [VbDispatchOp::Export, VbDispatchOp::ExportAck] {
            assert_eq!(
                dispatch(&mut session, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "re-export {op:?} after detach"
            );
            assert_eq!(session.export_id(), 1, "{op:?}: id monotonic, stable");
            assert_eq!(session.next_export_id, 2, "{op:?}");
            assert!(!session.ready_sub_state().attached, "{op:?}");
        }
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "re-export alone does not re-open the FUNC gate"
        );
        // Re-attach (send + ack) on the standing export: the
        // forgotten request id and ping tag are fresh again.
        let _ = dispatch(&mut session, VbDispatchOp::Attach);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Err(VbDispatchError::BadState {
                code: VB_ERR_BAD_STATE,
            }),
            "send alone still gated"
        );
        let _ = dispatch(&mut session, VbDispatchOp::AttachAck);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::FuncReq { request_id: 7 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::FuncReq { request_id: 7 },
                negotiated: granted,
            }),
            "same id fresh after detach+re-attach"
        );
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Ping { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::Accepted {
                op: VbDispatchOp::Ping { tag: 3, nonce: 4 },
                negotiated: granted,
            })
        );
        assert_eq!(session.export_id(), 1, "one mint for the whole epoch");
        assert_eq!(session.next_export_id, 2);
    }

    // -- BYE/close epoch composition (wave 47) --
    //
    // Each leg is pinned alone elsewhere (dirty BYE erasure,
    // awaiting-confirm grid, closed grid, HELLO-after-BYE,
    // forged re-entry mint); this pins their composition in
    // one epoch: BYE with inflight+attached+exported, every
    // op refused distinctly while the confirm is outstanding
    // and again after it lands, HELLO never re-entering the
    // same session, and a fresh session minting `1` again.

    #[test]
    fn bye_close_epoch_composition_refuses_each_phase_then_fresh_session_mints_one() {
        let granted = VbHelloNegotiated {
            version: 1,
            features: 0,
        };
        let awaiting = VbSessionState::AwaitingByeAck {
            version: 1,
            features: 0,
        };
        // Dirty epoch: attached+acknowledged+exported+tagged,
        // FUNC 7 and 8 and ping {3,4} outstanding, id 1 held.
        let mut session = dirty_ready_session();
        assert_dirty_beside_states(&session);
        assert_eq!(session.export_id(), 1);
        assert_eq!(session.next_export_id, 2);
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::Bye),
            Ok(VbDispatchEvent::ByeAccepted {
                negotiated: granted,
            }),
            "BYE with inflight+attached+exported"
        );
        assert_eq!(session.state(), awaiting);
        assert_eq!(
            session.negotiated(),
            Some(granted),
            "grant held for confirm"
        );
        assert_beside_states_empty(&session);
        assert_eq!(session.export_id(), 0);
        assert_eq!(session.next_export_id, 2, "BYE never re-arms");

        // Phase 1, confirm outstanding: every op but ByeAck —
        // the erased inflight identities included — refuses
        // BadState, distinctly not UnknownRequest (the erased
        // table is never consulted) and not TerminalClosed
        // (the confirm is still admissible). Zero mutation.
        for op in [
            VbDispatchOp::HelloAck,
            VbDispatchOp::Export,
            VbDispatchOp::ExportAck,
            VbDispatchOp::Attach,
            VbDispatchOp::AttachAck,
            VbDispatchOp::Detach,
            VbDispatchOp::DetachAck,
            VbDispatchOp::Bye,
            VbDispatchOp::Err,
            VbDispatchOp::Ping { tag: 3, nonce: 4 },
            VbDispatchOp::Pong { tag: 3, nonce: 4 },
            VbDispatchOp::FuncReq { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 7 },
            VbDispatchOp::FuncResp { request_id: 8 },
        ] {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::BadState {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} while BYE confirm outstanding"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{op:?} in AwaitingByeAck composition"),
            );
            assert_eq!(session.state(), awaiting, "{op:?}");
            assert_eq!(session.negotiated(), Some(granted), "{op:?}");
            assert_beside_states_empty(&session);
            assert_eq!(session.next_export_id, 2, "{op:?}");
        }
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::RefusedBadState {
                code: VB_ERR_BAD_STATE,
            },
            "HELLO cannot shortcut the confirm"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HELLO in AwaitingByeAck composition"),
        );

        // The confirm still lands after every refusal.
        assert_eq!(
            dispatch(&mut session, VbDispatchOp::ByeAck),
            Ok(VbDispatchEvent::ByeAckAccepted {
                negotiated: granted,
            }),
            "confirm after phase-1 refusals"
        );
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.negotiated(), None);
        assert_beside_states_empty(&session);
        assert_eq!(session.next_export_id, 2, "confirm never re-arms");

        // Phase 2, closed: every op — ByeAck and the erased
        // identities included — refuses TerminalClosed,
        // distinctly from phase 1's BadState. Zero mutation.
        for op in VbDispatchOp::ALL {
            let before = refusal_snapshot(&session);
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "{op:?} after BYE confirm"
            );
            assert_refusal_mutated_nothing(
                &before,
                &session,
                format_args!("{op:?} in Closed composition"),
            );
        }
        for op in [
            VbDispatchOp::FuncResp { request_id: 7 },
            VbDispatchOp::Pong { tag: 3, nonce: 4 },
        ] {
            assert_eq!(
                dispatch(&mut session, op),
                Err(VbDispatchError::TerminalClosed {
                    code: VB_ERR_BAD_STATE,
                }),
                "erased {op:?} after BYE confirm"
            );
        }
        let before = refusal_snapshot(&session);
        assert_eq!(
            session.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::Closed,
            "HELLO never re-enters the same session"
        );
        assert_refusal_mutated_nothing(
            &before,
            &session,
            format_args!("HELLO in Closed composition"),
        );
        assert_eq!(session.next_export_id, 2, "counter stays monotonic");

        // Re-entry is a fresh session object: HELLO accepts
        // erased, the first Export mints `1` again, and the
        // old epoch's identities are fresh and completable.
        let mut fresh = VbSession::new();
        assert_eq!(
            fresh.on_hello(VbHello::new(1, 1, 0)),
            VbSessionEvent::HelloAccepted(granted)
        );
        assert_beside_states_empty(&fresh);
        assert_eq!(fresh.export_id(), 0);
        assert_eq!(fresh.next_export_id, 1, "fresh epoch counter re-armed");
        for op in [
            VbDispatchOp::Export,
            VbDispatchOp::Attach,
            VbDispatchOp::AttachAck,
            VbDispatchOp::FuncReq { request_id: 7 },
            VbDispatchOp::Ping { tag: 3, nonce: 4 },
        ] {
            assert_eq!(
                dispatch(&mut fresh, op),
                Ok(VbDispatchEvent::Accepted {
                    op,
                    negotiated: granted,
                }),
                "fresh epoch {op:?}"
            );
        }
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::FuncResp { request_id: 7 }),
            Ok(VbDispatchEvent::FuncRespCompleted {
                request_id: 7,
                negotiated: granted,
            }),
            "fresh epoch completes the old id"
        );
        assert_eq!(
            dispatch(&mut fresh, VbDispatchOp::Pong { tag: 3, nonce: 4 }),
            Ok(VbDispatchEvent::PongCompleted {
                tag: 3,
                nonce: 4,
                negotiated: granted,
            }),
            "fresh epoch completes the old ping pair"
        );
        assert_eq!(fresh.export_id(), 1, "fresh epoch mints 1 again");
        assert_eq!(fresh.next_export_id, 2);
        assert_eq!(fresh.func_correlation(), VbFuncCorrelation::EMPTY);
        assert_eq!(fresh.outstanding_ping(), None);
        // Epochs are independent: the closed session is unmoved.
        assert_eq!(session.state(), VbSessionState::Closed);
        assert_eq!(session.next_export_id, 2);
    }
}
