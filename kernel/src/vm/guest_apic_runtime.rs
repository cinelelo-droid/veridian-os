//! Opt-in ICR transport. The scalar syscall ABI and row-56 broadcast stay intact.
//! The caller holds only its own vCPU latch. The bus never takes a sibling latch.

use super::*;
use crate::guest_apic::{Disposition, Event};

#[path = "../../../vmm_smoke/src/boot/insn.rs"]
#[allow(dead_code)]
mod insn;

pub struct Claim {
    vm: *mut VmObject,
    target: usize,
    event: Option<Event>,
}

impl Claim {
    pub fn encoding(&self) -> u64 {
        self.event.map(Event::encoding).unwrap_or(0)
    }

    pub fn complete(&mut self, interrupted: bool) {
        if let Some(event) = self.event.take() {
            // SAFETY: `self.vm` names the pinned live `VmObject` the `Claim` was minted on; shared reborrow locks the bus.
            let mut bus = unsafe { &(*self.vm).guest_apic }.lock();
            if interrupted {
                bus.local[self.target].failed(event);
            } else {
                bus.local[self.target].accepted(event);
            }
            crate::serial_println!(
                "[HYP] concurrency inject: target={} event={:?} accepted={}",
                self.target,
                event,
                !interrupted
            );
        }
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Some(event) = self.event.take() {
            // SAFETY: `self.vm` names the pinned live `VmObject` the `Claim` was minted on; shared reborrow locks the bus.
            unsafe { &(*self.vm).guest_apic }.lock().local[self.target].failed(event);
        }
    }
}

pub fn claim(vm: *mut VmObject, target: usize, flags: u64, shadow: u64, occupied: bool) -> Claim {
    let event = if occupied {
        None
    } else {
        // SAFETY: `vm` names the pinned live `VmObject` per the run arm's contract; `target` < MAX_VCPUS_PER_VM by the vCPU table bound.
        unsafe { &(*vm).guest_apic }.lock().local[target].take(flags, shadow)
    };
    Claim { vm, target, event }
}

/// An intercepted HLT has retired but no following guest instruction may run
/// until an interrupt is deliverable. Empty polling preserves the HLT marker.
pub fn sleeping(vcpu: *mut VcpuObject, vm: *mut VmObject) -> Result<bool, VmmError> {
    // SAFETY: `vcpu` names the pinned live object; the run arm calls `sleeping` under the held latch.
    let v = unsafe { &mut *vcpu };
    // SAFETY: `rdtsc` -- TSC read intrinsic, always available in kernel context.
    let now = unsafe { core::arch::x86_64::_rdtsc() };
    // SAFETY: `vm` names the pinned live object; shared reborrow locks the bus under the held latch.
    unsafe { &(*vm).guest_apic }.lock().local[v.table_slot as usize].tick_deadline(now);
    if !v.last_exit_hlt {
        return Ok(false);
    }
    let flags = v.reg_read(VcpuReg::Rflags)?;
    let shadow = match &v.backend_state {
        #[cfg(feature = "hypervisor-vmx")]
        VcpuBackendState::Vmx { vmcs, .. } => vmcs.sregs.evolved.interruptibility,
        #[cfg(feature = "hypervisor-svm")]
        VcpuBackendState::Svm { vmcb, .. } => {
            if vmcb.read_u64(0x68).map_err(svm_err_to_vmm)? & 1 != 0 {
                3
            } else {
                0
            }
        }
        _ => 0,
    };
    let deliverable = |vector: u8| vector < 32 || (flags & 0x200 != 0 && shadow & 3 == 0);
    let legacy = v.staged_inject.is_some_and(deliverable)
        || v.staged_inject_tail
            .iter()
            .any(|(vector, _)| deliverable(*vector))
        // SAFETY: `vm` names the pinned live object; `pending_vector` read under the held latch.
        || (unsafe { (*vm).irq_injection.pending_vector }.is_some_and(deliverable)
            // F-IRQ-7: a designated latch wakes only its destination.
            && !matches!(
                // SAFETY: `vm` names the pinned live object; `pending_dest` read under the held latch.
                unsafe { (*vm).irq_injection.pending_dest },
                Some(d) if d != v.table_slot
            ));
    #[cfg(feature = "hypervisor-svm")]
    let legacy = legacy
        || match &v.backend_state {
            VcpuBackendState::Svm { vmcb, .. } => {
                vmcb.read_int_control().map_err(svm_err_to_vmm)? & 0x100 != 0
                    && flags & 0x200 != 0
                    && shadow & 3 == 0
            }
            _ => false,
        };
    // SAFETY: `vm` names the pinned live object; shared reborrow locks the bus.
    let bus = unsafe { &(*vm).guest_apic }.lock();
    static SLEEP_LOG: [AtomicU64; MAX_VCPUS_PER_VM] =
        [const { AtomicU64::new(0) }; MAX_VCPUS_PER_VM];
    let polls = SLEEP_LOG[v.table_slot as usize].fetch_add(1, Ordering::Relaxed);
    if polls < 8 || polls.is_power_of_two() {
        let rip = v.reg_read(VcpuReg::Rip).unwrap_or(0);
        crate::serial_println!("[HYP] concurrency sleep: target={} rip={:#x} flags={:#x} shadow={:#x} legacy={} local={:?}",
            v.table_slot, rip, flags, shadow, legacy, bus.local[v.table_slot as usize]);
    }
    Ok(!legacy
        && bus.local[v.table_slot as usize]
            .peek(flags, shadow)
            .is_none())
}

