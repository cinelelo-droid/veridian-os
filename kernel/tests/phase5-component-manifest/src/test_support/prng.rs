//! Deterministic SplitMix64 PRNG for reproducible test campaigns.

/// SplitMix64 generator (legacy name `XorShift64` removed — use this type).
///
/// Seed must be explicit. Zero is remapped so the stream is never stuck at zero.
#[derive(Debug, Clone, Copy)]
pub struct SplitMix64 {
    state: u64,
}

/// Compatibility alias for older harness names.
pub type XorShift64 = SplitMix64;

impl SplitMix64 {
    /// Create from an explicit seed. Zero is remapped to the SplitMix increment constant.
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    /// Next `u64` (SplitMix64).
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Uniform in `0..bound`.
    pub fn gen_range(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }

    /// Fill buffer with random bytes.
    pub fn fill_bytes(&mut self, buf: &mut [u8]) {
        for chunk in buf.chunks_mut(8) {
            let v = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&v[..chunk.len()]);
        }
    }

    /// Inclusive length range.
    pub fn gen_len(&mut self, min: usize, max: usize) -> usize {
        if max <= min {
            return min;
        }
        min + self.gen_range(max - min + 1)
    }
}

/// First five outputs for seed `1` (contractual goldens for this algorithm).
pub const SPLITMIX64_SEED1_GOLDEN: [u64; 5] = [
    0x910a_2dec_8902_5cc1,
    0xbeeb_8da1_658e_ec67,
    0xf893_a2ee_fb32_555e,
    0x71c1_8690_ee42_c90b,
    0x71bb_54d8_d101_b5b9,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_sequence_seed_1() {
        let mut r = SplitMix64::new(1);
        for &expected in &SPLITMIX64_SEED1_GOLDEN {
            assert_eq!(r.next_u64(), expected);
        }
    }

    #[test]
    fn zero_seed_stable() {
        let mut a = SplitMix64::new(0);
        let mut b = SplitMix64::new(0);
        assert_eq!(a.next_u64(), b.next_u64());
    }
}
