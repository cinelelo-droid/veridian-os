//! The link trait — what a provider under test must implement.
//!
//! One `call` per request: `tid` is the sender identity the kernel's
//! IPC envelope would deliver as `sender_tid`, `w` the 8 protocol
//! words (`w[0]` = op). The reply is the single wire word verbatim.
//! A leg-0 host leg needs nothing else — the reply-bound wire has no
//! out-of-band channel, cap transfers ride inside HELLO only, and the
//! oracle never observes them.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkError {
    /// The provider never answered within the leg's bound.
    Timeout,
    /// The transport tore down mid-leg.
    Closed,
}

/// A provider under test. The in-process contract model (`model`) is
/// the leg-0 target; a future door-wire or bridge provider implements
/// the same surface.
pub trait AssistLink {
    /// Deliver one 8-word request on behalf of `tid`; return the
    /// provider's one-word reply verbatim.
    fn call(&mut self, tid: u64, w: &[u64; 8]) -> Result<u64, LinkError>;

    /// Provider label for the table banner (e.g. `model`,
    /// `assistant-tcg`, `ldd-bridge`).
    fn name(&self) -> &'static str;
}
