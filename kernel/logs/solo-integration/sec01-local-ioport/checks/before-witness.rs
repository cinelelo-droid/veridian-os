#[test]
fn revocation_commits_the_local_hardware_bitmap_before_return() {
    let root = std::env::var("R01A_HOST_REPO_ROOT").unwrap();
    let source = std::fs::read_to_string(format!("{root}/kernel/src/syscall/mod.rs")).unwrap();
    let sweep = source.split("fn recompute_ioport_ranges() {").nth(1).unwrap().split("/// T6:").next().unwrap();
    assert!(sweep.contains("scheduler::refresh_current_io_ports();"),
        "F-GC-2: revocation changes cached ranges without refreshing the local hardware bitmap");
}
