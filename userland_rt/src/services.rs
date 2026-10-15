//! Native filesystem API. One SDK operation per provider per process;
//! nested or concurrent filesystem operations refuse Busy before HELLO.

use crate::streams::{self, Error, Transport};
use core::sync::atomic::{AtomicBool, Ordering};
use libveridian::ipc::{OP_LOOKUP, ServiceName};
use libveridian::syscalls::{cnode_revoke, sched_now_us};
use libveridian::types::{MessageRegisters, RecvOutput};
use veridian_shared::slot_layout::DOMAIN_SERVICE_REGISTRY_SLOT;

static VFS_HELD: AtomicBool = AtomicBool::new(false);
static TMPFS_HELD: AtomicBool = AtomicBool::new(false);
static PM_HELD: AtomicBool = AtomicBool::new(false);

struct Permit(&'static AtomicBool);
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn permit(service: &str) -> Result<Permit, Error> {
    let flag = if service == "pm" {
        &PM_HELD
    } else if service == "tmpfs" {
        &TMPFS_HELD
    } else {
        &VFS_HELD
    };
    flag.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .map_err(|_| Error::Busy)?;
    Ok(Permit(flag))
}

/// Read-only process table; no rows escape before exact EOF and cleanup.
pub fn list_processes() -> Result<crate::process_snapshot::Snapshot, crate::process_snapshot::Error>
{
    let _guard = permit("pm")?;
    crate::process_snapshot::list(&mut Native)
}

struct Native;
impl Transport for Native {
    fn now_us(&mut self) -> u64 {
        sched_now_us()
    }
    fn lookup(&mut self, service: &str, timeout_us: u64) -> Result<u64, Error> {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        msg.words[1..5].copy_from_slice(&ServiceName::from_str(service).into_words());
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        let reply =
            crate::call_deadline_us(DOMAIN_SERVICE_REGISTRY_SLOT, &msg, &mut out, timeout_us);
        if reply == 0 && out.extra_caps_count == 1 && out.cap_slots[0] != 0 {
            return Ok(out.cap_slots[0]);
        }
        let mut clean = true;
        for slot in out
            .cap_slots
            .iter()
            .take(out.extra_caps_count.min(3) as usize)
        {
            clean &= cnode_revoke(*slot) == 0;
        }
        Err(if clean {
            Error::Unavailable
        } else {
            Error::LookupCleanup
        })
    }
    fn call(&mut self, endpoint: u64, words: &[u64; 8], timeout_us: u64) -> u64 {
        crate::call_words_deadline(endpoint, words, timeout_us)
    }
    fn revoke(&mut self, endpoint: u64) -> Result<(), Error> {
        if cnode_revoke(endpoint) == 0 {
            Ok(())
        } else {
            Err(Error::Cleanup)
        }
    }
}

/// Stream a flat tmp:/blk:/bare file with strict tagged reads and bounded
/// cleanup. Keep legacy raw clients out of this caller's held provider epoch.
pub fn read_file(path: &str, sink: impl FnMut(&[u8]) -> Result<(), Error>) -> Result<u64, Error> {
    let (service, _) = streams::path(path)?;
    let _guard = permit(service)?;
    streams::read_file(&mut Native, path, sink)
}

/// Raw bytes to the claimed native console, independent of input ownership.
pub fn write_stdout(bytes: &[u8]) -> Result<(), Error> {
    streams::write_output(&mut Native, bytes)
}

/// Complete, validated flat listing; no rows escape before EOF and cleanup.
pub fn list_files(root: &str) -> Result<crate::directory::Directory, Error> {
    let service = crate::directory::root(root)?;
    let _guard = permit(service)?;
    crate::directory::list(&mut Native, root)
}

/// A name-based metadata snapshot, not a descriptor or execution grant.
pub fn stat_file(path: &str) -> Result<crate::directory::Entry, Error> {
    let (service, _) = crate::directory::path(path)?;
    let _guard = permit(service)?;
    crate::directory::stat(&mut Native, path)
}

/// Exclusively create a RAM file from a bounded producer. Failures carry
/// creation/cleanup provenance; a partial destination can remain.
pub fn create_file_with(
    path: &str,
    len: u64,
    producer: impl FnMut(u64, &mut [u8]) -> Result<usize, Error>,
) -> Result<u64, crate::writer::Failure> {
    crate::writer::preflight(path, len).map_err(crate::writer::Failure::before_create)?;
    let _guard = permit("tmpfs").map_err(crate::writer::Failure::before_create)?;
    crate::writer::create(&mut Native, path, len, producer)
}

/// Exclusive byte-slice creation. Existing names are never replaced.
pub fn create_file(path: &str, bytes: &[u8]) -> Result<u64, crate::writer::Failure> {
    create_file_with(path, bytes.len() as u64, |at, buffer| {
        let at = at as usize;
        buffer.copy_from_slice(&bytes[at..at + buffer.len()]);
        Ok(buffer.len())
    })
}

/// Remove a canonical tmp: name. Failure reports whether the submitted
/// removal is known, possible or refused; no ambiguous operation is retried.
pub fn remove_file(path: &str) -> Result<(), crate::removal::Failure> {
    crate::removal::preflight(path).map_err(crate::removal::Failure::before_remove)?;
    let _guard = permit("tmpfs").map_err(crate::removal::Failure::before_remove)?;
    crate::removal::remove(&mut Native, path)
}
