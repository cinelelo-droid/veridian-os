//! Bounded binary file streams and stateless native terminal output.
//! Transport hooks make the production codecs executable on a host.

use veridian_shared::syscall_abi::is_lapse_word;
use veridian_shared::{console_contract as cc, d3_contract as fs};

pub const FILE_MAX: u64 = 64 * 1024;
const WINDOW: usize = 512;
const CALL_US: u64 = 1_000_000;
const TOTAL_US: u64 = 60_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Malformed,
    Unavailable,
    /// Lookup failed and at least one received-capability revoke was not acknowledged.
    LookupCleanup,
    Busy,
    Deadline,
    Protocol,
    TooLarge,
    File(u64),
    Console(u32),
    Cleanup,
}

impl Error {
    pub fn name(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::Unavailable | Self::LookupCleanup => "unavailable",
            Self::Busy => "busy",
            Self::Deadline => "deadline",
            Self::Protocol => "protocol",
            Self::TooLarge => "too-large",
            Self::Cleanup => "cleanup",
            Self::File(fs::D3_VFS_ERR_NOT_FOUND) => "not-found",
            Self::File(fs::D3_VFS_ERR_BAD_HANDLE) => "bad-handle",
            Self::File(fs::D3_VFS_ERR_SESSIONS_FULL) => "sessions-full",
            Self::File(fs::D3_VFS_ERR_UNKNOWN_OP) => "unknown-op",
            Self::File(fs::D3_VFS_ERR_EXISTS) => "exists",
            Self::File(fs::D3_VFS_ERR_NO_SPACE) => "no-space",
            Self::File(fs::D3_VFS_ERR_READ_ONLY) => "read-only",
            Self::File(fs::D3_VFS_ERR_TOO_MANY_FILES) => "too-many-files",
            Self::File(fs::D3_VFS_ERR_TOO_MANY_FDS) => "too-many-fds",
            Self::File(fs::D3_VFS_ERR_BUSY) => "busy",
            Self::File(_) => "filesystem",
            Self::Console(_) => "console",
        }
    }
}

pub trait Transport {
    fn now_us(&mut self) -> u64;
    fn lookup(&mut self, service: &str, timeout_us: u64) -> Result<u64, Error>;
    fn call(&mut self, endpoint: u64, words: &[u64; 8], timeout_us: u64) -> u64;
    fn revoke(&mut self, endpoint: u64) -> Result<(), Error>;
}

pub fn path(path: &str) -> Result<(&'static str, [u64; 4]), Error> {
    let (service, name) = if let Some(name) = path.strip_prefix("tmp:") {
        ("tmpfs", name)
    } else if let Some(name) = path.strip_prefix("blk:") {
        ("vfs", name)
    } else {
        ("vfs", path)
    };
    if name.is_empty() || name.len() > 32 || name.as_bytes().contains(&0) {
        return Err(Error::Malformed);
    }
    let mut bytes = [0; 32];
    bytes[..name.len()].copy_from_slice(name.as_bytes());
    if !fs::d3_tagged_name_ok(&bytes) {
        return Err(Error::Malformed);
    }
    let mut words = [0; 4];
    for (i, byte) in bytes.iter().enumerate() {
        words[i / 8] |= (*byte as u64) << (8 * (i % 8));
    }
    Ok((service, words))
}

pub(crate) fn call<T: Transport>(
    transport: &mut T,
    ep: u64,
    words: &[u64; 8],
    end: u64,
) -> Result<u64, Error> {
    let remaining = end.saturating_sub(transport.now_us());
    if remaining == 0 {
        return Err(Error::Deadline);
    }
    let reply = transport.call(ep, words, remaining.min(CALL_US));
    if is_lapse_word(reply) {
        Err(Error::Deadline)
    } else {
        Ok(reply)
    }
}

pub(crate) fn file_reply(word: u64) -> Result<u64, Error> {
    if fs::d3_vfs_err_reply(word) {
        Err(Error::File(fs::d3_vfs_err_code(word)))
    } else {
        Ok(word)
    }
}

