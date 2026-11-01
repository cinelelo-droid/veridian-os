//! Narrow oracle for the Ring 3 revocation probe; no hardware access.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub vector: u64,
    pub address: u64,
    pub error: u64,
    pub rip: u64,
    pub rflags: u64,
    pub rax: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    NoPermittedIo,
    RevokeFailed,
    WrongFault,
    WrongInstruction,
    PrivilegedFlags,
    InterruptedWindow,
}

/// RAX is loaded from the RO switch counter immediately before the denied IN.
/// The receiver must observe exactly the fault handoff's one context switch.
/// Together the two samples reject an intervening switch even after the RAX
/// load, which could otherwise hide the old delayed-IOPB bug.
pub fn validate(
    fault: Fault,
    expected_rip: u64,
    permitted_io: bool,
    revoke_result: u64,
    before_revoke: u64,
    at_receiver: u64,
) -> Result<(), Rejection> {
    if !permitted_io {
        return Err(Rejection::NoPermittedIo);
    }
    if revoke_result != 0 {
        return Err(Rejection::RevokeFailed);
    }
    if fault.vector != 13 || fault.address != 0 || fault.error != 0 {
        return Err(Rejection::WrongFault);
    }
    if fault.rip != expected_rip {
        return Err(Rejection::WrongInstruction);
    }
    if fault.rflags & ((3 << 12) | (1 << 17)) != 0 {
        return Err(Rejection::PrivilegedFlags);
    }
    if fault.rax != before_revoke || before_revoke.checked_add(1) != Some(at_receiver) {
        return Err(Rejection::InterruptedWindow);
    }
    Ok(())
}
