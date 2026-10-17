//! Lossless fixed-capacity storage for Notes' ASCII alphabet, including padding.
//! Six base-97 symbols fit in five bytes. The live editing buffer stays direct.
use crate::document::MAX;
pub const BYTES: usize = MAX.div_ceil(6) * 5;
pub struct Packed([u8; BYTES]);
impl Packed {
    pub const EMPTY: Self = Self([0; BYTES]);
    #[inline(never)]
    pub fn capture(&mut self, text: &[u8; MAX]) {
        for (block, target) in self.0.chunks_exact_mut(5).enumerate() {
            let mut value = 0u64;
            for offset in (0..6).rev() {
                let byte = text.get(block * 6 + offset).copied().unwrap_or(0);
                let symbol = match byte {
                    0 => 0,
                    b'\n' => 1,
                    b' '..=b'~' => u64::from(byte - 30),
                    _ => panic!("invalid Notes storage alphabet"),
                };
                value = value * 97 + symbol;
            }
            for byte in target {
                *byte = value as u8;
                value >>= 8;
            }
        }
    }
    #[inline(never)]
    pub fn restore(&self, text: &mut [u8; MAX]) {
        for (block, source) in self.0.chunks_exact(5).enumerate() {
            let mut value = 0u64;
            for &byte in source.iter().rev() {
                value = value * 256 + u64::from(byte);
            }
            for offset in 0..6 {
                let symbol = (value % 97) as u8;
                value /= 97;
                if let Some(byte) = text.get_mut(block * 6 + offset) {
                    *byte = match symbol {
                        0 => 0,
                        1 => b'\n',
                        _ => symbol + 30,
                    };
                }
            }
        }
    }
}
