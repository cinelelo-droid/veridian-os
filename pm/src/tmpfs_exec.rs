//! A bounded private ELF snapshot obtained through tmpfs exec leases.
//! EXEC_READ tags every 32 data bits with CHUNK, so ELF data can never
//! alias DONE, ERR or a kernel deadline-lapse word.

use veridian_shared::{d3_contract as d3, spawn_contract as sc};

pub const IMAGE_CAP: usize = 64 * 1024;
pub const READ_BUDGET_US: u64 = 30_000_000;
const CALL_BUDGET_US: u64 = 1_000_000;

pub trait Door {
    fn now_us(&mut self) -> u64;
    fn call(&mut self, words: &[u64; 8], timeout_us: u64) -> u64;
}

fn name_request(op: u64, name: &[u8]) -> [u64; 8] {
    let mut words = [0; 8];
    words[0] = op;
    for (i, &b) in name.iter().enumerate() {
        words[1 + i / 8] |= (b as u64) << ((i % 8) * 8);
    }
    words
}

fn refusal(reply: u64) -> u64 {
    if !d3::d3_vfs_err_reply(reply) {
        return sc::SPAWN_ERR_FS_IO;
    }
    match d3::d3_vfs_err_code(reply) {
        d3::D3_VFS_ERR_NOT_FOUND => sc::SPAWN_ERR_NO_SUCH_PROGRAM,
        d3::D3_VFS_ERR_PERMISSION => sc::SPAWN_ERR_NOT_EXECUTABLE,
        d3::D3_VFS_ERR_BUSY | d3::D3_VFS_ERR_SESSIONS_FULL | d3::D3_VFS_ERR_TOO_MANY_FDS => {
            sc::SPAWN_ERR_FS_BUSY
        }
        d3::D3_VFS_ERR_FILE_TOO_LARGE => sc::SPAWN_ERR_PROGRAM_TOO_LARGE,
        _ => sc::SPAWN_ERR_FS_IO,
    }
}

/// Closes the handle and epoch on every outcome. A successful snapshot
/// also needs both close ACKs: a lost cleanup reply refuses the spawn.
/// No retry can silently skip data after an ambiguous cursor advance.
pub fn read(door: &mut impl Door, name: &[u8], image: &mut [u8]) -> Result<usize, u64> {
    image.fill(0);
    if name.is_empty() || name.len() > sc::SPAWN_MAX_NAME_BYTES || image.len() != IMAGE_CAP {
        return Err(sc::SPAWN_ERR_MALFORMED);
    }
    let deadline = door.now_us().saturating_add(READ_BUDGET_US);
    let call = |door: &mut _, words: &[u64; 8]| {
        let left = deadline.saturating_sub(Door::now_us(door));
        if left == 0 {
            return Err(sc::SPAWN_ERR_FS_IO);
        }
        Ok(Door::call(door, words, left.min(CALL_BUDGET_US)))
    };
    let mut handle = None;
    let result = (|| {
        let hello = call(door, &[d3::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0])?;
        if hello != d3::D3_OP_ACK {
            return Err(refusal(hello));
        }
        let open = call(door, &name_request(d3::D3_VFS_EXEC_OPEN, name))?;
        if open as u32 as u64 != d3::D3_OP_ACK || open >> 32 >= d3::D3_VFS_MAX_FDS as u64 {
            return Err(refusal(open));
        }
        let fd = open >> 32;
        handle = Some(fd);
        let stat = call(door, &name_request(d3::D3_VFS_STAT, name))?;
        if stat != d3::D3_OP_CHUNK {
            return Err(refusal(stat));
        }
        // STAT is a fixed two-word row. Lengths that alias a pull
        // sentinel are already refused by the provider's STAT arm.
        let len = call(door, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0])?;
        let kind = call(door, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0])?;
        let end = call(door, &[d3::D3_OP_NEXT, 0, 0, 0, 0, 0, 0, 0])?;
        if len > IMAGE_CAP as u64 {
            return Err(if len > IMAGE_CAP as u64 && len < u64::MAX - 64 {
                sc::SPAWN_ERR_PROGRAM_TOO_LARGE
            } else {
                sc::SPAWN_ERR_FS_IO
            });
        }
        if kind != d3::D3_VFS_TYPE_FILE || end != d3::D3_OP_DONE {
            return Err(sc::SPAWN_ERR_FS_IO);
        }
        if len == 0 {
            return Err(sc::SPAWN_ERR_MALFORMED);
        }
        for off in (0..len as usize).step_by(4) {
            let reply = call(door, &[d3::D3_VFS_EXEC_READ, fd, 0, 0, 0, 0, 0, 0])?;
            if reply as u32 as u64 != d3::D3_OP_CHUNK {
                return Err(refusal(reply));
            }
            let data = ((reply >> 32) as u32).to_le_bytes();
            let take = (len as usize - off).min(4);
            if data[take..].iter().any(|&b| b != 0) {
                return Err(sc::SPAWN_ERR_FS_IO);
            }
            image[off..off + take].copy_from_slice(&data[..take]);
        }
        if call(door, &[d3::D3_VFS_EXEC_READ, fd, 0, 0, 0, 0, 0, 0])? != d3::D3_OP_DONE {
            return Err(sc::SPAWN_ERR_FS_IO);
        }
        Ok(len as usize)
    })();
    let fd_closed = handle.is_none_or(|fd| {
        door.call(&[d3::D3_VFS_CLOSE, fd, 0, 0, 0, 0, 0, 0], CALL_BUDGET_US) == d3::D3_OP_ACK
    });
    let epoch_closed =
        door.call(&[d3::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0], CALL_BUDGET_US) == d3::D3_OP_ACK;
    let result = result.and_then(|len| {
        if fd_closed && epoch_closed {
            Ok(len)
        } else {
            Err(sc::SPAWN_ERR_FS_IO)
        }
    });
    if result.is_err() {
        image.fill(0);
    }
    result
}
