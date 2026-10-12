//! Native ls/stat rendering. Names are escaped; Unix permissions are not invented.

use crate::directory::{Directory, Entry, Kind};
use crate::streams::Error;

struct Line {
    bytes: [u8; 256],
    len: usize,
}
impl Line {
    fn new() -> Self {
        Self {
            bytes: [0; 256],
            len: 0,
        }
    }
    fn push(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let end = self.len.checked_add(bytes.len()).ok_or(Error::TooLarge)?;
        if end > self.bytes.len() {
            return Err(Error::TooLarge);
        }
        self.bytes[self.len..end].copy_from_slice(bytes);
        self.len = end;
        Ok(())
    }
    fn number(&mut self, mut value: u64) -> Result<(), Error> {
        let mut buffer = [0; 20];
        let mut at = buffer.len();
        loop {
            at -= 1;
            buffer[at] = b'0' + (value % 10) as u8;
            value /= 10;
            if value == 0 {
                return self.push(&buffer[at..]);
            }
        }
    }
    fn name(&mut self, bytes: &[u8]) -> Result<(), Error> {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &byte in bytes {
            if (0x20..=0x7e).contains(&byte) && byte != b'\\' {
                self.push(&[byte])?;
            } else {
                self.push(&[
                    b'\\',
                    b'x',
                    HEX[(byte >> 4) as usize],
                    HEX[(byte & 15) as usize],
                ])?;
            }
        }
        Ok(())
    }
    fn metadata(&mut self, entry: &Entry) -> Result<(), Error> {
        self.push(match entry.kind() {
            Kind::File => b"file bytes=",
            Kind::Directory => b"dir bytes=",
        })?;
        self.number(entry.size())?;
        self.push(if entry.executable() {
            b" exec=yes "
        } else {
            b" exec=no "
        })
    }
}

pub fn list(
    directory: &Directory,
    long: bool,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    for entry in directory.entries() {
        let mut line = Line::new();
        if long {
            line.metadata(entry)?;
        }
        line.name(entry.name())?;
        if entry.kind() == Kind::Directory {
            line.push(b"/")?;
        }
        line.push(b"\r\n")?;
        output(&line.bytes[..line.len])?;
    }
    Ok(())
}

pub fn stat(
    entry: &Entry,
    path: &str,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    let mut line = Line::new();
    line.metadata(entry)?;
    line.push(b"name=")?;
    line.name(path.as_bytes())?;
    line.push(b"\r\n")?;
    output(&line.bytes[..line.len])
}
