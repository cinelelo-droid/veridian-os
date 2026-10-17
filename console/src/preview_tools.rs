//! Bounded file predicates and byte queries; no filesystem effects.
use crate::files::Row;
fn glob(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t, mut star, mut retry) = (0, 0, None, 0);
    while t < text.len() {
        if p < pattern.len() && (pattern[p] == b'?' || pattern[p].eq_ignore_ascii_case(&text[t])) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == b'*' {
            star = Some(p);
            p += 1;
            retry = t;
        } else if let Some(s) = star {
            retry += 1;
            t = retry;
            p = s + 1;
        } else {
            return false;
        }
    }
    while p < pattern.len() && pattern[p] == b'*' {
        p += 1;
    }
    p == pattern.len()
}
pub fn unsigned(bytes: &[u8]) -> Option<u64> {
    let (radix, text) = if bytes.starts_with(b"0x") || bytes.starts_with(b"0X") {
        (16, &bytes[2..])
    } else {
        (10, bytes)
    };
    if text.is_empty() {
        return None;
    }
    text.iter().try_fold(0u64, |v, &b| {
        let d = (b as char).to_digit(radix)? as u64;
        v.checked_mul(radix as u64)?.checked_add(d)
    })
}
/// Space-separated AND terms: substring, wildcard, !substring, ext:, min:, max:, type:.
/// Unknown or malformed structured terms match nothing, never widen a query.
pub fn matches(row: &Row, query: &[u8]) -> bool {
    query
        .split(|&b| b == b' ')
        .filter(|s| !s.is_empty())
        .all(|term| {
            if let Some(n) = term.strip_prefix(b"min:") {
                return unsigned(n).is_some_and(|n| row.size >= n);
            }
            if let Some(n) = term.strip_prefix(b"max:") {
                return unsigned(n).is_some_and(|n| row.size <= n);
            }
            if let Some(ext) = term.strip_prefix(b"ext:") {
                return !ext.is_empty()
                    && row
                        .name()
                        .rsplit(|&b| b == b'.')
                        .next()
                        .is_some_and(|s| s.eq_ignore_ascii_case(ext))
                    && row.name().contains(&b'.');
            }
            if let Some(t) = term.strip_prefix(b"type:") {
                return match t {
                    b"dir" => row.directory,
                    b"file" => !row.directory,
                    b"exec" => row.executable,
                    _ => false,
                };
            }
            if term.contains(&b':') {
                return false;
            }
            let (neg, word) = if let Some(w) = term.strip_prefix(b"!") {
                (true, w)
            } else {
                (false, term)
            };
            if word.is_empty() {
                return false;
            }
            let found = if word.contains(&b'*') || word.contains(&b'?') {
                glob(word, row.name())
            } else {
                row.name()
                    .windows(word.len())
                    .any(|s| s.eq_ignore_ascii_case(word))
            };
            found != neg
        })
}
pub fn hex_query(bytes: &[u8], out: &mut [u8; 32]) -> Option<usize> {
    let mut high = None;
    let mut len = 0;
    for &b in bytes {
        if b == b' ' {
            continue;
        }
        let d = (b as char).to_digit(16)? as u8;
        if let Some(h) = high {
            if len == out.len() {
                return None;
            }
            out[len] = h * 16 + d;
            len += 1;
            high = None;
        } else {
            high = Some(d);
        }
    }
    if len == 0 || high.is_some() {
        None
    } else {
        Some(len)
    }
}
pub fn find(bytes: &[u8], query: &[u8], from: usize, hex: bool) -> Option<usize> {
    let mut decoded = [0; 32];
    let needle = if hex {
        let len = hex_query(query, &mut decoded)?;
        &decoded[..len]
    } else {
        query
    };
    if needle.is_empty() || needle.len() > bytes.len() {
        return None;
    }
    let count = bytes.len() - needle.len() + 1;
    (0..count).map(|i| (from % count + i) % count).find(|&i| {
        let s = &bytes[i..i + needle.len()];
        if hex {
            s == needle
        } else {
            s.eq_ignore_ascii_case(needle)
        }
    })
}
