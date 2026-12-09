//! # The Ring-3 host-duty contract for `SYS_VCPU_RUN` exits
//!
//! PORT NOTE (`orch/lane5-parity`, from `alpha/l5-linux-bridge`): the
//! decoder table is verbatim; the sixteen `VCPU_RUN_EXIT_*` codes it
//! names are ported into `shared/src/syscall_abi.rs` alongside it (this
//! line has no exit-class ABI of its own yet). The `vmm_smoke` dispatch
//! this decoder was built to drive does not exist on this line, so the
//! dispatch-binding pins live in `r_l5_exit_duty` only as the
//! host-runnable subset — the `vmm_smoke` references below describe the
//! origin tree, not this one.
//!
//! `SYS_VCPU_RUN` returns one word — the exit class — drawn from a
//! closed space of sixteen codes (`shared/src/syscall_abi.rs:1153-1172`,
//! `VCPU_RUN_EXIT_*`). The kernel's encoder is total
//! (`kernel/src/vm.rs` `VmExit::encode`, `:569`), but the **caller**
//! side has never had a typed decoder: `vmm_smoke/src/linux_leg.rs`
//! re-derives the meaning of each class inside a ~7 900-line `match
//! exit` whose last arm is a bare `_ =>` that logs and resumes the
//! guest (`:25608`), and `vmm_smoke/src/main.rs:222` `describe_exit`
//! maps the sixteen codes to log labels with a `_ => "UNRECOGNIZED"`
//! fallthrough. Both are silent-by-construction for anything outside
//! the table.
//!
//! This module is that decoder, as a contract: for every code the ABI
//! can return it states **the duty the host owes**, and for every code
//! it cannot return it refuses, naming the reason. It is deliberately
//! data, not behaviour — nothing in the run loop is rewired by its
//! existence (the inline arms stay authoritative until a lane replaces
//! them), and the pins assert the two agree on a corpus of exit codes.
//!
//! ## Totality
//!
//! [`decode`] is total over `u64`: the sixteen codes return
//! `Ok(Decoded)`; **everything else** returns
//! `Err(Refusal::OutOfSpace { raw })`, including `0` (never emitted —
//! the encoder's first code is 1) and every code above
//! [`RUN_EXIT_CLASS_COUNT`]. There is no `_ =>` that quietly classifies
//! an unknown code as "not much"; the unknown arm is the refusal.
//!
//! ## Duties
//!
//! | class | duty | what the host owes |
//! |---|---|---|
//! | `IO` | `EmulatePort` | answer the port access from the device model (or the dead-bus default) |
//! | `MSR` | `EmulateMsr` | apply the write where a door can express it, otherwise swallow-and-log with a named bound |
//! | `CPUID` | `AnswerCpuid` | answer from the feature table the guest was authored against |
//! | `EPT_VIOLATION`, `NPF` | `ResolveGuestAccess` | decide the GPA access: service (MMIO/lazy map) or refuse — never guess |
//! | `HALT`, `PAUSE` | `ResumeParked` | the guest parked; the host's policy decides whether to keep the run alive |
//! | `EXTERNAL_INTERRUPT` | `ResumeWakeup` | a delivery already happened; re-enter |
//! | `TIMER`, `KICK` | `ResumeWakeup` | host-originated wakeups; re-enter |
//! | `SHUTDOWN` | `Terminate(GuestShutdown)` | the guest ended itself |
//! | `INVALID_INSTRUCTION`, `EXCEPTION` | `Terminate(GuestFault)` | the guest cannot continue; the run is over |
//! | `DEBUG` | `Unhandled(Debug)` | a host-debugger exit; no LDD duty is defined |
//! | `UNKNOWN` | `Unhandled(KernelUnknown)` | the kernel could not classify the hardware exit |
//! | `NESTED_PAGING_FAILURE` | `Unhandled(NestedPagingFailure)` | the vendor's nested-fault channel; no LDD duty is defined |
//!
//! The last three are exactly the classes the inline match reaches only
//! through its `_` arm. Naming them is the point: `Unhandled` is a
//! statement (no duty is defined for this class here), not a
//! fallthrough that pretends to handle it.