fn byte(gmem: &GuestMemoryObject, gpa: u64) -> Option<u8> {
    let m = gmem
        .mappings
        .iter()
        .find(|m| m.covers_gpa(gpa) && !m.uc && m.perms & 1 != 0)?;
    let hpa = m.hpa_base.checked_add(gpa - m.gpa_base)?;
    let va = crate::acpi::phys_to_virt(hpa).ok()?;
    // SAFETY: `va` is the direct-map window of the mapping's `hpa` resolved through `phys_to_virt`; volatile byte read inside the frame.
    Some(unsafe { (va as *const u8).read_volatile() })
}

fn qword(gmem: &GuestMemoryObject, gpa: u64) -> Option<u64> {
    let mut bytes = [0; 8];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = byte(gmem, gpa.checked_add(i as u64)?)?;
    }
    Some(u64::from_le_bytes(bytes))
}

/// Four-level long-mode walk only. Unsupported modes stay on the existing
/// userspace trap path; no decode length or effective address is guessed.
fn linear(gmem: &GuestMemoryObject, cr3: u64, va: u64) -> Option<u64> {
    if va >> 48 != if va & (1 << 47) != 0 { 0xffff } else { 0 } {
        return None;
    }
    let mut base = cr3 & 0x000f_ffff_ffff_f000;
    for shift in [39, 30, 21, 12] {
        let e = qword(gmem, base.checked_add(((va >> shift) & 511) * 8)?)?;
        if e & 1 == 0 {
            return None;
        }
        if (shift == 30 || shift == 21) && e & 128 != 0 {
            let mask = (1u64 << shift) - 1;
            return Some((e & 0x000f_ffff_ffff_f000 & !mask) | (va & mask));
        }
        base = e & 0x000f_ffff_ffff_f000;
    }
    Some(base | (va & 4095))
}