/// One fresh, exclusively held caller epoch. The native API supplies the
/// per-provider guard. Cleanup always tries fd CLOSE, epoch CLOSE and revoke,
/// even on an expired transfer clock. A success requires all three.
pub fn read_file<T: Transport>(
    transport: &mut T,
    name: &str,
    mut sink: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<u64, Error> {
    let (service, packed) = path(name)?;
    let end = transport
        .now_us()
        .checked_add(TOTAL_US)
        .ok_or(Error::Deadline)?;
    let ep = transport.lookup(service, CALL_US)?;
    let mut fd = None;
    let mut epoch_possible = false;
    let outcome = (|| {
        epoch_possible = true;
        let hello = call(transport, ep, &[fs::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0], end)?;
        if fs::d3_vfs_err_reply(hello) {
            epoch_possible = false; // explicit refusal did not admit this caller
            return Err(Error::File(fs::d3_vfs_err_code(hello)));
        }
        if hello != fs::D3_OP_ACK {
            return Err(Error::Protocol);
        }
        let raw = file_reply(call(
            transport,
            ep,
            &[
                fs::D3_VFS_OPEN_NAMED,
                packed[0],
                packed[1],
                packed[2],
                packed[3],
                0,
                0,
                0,
            ],
            end,
        )?)?;
        if raw as u32 as u64 != fs::D3_OP_ACK || raw >> 32 >= fs::D3_VFS_MAX_FDS as u64 {
            return Err(Error::Protocol);
        }
        let raw = raw >> 32;
        fd = Some(raw);
        let stat = file_reply(call(
            transport,
            ep,
            &[fs::D3_VFS_FSTAT, raw, 0, 0, 0, 0, 0, 0],
            end,
        )?)?;
        if stat as u32 as u64 != fs::D3_OP_ACK {
            return Err(Error::Protocol);
        }
        let len = stat >> 32;
        if len > FILE_MAX {
            return Err(Error::TooLarge);
        }
        let mut consumed = 0;
        let mut buffer = [0; WINDOW];
        loop {
            let want = (len - consumed).min(WINDOW as u64) as usize;
            let start = file_reply(call(
                transport,
                ep,
                &[
                    fs::D3_VFS_READ_TAGGED,
                    raw,
                    want.max(1) as u64,
                    0,
                    0,
                    0,
                    0,
                    0,
                ],
                end,
            )?)?;
            if start != fs::d3_vfs_val(fs::D3_OP_CHUNK, want as u64) {
                return Err(Error::Protocol);
            }
            for at in (0..want).step_by(4) {
                let reply = file_reply(call(
                    transport,
                    ep,
                    &[fs::D3_VFS_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                    end,
                )?)?;
                if reply as u32 as u64 != fs::D3_OP_CHUNK {
                    return Err(Error::Protocol);
                }
                let data = ((reply >> 32) as u32).to_le_bytes();
                let take = (want - at).min(4);
                if data[take..].iter().any(|&b| b != 0) {
                    return Err(Error::Protocol);
                }
                buffer[at..at + take].copy_from_slice(&data[..take]);
            }
            if file_reply(call(
                transport,
                ep,
                &[fs::D3_VFS_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                end,
            )?)? != fs::D3_OP_DONE
            {
                return Err(Error::Protocol);
            }
            if want == 0 {
                break;
            } // exact EOF after FSTAT length
            sink(&buffer[..want])?;
            consumed += want as u64;
        }
        Ok(consumed)
    })();
    let mut clean = true;
    if let Some(fd) = fd {
        clean &=
            transport.call(ep, &[fs::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0], CALL_US) == fs::D3_OP_ACK;
    }
    if epoch_possible {
        clean &=
            transport.call(ep, &[fs::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0], CALL_US) == fs::D3_OP_ACK;
    }
    clean &= transport.revoke(ep).is_ok();
    match outcome {
        Ok(_) if !clean => Err(Error::Cleanup),
        other => other,
    }
}

/// Output has no HELLO/CLOSE and cannot acquire, release or read an input
/// epoch. Partial UART output/lost ACK is an error, never a retry.
pub fn write_output<T: Transport>(transport: &mut T, bytes: &[u8]) -> Result<(), Error> {
    if bytes.is_empty() {
        return Ok(());
    }
    if bytes.len() > FILE_MAX as usize {
        return Err(Error::TooLarge);
    }
    let end = transport
        .now_us()
        .checked_add(TOTAL_US)
        .ok_or(Error::Deadline)?;
    let ep = transport.lookup("console", CALL_US)?;
    let outcome = (|| {
        for chunk in bytes.chunks(cc::CONSOLE_CHUNK_BYTES) {
            let mut words = [0; 8];
            words[0] = cc::CONSOLE_OP_OUTPUT;
            words[1] = chunk.len() as u64;
            for (i, byte) in chunk.iter().enumerate() {
                words[2 + i / 8] |= (*byte as u64) << (8 * (i % 8));
            }
            let reply = call(transport, ep, &words, end)?;
            let (class, payload) = cc::console_reply_split(reply);
            if class == cc::CONSOLE_OP_ERR {
                return Err(Error::Console(payload));
            }
            if reply != cc::console_reply(cc::CONSOLE_OP_ACK, chunk.len() as u32) {
                return Err(Error::Protocol);
            }
        }
        Ok(())
    })();
    let clean = transport.revoke(ep).is_ok();
    match outcome {
        Ok(()) if !clean => Err(Error::Cleanup),
        other => other,
    }
}
