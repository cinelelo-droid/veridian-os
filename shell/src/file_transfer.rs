//! Bounded native binary transfer. The door is held by the shell caller.
//! Source contents are not a snapshot; this is not an atomic rename.

use veridian_shared::d3_contract as d3;
use veridian_shared::syscall_abi::is_lapse_word;

pub const MAX_BYTES: u64 = 64 * 1024;
const WINDOW: usize = 512;
const BUDGET_US: u64 = 60_000_000;
const CALL_US: u64 = 1_000_000;

pub trait Door {
    fn now_us(&mut self) -> u64;
    fn call(&mut self, endpoint: u64, words: &[u64], timeout_us: u64) -> u64;
}

#[derive(Debug)]
pub enum Verdict {
    Copied(u64),
    NoSuchFile,
    Exists,
    Err(u64),
    /// The destination may remain: deletion was not acknowledged.
    Incomplete(u64),
}

struct Calls<'a, D> {
    door: &'a mut D,
    end: u64,
}

impl<D: Door> Calls<'_, D> {
    fn call(&mut self, ep: u64, words: &[u64]) -> Result<u64, u64> {
        let remaining = self.end.saturating_sub(self.door.now_us());
        if remaining == 0 {
            return Err(d3::D3_VFS_ERR_IO);
        }
        let word = self.door.call(ep, words, remaining.min(CALL_US));
        if is_lapse_word(word) {
            Err(d3::D3_VFS_ERR_IO)
        } else {
            Ok(word)
        }
    }

    fn reply(&mut self, ep: u64, words: &[u64]) -> Result<u64, u64> {
        let word = self.call(ep, words)?;
        if d3::d3_vfs_err_reply(word) {
            let code = d3::d3_vfs_err_code(word);
            Err(if code == 0 { d3::D3_VFS_ERR_IO } else { code })
        } else {
            Ok(word)
        }
    }

    fn close(&mut self, ep: u64, fd: u64) -> Result<(), u64> {
        if self.reply(ep, &[d3::D3_VFS_CLOSE, fd])? != d3::D3_OP_ACK {
            return Err(d3::D3_VFS_ERR_IO);
        }
        Ok(())
    }

    fn read(&mut self, ep: u64, fd: u64, buf: &mut [u8], want: usize) -> Result<(), u64> {
        let reply = self.reply(ep, &[d3::D3_VFS_READ_TAGGED, fd, want.max(1) as u64])?;
        if reply as u32 as u64 != d3::D3_OP_CHUNK || reply >> 32 != want as u64 {
            return Err(d3::D3_VFS_ERR_IO);
        }
        for at in (0..want).step_by(4) {
            let reply = self.reply(ep, &[d3::D3_VFS_NEXT_TAGGED])?;
            if reply as u32 as u64 != d3::D3_OP_CHUNK {
                return Err(d3::D3_VFS_ERR_IO);
            }
            let data = ((reply >> 32) as u32).to_le_bytes();
            let take = (want - at).min(4);
            if data[take..].iter().any(|&b| b != 0) {
                return Err(d3::D3_VFS_ERR_IO);
            }
            buf[at..at + take].copy_from_slice(&data[..take]);
        }
        if self.reply(ep, &[d3::D3_VFS_NEXT_TAGGED])? != d3::D3_OP_DONE {
            return Err(d3::D3_VFS_ERR_IO);
        }
        Ok(())
    }

    fn write(&mut self, ep: u64, fd: u64, buf: &[u8]) -> Result<(), u64> {
        for chunk in buf.chunks(d3::D3_VFS_WRITE_BYTES) {
            let mut words = [0; 8];
            words[0] = d3::D3_VFS_WRITE;
            words[1] = fd;
            words[2] = chunk.len() as u64;
            for (i, &byte) in chunk.iter().enumerate() {
                words[3 + i / 8] |= (byte as u64) << (8 * (i % 8));
            }
            if self.reply(ep, &words)? != d3::d3_vfs_val(d3::D3_OP_ACK, chunk.len() as u64) {
                return Err(d3::D3_VFS_ERR_IO);
            }
        }
        Ok(())
    }
}

fn name_request(op: u64, name: &str) -> Option<[u64; 8]> {
    if name.is_empty() || name.len() > 32 {
        return None;
    }
    let mut wire = [0; 32];
    wire[..name.len()].copy_from_slice(name.as_bytes());
    if !d3::d3_wire_name_ok(&wire) {
        return None;
    }
    let mut words = [0; 8];
    words[0] = op;
    for (i, bytes) in wire.chunks_exact(8).enumerate() {
        words[1 + i] = u64::from_le_bytes(bytes.try_into().unwrap());
    }
    Some(words)
}