fn store(v: &mut VcpuObject, gmem: &GuestMemoryObject) -> Option<(u32, u64)> {
    if v.sreg_read(VcpuSreg::Efer).ok()? & 0x400 == 0
        || v.sreg_read(VcpuSreg::Cr4).ok()? & (1 << 12) != 0
    {
        return None;
    }
    let rip = v.reg_read(VcpuReg::Rip).ok()?;
    let cr3 = v.sreg_read(VcpuSreg::Cr3).ok()?;
    let mut bytes = [0; 15];
    let mut have = 0;
    for (i, b) in bytes.iter_mut().enumerate() {
        let Some(gpa) = rip
            .checked_add(i as u64)
            .and_then(|va| linear(gmem, cr3, va))
        else {
            break;
        };
        let Some(value) = byte(gmem, gpa) else {
            break;
        };
        *b = value;
        have += 1;
    }
    let decoded = insn::decode(&bytes, have)?;
    let value = match decoded.op {
        insn::Op::Write { gpr, size: 4 } => v
            .reg_read(VcpuReg::from_u64(insn::DOOR_GPR[gpr as usize] as u64)?)
            .ok()?,
        insn::Op::WriteImm { imm, size: 4 } => imm,
        _ => return None,
    };
    Some((value as u32, rip.checked_add(decoded.len as u64)?))
}

