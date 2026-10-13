//! Binary-safe synchronous block reads over the registered door (ADR-0021).
use veridian_shared::{d3_contract as d3, g3_contract as g3};
use veridian_vfs_proto::{VfsError, VfsResult};

/// A lost pull may have advanced the provider cursor. Retry the complete
/// immutable range, never a single NEXT. The caller supplies IPC/time hooks.
pub fn read_range(
    lba: u64,
    count: u64,
    buf: &mut [u8],
    retries: u32,
    pull_timeout_us: u64,
    mut call: impl FnMut(&[u64; 8], Option<u64>) -> u64,
    mut yield_now: impl FnMut(),
) -> VfsResult<()> {
    if count == 0 || count > g3::D3_MAX_SECTORS || lba.checked_add(count).is_none() {
        return Err(VfsError::IoError);
    }
    let len = count as usize * 512;
    if len > 2048 || buf.len() > len {
        return Err(VfsError::IoError);
    }
    for _ in 0..retries {
        let first = call(
            &[d3::D3_OP_LOAD_RANGE_TAGGED, lba, count, 0, 0, 0, 0, 0],
            None,
        );
        if first != d3::d3_vfs_val(d3::D3_OP_CHUNK, len as u64) {
            yield_now();
            continue;
        }
        let mut off = 0;
        while off < len {
            let word = call(
                &[d3::D3_OP_NEXT_RANGE_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                Some(pull_timeout_us),
            );
            if word & 0xffff_ffff != d3::D3_OP_CHUNK {
                break;
            }
            let take = (buf.len().saturating_sub(off)).min(4);
            if take != 0 {
                let bytes = (d3::d3_vfs_val_payload(word) as u32).to_le_bytes();
                buf[off..off + take].copy_from_slice(&bytes[..take]);
            }
            off += 4;
        }
        // Even a short caller buffer consumes the full sector range and EOF.
        if off == len
            && call(
                &[d3::D3_OP_NEXT_RANGE_TAGGED, 0, 0, 0, 0, 0, 0, 0],
                Some(pull_timeout_us),
            ) == d3::d3_vfs_val(d3::D3_OP_DONE, 0)
        {
            return Ok(());
        }
        yield_now();
    }
    Err(VfsError::IoError)
}
