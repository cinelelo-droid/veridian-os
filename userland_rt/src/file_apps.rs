//! Reusable core for native cat and the single-file POSIX cksum form.

use crate::streams::Error;

/// The producer streams the actual file and owns its cleanup. Cat may have
/// emitted a prefix when either the producer or terminal subsequently fails.
pub fn cat(
    read: impl FnOnce(&mut dyn FnMut(&[u8]) -> Result<(), Error>) -> Result<u64, Error>,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<u64, Error> {
    read(&mut output)
}

fn update(mut crc: u32, byte: u8) -> u32 {
    crc ^= (byte as u32) << 24;
    for _ in 0..8 {
        crc = if crc & 0x8000_0000 != 0 {
            (crc << 1) ^ 0x04C1_1DB7
        } else {
            crc << 1
        };
    }
    crc
}

fn decimal(mut value: u64, output: &mut [u8; 20]) -> &[u8] {
    let mut at = output.len();
    loop {
        at -= 1;
        output[at] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            return &output[at..];
        }
    }
}

/// POSIX cksum CRC: initial zero, polynomial 0x04C11DB7, then the
/// least-significant length bytes and complement. Print only after a complete
/// read AND cleanup, avoiding a checksum line for failed/partial input.
pub fn cksum(
    name: &str,
    read: impl FnOnce(&mut dyn FnMut(&[u8]) -> Result<(), Error>) -> Result<u64, Error>,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<u32, Error> {
    let mut crc = 0;
    let mut seen = 0u64;
    let len = read(&mut |bytes| {
        seen = seen
            .checked_add(bytes.len() as u64)
            .ok_or(Error::TooLarge)?;
        for byte in bytes {
            crc = update(crc, *byte);
        }
        Ok(())
    })?;
    if seen != len {
        return Err(Error::Protocol);
    }
    let mut length = len;
    while length != 0 {
        crc = update(crc, length as u8);
        length >>= 8;
    }
    crc = !crc;
    let mut line = [0; 96];
    let mut digits = [0; 20];
    let first = decimal(crc as u64, &mut digits);
    line[..first.len()].copy_from_slice(first);
    let mut at = first.len();
    line[at] = b' ';
    at += 1;
    let second = decimal(len, &mut digits);
    line[at..at + second.len()].copy_from_slice(second);
    at += second.len();
    if name.len() > 36 {
        return Err(Error::Malformed);
    }
    line[at] = b' ';
    at += 1;
    line[at..at + name.len()].copy_from_slice(name.as_bytes());
    at += name.len();
    line[at] = b'\r';
    line[at + 1] = b'\n';
    at += 2;
    output(&line[..at])?;
    Ok(crc)
}
