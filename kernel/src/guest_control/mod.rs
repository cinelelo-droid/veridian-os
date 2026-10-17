//! # Guest Control Protocol (Phase 5 port)
//!
//! Transport-neutral wire format and deterministic protocol state machines,
//! ported by adaptation from the sealed
//! `veridian-guest-control-proto-sandbox` @ `b82993ae`
//! (GCP-9R reproducible handoff evidence).
//!
//! ## Modules
//!
//! - [`wire`] — allocation-free bounded wire format (VGCP)
//! - [`state`] — deterministic protocol state machines: the full GCP-2
//!   [`Handshake`](state::Handshake) plus the narrower adapter-level
//!   [`Negotiation`](state::Negotiation) seam (HELLO → capability
//!   intersection → negotiated feature bits) that gates
//!   negotiated-feature dispatch
//! - [`adapter`] — transport-neutral adapter core: send serialization,
//!   bounded stream reassembly with magic resynchronization, inbound
//!   frame classification feeding the `state` machines, and the
//!   negotiation send/receive glue
//! - [`exec`] — **draft** GCP-EXEC extension glue (feature `gcp-exec`,
//!   default OFF): `EXEC_COMMAND`/`EXEC_OUTPUT` extension-frame encoders,
//!   extension classification admitted only while the negotiated
//!   `FEATURE_GUEST_EXEC` bit is committed, and a stub dispatch that
//!   answers every well-formed command with
//!   `ExecResultPayload::not_implemented` (ENOSYS). No execution path
//!   exists; see `docs/phase-11_5-gcp-exec-proposal.md`.
//! - [`channel`] — transport-bound session pump: one
//!   [`StreamDecoder`](adapter::StreamDecoder) (guest → host), one
//!   [`Negotiation`](state::Negotiation), one bounded TX queue
//!   (host → guest), the admission layer that binds the
//!   ledger/tracker/telemetry machines once `Ready` commits, plus the
//!   refusal policy for unadmitted extension frames. This is the feed
//!   point a hypervisor exit handler drives — today the SVM COM1 UART
//!   model.

#![allow(dead_code)]
#![allow(unused_imports)]

pub mod wire;
pub mod state;
pub mod adapter;
#[cfg(feature = "gcp-exec")]
pub mod exec;
pub mod channel;

#[cfg(test)]
mod fuzz_harness;
