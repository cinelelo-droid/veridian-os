//! Bounded RAM-file removal with explicit mutation and cleanup provenance.

use crate::streams::{self, Error, Transport};
use veridian_shared::d3_contract as fs;
use veridian_shared::syscall_abi::is_lapse_word;

const CALL_US: u64 = 1_000_000;
const TOTAL_US: u64 = 60_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    NotRemoved,
    Possible,
    Removed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub error: Error,
    /// The object at the submitted name, not a promise of continued absence.
    pub removal: Removal,
    pub cleanup_complete: bool,
}

impl Failure {
    pub fn before_remove(error: Error) -> Self {
        Self {
            error: if error == Error::LookupCleanup {
                Error::Unavailable
            } else {
                error
            },
            removal: Removal::NotRemoved,
            cleanup_complete: error != Error::LookupCleanup,
        }
    }
}

pub fn preflight(path: &str) -> Result<[u64; 4], Error> {
    let (service, name) = streams::path(path)?;
    if service != "tmpfs" {
        return Err(Error::File(fs::D3_VFS_ERR_READ_ONLY));
    }
    Ok(name)
}

/// Caller must hold its provider permit. No fd or metadata snapshot is
/// acquired. A foreign caller may recreate a removed name immediately;
/// retrying an ambiguous DELETE could then delete that different object.
pub fn remove<T: Transport>(transport: &mut T, path: &str) -> Result<(), Failure> {
    let name = preflight(path).map_err(Failure::before_remove)?;
    let end = transport
        .now_us()
        .checked_add(TOTAL_US)
        .ok_or_else(|| Failure::before_remove(Error::Deadline))?;
    let ep = transport
        .lookup("tmpfs", CALL_US)
        .map_err(Failure::before_remove)?;
    let mut epoch_possible = false;
    let mut removal = Removal::NotRemoved;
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
        let remaining = end.saturating_sub(transport.now_us());
        if remaining == 0 {
            return Err(Error::Deadline);
        }
        removal = Removal::Possible;
        let reply = transport.call(
            ep,
            &[
                fs::D3_VFS_DELETE_NAMED,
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
            removal = Removal::NotRemoved;
            return Err(Error::File(fs::d3_vfs_err_code(reply)));
        }
        if reply != fs::D3_OP_ACK {
            return Err(Error::Protocol);
        }
        removal = Removal::Removed;
        Ok(())
    })();
    let mut clean = true;
    if epoch_possible {
        clean &=
            transport.call(ep, &[fs::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0], CALL_US) == fs::D3_OP_ACK;
    }
    clean &= transport.revoke(ep).is_ok();
    match outcome {
        Ok(()) if clean => Ok(()),
        other => Err(Failure {
            error: other.err().unwrap_or(Error::Cleanup),
            removal,
            cleanup_complete: clean,
        }),
    }
}

pub fn report_failure(
    failure: Failure,
    mut output: impl FnMut(&[u8]) -> Result<(), Error>,
) -> Result<(), Error> {
    output(b"rm: err ")?;
    output(failure.error.name().as_bytes())?;
    output(match failure.removal {
        Removal::NotRemoved => b" removal=not-removed",
        Removal::Possible => b" removal=possible",
        Removal::Removed => b" removal=removed",
    })?;
    output(if failure.cleanup_complete {
        b" cleanup=complete\r\n"
    } else {
        b" cleanup=incomplete\r\n"
    })
}
