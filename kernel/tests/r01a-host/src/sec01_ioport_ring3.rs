//! The production userland oracle must reject unrelated faults and switches.
#[path = "../../../../init/src/ioport_probe/contract.rs"]
mod production;
use production::{Fault, Rejection, validate};

fn fault() -> Fault {
    Fault {
        vector: 13,
        address: 0,
        error: 0,
        rip: 0x400123,
        rflags: 0x202,
        rax: 42,
    }
}

#[test]
fn exact_revoked_instruction_and_only_fault_handoff_are_accepted() {
    assert_eq!(validate(fault(), 0x400123, true, 0, 42, 43), Ok(()));
}

#[test]
fn missing_initial_io_success_is_not_a_revocation_proof() {
    assert_eq!(
        validate(fault(), 0x400123, false, 0, 42, 43),
        Err(Rejection::NoPermittedIo)
    );
}

#[test]
fn failed_or_unexpected_revoke_return_is_refused() {
    for result in [1, u64::MAX] {
        assert_eq!(
            validate(fault(), 0x400123, true, result, 42, 43),
            Err(Rejection::RevokeFailed)
        );
    }
}

#[test]
fn unrelated_fault_vector_address_or_error_is_refused() {
    for (vector, address, error) in [(6, 0, 0), (14, 0, 0), (13, 1, 0), (13, 0, 1)] {
        let observed = Fault {
            vector,
            address,
            error,
            ..fault()
        };
        assert_eq!(
            validate(observed, 0x400123, true, 0, 42, 43),
            Err(Rejection::WrongFault)
        );
    }
}

#[test]
fn fault_at_another_instruction_cannot_count_as_a_denied_in() {
    for rip in [0, 0x400122, 0x400124] {
        assert_eq!(
            validate(Fault { rip, ..fault() }, 0x400123, true, 0, 42, 43),
            Err(Rejection::WrongInstruction)
        );
    }
}

#[test]
fn privileged_iopl_or_virtual_8086_flags_are_refused() {
    for flags in [1 << 12, 2 << 12, 3 << 12, 1 << 17] {
        assert_eq!(
            validate(
                Fault {
                    rflags: 0x202 | flags,
                    ..fault()
                },
                0x400123,
                true,
                0,
                42,
                43
            ),
            Err(Rejection::PrivilegedFlags)
        );
    }
}

#[test]
fn switches_before_and_after_the_last_counter_load_are_both_refused() {
    assert_eq!(
        validate(Fault { rax: 44, ..fault() }, 0x400123, true, 0, 42, 45),
        Err(Rejection::InterruptedWindow)
    );
    for at_receiver in [0, 42, 44, 45, 46] {
        assert_eq!(
            validate(fault(), 0x400123, true, 0, 42, at_receiver),
            Err(Rejection::InterruptedWindow)
        );
    }
}

#[test]
fn switch_counter_wraparound_does_not_create_a_valid_window() {
    assert_eq!(
        validate(
            Fault {
                rax: u64::MAX,
                ..fault()
            },
            0x400123,
            true,
            0,
            u64::MAX,
            0
        ),
        Err(Rejection::InterruptedWindow)
    );
}

#[test]
fn probe_uses_scoped_capabilities_and_the_normal_fault_snapshot_abi() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let source = std::fs::read_to_string(root.join("init/src/ioport_probe/mod.rs")).unwrap();
    let worker = source
        .split("fn worker() -> ! {")
        .nth(1)
        .unwrap()
        .split("fn recovered_worker")
        .next()
        .unwrap();
    assert!(
        worker.find("cnode_revoke(CHILD_PORT)").unwrap()
            < worker.find("denied_in(switches()").unwrap()
    );
    assert!(!worker.contains("yield_now()"));
    let compact: String = source.split_whitespace().collect();
    assert!(compact.contains("cnode_mint(PORT_GRANT,CHILD_ROOT,CHILD_PORT,"));
    assert!(compact.contains("tcb_fault_get_snapshot(WORKER,"));
    assert!(compact.contains("tcb_fault_reply_restart_at(WORKER,"));
    for instruction in ["popfq", "wrmsr", "reset_io_ports", "enable_io_port("] {
        assert!(
            !source.contains(instruction),
            "probe must use capability syscalls: {instruction}"
        );
    }
}
