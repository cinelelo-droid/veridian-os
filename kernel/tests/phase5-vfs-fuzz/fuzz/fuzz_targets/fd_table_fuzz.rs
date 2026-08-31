//! Fuzz target: file descriptor table operations.
//! Exercises FileDescriptorTable::allocate, set, close, get, contains,
//! iter, open_count with arbitrary sequences.
#![no_main]

use libfuzzer_sys::fuzz_target;
use veridian_vfs_proto::fd_table::FileDescriptorTable;
use veridian_vfs_proto::fd_table::FdEntry;
use veridian_vfs_proto::types::{FileMode, FileDescriptor, OpenFlags, VfsHandle};

fuzz_target!(|data: &[u8]| {
    if data.len() < 4 || data.len() > 512 {
        return;
    }
    let mut table = FileDescriptorTable::new();
    let mut i = 0;
    while i + 4 <= data.len() {
        let op = data[i] % 5;
        let fd_raw = data[i + 1] as i32;
        let handle = VfsHandle::new(data[i + 2] as u64);
        // Use empty flags/mode to avoid invalid bit patterns.
        let flags = OpenFlags::empty();
        let mode = FileMode::empty();
        i += 4;

        match op {
            0 => {
                // allocate
                let _ = table.allocate(handle, flags, mode);
            }
            1 => {
                // set (if fd in valid range)
                if fd_raw >= 0 && (fd_raw as usize) < 64 {
                    let entry = FdEntry::new(handle, flags, mode);
                    let _ = table.set(FileDescriptor::new(fd_raw), entry);
                }
            }
            2 => {
                // close
                if fd_raw >= 0 {
                    let _ = table.close(FileDescriptor::new(fd_raw));
                }
            }
            3 => {
                // get
                if fd_raw >= 0 {
                    let _ = table.get(FileDescriptor::new(fd_raw));
                }
            }
            4 => {
                // contains + iter + open_count
                if fd_raw >= 0 {
                    let _ = table.contains(FileDescriptor::new(fd_raw));
                }
                let _ = table.iter().count();
                let _ = table.open_count();
            }
            _ => {}
        }
    }
    let _ = table.len();
    let _ = table.is_empty();
});
