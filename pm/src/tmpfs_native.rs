//! Native transport for the private runtime ELF snapshot.
use libveridian::ipc::{OP_LOOKUP, ServiceName};
use libveridian::syscalls::{cnode_move, cnode_revoke, sched_now_us};
use libveridian::types::{MessageRegisters, RecvOutput};
use userland_rt::{call_deadline_us, call_words_deadline};
use veridian_shared::pm_pack::PM_REGISTRY_ENDPOINT_SLOT;
use veridian_shared::spawn_contract as sc;

/// pm-root reservation: above the retired probe 944, below door 1059;
/// pack caps are 64..256, spawned bands 3760..3888. No init-root mint.
const TMPFS_DOOR_SLOT: u64 = 945;

pub struct NativeDoor;

impl NativeDoor {
    pub fn open() -> Result<Self, u64> {
        let mut msg = MessageRegisters::new();
        msg.words[0] = OP_LOOKUP;
        msg.words[1..5].copy_from_slice(&ServiceName::from_str("tmpfs").into_words());
        msg.info.length = 5;
        let mut out = RecvOutput::new();
        let reply = call_deadline_us(PM_REGISTRY_ENDPOINT_SLOT, &msg, &mut out, 1_000_000);
        if reply != 0 || out.extra_caps_count != 1 {
            for &slot in out
                .cap_slots
                .iter()
                .take(out.extra_caps_count.min(3) as usize)
            {
                let _ = cnode_revoke(slot);
            }
            return Err(sc::SPAWN_ERR_FS_UNAVAILABLE);
        }
        let cap = out.cap_slots[0];
        if cnode_move(cap, 0, TMPFS_DOOR_SLOT).is_err() {
            let _ = cnode_revoke(cap);
            return Err(sc::SPAWN_ERR_FS_UNAVAILABLE);
        }
        Ok(Self)
    }
}

impl crate::tmpfs_exec::Door for NativeDoor {
    fn now_us(&mut self) -> u64 {
        sched_now_us()
    }

    fn call(&mut self, words: &[u64; 8], timeout_us: u64) -> u64 {
        call_words_deadline(TMPFS_DOOR_SLOT, words, timeout_us)
    }
}

impl Drop for NativeDoor {
    fn drop(&mut self) {
        let _ = cnode_revoke(TMPFS_DOOR_SLOT);
    }
}
