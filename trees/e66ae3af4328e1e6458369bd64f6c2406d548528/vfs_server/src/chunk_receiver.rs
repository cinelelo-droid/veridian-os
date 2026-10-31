use veridian_shared::d3_contract::{D3_CHUNK_BYTES, D3_CHUNK_DATA_WORDS};

/// Collect the provider's ordered, fixed-width packets into the requested
/// range. Only the final packet may extend into padding beyond that range.
pub(crate) struct ChunkReceiver<'a> {
    buffer: &'a mut [u8],
    received: usize,
}

impl<'a> ChunkReceiver<'a> {
    pub(crate) fn new(buffer: &'a mut [u8]) -> Self {
        Self { buffer, received: 0 }
    }

    pub(crate) fn push(&mut self, offset: u64, words: &[u64]) -> Result<(), ()> {
        if words.len() != D3_CHUNK_DATA_WORDS
            || offset != self.received as u64
            || self.received >= self.buffer.len()
        {
            return Err(());
        }
        let length = D3_CHUNK_BYTES.min(self.buffer.len() - self.received);
        for i in 0..length {
            self.buffer[self.received + i] = (words[i / 8] >> ((i % 8) * 8)) as u8;
        }
        self.received += length;
        Ok(())
    }

    pub(crate) fn finish(self) -> Result<(), ()> {
        if self.received == self.buffer.len() {
            Ok(())
        } else {
            Err(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sector_stream_accepts_the_32_byte_tail_without_writing_padding() {
        let expected: [u8; 512] = core::array::from_fn(|i| i.wrapping_mul(37) as u8);
        let mut destination = [0xA5; 544];
        let mut receiver = ChunkReceiver::new(&mut destination[..512]);
        for offset in (0..512).step_by(D3_CHUNK_BYTES) {
            let words: [u64; 6] = core::array::from_fn(|word| {
                let bytes = core::array::from_fn(|i| {
                    expected.get(offset + word * 8 + i).copied().unwrap_or(0xFF)
                });
                u64::from_le_bytes(bytes)
            });
            receiver.push(offset as u64, &words).unwrap();
        }
        receiver.finish().unwrap();
        assert_eq!(destination[..512], expected);
        assert!(destination[512..].iter().all(|&byte| byte == 0xA5));
    }

    #[test]
    fn gap_duplicate_and_oversized_offsets_cannot_modify_the_buffer() {
        let mut buffer = [0xA5; 512];
        let mut receiver = ChunkReceiver::new(&mut buffer);
        assert_eq!(receiver.push(48, &[0; 6]), Err(()));
        assert_eq!(receiver.push(u64::MAX, &[0; 6]), Err(()));
        receiver.push(0, &[0; 6]).unwrap();
        assert_eq!(receiver.push(0, &[u64::MAX; 6]), Err(()));
        assert_eq!(receiver.push(48, &[0; 5]), Err(()));
        assert_eq!(receiver.finish(), Err(()));
        assert!(buffer[..48].iter().all(|&byte| byte == 0));
        assert!(buffer[48..].iter().all(|&byte| byte == 0xA5));
    }

    #[test]
    fn done_before_all_requested_bytes_is_rejected() {
        let mut buffer = [0; 512];
        assert_eq!(ChunkReceiver::new(&mut buffer).finish(), Err(()));
    }
}
