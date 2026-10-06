//! Exact production COPY/MINT arms and row-23 result mapping.
//! The surrounding scheduler/frame setup is a host fixture. Revoke's
//! ambient pending-reclaim/IRQ drains are outside this CNode-only product.
use crate::cap::capability::{CapRights, CapType, Capability};
use crate::sched::scheduler;
use crate::syscall::abi::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub rax: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub r10: u64,
    pub r8: u64,
}
#[rustfmt::skip]
pub(super) fn current_cspace_root() -> Result<Capability, &'static str> {
    let idx = scheduler::current_thread_idx().ok_or("no current thread")?;
    let root = scheduler::with_tcb_mut(idx, |tcb| tcb.cspace_root.clone())
        .and_then(|v| v)
        .ok_or("thread has no CSpace root")?;
    if root.cap_type != CapType::CNode {
        return Err("thread CSpace root is not a CNode capability");
    }
    // REV-01: the stored root must still name the exact live CNode on a
    // live edge — a recycled or revoked root can never be walked.
    if !crate::cap::space::cap_still_live(&root) {
        return Err("thread CSpace root is dead or recycled");
    }
    Ok(root)
}
#[rustfmt::skip]
pub fn dispatch(frame: &mut Frame) -> u64 {
    match frame.rax {
SYS_CNODE_COPY => {
            // RDI = source cap CPtr
            // RSI = destination CNode CPtr
            // RDX = destination slot index
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(slot) => slot,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_COPY: invalid destination slot");
                    return u64::MAX;
                }
            };

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_COPY: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::copy_cap_to_cnode_slot(
                &root,
                frame.rdi,
                frame.rsi,
                dest_slot,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_COPY: {}", err);
                    u64::MAX
                }
            }
        }
SYS_CNODE_MINT => {
            // RDI = source cap CPtr
            // RSI = destination CNode CPtr
            // RDX = destination slot index
            // R10 = new rights bits
            // R8  = badge value
            let dest_slot = match usize::try_from(frame.rdx) {
                Ok(slot) => slot,
                Err(_) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: invalid destination slot");
                    return u64::MAX;
                }
            };
            // a-fp-corr (F-FP-1-3): decode the width — a bare `as u32`
            // truncation let a ≥2³² r10 alias legal rights bits before
            // from_bits' own mask ran (the sys-corr try_from convention).
            let new_rights = match u32::try_from(frame.r10) {
                Ok(bits) => CapRights::from_bits(bits),
                Err(_) => {
                    crate::serial_println!(
                        "[SYSCALL] SYS_CNODE_MINT: invalid rights bits {}",
                        frame.r10
                    );
                    return u64::MAX;
                }
            };
            let badge = frame.r8;

            let root = match current_cspace_root() {
                Ok(cap) => cap,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    return u64::MAX;
                }
            };

            match crate::cap::space::mint_cap_to_cnode_slot(
                &root,
                frame.rdi,
                frame.rsi,
                dest_slot,
                new_rights,
                badge,
            ) {
                Ok(()) => 0,
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_MINT: {}", err);
                    u64::MAX
                }
            }
        }
        _ => panic!("door outside CNode COPY/MINT scope"),
    }
}
#[rustfmt::skip]
pub fn revoke(frame: &mut Frame) -> u64 {
    let root = match current_cspace_root() {
        Ok(cap) => cap,
        Err(_) => return u64::MAX,
    };
let result = match crate::cap::space::revoke_cap_in_slot(&root, frame.rdi) {
                Ok((removed_ioport, retained)) => {
                    if removed_ioport {
                        recompute_ioport_ranges();
                    }
                    // A-19-5: success-with-information — Phase A removed the
                    // authority either way; report a retained Phase B object.
                    if retained > 0 {
                        SYS_ERR_RECLAIM_RETAINED
                    } else {
                        0
                    }
                }
                Err(err) => {
                    crate::serial_println!("[SYSCALL] SYS_CNODE_REVOKE: {}", err);
                    u64::MAX
                }
            };
    result
}
fn recompute_ioport_ranges() {
    panic!("STOP (d): IoPort reclamation outside CNode product");
}
