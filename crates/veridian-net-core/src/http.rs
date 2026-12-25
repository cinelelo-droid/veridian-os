//! `http://host[:port][/path]` and HTTP/1.x response-head parsing. Input
//! comes from the command line and from the network: every access is
//! bounds-checked and the head is length-capped.

/// Longest response head accepted before the peer is refused.
pub const HEAD_MAX: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Url<'a> {
    pub host: &'a [u8],
    pub port: u16,
    /// Always starts with `/`.
    pub path: &'a [u8],
}

/// Parse an `http://` URL. Control bytes and spaces are refused outright so
/// a URL can never inject request lines or headers.
pub fn parse_url(url: &[u8]) -> Option<Url<'_>> {
    if url.iter().any(|b| *b <= b' ' || *b == 0x7F) {
        return None;
    }
    let rest = url.strip_prefix(b"http://")?;
    let (authority, path) = match rest.iter().position(|b| *b == b'/') {
        Some(i) => (rest.get(..i)?, rest.get(i..)?),
        None => (rest, &b"/"[..]),
    };
    let (host, port) = match authority.iter().position(|b| *b == b':') {
        Some(i) => (authority.get(..i)?, parse_port(authority.get(i + 1..)?)?),
        None => (authority, 80),
    };
    if host.is_empty() || !host.iter().all(|b| is_host_byte(*b)) {
        return None;
    }
    Some(Url { host, port, path })
}

/// Letters, digits, `-`, `.`, `_`: what a DNS label or dotted quad needs.
pub fn is_host_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_')
}

/// Decimal `1..=65535`.
pub fn parse_port(text: &[u8]) -> Option<u16> {
    match parse_dec(text)? {
        v @ 1..=65535 => Some(v as u16),
        _ => None,
    }
}

/// Non-empty decimal without sign, refusing overflow.
pub fn parse_dec(text: &[u8]) -> Option<u64> {
    if text.is_empty() {
        return None;
    }
    let mut v = 0u64;
    for b in text {
        if !b.is_ascii_digit() {
            return None;
        }
        v = v.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    Some(v)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head {
    /// More bytes are needed.
    More,
    /// The blank line was consumed; the next byte is body.
    Done {
        status: u16,
        content_length: Option<u64>,
        chunked: bool,
    },
    /// Not an HTTP/1.x response, conflicting lengths, or too long.
    Bad,
}

const LINE_MAX: usize = 128;

/// Byte-at-a-time response-head parser. Only the first [`LINE_MAX`] bytes
/// of a line are looked at; longer header lines are skipped, not stored.
pub struct HeadParser {
    line: [u8; LINE_MAX],
    line_len: usize,
    total: usize,
    status: Option<u16>,
    content_length: Option<u64>,
    chunked: bool,
}

impl Default for HeadParser {
    fn default() -> Self {
        Self::new()
    }
}

impl HeadParser {
    pub const fn new() -> Self {
        Self {
            line: [0; LINE_MAX],
            line_len: 0,
            total: 0,
            status: None,
            content_length: None,
            chunked: false,
        }
    }

    pub fn push(&mut self, b: u8) -> Head {
        self.total += 1;
        if self.total > HEAD_MAX {
            return Head::Bad;
        }
        if b != b'\n' {
            if let Some(slot) = self.line.get_mut(self.line_len) {
                *slot = b;
            }
            // Counts past LINE_MAX so an overlong line is never read as a
            // short one; HEAD_MAX bounds the counter.
            self.line_len += 1;
            return Head::More;
        }
        let len = core::mem::replace(&mut self.line_len, 0);
        let line_buf = self.line;
        let Some(raw) = line_buf.get(..len) else {
            // Overlong. A status line never is.
            return if self.status.is_some() { Head::More } else { Head::Bad };
        };
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let Some(status) = self.status else {
            return match parse_status_line(line) {
                Some(s) => {
                    self.status = Some(s);
                    Head::More
                }
                None => Head::Bad,
            };
        };
        if line.is_empty() {
            return Head::Done {
                status,
                content_length: self.content_length,
                chunked: self.chunked,
            };
        }
        if let Some(v) = header_value(line, b"content-length") {
            match (parse_dec(v), self.content_length) {
                (Some(n), None) => self.content_length = Some(n),
                (Some(n), Some(prev)) if n == prev => {}
                _ => return Head::Bad,
            }
        } else if let Some(v) = header_value(line, b"transfer-encoding") {
            if !v.eq_ignore_ascii_case(b"identity") {
                self.chunked = true;
            }
        }
        Head::More
    }
}

fn parse_status_line(line: &[u8]) -> Option<u16> {
    let rest = line.strip_prefix(b"HTTP/1.")?;
    if !rest.first()?.is_ascii_digit() || *rest.get(1)? != b' ' {
        return None;
    }
    let code = parse_dec(rest.get(2..5)?)?;
    match rest.get(5) {
        None | Some(b' ') if (100..=599).contains(&code) => Some(code as u16),
        _ => None,
    }
}

fn header_value<'a>(line: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let key = line.get(..name.len())?;
    if !key.eq_ignore_ascii_case(name) || line.get(name.len()) != Some(&b':') {
        return None;
    }
    Some(line.get(name.len() + 1..)?.trim_ascii())
}
