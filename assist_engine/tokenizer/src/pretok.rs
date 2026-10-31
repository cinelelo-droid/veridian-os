//! Pretokenizers: split input text into the pieces BPE merges operate on.
//!
//! `Gpt2` is the classic GPT-2 split regex
//! (`'s|'t|'re|'ve|'m|'ll|'d| ?\p{L}+| ?\p{N}+| ?[^\s\p{L}\p{N}]+|\s+(?!\S)|\s+`,
//! contractions case-sensitive).
//! `LlamaBpe` is the llama.cpp `llama-bpe` variant (GGUF
//! `tokenizer.ggml.pre = "llama-bpe"`, the Llama-3-class pattern):
//! case-insensitive contractions, `[^\r\n\p{L}\p{N}]?\p{L}+`,
//! `\p{N}{1,3}`, ` ?[^\s\p{L}\p{N}]+[\r\n]*`, `\s*[\r\n]+`, then the same
//! whitespace rules.
//!
//! Unicode classes use `char::is_alphabetic` for `\p{L}` (a minor superset —
//! `Alphabetic` ⊃ `L` — affecting only non-letter alphabetic codepoints),
//! `char::is_numeric` for `\p{N}` (exact), `char::is_whitespace` for `\s`.

use core::str::Chars;

/// Which pretokenizer a model declares (GGUF `tokenizer.ggml.pre`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PretokenizerKind {
    /// No split — the whole input is one BPE piece.
    None,
    /// Classic GPT-2 split (vocab files whose `pre` is unset/`"gpt2"`).
    Gpt2,
    /// llama.cpp `llama-bpe` split (`pre = "llama-bpe"`).
    LlamaBpe,
    /// llama.cpp `smollm` split: `\p{N}` digit fragments first, then the
    /// GPT-2 alternation without the bare `\s+` tail — whitespace runs
    /// ahead of content stay whole pieces, and digits never take a ` ?`
    /// prefix (the digit stage already cut them loose).
    Smollm,
}

impl PretokenizerKind {
    /// Map a GGUF `tokenizer.ggml.pre` string to a kind; unknown values are
    /// `None` here so the caller can decide — `None` (the variant) is the
    /// fail-closed fallback, not an error.
    pub fn from_gguf_pre(pre: &[u8]) -> Self {
        match pre {
            b"llama-bpe" => Self::LlamaBpe,
            b"gpt2" => Self::Gpt2,
            b"smollm" => Self::Smollm,
            _ => Self::None,
        }
    }
}

/// Call `emit` with each pretokenized piece of `text`, in order.
/// Returns the number of pieces.
pub fn piece_ranges<'a, E: FnMut(&'a str)>(
    text: &'a str,
    kind: PretokenizerKind,
    mut emit: E,
) -> usize {
    match kind {
        PretokenizerKind::None => {
            if !text.is_empty() {
                emit(text);
                1
            } else {
                0
            }
        }
        PretokenizerKind::Gpt2 => split_gpt2(text, &mut emit),
        PretokenizerKind::LlamaBpe => split_llama_bpe(text, &mut emit),
        PretokenizerKind::Smollm => split_smollm(text, &mut emit),
    }
}

fn is_l(c: char) -> bool {
    c.is_alphabetic()
}
fn is_n(c: char) -> bool {
    c.is_numeric()
}
fn is_w(c: char) -> bool {
    c.is_whitespace()
}

/// Byte length of `s`'s first `n` chars (n ≤ char count).
fn byte_len_of_chars(s: &str, n: usize) -> usize {
    s.chars().take(n).map(|c| c.len_utf8()).sum()
}

fn contraction_len_gpt2(rest: &str) -> usize {
    // 's|'t|'re|'ve|'m|'ll|'d — case-sensitive.
    for suf in ["'re", "'ve", "'ll", "'s", "'t", "'m", "'d"] {
        if rest.starts_with(suf) {
            return suf.len();
        }
    }
    0
}

