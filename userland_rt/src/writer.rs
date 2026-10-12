//! Exclusive, bounded RAM-file creation. Errors retain destination provenance.
//! A lost reply is never retried or treated as proof that nothing was written.

use crate::streams::{self, Error, FILE_MAX, Transport};
use veridian_shared::d3_contract as fs;
use veridian_shared::syscall_abi::is_lapse_word;

const CALL_US: u64 = 1_000_000;
const TOTAL_US: u64 = 60_000_000;
const WRITE_BYTES: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Creation {
    NotCreated,
    Possible,
    Created,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub error: Error,
    pub creation: Creation,
    /// Bytes acknowledged exactly. An ambiguous write may have stored more.
    pub acknowledged: u64,
    /// Required fd/session closes and endpoint revocation all acknowledged.
    pub cleanup_complete: bool,
}

impl Failure {
    pub fn before_create(error: Error) -> Self {
        Self {
            error: if error == Error::LookupCleanup {
                Error::Unavailable
            } else {
                error
            },
            creation: Creation::NotCreated,
            acknowledged: 0,
            cleanup_complete: error != Error::LookupCleanup,
        }
    }
}

pub fn preflight(path: &str, len: u64) -> Result<[u64; 4], Error> {
    let (service, name) = streams::path(path)?;
    if len > FILE_MAX {
        return Err(Error::TooLarge);
    }
    if service != "tmpfs" {
        return Err(Error::File(fs::D3_VFS_ERR_READ_ONLY));
    }
    Ok(name)
}

/// Producer fills exactly the supplied slice (at most 40 bytes). Zero length
/// creates an empty file without invoking it. No rollback/delete is attempted:
/// concurrent observers may already hold this name or a replacement object.
/// The native adapter must hold its provider permit for this entire operation.
pub fn create<T: Transport>(
    transport: &mut T,
    path: &str,
    len: u64,
    mut producer: impl FnMut(u64, &mut [u8]) -> Result<usize, Error>,
) -> Result<u64, Failure> {
    let name = preflight(path, len).map_err(Failure::before_create)?;
    let end = transport
        .now_us()
        .checked_add(TOTAL_US)
        .ok_or_else(|| Failure::before_create(Error::Deadline))?;
    let ep = transport
        .lookup("tmpfs", CALL_US)
        .map_err(Failure::before_create)?;
    let mut epoch_possible = false;
    let mut fd = None;
    let mut creation = Creation::NotCreated;
    let mut acknowledged = 0;
    let outcome = (|| {
        epoch_possible = true;
        let hello = streams::call(transport, ep, &[fs::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0], end)?;
        if fs::d3_vfs_err_reply(hello) {
            epoch_possible = false;
            return Err(Error::File(fs::d3_vfs_err_code(hello)));
        }
        if hello != fs::D3_OP_ACK {
            return Err(Error::Protocol);
        }
        // Set Possible only when the mutation will actually be submitted.
        let remaining = end.saturating_sub(transport.now_us());
        if remaining == 0 {
            return Err(Error::Deadline);
        }
        creation = Creation::Possible;
        let reply = transport.call(
            ep,
            &[
                fs::D3_VFS_CREATE_NEW_NAMED,
                name[0],
                name[1],
                name[2],
                name[3],
                0,
                0,
                0,
            ],
            remaining.min(CALL_US),
        );
        if is_lapse_word(reply) {
            return Err(Error::Deadline);
        }
        if fs::d3_vfs_err_reply(reply) {
            creation = Creation::NotCreated; // provider refusal precedes mutation
            return Err(Error::File(fs::d3_vfs_err_code(reply)));
        }
        if reply as u32 as u64 != fs::D3_OP_ACK || reply >> 32 >= fs::D3_VFS_MAX_FDS as u64 {
            return Err(Error::Protocol);
        }
        let handle = reply >> 32;
        fd = Some(handle);
        creation = Creation::Created;
        while acknowledged < len {
            let want = (len - acknowledged).min(WRITE_BYTES as u64) as usize;
            let mut buffer = [0; WRITE_BYTES];
            if producer(acknowledged, &mut buffer[..want])? != want {
                return Err(Error::Protocol);
            }
            let mut words = [0; 8];
            words[0] = fs::D3_VFS_WRITE;
            words[1] = handle;
            words[2] = want as u64;
            for (i, byte) in buffer[..want].iter().enumerate() {
                words[3 + i / 8] |= (*byte as u64) << (8 * (i % 8));
            }
            let reply = streams::file_reply(streams::call(transport, ep, &words, end)?)?;
            if reply != fs::d3_vfs_val(fs::D3_OP_ACK, want as u64) {
                return Err(Error::Protocol);
            }
            acknowledged += want as u64;
        }
        let stat = streams::file_reply(streams::call(
            transport,
            ep,
            &[fs::D3_VFS_FSTAT, handle, 0, 0, 0, 0, 0, 0],
            end,
        )?)?;
        if stat != fs::d3_vfs_val(fs::D3_OP_ACK, len) {
            return Err(Error::Protocol);
        }
        Ok(acknowledged)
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
        Ok(count) if clean => Ok(count),
        other => Err(Failure {
            error: other.err().unwrap_or(Error::Cleanup),
            creation,
            acknowledged,
            cleanup_complete: clean,
        }),
    }
}
