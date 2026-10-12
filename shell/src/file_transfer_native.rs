//! Native capability calls and scheduler clock for the bounded transfer.

use crate::file_transfer::{self, Door, Verdict};
use libveridian::syscalls::sched_now_us;
use userland_rt::call_words_deadline;

struct NativeDoor;

impl Door for NativeDoor {
    fn now_us(&mut self) -> u64 {
        sched_now_us()
    }
    fn call(&mut self, endpoint: u64, words: &[u64], timeout_us: u64) -> u64 {
        if words.len() > 8 {
            return veridian_shared::d3_contract::d3_vfs_err(
                veridian_shared::d3_contract::D3_VFS_ERR_MALFORMED,
            );
        }
        let mut message = [0; 8];
        message[..words.len()].copy_from_slice(words);
        call_words_deadline(endpoint, &message, timeout_us)
    }
}

pub fn copy(sep: u64, source: &str, dep: u64, dest: &str, executable: bool) -> Verdict {
    file_transfer::copy(&mut NativeDoor, sep, source, dep, dest, executable)
}
