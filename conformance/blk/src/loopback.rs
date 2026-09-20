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
pub const fn image_byte(index: usize) -> u8 {
    (index as u8).wrapping_mul(3).wrapping_add(1)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mutation {
    None,
    DropDone,
    WrongChunkOffset,
    NoErrOnOversized,
    /// Provider never emits the STORE_CHUNK ack (contract violation).
    NoAckOnStoreChunk,
}

pub struct LoopbackProvider {
    pub image: Vec<u8>,
    pub stage: [u8; 2048],
    pub requester_deposited: bool,
    pub pending_err: bool,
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
            pending_err: false,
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

    /// `pub(crate)` so `tests::DoorWireSim` can adapt the provider to
    /// the door wire's observability shape (29.7b).
    pub(crate) fn step(&mut self, msg: [u64; 8], replies: &mut VecDeque<[u64; 8]>) {
        if msg[0] == d3::D3_OP_HELLO {
            self.requester_deposited = true;
            if self.pending_err {
                self.pending_err = false;
                self.emit_err(replies, "no-hello");
            }
            // Contract: HELLO's reply is an ACK on the door wire.
            self.emit(replies, [d3::D3_OP_ACK, 0, 0, 0, 0, 0, 0, 0]);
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
            _ => self.emit_err(replies, "unknown-op"),
        }
    }
}

pub struct LoopbackLink {
    pub provider: LoopbackProvider,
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
            self.provider.step(next, &mut self.to_requester);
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
}
