//! In-process provider model — the host-leg half of the oracle.
//!
//! `LoopbackProvider` is NOT a copy of the virtio-blk driver. It is a
//! hand-written emulation of the **contract** — the paper definition of
//! what any conformant vblk provider must do — kept deliberately small
//! so the test oracle and the driver share no code. A divergence
//! between `LoopbackProvider` and the real driver is evidence against
//! the driver, never the other way around.
//!
//! Reply-bound adaptation (29.2 / P29-R4): the merged-tree contract
//! requires `D3_OP_ACK` as the synchronous reply for HELLO and for a
//! successful STORE_CHUNK ("the requester ignores it"). The model emits
//! that ACK; `LoopbackLink::send` drains it the way the door's reply
//! binding delivers it — to the request's own reply slot, not into the
//! requester-observable stream — so the case flow in `cases.rs` is
//! unchanged. An ACK-bearing op that produces no reply at all is a
//! contract divergence and `send` fails closed. ERR replies still
//! surface through `recv` like every other op.
//!
//! Mutation hooks exist to prove the harness actually checks what it
//! claims: `Mutation` lets a test deliberately break the provider and
//! assert the matching case fails.

use std::collections::VecDeque;

use veridian_shared::{d3_contract as d3, g3_contract as g3};

use crate::link::{D3Link, LinkError, Observability};

