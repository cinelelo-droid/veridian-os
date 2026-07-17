/// Gerador pseudoaleatório determinístico simples (PCG32)
/// Garante que a mesma semente produz os mesmos interleavings lógicos.
#[derive(Clone, Debug)]
pub struct DeterministicGenerator {
    state: u64,
    inc: u64,
}

impl DeterministicGenerator {
    pub fn new(seed: u64) -> Self {
        let mut gen = Self {
            state: 0,
            inc: (seed << 1) | 1,
        };
        gen.next_u32();
        gen.state = gen.state.wrapping_add(seed);
        gen.next_u32();
        gen
    }

    pub fn next_u32(&mut self) -> u32 {
        let old_state = self.state;
        self.state = old_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(self.inc);
        let xorshifted = (((old_state >> 18) ^ old_state) >> 27) as u32;
        let rot = (old_state >> 59) as u32;
        (xorshifted >> rot) | (xorshifted << ((rot.wrapping_neg()) & 31))
    }

    /// Retorna um valor `usize` num limite `[0, bound)`.
    pub fn next_usize(&mut self, bound: usize) -> usize {
        if bound == 0 {
            return 0;
        }
        let threshold = (bound.wrapping_neg()) % bound;
        loop {
            let r = self.next_u32() as usize;
            if r >= threshold {
                return r % bound;
            }
        }
    }
}