fn contraction_len_llama(rest: &str) -> usize {
    // '[sS]|'[tT]|'[rR][eE]|'[vV][eE]|'[mM]|'[lL][lL]|'[dD]
    let lower_len = contraction_len_gpt2(rest);
    if lower_len != 0 {
        return lower_len;
    }
    for suf in ["'RE", "'VE", "'LL", "'S", "'T", "'M", "'D"] {
        if rest.starts_with(suf) {
            return suf.len();
        }
    }
    // Mixed case like 'Re — walk char-wise.
    let mut chars = rest.chars();
    if chars.next() != Some('\'') {
        return 0;
    }
    let tail: &str = chars.as_str();
    let tl = tail.as_bytes();
    let two = if tl.len() >= 2 { &tl[..2] } else { &[] };
    let one = if !tl.is_empty() { &tl[..1] } else { &[] };
    if two.eq_ignore_ascii_case(b"re")
        || two.eq_ignore_ascii_case(b"ve")
        || two.eq_ignore_ascii_case(b"ll")
    {
        return 3;
    }
    if one.eq_ignore_ascii_case(b"s")
        || one.eq_ignore_ascii_case(b"t")
        || one.eq_ignore_ascii_case(b"m")
        || one.eq_ignore_ascii_case(b"d")
    {
        return 2;
    }
    0
}

/// Character class of `c` for the "word body" alternatives.
#[derive(Clone, Copy, PartialEq)]
enum Body {
    Letter,
    Number,
    Punct,
    Space,
}

fn body_of(c: char) -> Body {
    if is_w(c) {
        Body::Space
    } else if is_l(c) {
        Body::Letter
    } else if is_n(c) {
        Body::Number
    } else {
        Body::Punct
    }
}

fn split_gpt2<'a, E: FnMut(&'a str)>(text: &'a str, emit: &mut E) -> usize {
    let chars: Chars = text.chars();
    let _ = chars;
    let mut count = 0;
    let mut byte_pos = 0usize;
    let n = text.len();

    while byte_pos < n {
        let rest = &text[byte_pos..];
        let c = rest.chars().next().unwrap();

        let cl = contraction_len_gpt2(rest);
        if cl != 0 {
            emit(&rest[..cl]);
            byte_pos += cl;
            count += 1;
            continue;
        }

        // ` ?`-prefixed alternatives: a single space attaches to a following
        // letter/number/punct run.
        let (lead, mut run_start_body) = if c == ' ' {
            let after = &rest[1..];
            match after.chars().next() {
                Some(n2) if is_l(n2) || is_n(n2) => (1usize, body_of(n2)),
                Some(n2) if !is_w(n2) => (1usize, Body::Punct),
                _ => (0usize, Body::Space),
            }
        } else {
            (0usize, body_of(c))
        };

        if c == ' ' && lead == 0 {
            // whitespace alternative: \s+(?!\S) then \s+
            let run_chars = rest.chars().take_while(|&w| is_w(w)).count();
            let run_bytes = byte_len_of_chars(rest, run_chars);
            let after_ws = &rest[run_bytes..];
            let piece_bytes = if !after_ws.is_empty() && run_chars > 1 {
                // leave the last whitespace char for the next piece's ` ?`
                byte_len_of_chars(rest, run_chars - 1)
            } else {
                run_bytes
            };
            emit(&rest[..piece_bytes]);
            byte_pos += piece_bytes;
            count += 1;
            continue;
        }

        if c != ' ' {
            run_start_body = body_of(c);
        }

        // consume a maximal run of the run body class
        let start_bytes = lead;
        let body_slice = &rest[start_bytes..];
        let run_chars = body_slice
            .chars()
            .take_while(|&w| body_of(w) == run_start_body)
            .count();
        let piece_bytes = start_bytes + byte_len_of_chars(body_slice, run_chars);
        emit(&rest[..piece_bytes]);
        byte_pos += piece_bytes;
        count += 1;
    }
    count
}

/// llama.cpp `smollm`: stage 1 splits `\p{N}` into single-digit pieces,
/// stage 2 runs the GPT-2 alternation on the digit-free fragments with
/// one difference — a whitespace run before content is never split
/// (no bare `\s+` fallback), so it becomes one raw piece.
fn split_smollm<'a, E: FnMut(&'a str)>(text: &'a str, emit: &mut E) -> usize {
    let mut count = 0;
    let mut pos = 0usize;
    let n = text.len();
    while pos < n {
        let rest = &text[pos..];
        let c = rest.chars().next().unwrap();
        if is_n(c) {
            emit(&rest[..c.len_utf8()]);
            pos += c.len_utf8();
            count += 1;
            continue;
        }
        let run_chars = rest.chars().take_while(|&w| !is_n(w)).count();
        let run_bytes = byte_len_of_chars(rest, run_chars);
        count += split_smollm_body(&rest[..run_bytes], emit);
        pos += run_bytes;
    }
    count
}

