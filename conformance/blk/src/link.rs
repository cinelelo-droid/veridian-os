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
}
