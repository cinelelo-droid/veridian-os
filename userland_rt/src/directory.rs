//! Complete tagged metadata snapshots over the native flat filesystem wire.

use crate::streams::{Error, Transport, call, file_reply};
use veridian_shared::d3_contract as fs;

const CALL_US: u64 = 1_000_000;
const TOTAL_US: u64 = 60_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Directory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    name: [u8; 32],
    size: u64,
    kind: Kind,
    attrs: u64,
}

impl Entry {
    const EMPTY: Self = Self {
        name: [0; 32],
        size: 0,
        kind: Kind::File,
        attrs: 0,
    };

    pub fn name(&self) -> &[u8] {
        let len = self.name.iter().position(|&b| b == 0).unwrap_or(32);
        &self.name[..len]
    }
    pub fn size(&self) -> u64 {
        self.size
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    pub fn executable(&self) -> bool {
        self.attrs & fs::D3_VFS_ATTR_EXEC != 0
    }

    fn decode(row: &[u8]) -> Result<Self, Error> {
        let mut name = [0; 32];
        name.copy_from_slice(&row[..32]);
        if !fs::d3_tagged_name_ok(&name) {
            return Err(Error::Protocol);
        }
        let size = u64::from_le_bytes(row[32..40].try_into().map_err(|_| Error::Protocol)?);
        let raw_kind = u64::from_le_bytes(row[40..48].try_into().map_err(|_| Error::Protocol)?);
        let attrs = u64::from_le_bytes(row[48..56].try_into().map_err(|_| Error::Protocol)?);
        if attrs & !fs::D3_VFS_ATTR_KNOWN != 0 {
            return Err(Error::Protocol);
        }
        let kind = match raw_kind {
            fs::D3_VFS_TYPE_FILE => Kind::File,
            fs::D3_VFS_TYPE_DIR if size == 0 && attrs == 0 => Kind::Directory,
            _ => return Err(Error::Protocol),
        };
        Ok(Self {
            name,
            size,
            kind,
            attrs,
        })
    }
}

/// At most 16 validated, unique rows, sorted by name bytes. Neither partial
/// rows nor a successful result escape before DONE and cleanup succeed.
pub struct Directory {
    rows: [Entry; fs::D3_VFS_METADATA_MAX],
    len: usize,
}

impl Directory {
    pub fn entries(&self) -> &[Entry] {
        &self.rows[..self.len]
    }
}

/// Current providers have flat roots, not a traversable directory tree.
pub fn root(root: &str) -> Result<&'static str, Error> {
    match root {
        "" | "blk:" => Ok("vfs"),
        "tmp:" => Ok("tmpfs"),
        _ => Err(Error::Malformed),
    }
}

pub fn path(path: &str) -> Result<(&'static str, [u8; 32]), Error> {
    let (service, leaf) = if let Some(leaf) = path.strip_prefix("tmp:") {
        ("tmpfs", leaf)
    } else if let Some(leaf) = path.strip_prefix("blk:") {
        ("vfs", leaf)
    } else {
        ("vfs", path)
    };
    if leaf.is_empty() || leaf.len() > 32 || leaf.as_bytes().contains(&0) {
        return Err(Error::Malformed);
    }
    let mut name = [0; 32];
    name[..leaf.len()].copy_from_slice(leaf.as_bytes());
    if !fs::d3_tagged_name_ok(&name) {
        return Err(Error::Malformed);
    }
    Ok((service, name))
}

fn snapshot<T: Transport>(
    transport: &mut T,
    service: &str,
    request: &[u64; 8],
    query: Option<[u8; 32]>,
) -> Result<Directory, Error> {
    let end = transport
        .now_us()
        .checked_add(TOTAL_US)
        .ok_or(Error::Deadline)?;
    let ep = transport.lookup(service, CALL_US)?;
    let mut epoch_possible = false;
    let result = (|| {
        epoch_possible = true;
        let hello = call(transport, ep, &[fs::D3_VFS_HELLO, 0, 0, 0, 0, 0, 0, 0], end)?;
        if fs::d3_vfs_err_reply(hello) {
            epoch_possible = false;
            return Err(Error::File(fs::d3_vfs_err_code(hello)));
        }
        if hello != fs::D3_OP_ACK {
            return Err(Error::Protocol);
        }
        let start = file_reply(call(transport, ep, request, end)?)?;
        if start as u32 as u64 != fs::D3_OP_CHUNK {
            return Err(Error::Protocol);
        }
        let count = start >> 32;
        if count > fs::D3_VFS_METADATA_MAX as u64 {
            return Err(Error::TooLarge);
        }
        if query.is_some() && count != 1 {
            return Err(Error::Protocol);
        }
        let bytes = count as usize * fs::D3_VFS_METADATA_BYTES;
        let mut buffer = [0; fs::D3_VFS_METADATA_MAX * fs::D3_VFS_METADATA_BYTES];
        for at in (0..bytes).step_by(4) {
            let word = file_reply(call(
                transport,
                ep,
                &[fs::D3_VFS_NEXT_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                end,
            )?)?;
            if word as u32 as u64 != fs::D3_OP_CHUNK {
                return Err(Error::Protocol);
            }
            buffer[at..at + 4].copy_from_slice(&((word >> 32) as u32).to_le_bytes());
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
        let mut directory = Directory {
            rows: [Entry::EMPTY; fs::D3_VFS_METADATA_MAX],
            len: count as usize,
        };
        for i in 0..directory.len {
            let at = i * fs::D3_VFS_METADATA_BYTES;
            let entry = Entry::decode(&buffer[at..at + fs::D3_VFS_METADATA_BYTES])?;
            if query.is_some_and(|name| name != entry.name) {
                return Err(Error::Protocol);
            }
            let mut j = i;
            while j > 0 && directory.rows[j - 1].name > entry.name {
                directory.rows[j] = directory.rows[j - 1];
                j -= 1;
            }
            if (j > 0 && directory.rows[j - 1].name == entry.name)
                || (j < i && directory.rows[j].name == entry.name)
            {
                return Err(Error::Protocol);
            }
            directory.rows[j] = entry;
        }
        Ok(directory)
    })();
    let mut clean = true;
    if epoch_possible {
        clean &=
            transport.call(ep, &[fs::D3_OP_CLOSE, 0, 0, 0, 0, 0, 0, 0], CALL_US) == fs::D3_OP_ACK;
    }
    clean &= transport.revoke(ep).is_ok();
    match result {
        Ok(_) if !clean => Err(Error::Cleanup),
        other => other,
    }
}

pub fn list<T: Transport>(transport: &mut T, root_name: &str) -> Result<Directory, Error> {
    snapshot(
        transport,
        root(root_name)?,
        &[fs::D3_VFS_LS_TAGGED, 0, 0, 0, 0, 0, 0, 0],
        None,
    )
}

pub fn stat<T: Transport>(transport: &mut T, path_name: &str) -> Result<Entry, Error> {
    let (service, name) = path(path_name)?;
    let mut request = [0; 8];
    request[0] = fs::D3_VFS_STAT_TAGGED;
    for (i, word) in name.chunks_exact(8).enumerate() {
        request[i + 1] = u64::from_le_bytes(word.try_into().map_err(|_| Error::Malformed)?);
    }
    let directory = snapshot(transport, service, &request, Some(name))?;
    Ok(directory.rows[0])
}