fn split_smollm_body<'a, E: FnMut(&'a str)>(text: &'a str, emit: &mut E) -> usize {
    let mut count = 0;
    let mut byte_pos = 0usize;
    let n = text.len();
    while byte_pos < n {
        let rest = &text[byte_pos..];
        let c = rest.chars().next().unwrap();

        let cl = contraction_len_gpt2(rest);
        if cl != 0 {
            emit(&rest[..cl]);
            byte_pos += cl;
            count += 1;
            continue;
        }

        // ` ?`-prefixed alternatives: one space attaches to a following
        // letter or punct run (digits cannot occur — stage 1 cut them).
        let (lead, mut run_start_body) = if c == ' ' {
            let after = &rest[1..];
            match after.chars().next() {
                Some(n2) if is_l(n2) => (1usize, Body::Letter),
                Some(n2) if !is_w(n2) => (1usize, Body::Punct),
                _ => (0usize, Body::Space),
            }
        } else {
            (0usize, body_of(c))
        };

        if c == ' ' && lead == 0 {
            // `\s+(?!\S)` or an unmatched run before content — either way
            // the whole run is one piece.
            let run_chars = rest.chars().take_while(|&w| is_w(w)).count();
            let run_bytes = byte_len_of_chars(rest, run_chars);
            emit(&rest[..run_bytes]);
            byte_pos += run_bytes;
            count += 1;
            continue;
        }

        if c != ' ' {
            run_start_body = body_of(c);
        }

        let start_bytes = lead;
        let body_slice = &rest[start_bytes..];
        let run_chars = body_slice
            .chars()
            .take_while(|&w| body_of(w) == run_start_body)
            .count();
        let piece_bytes = start_bytes + byte_len_of_chars(body_slice, run_chars);
        emit(&rest[..piece_bytes]);
        byte_pos += piece_bytes;
        count += 1;
    }
    count
}