use crate::syscall_abi::{
    VCPU_RUN_EXIT_CPUID, VCPU_RUN_EXIT_DEBUG, VCPU_RUN_EXIT_EPT_VIOLATION, VCPU_RUN_EXIT_EXCEPTION,
    VCPU_RUN_EXIT_EXTERNAL_INTERRUPT, VCPU_RUN_EXIT_HALT, VCPU_RUN_EXIT_INVALID_INSTRUCTION,
    VCPU_RUN_EXIT_IO, VCPU_RUN_EXIT_KICK, VCPU_RUN_EXIT_MSR, VCPU_RUN_EXIT_NESTED_PAGING_FAILURE,
    VCPU_RUN_EXIT_NPF, VCPU_RUN_EXIT_PAUSE, VCPU_RUN_EXIT_SHUTDOWN, VCPU_RUN_EXIT_TIMER,
    VCPU_RUN_EXIT_UNKNOWN,
};

/// Size of the closed exit-class space: `VCPU_RUN_EXIT_*` is `1..=16`.
pub const RUN_EXIT_CLASS_COUNT: u64 = 16;

/// Why a run code cannot be decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The code is outside the closed space `1..=RUN_EXIT_CLASS_COUNT`.
    /// `KIND` is what the ABI actually returned; a host that sees this
    /// has a kernel/caller disagreement, not a guest problem.
    OutOfSpace { raw: u64 },
}

/// The guest cannot continue; the run ends here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The guest executed a shutdown.
    GuestShutdown,
    /// The guest took a fault it cannot recover from.
    GuestFault,
}

/// A class this host defines **no** duty for, named rather than
/// swallowed by a catch-all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unhandled {
    /// `DEBUG`: a host-debugger exit.
    Debug,
    /// `UNKNOWN`: the kernel could not classify the hardware exit.
    KernelUnknown,
    /// `NESTED_PAGING_FAILURE`: the vendor nested-fault channel.
    NestedPagingFailure,
}

/// The duty the host owes for one run exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostDuty {
    /// Answer a guest port access.
    EmulatePort,
    /// Answer a guest MSR access.
    EmulateMsr,
    /// Answer a guest CPUID.
    AnswerCpuid,
    /// Decide a guest GPA access (`EPT_VIOLATION` / `NPF`).
    ResolveGuestAccess,
    /// The guest parked (`HALT` / `PAUSE`); resume or stop by policy.
    ResumeParked,
    /// A wakeup was consumed (`EXTERNAL_INTERRUPT` / `TIMER` / `KICK`).
    ResumeWakeup,
    /// The run is over; `Stop` says why.
    Terminate(Stop),
    /// No duty is defined for this class here; `Unhandled` says which.
    Unhandled(Unhandled),
}

impl HostDuty {
    /// Whether this class needs a *named* arm in any host dispatch —
    /// i.e. the host owes something. `Unhandled` classes are the ones a
    /// catch-all may legitimately cover (they are logged, not served).
    pub const fn is_named(&self) -> bool {
        !matches!(self, HostDuty::Unhandled(_))
    }

    /// Whether the run ends with this duty.
    pub const fn is_terminal(&self) -> bool {
        matches!(self, HostDuty::Terminate(_))
    }
}

/// One decoded run exit: the class, its ABI label, and the duty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decoded {
    /// The exit class as returned by `SYS_VCPU_RUN`.
    pub kind: u64,
    /// The label `vmm_smoke`'s `describe_exit` prints for this class.
    pub name: &'static str,
    /// What the host owes.
    pub duty: HostDuty,
}

