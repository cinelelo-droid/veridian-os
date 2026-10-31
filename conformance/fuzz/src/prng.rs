//! SplitMix64 — the deterministic stream every seeded leg rides.
//!
//! Algorithm identical to `kernel/src/guest_control/fuzz_harness.rs`'s
//! generator (the 39.4-retired harness — the generator is one of the
//! pieces that carries): same constants, same `bounded`/`fill_bytes`
//! shapes, so a seed names the same sequence here it named there.

/// A 64-bit SplitMix stream. Copy semantics kept off the type so a
/// leg can't accidentally fork a stream.
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Stream seeded at `seed`.
    pub fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    /// Next raw word.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Next word in `[lo, hi]` inclusive.
    pub fn bounded(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.next_u64() % (hi - lo + 1)
    }

    /// Fill `buf` with stream bytes.
    pub fn fill_bytes(&mut self, buf: &mut [u8]) {
        let mut off = 0;
        while off < buf.len() {
            let w = self.next_u64().to_le_bytes();
            let n = w.len().min(buf.len() - off);
            buf[off..off + n].copy_from_slice(&w[..n]);
            off += n;
        }
    }
}