fn split_llama_bpe<'a, E: FnMut(&'a str)>(text: &'a str, emit: &mut E) -> usize {
    let mut count = 0;
    let mut byte_pos = 0usize;
    let n = text.len();

    while byte_pos < n {
        let rest = &text[byte_pos..];
        let c = rest.chars().next().unwrap();

        let cl = contraction_len_llama(rest);
        if cl != 0 {
            emit(&rest[..cl]);
            byte_pos += cl;
            count += 1;
            continue;
        }

        // `[^\r\n\p{L}\p{N}]?\p{L}+` — a non-newline non-L/N prefix char
        // (space or punct) attaches to a following letter run.
        if is_l(c) {
            let run_chars = rest.chars().take_while(|&w| is_l(w)).count();
            let pb = byte_len_of_chars(rest, run_chars);
            emit(&rest[..pb]);
            byte_pos += pb;
            count += 1;
            continue;
        }
        if c != '\r' && c != '\n' && !is_l(c) && !is_n(c) {
            let after = &rest[c.len_utf8()..];
            if after.chars().next().is_some_and(is_l) {
                let run_chars = after.chars().take_while(|&w| is_l(w)).count();
                let pb = c.len_utf8() + byte_len_of_chars(after, run_chars);
                emit(&rest[..pb]);
                byte_pos += pb;
                count += 1;
                continue;
            }
        }

        // `\p{N}{1,3}` — digit chunks of at most 3, no prefix char.
        if is_n(c) {
            let run_chars = rest.chars().take_while(|&w| is_n(w)).take(3).count();
            let pb = byte_len_of_chars(rest, run_chars);
            emit(&rest[..pb]);
            byte_pos += pb;
            count += 1;
            continue;
        }

        // ` ?[^\s\p{L}\p{N}]+[\r\n]*` — punct run, optional space prefix,
        // absorbs trailing newlines.
        if c == ' ' {
            let after = &rest[1..];
            if after
                .chars()
                .next()
                .is_some_and(|p| body_of(p) == Body::Punct)
            {
                let mut pb = 1;
                let mut iter = after.chars();
                while let Some(w) = iter.next() {
                    if body_of(w) == Body::Punct {
                        pb += w.len_utf8();
                    } else {
                        break;
                    }
                }
                while rest[pb..].starts_with('\r') || rest[pb..].starts_with('\n') {
                    pb += 1;
                }
                emit(&rest[..pb]);
                byte_pos += pb;
                count += 1;
                continue;
            }
        }
        if body_of(c) == Body::Punct {
            let mut pb = 0;
            for w in rest.chars() {
                if body_of(w) == Body::Punct {
                    pb += w.len_utf8();
                } else {
                    break;
                }
            }
            while rest[pb..].starts_with('\r') || rest[pb..].starts_with('\n') {
                pb += 1;
            }
            emit(&rest[..pb]);
            byte_pos += pb;
            count += 1;
            continue;
        }

        // Whitespace: `\s*[\r\n]+` first, then `\s+(?!\S)|\s+`.
        let ws_chars = rest.chars().take_while(|&w| is_w(w)).count();
        let ws_bytes = byte_len_of_chars(rest, ws_chars);
        // find the end of the first maximal \r\n run inside the ws run
        let mut i = 0usize;
        let mut piece_bytes = 0usize;
        let mut saw_nl = false;
        while i < ws_bytes {
            let b = rest.as_bytes()[i];
            if b == b'\r' || b == b'\n' {
                saw_nl = true;
                i += 1;
                while i < ws_bytes && (rest.as_bytes()[i] == b'\r' || rest.as_bytes()[i] == b'\n') {
                    i += 1;
                }
                piece_bytes = i;
                break;
            } else {
                i += 1;
            }
        }
        if saw_nl {
            emit(&rest[..piece_bytes]);
            byte_pos += piece_bytes;
            count += 1;
            continue;
        }
        let after_ws = &rest[ws_bytes..];
        let pb = if !after_ws.is_empty() && ws_chars > 1 {
            byte_len_of_chars(rest, ws_chars - 1)
        } else {
            ws_bytes
        };
        emit(&rest[..pb]);
        byte_pos += pb;
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate alloc;
    use alloc::vec::Vec;

    fn pieces(text: &str, kind: PretokenizerKind) -> Vec<&str> {
        // SAFETY-free: just collect pieces via closure over the input lifetime.
        let mut out: Vec<&str> = Vec::new();
        let mut t = text;
        let mut collected: Vec<&str> = Vec::new();
        piece_ranges(t, kind, |p| collected.push(p));
        let _ = &mut t;
        out.append(&mut collected);
        out
    }

    #[test]
    fn gpt2_splits_words_spaces_digits_and_punct() {
        let p = pieces("  hello123  world!\n", PretokenizerKind::Gpt2);
        assert_eq!(
            p,
            [" ", " hello", "123", " ", " world", "!", "\n"]
        );
    }

    #[test]
    fn gpt2_contractions_split() {
        let p = pieces("it's I'M they'll", PretokenizerKind::Gpt2);
        assert_eq!(p, ["it", "'s", " I", "'", "M", " they", "'ll"]);
    }

    #[test]
    fn gpt2_trailing_whitespace_runs() {
        let p = pieces("hi   ", PretokenizerKind::Gpt2);
        assert_eq!(p, ["hi", "   "]);
        // `\s+(?!\S)` backtracks to " \n" (next char is whitespace), then
        // ` ?\p{L}+` claims " there" — matches Python `re` behavior.
        let p = pieces("hi \n there", PretokenizerKind::Gpt2);
        assert_eq!(p, ["hi", " \n", " there"]);
    }

    #[test]
    fn llama_bpe_digit_chunks_and_case_contractions() {
        let p = pieces("I'M call 12345", PretokenizerKind::LlamaBpe);
        assert_eq!(p, ["I", "'M", " call", " ", "123", "45"]);
    }

    #[test]
    fn llama_bpe_newline_grouping() {
        let p = pieces("a\n\nb \n c", PretokenizerKind::LlamaBpe);
        assert_eq!(p, ["a", "\n\n", "b", " \n", " c"]);
    }

    #[test]
    fn passthrough_emits_whole_text() {
        let p = pieces("a b  c", PretokenizerKind::None);
        assert_eq!(p, ["a b  c"]);
    }
}
