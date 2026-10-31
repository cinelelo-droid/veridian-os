//! Deterministic fuzz harness for parsers and validators.
//!
//! Seeds are fixed constants, so every run is reproducible. The harness feeds
//! random byte strings, mutated valid headers, out-of-range strides and random
//! protocol messages. A panic fails the test; every parser must return a typed
//! error instead.

extern crate vision_core;
extern crate vision_protocol;

use vision_core::{ImageView, Format, Limits, decode, decode_gray};
use vision_protocol::{decode_request, decode_response, parse_components, parse_ocr, parse_stats};

const LIMITS: Limits = vision_core::DEFAULT_LIMITS;

struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn byte(&mut self) -> u8 {
        (self.next() >> 24) as u8
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() as usize) % n
        }
    }
}

fn seeds() -> Vec<Vec<u8>> {
    let dir = std::env::var("VISION_CORPUS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from("testdata/vision-corpus"));
    let mut out = Vec::new();
    for name in ["clean_1.pgm", "bmp_text.bmp", "ppm_text.ppm", "shapes.pgm"] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            out.push(bytes);
        }
    }
    out
}

#[test]
fn decode_and_view_fuzz_is_panic_free() {
    let mut rng = XorShift(0x1234_5678_9ABC_DEF0);
    let corpus = seeds();
    for _ in 0..4000 {
        let len = rng.below(600);
        let mut buf = vec![0u8; len];
        for b in buf.iter_mut() {
            *b = rng.byte();
        }
        let _ = decode(&buf, &LIMITS);
        let _ = decode_gray(&buf, &LIMITS);

        // Random valid/edge view parameters.
        let w = (rng.next() % 600) as u32;
        let h = (rng.next() % 600) as u32;
        let stride = rng.below(2000);
        let fmt = if rng.byte() & 1 == 0 { Format::Gray8 } else { Format::Rgb8 };
        let _ = ImageView::new(&buf, w, h, stride, fmt, &LIMITS);
    }
    for seed in &corpus {
        for _ in 0..500 {
            let mut buf = seed.clone();
            let mutations = 1 + rng.below(8);
            for _ in 0..mutations {
                match rng.below(3) {
                    0 => {
                        let i = rng.below(buf.len());
                        buf[i] = rng.byte();
                    }
                    1 => {
                        let i = rng.below(buf.len());
                        buf[i] ^= 1 << rng.below(8);
                    }
                    _ => {
                        let cut = rng.below(buf.len());
                        buf.truncate(cut);
                    }
                }
                if buf.is_empty() {
                    break;
                }
            }
            let _ = decode(&buf, &LIMITS);
            let _ = decode_gray(&buf, &LIMITS);
        }
    }
}

#[test]
fn protocol_fuzz_is_panic_free() {
    let mut rng = XorShift(0xDEAD_BEEF_0BAD_F00D);
    for _ in 0..10_000 {
        let mut words = [0u64; 8];
        for w in words.iter_mut() {
            *w = rng.next();
        }
        let label = rng.next();
        let _ = decode_request(label, &words);
        let _ = decode_response(label, &words);
        let len = rng.below(300);
        let mut buf = vec![0u8; len];
        for b in buf.iter_mut() {
            *b = rng.byte();
        }
        let _ = parse_stats(&buf);
        let _ = parse_ocr(&buf);
        let _ = parse_components(&buf);
    }
}
