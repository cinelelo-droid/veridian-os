//! The in-process byte pipe — §2's stream abstraction realized as a
//! pair of bounded byte queues (reliable, ordered, full-duplex;
//! teardown observable at both ends). The harness's round-trip and
//! fuzz legs ride this; the real binding (AF_VSOCK `SOCK_STREAM` over
//! virtio-vsock, guest CID 3 → host CID 2 port 1024) is K-parked.

use super::codec::FeedReport;
use super::connector::Connector;
use super::session::Session;

/// A bounded FIFO byte queue — one direction of the stream.
pub struct Q<const N: usize> {
    buf: [u8; N],
    head: usize,
    len: usize,
}

/// The queue ran out of space — a typed refusal, never a silent drop.
pub struct QFull;

impl<const N: usize> Q<N> {
    pub const fn new() -> Self {
        Q {
            buf: [0u8; N],
            head: 0,
            len: 0,
        }
    }

    /// Buffered bytes in stream order (compacted on demand).
    pub fn as_slice(&self) -> &[u8] {
        &self.buf[self.head..self.head + self.len]
    }

    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Drop `n` bytes off the head (consumed by a decode).
    pub fn consume(&mut self, n: usize) {
        let n = n.min(self.len);
        self.head += n;
        self.len -= n;
        if self.len == 0 {
            self.head = 0;
        }
    }

    /// Append bytes; `Err(QFull)` when capacity is exhausted — the
    /// caller sees the refusal, nothing is silently truncated.
    pub fn push(&mut self, bytes: &[u8]) -> Result<(), QFull> {
        if self.head > 0 && self.head + self.len + bytes.len() > N {
            // Compact: slide the live window to the buffer head.
            self.buf.copy_within(self.head..self.head + self.len, 0);
            self.head = 0;
        }
        if self.head + self.len + bytes.len() > N {
            return Err(QFull);
        }
        self.buf[self.head + self.len..self.head + self.len + bytes.len()]
            .copy_from_slice(bytes);
        self.len += bytes.len();
        Ok(())
    }

    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

/// The in-process stream pair: `a_out` carries accepter→connector
/// bytes, `c_out` connector→accepter. `dead` is set once either end
/// closes — the contract's observable teardown.
pub struct Wire<const N: usize> {
    /// Bytes in flight accepter → connector.
    pub a_out: Q<N>,
    /// Bytes in flight connector → accepter.
    pub c_out: Q<N>,
    pub dead: bool,
}

impl<const N: usize> Wire<N> {
    pub const fn new() -> Self {
        Wire {
            a_out: Q::new(),
            c_out: Q::new(),
            dead: false,
        }
    }

    /// Shuttle frames until quiescent — the round-trip driver. A
    /// closing endpoint's already-emitted bytes still deliver to the
    /// peer before the wire dies (a real ordered stream delivers
    /// in-flight data ahead of teardown: the BYE_ACK reaches the
    /// initiator). Once quiescent, if either end is dead the wire
    /// itself is dead.
    pub fn pump(&mut self, a: &mut Session, c: &mut Connector) -> FeedReport {
        let mut rep = FeedReport::default();
        loop {
            let ra = a.feed_wire(&mut self.c_out, &mut self.a_out);
            let rc = c.feed_wire(&mut self.a_out, &mut self.c_out);
            rep.frames += ra.frames + rc.frames;
            rep.emitted += ra.emitted + rc.emitted;
            rep.tx_dropped += ra.tx_dropped + rc.tx_dropped;
            rep.closed |= ra.closed || rc.closed;
            if ra.frames == 0 && rc.frames == 0 {
                break;
            }
        }
        if rep.closed || !a.alive() || !c.alive() {
            self.dead = true;
            self.a_out.clear();
            self.c_out.clear();
            rep.closed = true;
        }
        rep
    }
}