/// Decode one `SYS_VCPU_RUN` exit class. Total over `u64`: the sixteen
/// ABI codes decode, everything else is `Refusal::OutOfSpace`. The
/// unknown arm is explicit and is the refusal — never a silent
/// classification.
pub const fn decode(kind: u64) -> Result<Decoded, Refusal> {
    let (name, duty) = match kind {
        VCPU_RUN_EXIT_IO => ("IO", HostDuty::EmulatePort),
        VCPU_RUN_EXIT_MSR => ("MSR", HostDuty::EmulateMsr),
        VCPU_RUN_EXIT_CPUID => ("CPUID", HostDuty::AnswerCpuid),
        VCPU_RUN_EXIT_EPT_VIOLATION => ("EPT_VIOLATION", HostDuty::ResolveGuestAccess),
        VCPU_RUN_EXIT_NPF => ("NPF", HostDuty::ResolveGuestAccess),
        VCPU_RUN_EXIT_HALT => ("HALT", HostDuty::ResumeParked),
        VCPU_RUN_EXIT_PAUSE => ("PAUSE", HostDuty::ResumeParked),
        VCPU_RUN_EXIT_EXTERNAL_INTERRUPT => ("EXTERNAL_INTERRUPT", HostDuty::ResumeWakeup),
        VCPU_RUN_EXIT_TIMER => ("TIMER", HostDuty::ResumeWakeup),
        VCPU_RUN_EXIT_KICK => ("KICK", HostDuty::ResumeWakeup),
        VCPU_RUN_EXIT_SHUTDOWN => ("SHUTDOWN", HostDuty::Terminate(Stop::GuestShutdown)),
        VCPU_RUN_EXIT_INVALID_INSTRUCTION => {
            ("INVALID_INSTRUCTION", HostDuty::Terminate(Stop::GuestFault))
        }
        VCPU_RUN_EXIT_EXCEPTION => ("EXCEPTION", HostDuty::Terminate(Stop::GuestFault)),
        VCPU_RUN_EXIT_DEBUG => ("DEBUG", HostDuty::Unhandled(Unhandled::Debug)),
        VCPU_RUN_EXIT_UNKNOWN => ("UNKNOWN", HostDuty::Unhandled(Unhandled::KernelUnknown)),
        VCPU_RUN_EXIT_NESTED_PAGING_FAILURE => (
            "NESTED_PAGING_FAILURE",
            HostDuty::Unhandled(Unhandled::NestedPagingFailure),
        ),
        raw => return Err(Refusal::OutOfSpace { raw }),
    };
    Ok(Decoded { kind, name, duty })
}

/// Whether `kind` is one of the sixteen codes the ABI defines.
pub const fn is_class(kind: u64) -> bool {
    kind >= 1 && kind <= RUN_EXIT_CLASS_COUNT
}