/// The generated image's content — byte `index` of the disk every
/// `LoopbackProvider` serves. The `load-*` cases verify every
/// returned byte against it (29.7b: the payload check the door-wire
/// prefix spot-check approximates).
/// 31.7 (F-30-05-5): the alphabet widened past its period-256
/// blindness — folding `index >> 8` into the byte gives the generator
/// a 64 KiB period, so staging the wrong LBA can no longer produce
/// identical bytes on the host leg's 32 KiB image (the stage-source
/// bug class the first TCG run caught).
pub const fn image_byte(index: usize) -> u8 {
    (index.wrapping_mul(3).wrapping_add(1) ^ (index >> 8)) as u8
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mutation {
    None,
    DropDone,
    WrongChunkOffset,
    NoErrOnOversized,
    /// Provider never emits the STORE_CHUNK ack (contract violation).
    NoAckOnStoreChunk,
    /// Provider corrupts CHUNK payload bytes (30.5 — proves the v2
    /// content-pinned leg observes payload, not just framing).
    CorruptPayload,
    /// Provider ACKs a foreign-tid HELLO instead of rejecting it busy
    /// (30.5 — proves the single-requester binding is observed).
    NoBusyOnForeignHello,
    /// Provider rejects a HELLO carrying payload words (the strict
    /// reading of the contract's `[op] + cap` shape — 30.5).
    StrictHello,
    /// Provider ACKs a foreign-tid CLOSE on an open epoch — the epoch
    /// dies by a foreign hand (31.7 — proves `foreign-tid-close-busy`
    /// observes the busy rejection).
    NoBusyOnForeignClose,
    /// Provider answers a dead-epoch CLOSE with ERR instead of the
    /// contract's idempotent ACK (31.7 — proves `close-idempotent`).
    StrictClose,
    /// Provider's pull cursor survives non-NEXT ops — the un-amended
    /// shape (31.7 — proves the lapse legs observe the cursor's
    /// lifetime: a NEXT after a non-NEXT op serves a residual staged
    /// word instead of DONE).
    StickyPull,
}

pub struct LoopbackProvider {
    pub image: Vec<u8>,
    pub stage: [u8; 2048],
    pub requester_deposited: bool,
    /// 30.5: the door epoch's bound sender — `requester_deposited`
    /// tracks session openness; `session_tid` is who opened it (the
    /// DQ-28-9a single-requester binding the real door enforces).
    pub session_tid: Option<u64>,
    pub pending_err: bool,
    /// 31.7 (A-31-BLK v1.1): the provider-side pull cursor. The eager
    /// fold keeps it at its end (`pull_off == pull_len` — the stream's
    /// bytes were all delivered at LOAD_RANGE time); the StickyPull
    /// mutation leaves it standing so the v3 lapse legs are provable
    /// on the host model.
    pull_off: usize,
    pull_len: usize,
    mutation: Mutation,
}

impl LoopbackProvider {
    pub fn new(backing_sectors: u64) -> Self {
        let len = backing_sectors.saturating_mul(512) as usize;
        let mut image = vec![0; len];
        for (index, byte) in image.iter_mut().enumerate() {
            *byte = image_byte(index);
        }
        Self {
            image,
            stage: [0; 2048],
            requester_deposited: false,
            session_tid: None,
            pending_err: false,
            pull_off: 0,
            pull_len: 0,
            mutation: Mutation::None,
        }
    }

    pub fn with_mutation(backing_sectors: u64, mutation: Mutation) -> Self {
        let mut provider = Self::new(backing_sectors);
        provider.mutation = mutation;
        provider
    }

    fn emit(&self, queue: &mut VecDeque<[u64; 8]>, mut msg: [u64; 8]) {
        match self.mutation {
            Mutation::DropDone if msg[0] == d3::D3_OP_DONE => return,
            Mutation::WrongChunkOffset if msg[0] == d3::D3_OP_CHUNK => {
                msg[1] = msg[1].wrapping_add(1);
            }
            _ => {}
        }
        queue.push_back(msg);
    }

    fn emit_err(&self, queue: &mut VecDeque<[u64; 8]>, reason: &'static str) {
        if self.mutation == Mutation::NoErrOnOversized && reason == "oversized-range" {
            return;
        }
        self.emit(queue, [d3::D3_OP_ERR, 0, 0, 0, 0, 0, 0, 0]);
    }

    fn emit_done(&self, queue: &mut VecDeque<[u64; 8]>) {
        self.emit(queue, [d3::D3_OP_DONE, 0, 0, 0, 0, 0, 0, 0]);
    }

    fn emit_chunks(&self, queue: &mut VecDeque<[u64; 8]>, data: &[u8]) {
        let mut offset = 0;
        while offset < data.len() {
            let mut msg = [0u64; 8];
            msg[0] = d3::D3_OP_CHUNK;
            msg[1] = offset as u64;
            for i in 0..d3::D3_CHUNK_DATA_WORDS {
                let start = offset + i * 8;
                if start + 8 <= data.len() {
                    let mut bytes = [0u8; 8];
                    bytes.copy_from_slice(&data[start..start + 8]);
                    msg[2 + i] = u64::from_le_bytes(bytes);
                }
            }
            if self.mutation == Mutation::CorruptPayload {
                msg[2] ^= 0xff;
            }
            self.emit(queue, msg);
            offset += d3::D3_CHUNK_BYTES;
        }
    }

    fn valid_range(&self, lba: u64, count: u64) -> Option<(usize, usize)> {
        if count == 0 || count > g3::D3_MAX_SECTORS {
            return None;
        }
        let byte_len = (count as usize).checked_mul(512)?;
        let start = (lba as usize).checked_mul(512)?;
        let end = start.checked_add(byte_len)?;
        (end <= self.image.len()).then_some((start, byte_len))
    }

    /// 30.5: the HELLO decision isolated from any link's queue — the
    /// reply word the *calling* sender observes. ACK binds the epoch
    /// to that sender; an open epoch rejects a foreign sender's HELLO
    /// busy (DQ-28-9a). Same-sender re-HELLO is idempotent.
    pub fn hello_reply(&mut self, sender_tid: u64) -> u64 {
        match self.session_tid {
            Some(bound) if bound != sender_tid => {
                if self.mutation == Mutation::NoBusyOnForeignHello {
                    d3::D3_OP_ACK
                } else {
                    d3::D3_OP_ERR
                }
            }
            _ => {
                self.session_tid = Some(sender_tid);
                self.requester_deposited = true;
                d3::D3_OP_ACK
            }
        }
    }

    /// 31.7 (A-31-BLK v1.1): the CLOSE decision — same isolation as
    /// `hello_reply`. On an open epoch the bound sender's CLOSE lapses
    /// the armed pull, clears the binding, and ACKs; a dead epoch
    /// still ACKs (idempotent teardown); a foreign tid on an open
    /// epoch is the `busy` ERR and the epoch survives.
    pub fn close_reply(&mut self, sender_tid: u64) -> u64 {
        match self.session_tid {
            Some(bound) if bound != sender_tid => {
                if self.mutation == Mutation::NoBusyOnForeignClose {
                    self.session_tid = None;
                    self.requester_deposited = false;
                    d3::D3_OP_ACK
                } else {
                    d3::D3_OP_ERR
                }
            }
            Some(_) => {
                self.session_tid = None;
                self.requester_deposited = false;
                d3::D3_OP_ACK
            }
            None => {
                if self.mutation == Mutation::StrictClose {
                    d3::D3_OP_ERR
                } else {
                    d3::D3_OP_ACK
                }
            }
        }
    }

    /// `pub(crate)` so `tests::DoorWireSim` can adapt the provider to
    /// the door wire's observability shape (29.7b).
    pub(crate) fn step(
        &mut self,
        msg: [u64; 8],
        sender_tid: u64,
        replies: &mut VecDeque<[u64; 8]>,
    ) {
        // 31.7 (A-31-BLK v1.1): the armed pull lapses on the arrival
        // of any op that is not D3_OP_NEXT — HELLO and CLOSE included.
        // The StickyPull mutation withholds the lapse so the v3 legs
        // observe the cursor's lifetime on the host model too.
        if msg[0] != d3::D3_OP_NEXT && self.mutation != Mutation::StickyPull {
            self.pull_off = self.pull_len;
        }
        if msg[0] == d3::D3_OP_HELLO {
            if self.mutation == Mutation::StrictHello && msg[1..].iter().any(|word| *word != 0) {
                self.emit_err(replies, "strict-hello");
                return;
            }
            let word = self.hello_reply(sender_tid);
            // The deferred pre-HELLO ERR flushes only on a binding
            // (ACK) HELLO — a busy rejection does not open the epoch.
            if word == d3::D3_OP_ACK && self.pending_err {
                self.pending_err = false;
                self.emit_err(replies, "no-hello");
            }
            // Contract: HELLO's reply is an ACK on the door wire (ERR
            // when the epoch is already bound to another sender).
            self.emit(replies, [word, 0, 0, 0, 0, 0, 0, 0]);
            return;
        }
        // 31.7: CLOSE is a session-boundary op like HELLO — it dispatches
        // before the deposit gate (a dead-epoch close still answers ACK).
        if msg[0] == d3::D3_OP_CLOSE {
            let word = self.close_reply(sender_tid);
            self.emit(replies, [word, 0, 0, 0, 0, 0, 0, 0]);
            return;
        }
        if !self.requester_deposited {
            self.pending_err = true;
            return;
        }
        match msg[0] {
            d3::D3_OP_LOAD_RANGE => {
                let lba = msg[1];
                let count = msg[2];
                let Some((start, byte_len)) = self.valid_range(lba, count) else {
                    self.emit_err(
                        replies,
                        if count == 0 || count > g3::D3_MAX_SECTORS {
                            "oversized-range"
                        } else {
                            "device-io"
                        },
                    );
                    return;
                };
                self.stage[..byte_len].copy_from_slice(&self.image[start..start + byte_len]);
                self.emit_chunks(replies, &self.stage[..byte_len]);
                self.emit_done(replies);
                // A successful LOAD_RANGE arms the pull cursor. The
                // eager fold delivers the stream whole, so the cursor
                // lands at its end; StickyPull leaves it standing.
                self.pull_len = byte_len;
                self.pull_off = if self.mutation == Mutation::StickyPull {
                    0
                } else {
                    byte_len
                };
            }
            d3::D3_OP_STORE_CHUNK => {
                let offset = msg[1] as usize;
                let Some(end) = offset.checked_add(d3::D3_CHUNK_BYTES) else {
                    self.emit_err(replies, "oversized-range");
                    return;
                };
                if end > self.stage.len() {
                    self.emit_err(replies, "oversized-range");
                    return;
                }
                for i in 0..d3::D3_CHUNK_DATA_WORDS {
                    let start = offset + i * 8;
                    self.stage[start..start + 8].copy_from_slice(&msg[2 + i].to_le_bytes());
                }
                // Contract: a successful store chunk replies ACK on the
                // door wire (the requester ignores it — P29-R4).
                if self.mutation != Mutation::NoAckOnStoreChunk {
                    self.emit(replies, [d3::D3_OP_ACK, 0, 0, 0, 0, 0, 0, 0]);
                }
            }
            d3::D3_OP_STORE_RANGE => {
                let lba = msg[1];
                let count = msg[2];
                let Some((start, byte_len)) = self.valid_range(lba, count) else {
                    self.emit_err(
                        replies,
                        if count == 0 || count > g3::D3_MAX_SECTORS {
                            "oversized-range"
                        } else {
                            "device-io"
                        },
                    );
                    return;
                };
                self.image[start..start + byte_len].copy_from_slice(&self.stage[..byte_len]);
                self.emit_done(replies);
            }
            // 30.5: NEXT on the reply-bound wire is the stream pull —
            // the model folds the pull into whole-CHUNK messages, so a
            // bare NEXT observes the cursor at its end: the contract's
            // past-end terminator is D3_OP_DONE. Under StickyPull the
            // un-lapsed cursor stands: NEXT serves a residual staged
            // CHUNK frame — the pre-amendment shape the v3 legs reject.
            d3::D3_OP_NEXT => {
                if self.pull_off < self.pull_len {
                    let chunk_end = (self.pull_off + d3::D3_CHUNK_BYTES).min(self.pull_len);
                    let mut frame = [0u64; 8];
                    frame[0] = d3::D3_OP_CHUNK;
                    frame[1] = self.pull_off as u64;
                    for i in 0..d3::D3_CHUNK_DATA_WORDS {
                        let start = self.pull_off + i * 8;
                        if start + 8 <= chunk_end {
                            let mut bytes = [0u8; 8];
                            bytes.copy_from_slice(&self.stage[start..start + 8]);
                            frame[2 + i] = u64::from_le_bytes(bytes);
                        }
                    }
                    self.emit(replies, frame);
                    self.pull_off = chunk_end;
                } else {
                    self.emit_done(replies);
                }
            }
            _ => self.emit_err(replies, "unknown-op"),
        }
    }
}

pub struct LoopbackLink {
    pub provider: LoopbackProvider,
    /// This link's sender identity — the loopback analogue of the door
    /// wire's kernel-delivered sender tid (30.5 session-epoch legs).
    pub tid: u64,
    to_provider: VecDeque<[u64; 8]>,
    to_requester: VecDeque<[u64; 8]>,
}

impl LoopbackLink {
    pub fn new(backing_sectors: u64) -> Self {
        Self::with_provider(LoopbackProvider::new(backing_sectors))
    }

    pub fn with_provider(provider: LoopbackProvider) -> Self {
        Self {
            provider,
            tid: 1,
            to_provider: VecDeque::new(),
            to_requester: VecDeque::new(),
        }
    }
}

impl D3Link for LoopbackLink {
    fn hello(&mut self) -> Result<(), LinkError> {
        self.send(&[d3::D3_OP_HELLO, 0, 0, 0, 0, 0, 0, 0])
    }

    fn send(&mut self, msg: &[u64; 8]) -> Result<(), LinkError> {
        self.to_provider.push_back(*msg);
        let queued_before = self.to_requester.len();
        while let Some(next) = self.to_provider.pop_front() {
            self.provider.step(next, self.tid, &mut self.to_requester);
        }
        // Reply-bound drain: HELLO and a successful STORE_CHUNK reply
        // with ACK on the door wire — the requester ignores it, so the
        // link consumes it here. Scan only what this step emitted (a
        // deferred pre-HELLO ERR may already be queued); an op that
        // produced no reply at all is a contract divergence.
        if msg[0] == d3::D3_OP_HELLO || msg[0] == d3::D3_OP_STORE_CHUNK {
            let ack = self
                .to_requester
                .range(queued_before..)
                .position(|queued| queued[0] == d3::D3_OP_ACK);
            match ack {
                Some(index) => {
                    self.to_requester.remove(queued_before + index);
                }
                None if self.to_requester.len() == queued_before => {
                    return Err(LinkError::Closed);
                }
                None => {}
            }
        }
        Ok(())
    }

    fn recv(&mut self) -> Result<[u64; 8], LinkError> {
        self.to_requester.pop_front().ok_or(LinkError::Timeout)
    }

    fn observability(&self) -> Observability {
        // The loopback link carries whole queued frames — every field
        // a case asserts is provider-emitted data.
        Observability::ALL
    }

    fn recv_unsolicited(&mut self) -> Result<[u64; 8], LinkError> {
        self.recv()
    }

    fn abandon_stream(&mut self) {
        // The eager model already queued the stream's CHUNKs plus the
        // trailing DONE — drain exactly that tail so the next op's
        // replies are not smeared.
        while matches!(self.to_requester.front(), Some(msg) if msg[0] == d3::D3_OP_CHUNK) {
            self.to_requester.pop_front();
        }
        if matches!(self.to_requester.front(), Some(msg) if msg[0] == d3::D3_OP_DONE) {
            self.to_requester.pop_front();
        }
    }

    fn foreign_hello(&mut self) -> Result<u64, LinkError> {
        // A sender distinct from this link's bound identity; its reply
        // is returned directly (the foreign SYS_CALL's own reply slot).
        Ok(self.provider.hello_reply(!self.tid))
    }

    /// 31.7: CLOSE's reply rides the call's own reply slot — consume
    /// exactly the frame this op emitted (ACK on open-epoch teardown
    /// and dead-epoch resend alike) rather than leaving it for `recv`.
    fn close(&mut self) -> Result<u64, LinkError> {
        self.to_provider
            .push_back([d3::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0]);
        let queued_before = self.to_requester.len();
        while let Some(next) = self.to_provider.pop_front() {
            self.provider.step(next, self.tid, &mut self.to_requester);
        }
        match self.to_requester.remove(queued_before) {
            Some(frame) => Ok(frame[0]),
            None => Err(LinkError::Closed),
        }
    }

    /// 31.7: a foreign sender's CLOSE — same discipline as
    /// `foreign_hello`: the provider sees a tid that is not this
    /// link's, and the word comes back directly.
    fn foreign_close(&mut self) -> Result<u64, LinkError> {
        Ok(self.provider.close_reply(!self.tid))
    }
}

const fn loopback_sector(lba: usize) -> [u8; 512] {
    let mut sector = [0u8; 512];
    let mut i = 0;
    while i < 512 {
        sector[i] = image_byte(lba * 512 + i);
        i += 1;
    }
    sector
}

const LOOPBACK_LBA0: [u8; 512] = loopback_sector(0);
const LOOPBACK_LBA3: [u8; 512] = loopback_sector(3);
const LOOPBACK_LBA9: [u8; 512] = loopback_sector(9);

/// Content pins for the host leg — the model's deterministic image
/// (30.5: `expect` is the whole sector — the host drain is cheap, so
/// the pins are byte-for-byte, not prefixes).
pub const LOOPBACK_PINS: &[crate::cases::ContentPin] = &[
    crate::cases::ContentPin {
        lba: 0,
        sectors: 1,
        expect: &LOOPBACK_LBA0,
    },
    crate::cases::ContentPin {
        lba: 3,
        sectors: 1,
        expect: &LOOPBACK_LBA3,
    },
    crate::cases::ContentPin {
        lba: 9,
        sectors: 1,
        expect: &LOOPBACK_LBA9,
    },
];
