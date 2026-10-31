//! The GPT-2/llama-bpe byte-level alphabet: a bijection between the 256 raw
//! bytes and 256 printable Unicode codepoints. Bytes that are already
//! "printable" (`!`–`~`, `¡`–`¬`, `®`–`ÿ`) map to themselves; the remaining
//! 68 bytes map to codepoints `U+0100 + n` in order (so space `0x20` → `Ġ`,
//! newline `0x0A` → `Ċ`). Vocab strings in byte-level BPE models are stored
//! in this encoded form.

const fn is_direct(b: u8) -> bool {
    (b >= 33 && b <= 126) || (b >= 161 && b <= 172) || b >= 174
}

const fn byte_to_codepoint(b: u8) -> u32 {
    if is_direct(b) {
        return b as u32;
    }
    let mut n: u32 = 0;
    let mut i: u32 = 0;
    while i < b as u32 {
        if !is_direct(i as u8) {
            n += 1;
        }
        i += 1;
    }
    256 + n
}

const fn build_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = byte_to_codepoint(i as u8);
        i += 1;
    }
    t
}

/// Byte → Unicode codepoint (the value the vocab's token strings encode).
pub const BYTE_TO_CODEPOINT: [u32; 256] = build_table();

/// Byte → the `char` a byte-level vocab string encodes it as.
pub fn byte_to_char(b: u8) -> char {
    // All codepoints in the table are ≤ 0x143 and non-surrogate.
    match char::from_u32(BYTE_TO_CODEPOINT[b as usize]) {
        Some(c) => c,
        None => '\u{FFFD}',
    }
}

/// Inverse of [`byte_to_char`]; `None` when `c` is not in the byte alphabet.
pub fn char_to_byte(c: char) -> Option<u8> {
    let cp = c as u32;
    if cp < 256 {
        if is_direct(cp as u8) {
            return Some(cp as u8);
        }
        return None;
    }
    if !(256..256 + 68).contains(&cp) {
        return None;
    }
    let mut seen = 0u32;
    let mut b = 0usize;
    while b < 256 {
        if !is_direct(b as u8) {
            if seen == cp - 256 {
                return Some(b as u8);
            }
            seen += 1;
        }
        b += 1;
    }
    None
}

/// Write the byte-level encoding of `b` (a 1–2 byte UTF-8 sequence) into `out`;
/// returns bytes written. `out` must be ≥ 2 bytes.
pub fn encode_byte_utf8(b: u8, out: &mut [u8]) -> usize {
    let mut tmp = [0u8; 4];
    let s = byte_to_char(b).encode_utf8(&mut tmp);
    out[..s.len()].copy_from_slice(s.as_bytes());
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_is_a_bijection_on_all_256_bytes() {
        let mut seen = [false; 256];
        for b in 0..=255u8 {
            let c = byte_to_char(b);
            let back = char_to_byte(c).expect("inverse exists");
            assert_eq!(back, b);
            seen[b as usize] = true;
        }
        assert!(seen.iter().all(|&x| x));
    }

    #[test]
    fn pinned_mappings_match_gpt2_convention() {
        assert_eq!(byte_to_char(b' '), '\u{120}'); // Ġ
        assert_eq!(byte_to_char(b'\n'), '\u{10A}'); // Ċ
        assert_eq!(byte_to_char(b'\t'), '\u{109}'); // ĉ
        assert_eq!(byte_to_char(b'A'), 'A');
        assert_eq!(byte_to_char(0), '\u{100}'); // Ā
        assert_eq!(byte_to_char(173), '\u{143}'); // Ń — last remapped byte
        assert_eq!(char_to_byte('Ġ'), Some(b' '));
        assert_eq!(char_to_byte('Ċ'), Some(b'\n'));
        assert_eq!(char_to_byte('\u{144}'), None);
        assert_eq!(char_to_byte('\u{7f}'), None); // DEL is remapped, not direct
    }
}