/// Whether a host dispatch must name `kind` in an arm of its own
/// (rather than covering it with a catch-all). Out-of-space codes are
/// not classes and must be refused, so they answer `false` here and are
/// checked by [`decode`].
pub const fn requires_named_arm(kind: u64) -> bool {
    match decode(kind) {
        Ok(d) => d.duty.is_named(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sixteen_codes_decode_and_nothing_else_does() {
        let mut seen = 0u64;
        for kind in 0..=64u64 {
            match decode(kind) {
                Ok(d) => {
                    assert_eq!(d.kind, kind);
                    assert!(is_class(kind), "code {kind} decoded but is not a class");
                    seen += 1;
                }
                Err(Refusal::OutOfSpace { raw }) => {
                    assert_eq!(raw, kind);
                    assert!(!is_class(kind), "class {kind} was refused");
                }
            }
        }
        assert_eq!(seen, RUN_EXIT_CLASS_COUNT, "class-space count");
    }

    #[test]
    fn zero_and_past_the_space_are_refused() {
        assert_eq!(decode(0), Err(Refusal::OutOfSpace { raw: 0 }));
        assert_eq!(
            decode(RUN_EXIT_CLASS_COUNT + 1),
            Err(Refusal::OutOfSpace {
                raw: RUN_EXIT_CLASS_COUNT + 1
            })
        );
        assert_eq!(
            decode(u64::MAX),
            Err(Refusal::OutOfSpace { raw: u64::MAX })
        );
    }

    #[test]
    fn the_duty_table_is_pinned() {
        let expect = [
            (VCPU_RUN_EXIT_IO, "IO", HostDuty::EmulatePort),
            (VCPU_RUN_EXIT_MSR, "MSR", HostDuty::EmulateMsr),
            (VCPU_RUN_EXIT_CPUID, "CPUID", HostDuty::AnswerCpuid),
            (VCPU_RUN_EXIT_EPT_VIOLATION, "EPT_VIOLATION", HostDuty::ResolveGuestAccess),
            (VCPU_RUN_EXIT_NPF, "NPF", HostDuty::ResolveGuestAccess),
            (VCPU_RUN_EXIT_HALT, "HALT", HostDuty::ResumeParked),
            (VCPU_RUN_EXIT_PAUSE, "PAUSE", HostDuty::ResumeParked),
            (VCPU_RUN_EXIT_EXTERNAL_INTERRUPT, "EXTERNAL_INTERRUPT", HostDuty::ResumeWakeup),
            (VCPU_RUN_EXIT_TIMER, "TIMER", HostDuty::ResumeWakeup),
            (VCPU_RUN_EXIT_KICK, "KICK", HostDuty::ResumeWakeup),
            (VCPU_RUN_EXIT_SHUTDOWN, "SHUTDOWN", HostDuty::Terminate(Stop::GuestShutdown)),
            (VCPU_RUN_EXIT_INVALID_INSTRUCTION, "INVALID_INSTRUCTION", HostDuty::Terminate(Stop::GuestFault)),
            (VCPU_RUN_EXIT_EXCEPTION, "EXCEPTION", HostDuty::Terminate(Stop::GuestFault)),
            (VCPU_RUN_EXIT_DEBUG, "DEBUG", HostDuty::Unhandled(Unhandled::Debug)),
            (VCPU_RUN_EXIT_UNKNOWN, "UNKNOWN", HostDuty::Unhandled(Unhandled::KernelUnknown)),
            (VCPU_RUN_EXIT_NESTED_PAGING_FAILURE, "NESTED_PAGING_FAILURE", HostDuty::Unhandled(Unhandled::NestedPagingFailure)),
        ];
        assert_eq!(expect.len() as u64, RUN_EXIT_CLASS_COUNT);
        for (kind, name, duty) in expect {
            let d = decode(kind).expect("class decodes");
            assert_eq!(d.name, name, "label for {kind}");
            assert_eq!(d.duty, duty, "duty for {kind}");
        }
    }

    #[test]
    fn the_unhandled_set_is_exactly_three() {
        let mut unhandled = 0;
        for kind in 1..=RUN_EXIT_CLASS_COUNT {
            let d = decode(kind).unwrap();
            if d.duty.is_named() {
                assert!(requires_named_arm(kind));
            } else {
                assert!(!requires_named_arm(kind));
                unhandled += 1;
            }
        }
        assert_eq!(unhandled, 3, "DEBUG + UNKNOWN + NESTED_PAGING_FAILURE");
        assert_eq!(requires_named_arm(0), false);
        assert_eq!(requires_named_arm(RUN_EXIT_CLASS_COUNT + 1), false);
    }

    #[test]
    fn terminality_is_the_two_stops() {
        assert!(decode(VCPU_RUN_EXIT_SHUTDOWN).unwrap().duty.is_terminal());
        assert!(decode(VCPU_RUN_EXIT_EXCEPTION).unwrap().duty.is_terminal());
        assert!(
            decode(VCPU_RUN_EXIT_INVALID_INSTRUCTION)
                .unwrap()
                .duty
                .is_terminal()
        );
        for kind in [VCPU_RUN_EXIT_IO, VCPU_RUN_EXIT_HALT, VCPU_RUN_EXIT_KICK] {
            assert!(!decode(kind).unwrap().duty.is_terminal(), "{kind}");
        }
    }
}
