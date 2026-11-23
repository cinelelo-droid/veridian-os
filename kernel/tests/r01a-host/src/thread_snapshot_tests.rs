use crate::syscall_abi::{
    PMM_STAT_MAGIC, PMM_STAT_VERSION, PmmStatAbi, THREAD_SNAPSHOT_MAGIC,
    THREAD_SNAPSHOT_MAX_ENTRIES, THREAD_SNAPSHOT_NAME_LEN, THREAD_SNAPSHOT_VERSION,
    ThreadSnapshotAbi, ThreadSnapshotEntryAbi,
};

#[test]
fn thread_snapshot_abi_has_stable_bounded_layout() {
    assert_eq!(THREAD_SNAPSHOT_MAX_ENTRIES, 32);
    assert_eq!(THREAD_SNAPSHOT_NAME_LEN, 24);
    assert_eq!(core::mem::size_of::<ThreadSnapshotEntryAbi>(), 40);
    assert_eq!(core::mem::align_of::<ThreadSnapshotEntryAbi>(), 8);
    assert_eq!(core::mem::size_of::<ThreadSnapshotAbi>(), 24 + 32 * 40);
    assert_eq!(core::mem::align_of::<ThreadSnapshotAbi>(), 8);
    assert_eq!(core::mem::offset_of!(ThreadSnapshotAbi, entries), 24);
    assert_eq!(core::mem::offset_of!(ThreadSnapshotEntryAbi, name), 12);
}

#[test]
fn thread_snapshot_entry_sanitizes_and_truncates_names() {
    let entry = ThreadSnapshotEntryAbi::new(42, 7, 2, b"shell\n\x01tail");
    assert_eq!(entry.tid, 42);
    assert_eq!(entry.priority, 7);
    assert_eq!(entry.state, 2);
    assert_eq!(entry.reserved, 0);
    assert_eq!(&entry.name[..11], b"shell??tail");
    assert!(entry.name[11..].iter().all(|byte| *byte == 0));

    let long = ThreadSnapshotEntryAbi::new(1, 128, 1, &[b'A'; 64]);
    assert_eq!(&long.name[..THREAD_SNAPSHOT_NAME_LEN - 1], &[b'A'; 23]);
    assert_eq!(long.name[THREAD_SNAPSHOT_NAME_LEN - 1], 0);
}

#[test]
fn thread_snapshot_default_is_zeroed_and_metadata_is_explicit() {
    let snapshot = ThreadSnapshotAbi::default();
    assert_eq!(snapshot.magic, 0);
    assert_eq!(snapshot.count, 0);
    assert_eq!(snapshot.total, 0);
    assert!(snapshot.entries.iter().all(|entry| entry.tid == 0));
    assert_ne!(THREAD_SNAPSHOT_MAGIC, 0);
    assert_eq!(THREAD_SNAPSHOT_VERSION, 1);
}

#[test]
fn pmm_stat_abi_has_fixed_versioned_layout() {
    assert_eq!(core::mem::size_of::<PmmStatAbi>(), 32);
    assert_eq!(core::mem::align_of::<PmmStatAbi>(), 8);
    assert_eq!(core::mem::offset_of!(PmmStatAbi, magic), 0);
    assert_eq!(core::mem::offset_of!(PmmStatAbi, version), 8);
    assert_eq!(core::mem::offset_of!(PmmStatAbi, entry_size), 10);
    assert_eq!(core::mem::offset_of!(PmmStatAbi, reserved), 12);
    assert_eq!(core::mem::offset_of!(PmmStatAbi, total_frames), 16);
    assert_eq!(core::mem::offset_of!(PmmStatAbi, free_frames), 24);
    assert_ne!(PMM_STAT_MAGIC, 0);
    assert_eq!(PMM_STAT_VERSION, 1);
}

#[test]
fn pmm_stat_default_is_zeroed_and_has_no_implicit_controls() {
    let stats = PmmStatAbi::default();
    assert_eq!(stats.magic, 0);
    assert_eq!(stats.version, 0);
    assert_eq!(stats.entry_size, 0);
    assert_eq!(stats.reserved, 0);
    assert_eq!(stats.total_frames, 0);
    assert_eq!(stats.free_frames, 0);
    assert_eq!(core::mem::size_of_val(&stats), 32);
}