/// Copy into a new file with attributes zero. Optional EXEC is an explicit
/// ATTR grant only after exact transfer, EOF, and both fd CLOSE acknowledgments.
/// No retry of READ/NEXT/WRITE/CREATE/ATTR after an ambiguous reply. A CREATE
/// lapse may leave an unacknowledged empty file, reported as Incomplete.
pub fn copy<D: Door>(
    door: &mut D,
    sep: u64,
    source: &str,
    dep: u64,
    dest: &str,
    executable: bool,
) -> Verdict {
    let Some(open) = name_request(d3::D3_VFS_OPEN, source) else {
        return Verdict::Err(d3::D3_VFS_ERR_MALFORMED);
    };
    let Some(create) = name_request(d3::D3_VFS_CREATE_NEW, dest) else {
        return Verdict::Err(d3::D3_VFS_ERR_MALFORMED);
    };
    let Some(end) = door.now_us().checked_add(BUDGET_US) else {
        return Verdict::Err(d3::D3_VFS_ERR_IO);
    };
    let mut calls = Calls { door, end };
    let (mut sfd, mut dfd) = (None, None);
    let mut created = false;
    let mut ambiguous_create = false;
    let outcome = (|| -> Result<u64, u64> {
        let fd = calls.reply(sep, &open)?;
        if fd >= d3::D3_VFS_MAX_FDS as u64 {
            return Err(d3::D3_VFS_ERR_IO);
        }
        sfd = Some(fd);
        let stat = calls.reply(sep, &[d3::D3_VFS_FSTAT, fd])?;
        if stat as u32 as u64 != d3::D3_OP_ACK {
            return Err(d3::D3_VFS_ERR_IO);
        }
        let len = stat >> 32;
        if len > MAX_BYTES {
            return Err(d3::D3_VFS_ERR_FILE_TOO_LARGE);
        }
        // Atomic absent-name gate replaces the old STAT-then-CREATE race.
        let reply = match calls.call(dep, &create) {
            Ok(word) => word,
            Err(code) => {
                ambiguous_create = true;
                return Err(code);
            }
        };
        if d3::d3_vfs_err_reply(reply) {
            return Err(d3::d3_vfs_err_code(reply));
        }
        if reply as u32 as u64 != d3::D3_OP_ACK || reply >> 32 >= d3::D3_VFS_MAX_FDS as u64 {
            ambiguous_create = true;
            return Err(d3::D3_VFS_ERR_IO);
        }
        dfd = Some(reply >> 32);
        created = true;
        let mut buf = [0; WINDOW];
        let mut copied = 0;
        while copied < len {
            let want = (len - copied).min(WINDOW as u64) as usize;
            calls.read(sep, fd, &mut buf, want)?;
            calls.write(dep, dfd.unwrap(), &buf[..want])?;
            copied += want as u64;
        }
        // Reject a source that grew beyond its FSTAT length too.
        calls.read(sep, fd, &mut [], 0)?;
        calls.close(sep, fd)?;
        sfd = None;
        calls.close(dep, dfd.unwrap())?;
        dfd = None;
        if executable {
            let mut grant = create;
            grant[0] = d3::D3_VFS_ATTR;
            grant[5] = d3::D3_VFS_ATTR_EXEC;
            grant[6] = d3::D3_VFS_ATTR_EXEC;
            if calls.reply(dep, &grant)? != d3::d3_vfs_val(d3::D3_OP_ACK, d3::D3_VFS_ATTR_EXEC) {
                return Err(d3::D3_VFS_ERR_IO);
            }
        }
        Ok(copied)
    })();
    if let Ok(n) = outcome {
        return Verdict::Copied(n);
    }
    let code = outcome.err().unwrap();
    // Cleanup has its own three-call bound even if the transfer clock expired.
    for (ep, fd) in [(sep, sfd), (dep, dfd)] {
        if let Some(fd) = fd {
            let _ = calls.door.call(ep, &[d3::D3_VFS_CLOSE, fd], CALL_US);
        }
    }
    if created {
        let mut delete = create;
        delete[0] = d3::D3_VFS_DELETE;
        let reply = calls.door.call(dep, &delete, CALL_US);
        if reply != d3::D3_OP_ACK && reply != d3::d3_vfs_err(d3::D3_VFS_ERR_NOT_FOUND) {
            return Verdict::Incomplete(code);
        }
    } else if ambiguous_create {
        // No ownership acknowledgment: never DELETE an uncertain path.
        return Verdict::Incomplete(code);
    }
    if code == d3::D3_VFS_ERR_NOT_FOUND && !created {
        Verdict::NoSuchFile
    } else if code == d3::D3_VFS_ERR_EXISTS && !created {
        Verdict::Exists
    } else {
        Verdict::Err(code)
    }
}
