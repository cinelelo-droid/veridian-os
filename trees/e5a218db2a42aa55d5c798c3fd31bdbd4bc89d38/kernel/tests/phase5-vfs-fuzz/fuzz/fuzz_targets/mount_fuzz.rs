//! Fuzz target: mount table operations.
//! Exercises MountTable::mount, unmount, resolve, find_by_mount_id,
//! find_free_slot with arbitrary sequences of operations.
#![no_main]

use libfuzzer_sys::fuzz_target;
use veridian_vfs_proto::mount::{MountTable, MountId, FsDriverId, MountFlags};
use veridian_vfs_proto::path::normalize_path_bytes;

fuzz_target!(|data: &[u8]| {
    if data.len() < 4 || data.len() > 512 {
        return;
    }
    let mut table = MountTable::new();
    let mut mount_ids: [Option<MountId>; 16] = [None; 16];

    let mut i = 0;
    while i + 4 <= data.len() {
        let op = data[i] % 4;
        let idx = (data[i + 1] as usize) % 16;
        let driver = FsDriverId(data[i + 2] as u64);
        let flags = MountFlags(data[i + 3] as u32);
        i += 4;

        match op {
            0 => {
                // mount at a synthetic absolute path
                let path_bytes = [b'/', b'a' + (data.get(i.wrapping_sub(2)).copied().unwrap_or(0) % 26)];
                if let Ok(np) = normalize_path_bytes(&path_bytes) {
                    let mid = MountId(data[i.wrapping_sub(1) % data.len()] as u64);
                    if table.mount(idx, np, mid, driver, flags).is_ok() {
                        mount_ids[idx] = Some(mid);
                    }
                }
            }
            1 => {
                // unmount by mount_id if present
                if let Some(mid) = mount_ids[idx] {
                    let _ = table.unmount_by_mount_id(mid);
                    mount_ids[idx] = None;
                }
            }
            2 => {
                // find_by_mount_id
                if let Some(mid) = mount_ids[idx] {
                    let _ = table.find_by_mount_id(mid);
                }
            }
            3 => {
                // find_free_slot
                let _ = table.find_free_slot();
            }
            _ => {}
        }
    }
    // Exercise len/is_empty at the end.
    let _ = table.len();
    let _ = table.is_empty();
});
