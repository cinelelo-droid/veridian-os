use std::collections::VecDeque;

use veridian_shared::{d3_contract as d3, g3_contract as g3};

use crate::link::{D3Link, LinkError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mutation {
    None,
    DropDone,
    WrongChunkOffset,
    NoErrOnOversized,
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
            *byte = (index as u8).wrapping_mul(3).wrapping_add(1);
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

    fn step(&mut self, msg: [u64; 8], replies: &mut VecDeque<[u64; 8]>) {
        if msg[0] == d3::D3_OP_HELLO {
            self.requester_deposited = true;
            if self.pending_err {
                self.pending_err = false;
                self.emit_err(replies, "no-hello");
            }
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
        while let Some(next) = self.to_provider.pop_front() {
            self.provider.step(next, &mut self.to_requester);
        }
        Ok(())
    }

    fn recv(&mut self) -> Result<[u64; 8], LinkError> {
        self.to_requester.pop_front().ok_or(LinkError::Timeout)
    }
}
