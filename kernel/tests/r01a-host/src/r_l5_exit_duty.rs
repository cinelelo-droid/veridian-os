//! Lane 5 (`alpha/l5-linux-bridge`, Wave-2 port) — pins for the typed
//! `SYS_VCPU_RUN` exit -> host-duty contract in
//! `shared/src/run_exit_duty.rs`.
//!
//! PORT SCOPE (adapted to this line): this file keeps the **host-runnable
//! subset** of the origin pins — the value/space pins over the decoder
//! itself plus the module house-discipline pin. DROPPED, not weakened:
//! the six dispatch-binding pins (`the_run_loop_dispatches_on_the_decoder`,
//! `the_pre_decoder_class_match_is_gone`,
//! `every_duty_variant_has_exactly_one_arm`,
//! `every_body_is_still_under_its_own_duty`,
//! `nested_class_lists_match_the_decoder_table`,
//! `labels_match_describe_exit`) parse `vmm_smoke/src/linux_leg.rs` and
//! `vmm_smoke/src/main.rs`, which do not exist on this line. Rebuilding
//! that seam here would be guest-wiring scope expansion (deferred per the
//! Wave-2 ruling: LDD guest daemon + vbridge wire stay deferred until the
//! Native Alpha path boots). Re-attach those pins — verbatim from the
//! origin branch — when a `run_exit_duty::decode` call site lands.

#[cfg(test)]
mod tests {
    use crate::run_exit_duty::{self as d, HostDuty, Refusal, Stop, Unhandled};
    use crate::source_pins::read_anchor;

    const DUTY_RS: &str = "shared/src/run_exit_duty.rs";

    // ── 1. Value / space (origin contract pins, verbatim) ──────────

    #[test]
    fn class_space_is_closed_and_literal() {
        assert_eq!(d::RUN_EXIT_CLASS_COUNT, 16, "class-space size");
        assert_eq!(crate::syscall_abi::VCPU_RUN_EXIT_KICK, 16);
        assert!(d::is_class(1) && d::is_class(16));
        assert!(!d::is_class(0) && !d::is_class(17));
        for kind in 0..=1024u64 {
            match d::decode(kind) {
                Ok(dec) => {
                    assert_eq!(dec.kind, kind);
                    assert!((1..=16).contains(&kind), "{kind} decoded out of space");
                    assert!(!dec.name.is_empty());
                    assert!(dec.name.chars().all(|c| c.is_ascii_uppercase() || c == '_'));
                }
                Err(Refusal::OutOfSpace { raw }) => {
                    assert_eq!(raw, kind);
                    assert!(!d::is_class(kind), "{kind} refused but in space");
                }
            }
        }
        assert_eq!(d::decode(u64::MAX), Err(Refusal::OutOfSpace { raw: u64::MAX }));
    }

    #[test]
    fn duty_table_is_literal() {
        let expect = [
            (1u64, "HALT", HostDuty::ResumeParked),
            (2, "PAUSE", HostDuty::ResumeParked),
            (3, "IO", HostDuty::EmulatePort),
            (4, "MSR", HostDuty::EmulateMsr),
            (5, "CPUID", HostDuty::AnswerCpuid),
            (6, "EXCEPTION", HostDuty::Terminate(Stop::GuestFault)),
            (7, "EPT_VIOLATION", HostDuty::ResolveGuestAccess),
            (8, "NPF", HostDuty::ResolveGuestAccess),
            (9, "SHUTDOWN", HostDuty::Terminate(Stop::GuestShutdown)),
            (
                10,
                "INVALID_INSTRUCTION",
                HostDuty::Terminate(Stop::GuestFault),
            ),
            (11, "EXTERNAL_INTERRUPT", HostDuty::ResumeWakeup),
            (12, "TIMER", HostDuty::ResumeWakeup),
            (
                13,
                "NESTED_PAGING_FAILURE",
                HostDuty::Unhandled(Unhandled::NestedPagingFailure),
            ),
            (14, "DEBUG", HostDuty::Unhandled(Unhandled::Debug)),
            (15, "UNKNOWN", HostDuty::Unhandled(Unhandled::KernelUnknown)),
            (16, "KICK", HostDuty::ResumeWakeup),
        ];
        for (kind, name, want) in expect {
            let dec = d::decode(kind).expect("class decodes");
            assert_eq!(dec.name, name, "label for code {kind}");
            assert_eq!(dec.duty, want, "duty for code {kind}");
        }
    }

    #[test]
    fn refusals_are_typed_not_silent() {
        for raw in [0u64, 17, 18, 255, 1 << 32, u64::MAX] {
            assert_eq!(d::decode(raw), Err(Refusal::OutOfSpace { raw }), "{raw}");
        }
    }

    // ── 2. House discipline (origin pin, verbatim) ──────────────────

    #[test]
    fn the_decoder_module_stays_no_std_and_alloc_free() {
        let src = read_anchor(DUTY_RS);
        let (surface, _) = src
            .split_once("#[cfg(test)]")
            .expect("the module keeps its unit tests under one cfg(test)");
        for banned in ["unsafe", "alloc::", "std::", "Vec<", "Box<"] {
            assert!(
                !surface.contains(banned),
                "`{banned}` breaks the contract module's no_std/alloc-free rule"
            );
        }
    }
}
