//! Bounded genfile argument parsing, byte production and native diagnostics.

use crate::streams::{Error, FILE_MAX};
use crate::writer::{Creation, Failure};

pub fn size(text: &str) -> Result<u64, Error> {
    if text.is_empty() {
        return Err(Error::Malformed);
    }
    let mut n = 0u64;
    for byte in text.bytes() {
        if !byte.is_ascii_digit() {
            return Err(Error::Malformed);
        }
        n = n
            .checked_mul(10)
            .and_then(|n| n.checked_add((byte - b'0') as u64))
            .ok_or(Error::TooLarge)?;
        if n > FILE_MAX {
            return Err(Error::TooLarge);
        }
    }
    Ok(n)
}

/// Optional pattern repeats verbatim; absent pattern produces 0..255 bytes.
pub fn fill(offset: u64, bytes: &mut [u8], pattern: Option<&[u8]>) -> Result<usize, Error> {
    if offset
        .checked_add(bytes.len() as u64)
        .is_none_or(|end| end > FILE_MAX)
    {
        return Err(Error::TooLarge);
    }
    if pattern.is_some_and(|p| p.is_empty()) {
        return Err(Error::Malformed);
    }
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = match pattern {
            Some(p) => p[((offset + i as u64) % p.len() as u64) as usize],
            None => (offset + i as u64) as u8,
        };
    }
    Ok(bytes.len())
}

fn number(mut n: u64, output: &mut impl FnMut(&[u8]) -> Result<(), Error>) -> Result<(), Error> {
    let mut bytes = [0; 20];
    let mut at = bytes.len();
    loop {
        at -= 1;
        bytes[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            return output(&bytes[at..]);
        }
    }
}

pub fn success(
    count: u64,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    output(b"genfile: created bytes=")?;
    number(count, &mut output)?;
    output(b"\r\n")
}

pub fn failure(
    failure: Failure,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    output(b"genfile: err ")?;
    output(failure.error.name().as_bytes())?;
    match failure.creation {
        Creation::NotCreated => output(b" destination=not-created")?,
        Creation::Possible => output(b" destination=possible")?,
        Creation::Created => output(b" destination=created")?,
    }
    output(b" acknowledged=")?;
    number(failure.acknowledged, &mut output)?;
    output(if failure.cleanup_complete {
        b" cleanup=complete\r\n"
    } else {
        b" cleanup=incomplete\r\n"
    })
}