/// Fixed/lowest/NMI ICR and EOI stores finish inside the kernel, then report
/// the hardware reason through the existing Unknown exit. Configuration and
/// startup stores only update an idempotent shadow and retain their old trap.
pub fn observe(
    vcpu: *mut VcpuObject,
    vm: *mut VmObject,
    gmem: *mut GuestMemoryObject,
    exit: VmExit,
) -> Result<VmExit, VmmError> {
    // SAFETY: `vcpu` names the pinned live object; the run arm calls `observe` under the held latch.
    let v = unsafe { &mut *vcpu };
    let target = v.table_slot as usize;
    let (offset, value, next, raw, x2) = match exit {
        VmExit::Msr {
            index: 0x6e0,
            write: true,
            value,
        } => (0xffff, value, None, 0, true),
        VmExit::EptViolation { gpa, .. } | VmExit::Npf { gpa, .. }
            if (0xfee0_0000..0xfee0_1000).contains(&gpa) =>
        {
            // SAFETY: `gmem` names the pinned live `GuestMemoryObject` per `observe`'s contract; shared reborrow for the store decode.
            let Some((value, next)) = store(v, unsafe { &*gmem }) else {
                static DECODE_LOG: AtomicU64 = AtomicU64::new(0);
                if DECODE_LOG.fetch_add(1, Ordering::Relaxed) < 32 {
                    let rip = v.reg_read(VcpuReg::Rip).unwrap_or(0);
                    let cr3 = v.sreg_read(VcpuSreg::Cr3).unwrap_or(0);
                    let efer = v.sreg_read(VcpuSreg::Efer).unwrap_or(0);
                    let cr4 = v.sreg_read(VcpuSreg::Cr4).unwrap_or(0);
                    // SAFETY: `gmem` names the pinned live `GuestMemoryObject` per `observe`'s contract; shared reborrow for the linear walk.
                    let code = linear(unsafe { &*gmem }, cr3, rip)
                        // SAFETY: `gmem` names the pinned live `GuestMemoryObject` per `observe`'s contract; shared reborrow for the qword read.
                        .and_then(|gpa| qword(unsafe { &*gmem }, gpa));
                    crate::serial_println!("[HYP] concurrency decode defer: target={} gpa={:#x} rip={:#x} cr3={:#x} cr4={:#x} efer={:#x} code={:?}",
                        target, gpa, rip, cr3, cr4, efer, code);
                }
                return Ok(exit);
            };
            (
                gpa - 0xfee0_0000,
                u64::from(value),
                Some(next),
                if matches!(exit, VmExit::Npf { .. }) {
                    0x400
                } else {
                    48
                },
                false,
            )
        }
        VmExit::Msr {
            index,
            write: true,
            value,
        } if (0x800..=0x83f).contains(&index) => (
            u64::from(index - 0x800) * 16,
            value,
            None,
            if matches!(v.backend_state, VcpuBackendState::Svm { .. }) {
                0x7c
            } else {
                32
            },
            true,
        ),
        _ => return Ok(exit),
    };
    // SAFETY: `vm` names the pinned live object; shared reborrow locks the bus under the held latch.
    let mut bus = unsafe { &(*vm).guest_apic }.lock();
    // F-IRQ-6: the EOI arm reports the vector it retired -- every
    // other complete arm leaves the pair empty.
    let mut eoi_vector = None;
    let mut eoi_seen = false;
    // F-VR-6 (corr-w25-vcpu-lifecycle-order): the complete arms' RIP
    // advance is the only fallible step -- it runs BEFORE the shadow
    // side-effects commit, still inside the critical section, so a
    // refused `set_guest_rip` propagates with every LAPIC state
    // untouched (the reset transaction's all-or-nothing shape; the
    // F-VD-2 effect-before-retire ordering). `retires` names the
    // arms that can complete: the EOI arm always does; the ICR-low
    // arm completes exactly when `send` would Deliver, which the
    // read-only `targets` surface and the legality predicate decide
    // without mutating.
    let retires = match offset {
        0xb0 => true,
        0x300 if matches!((value >> 8) & 7, 0 | 1 | 4) => {
            let icr = if x2 {
                value
            } else {
                (u64::from(bus.local[target].icr_high) << 32) | value
            };
            let low = icr as u32;
            !(((low >> 8) & 7) != 4 && (low as u8) < 16)
                && bus.targets(target, icr, x2, bus.populated).is_some()
        }
        _ => false,
    };
    if retires {
        if let Some(next) = next {
            v.reg_write(VcpuReg::Rip, next)?;
        }
    }
    let complete = match offset {
        0x80 => {
            bus.local[target].tpr = value as u8;
            false
        }
        0xb0 => {
            eoi_seen = true;
            eoi_vector = bus.local[target].eoi();
            true
        }
        0xd0 if !x2 => {
            bus.local[target].ldr = value as u32;
            false
        }
        0xe0 if !x2 => {
            bus.local[target].dfr = value as u32;
            false
        }
        0xf0 => {
            bus.local[target].enabled = value & 0x100 != 0;
            false
        }
        0x310 if !x2 => {
            bus.local[target].icr_high = value as u32;
            false
        }
        0x320 => {
            bus.local[target].timer_lvt = value as u32;
            false
        }
        0x380 => {
            // Intel SDM: initial-count writes are ignored in deadline mode.
            if (bus.local[target].timer_lvt >> 17) & 3 != 2 {
                bus.local[target].timer_initial = value;
                bus.local[target].timer_current = value;
            }
            false
        }
        0x3e0 => {
            bus.local[target].timer_divide = value as u32;
            false
        }
        0xffff => {
            bus.local[target].deadline = value;
            false
        }
        0x300 if matches!((value >> 8) & 7, 0 | 1 | 4) => {
            let icr = if x2 {
                value
            } else {
                (u64::from(bus.local[target].icr_high) << 32) | value
            };
            let populated = bus.populated;
            match bus.send(target, icr, x2, populated) {
                Disposition::Delivered(recipients) => {
                    let other_parked = (0..crate::guest_apic::MAX_APICS).fold(0u16, |mask, id| {
                        if id != target && recipients & (1 << id) != 0 && bus.local[id].halted {
                            mask | (1 << id)
                        } else {
                            mask
                        }
                    });
                    crate::serial_println!("[HYP] concurrency ICR: sender={} raw={:#x} targets={:#x} shorthand={} dest={} other-parked={:#x}",
                        target, icr, recipients, (value >> 18) & 3, if x2 { icr >> 32 } else { icr >> 56 }, other_parked);
                    true
                }
                _ => false,
            }
        }
        _ => false,
    };
    drop(bus);
    if complete {
        if eoi_seen {
            // F-IRQ-6 (corr-w25-irq-delivery-fixes): the EOI-complete
            // exit carries the retired vector in the payload register
            // the plain Unknown arm always zeroed -- the VMM bridges
            // it into the IOAPIC remote-IRR clear.
            Ok(VmExit::Eoi {
                raw,
                vector: eoi_vector.unwrap_or(0),
            })
        } else {
            Ok(VmExit::Unknown { raw })
        }
    } else {
        Ok(exit)
    }
}
