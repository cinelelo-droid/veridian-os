#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkError {
    Closed,
    Timeout,
}

/// Which parts of a D3 message the transport actually carries — the
/// honest-assertion contract from 29.7b (29-rev F-29-02). A wire that
/// cannot observe a field must not let the case assert it: the verdict
/// cell reports the skipped sub-assertions as `n/a-wire` instead of
/// passing vacuously.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Observability {
    /// CHUNK `msg[1]` is a real wire word (on the door wire the client
    /// synthesizes it from its own pull cursor).
    pub chunk_offset: bool,
    /// CHUNK tail padding is real wire data (on the door wire words
    /// past the pulled payload are the adapter's own zero-fill).
    pub chunk_pad: bool,
    /// DONE/ERR payload words `msg[1..]` are real (the door wire
    /// replies one word — the adapter fabricates the zero padding).
    pub terminator_payload: bool,
    /// Post-terminal traffic is observable (on the door wire a
    /// terminal word disarms the stream, so "no extra message" is
    /// vacuous).
    pub post_terminal: bool,
}

impl Observability {
    /// A transport carrying whole frames (the loopback model).
    pub const ALL: Self = Self {
        chunk_offset: true,
        chunk_pad: true,
        terminator_payload: true,
        post_terminal: true,
    };
    /// The reply-bound door wire: one reply word per call — everything
    /// else the frame shape implies is adapter-synthesized.
    pub const DOOR_WIRE: Self = Self {
        chunk_offset: false,
        chunk_pad: false,
        terminator_payload: false,
        post_terminal: false,
    };
}

pub trait D3Link {
    fn hello(&mut self) -> Result<(), LinkError>;
    fn send(&mut self, msg: &[u64; 8]) -> Result<(), LinkError>;
    fn recv(&mut self) -> Result<[u64; 8], LinkError>;
    /// What the transport can observe — 29.7b: the cases skip the
    /// sub-assertions this link cannot carry and mark the cell
    /// `n/a-wire` for them.
    fn observability(&self) -> Observability;
    /// 30.5: answers "did the provider push an unsolicited reply?" On
    /// the reply-bound door wire nothing arrives unasked — an armed
    /// NEXT pull is requester-driven, not a pending message — so this
    /// surfaces only terminal words `send` already captured. The eager
    /// loopback model has no lazy pull, so its queue pop IS this.
    fn recv_unsolicited(&mut self) -> Result<[u64; 8], LinkError>;
    /// 30.5: hang up on an armed load stream without draining it. The
    /// contract is silent on pull-cursor lifetime; the merged provider
    /// resets it on the next LOAD_RANGE, so abandoning is safe (the
    /// finding is recorded in README). The eager model drains its
    /// queued CHUNK..DONE tail here instead.
    fn abandon_stream(&mut self);

    /// 30.5: a single bounded attempt — no retries, short deadline.
    /// The device-fault legs use it for the post-ERR probe: a provider
    /// that never answers is itself the finding, and it must fail the
    /// case fast instead of hanging the suite on the retry budget.
    /// `Ok(())` means the door delivered *a* reply word — the caller
    /// inspects `recv_unsolicited`/the armed state for which.
    fn send_once(&mut self, msg: &[u64; 8]) -> Result<(), LinkError> {
        self.send(msg)
    }

    /// 30.5: issue a HELLO from a sender that is not this session's
    /// bound requester; returns the raw reply word delivered to that
    /// foreign sender (`D3_OP_ACK`/`D3_OP_ERR`). The bound session's
    /// own stream is untouched — on the real door wire the foreign
    /// sender's reply rides its own SYS_CALL reply slot, so the model
    /// returns the word directly instead of queueing it.
    fn foreign_hello(&mut self) -> Result<u64, LinkError>;

    /// 31.7 (A-31-BLK v1.1): issue `D3_OP_CLOSE` as this link's bound
    /// sender; returns the raw reply word — `D3_OP_ACK` for both an
    /// open-epoch teardown and a dead-epoch resend (idempotent), or a
    /// refusal word a diverging provider emits. The reply rides the
    /// call's own reply slot, so it never enters the `recv` stream.
    fn close(&mut self) -> Result<u64, LinkError>;

    /// 31.7: a CLOSE from a sender that is not the bound requester —
    /// the foreign HELLO discipline applied to the teardown op: the
    /// reply rides the foreign sender's own reply slot and comes back
    /// directly (`D3_OP_ERR` busy on a conforming open epoch).
    fn foreign_close(&mut self) -> Result<u64, LinkError>;
}
