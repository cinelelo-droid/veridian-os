//! Local F-GC-2: production bitmap rendering and the hardware-commit hook.
#[path = "../../../src/arch/x86_64/io_bitmap.rs"]
mod production;
use production::{BITMAP_BYTES, replace};

fn permits(bitmap: &[u8; BITMAP_BYTES], port: u16) -> bool {
    bitmap[port as usize / 8] & (1 << (port % 8)) == 0
}

#[test]
fn revocation_commits_the_local_bitmap_and_switches_use_the_same_renderer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let syscall = std::fs::read_to_string(root.join("kernel/src/syscall/mod.rs")).unwrap();
    let sweep = syscall
        .split("fn recompute_ioport_ranges()")
        .nth(1)
        .unwrap()
        .split("/// T6:")
        .next()
        .unwrap();
    let rewrite = sweep
        .find("tcb.allowed_io_ranges = if root_matches && !tcb.dying")
        .unwrap();
    let commit = sweep
        .find("scheduler::refresh_current_io_ports();")
        .unwrap();
    assert!(rewrite < commit);
    assert!(sweep.contains("tcb.generation != snapshot.generation"));
    assert!(sweep.contains("cap.cdt_node == snapshot.root_cdt_node"));
    assert!(sweep.contains("tcb.active_on_cpu"));
    let sync = sweep
        .find("scheduler::synchronize_ioport_iopb(cpu)")
        .unwrap();
    assert!(commit < sync, "commit locally before awaiting remote ACKs");
    assert!(
        !sweep.contains("if thread_count == 0"),
        "even a missing TCB must disarm locally"
    );
    let scheduler = std::fs::read_to_string(root.join("kernel/src/sched/scheduler.rs")).unwrap();
    assert!(scheduler.contains("tss::replace_io_ports(&entry.tcb.allowed_io_ranges)"));
    let refresh = scheduler
        .split("pub fn refresh_current_io_ports() {")
        .nth(1)
        .unwrap()
        .split("/// Get the cache color")
        .next()
        .unwrap();
    assert!(refresh.contains("interrupts::without_interrupts("));
    assert!(refresh.contains("with_tcb_mut(idx,"));
    assert!(refresh.contains("tss::replace_io_ports(&tcb.allowed_io_ranges)"));
    assert!(refresh.contains("tss::replace_io_ports(&[(0, 0); 4])"));
}

#[test]
fn replacing_with_no_grants_disarms_every_previously_enabled_port() {
    let mut bitmap = [0; BITMAP_BYTES];
    replace(&mut bitmap, &[(0, 0); 4]);
    assert!(bitmap.iter().all(|&byte| byte == 0xff));
}

#[test]
fn one_port_does_not_enable_any_neighbor() {
    for port in [1, 7, 8, 0x80, 0x3f8, 65535] {
        let mut bitmap = [0; BITMAP_BYTES];
        replace(&mut bitmap, &[(port, port), (0, 0), (0, 0), (0, 0)]);
        for candidate in 0..=u16::MAX {
            assert_eq!(permits(&bitmap, candidate), candidate == port);
        }
    }
}

#[test]
fn inclusive_ranges_cross_byte_boundaries_without_widening() {
    let mut bitmap = [0; BITMAP_BYTES];
    replace(&mut bitmap, &[(6, 10), (65530, 65535), (0, 0), (0, 0)]);
    for port in 0..=u16::MAX {
        assert_eq!(
            permits(&bitmap, port),
            (6..=10).contains(&port) || port >= 65530
        );
    }
}

#[test]
fn overlapping_and_adjacent_ranges_are_a_union() {
    let mut bitmap = [0xff; BITMAP_BYTES];
    replace(&mut bitmap, &[(3, 10), (8, 14), (15, 16), (1000, 1008)]);
    for port in 0..=u16::MAX {
        assert_eq!(
            permits(&bitmap, port),
            (3..=16).contains(&port) || (1000..=1008).contains(&port)
        );
    }
}

#[test]
fn replacement_removes_only_old_grants_and_retains_the_surviving_ranges() {
    let mut bitmap = [0xff; BITMAP_BYTES];
    replace(
        &mut bitmap,
        &[(0x3f8, 0x3ff), (0x2f8, 0x2ff), (0, 0), (0, 0)],
    );
    replace(&mut bitmap, &[(0x2f8, 0x2ff), (0, 0), (0, 0), (0, 0)]);
    for port in 0..=u16::MAX {
        assert_eq!(permits(&bitmap, port), (0x2f8..=0x2ff).contains(&port));
    }
}

#[test]
fn invalid_and_empty_slots_do_not_authorize_ports() {
    let mut bitmap = [0; BITMAP_BYTES];
    replace(&mut bitmap, &[(8, 7), (65535, 1), (0, 0), (80, 81)]);
    for port in 0..=u16::MAX {
        assert_eq!(permits(&bitmap, port), port == 80 || port == 81);
    }
}

#[test]
fn full_port_space_and_zero_containing_range_keep_the_existing_sentinel_contract() {
    let mut bitmap = [0xff; BITMAP_BYTES];
    replace(&mut bitmap, &[(0, u16::MAX), (0, 0), (0, 0), (0, 0)]);
    assert!(bitmap.iter().all(|&byte| byte == 0));
    replace(&mut bitmap, &[(0, 1), (0, 0), (0, 0), (0, 0)]);
    assert!(permits(&bitmap, 0) && permits(&bitmap, 1));
    assert!(!permits(&bitmap, 2));
    replace(&mut bitmap, &[(0, 0); 4]);
    assert!(!permits(&bitmap, 0));
}

#[test]
fn all_start_and_end_bit_offsets_match_an_independent_port_reference() {
    let mut bitmap = [0; BITMAP_BYTES];
    for start_bit in 0..8 {
        for end_bit in 0..8 {
            let ranges = [
                (16 + start_bit, 40 + end_bit),
                (0xfff0 + start_bit, 0xfff8 + end_bit),
                (0, 0),
                (0, 0),
            ];
            replace(&mut bitmap, &ranges);
            for port in 0..=u16::MAX {
                let expected = ranges
                    .iter()
                    .any(|&(start, end)| end != 0 && start <= port && port <= end);
                assert_eq!(
                    permits(&bitmap, port),
                    expected,
                    "port={port} ranges={ranges:?}"
                );
            }
        }
    }
}
