//! Binary-safe read cursor for the registered block endpoint (ADR-0021).
use veridian_shared::{d3_contract as d3, g3_contract as g3};
use veridian_vfs_proto::tagged_pull::TaggedPull;

pub struct BlockReadCursor {
    pull: TaggedPull,
}

impl BlockReadCursor {
    pub const fn new() -> Self {
        Self {
            pull: TaggedPull::new(),
        }
    }

    pub fn clear(&mut self) {
        self.pull.clear();
    }

    pub fn before_op(&mut self, op: u64) {
        if op != d3::D3_OP_NEXT_RANGE_TAGGED {
            self.clear();
        }
    }

    pub fn after_reply(&mut self, reply: u64) {
        if d3::d3_vfs_err_reply(reply) {
            self.clear();
        }
    }

    /// Validate the declared extent before touching the device. The caller
    /// enforces the existing HELLO/opener/probe-tid gate before this method.
    pub fn load(
        &mut self,
        lba: u64,
        count: u64,
        stage: &mut [u8],
        mut read: impl FnMut(u64, u64, &mut [u8]) -> Result<(), ()>,
    ) -> u64 {
        self.clear();
        if count == 0 || count > g3::D3_MAX_SECTORS || lba.checked_add(count).is_none() {
            return d3::d3_vfs_err(d3::D3_VFS_ERR_MALFORMED);
        }
        let len = count as usize * 512;
        if len > 2048 || len > stage.len() {
            return d3::d3_vfs_err(d3::D3_VFS_ERR_MALFORMED);
        }
        if read(lba, count, &mut stage[..len]).is_err() {
            return d3::d3_vfs_err(d3::D3_VFS_ERR_IO);
        }
        self.pull.arm(len);
        d3::d3_vfs_val(d3::D3_OP_CHUNK, len as u64)
    }

    pub fn next(&mut self, stage: &[u8]) -> u64 {
        match self.pull.next(stage) {
            Ok(Some(word)) => d3::d3_vfs_val(d3::D3_OP_CHUNK, u64::from(word)),
            Ok(None) => d3::d3_vfs_val(d3::D3_OP_DONE, 0),
            Err(()) => d3::d3_vfs_err(d3::D3_VFS_ERR_BAD_HANDLE),
        }
    }
}
