//! SHA-256 over a labelled captured byte sequence, never over unseen file suffixes.
use crate::buffer::Buffer;
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    let mut state = [
        0x6a09e667u32,
        0xbb67ae85,
        0x3c6ef372,
        0xa54ff53a,
        0x510e527f,
        0x9b05688c,
        0x1f83d9ab,
        0x5be0cd19,
    ];
    let blocks = (bytes.len() + 9).div_ceil(64);
    let length = (bytes.len() as u64).wrapping_mul(8).to_be_bytes();
    for block in 0..blocks {
        let mut w = [0u32; 64];
        for i in 0..64 {
            let at = block * 64 + i;
            let b = if at < bytes.len() {
                bytes[at]
            } else if at == bytes.len() {
                0x80
            } else if at >= blocks * 64 - 8 {
                length[at - (blocks * 64 - 8)]
            } else {
                0
            };
            w[i / 4] |= u32::from(b) << (24 - (i % 4) * 8);
        }
        for i in 16..64 {
            let a = w[i - 15];
            let b = w[i - 2];
            w[i] = w[i - 16]
                .wrapping_add(a.rotate_right(7) ^ a.rotate_right(18) ^ (a >> 3))
                .wrapping_add(w[i - 7])
                .wrapping_add(b.rotate_right(17) ^ b.rotate_right(19) ^ (b >> 10));
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let t = h
                .wrapping_add(e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25))
                .wrapping_add((e & f) ^ (!e & g))
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s = (a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22))
                .wrapping_add((a & b) ^ (a & c) ^ (b & c));
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t);
            d = c;
            c = b;
            b = a;
            a = t.wrapping_add(s);
        }
        for (s, v) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
    let mut out = [0; 32];
    for (i, v) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}
pub fn hex(bytes: &[u8], out: &mut Buffer<64>) {
    const H: &[u8; 16] = b"0123456789abcdef";
    out.clear();
    for &v in bytes {
        out.insert(&[H[(v >> 4) as usize], H[(v & 15) as usize]]);
    }
}
pub struct Digest {
    pub expected: Buffer<64>,
    pub hash: Buffer<64>,
    pub bytes: usize,
    pub total: u64,
    pub file: bool,
    pub ready: bool,
    pub compared: Option<bool>,
    pub output: Buffer<256>,
}
impl Digest {
    pub const fn new() -> Self {
        Self {
            expected: Buffer::new(),
            hash: Buffer::new(),
            bytes: 0,
            total: 0,
            file: false,
            ready: false,
            compared: None,
            output: Buffer::new(),
        }
    }
    pub fn load(&mut self, b: &[u8], total: u64, file: bool) {
        hex(&sha256(b), &mut self.hash);
        self.bytes = b.len();
        self.total = total;
        self.file = file;
        self.ready = true;
        self.compared = None;
        self.report();
    }
    pub fn compare(&mut self) -> Result<(), &'static str> {
        self.compared = None;
        if !self.ready {
            return Err("Captura uma origem antes de comparar.");
        }
        if self.expected.len != 64 || !self.expected.value().iter().all(u8::is_ascii_hexdigit) {
            return Err("SHA-256 esperado: 64 digitos hexadecimais.");
        }
        self.compared = Some(
            self.hash
                .value()
                .eq_ignore_ascii_case(self.expected.value()),
        );
        Ok(())
    }
    fn report(&mut self) {
        self.output.clear();
        self.output.insert(b"SHA-256\n");
        self.output.insert(self.hash.value());
        self.output.insert(b"\nBytes capturados: ");
        crate::finance::number(&mut self.output, self.bytes as u64);
        self.output.insert(b"\nBytes da origem: ");
        crate::finance::number(&mut self.output, self.total);
        self.output.insert(if self.total > self.bytes as u64 {
            b"\nAPENAS PREFIXO; nao verifica o ficheiro completo.\n"
        } else {
            b"\nConteudo capturado completo.\n"
        });
    }
}
